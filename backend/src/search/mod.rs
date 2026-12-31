//! Project search: SQLite FTS5 with typo tolerance, tag and format filters
//! and cursor based pagination.

pub mod fuzzy;
pub mod query;

use std::collections::HashMap;

use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, QueryBuilder, Sqlite, SqlitePool};

use crate::error::{Error, Result};
use crate::library::file_kind::{self, FileKind};
use crate::library::from_ms;
use crate::library::model::{Page, ProjectSummary};
use crate::text::{self, SearchToken};
use query::ParsedQuery;

pub const DEFAULT_LIMIT: u32 = 24;
pub const MAX_LIMIT: u32 = 100;
/// Close vocabulary words added to each searched word.
const EXPANSIONS_PER_WORD: usize = 12;
/// Column weights for ranking: name, tags, description, files, notes.
const RANK: &str = "bm25(projects_fts, 10.0, 6.0, 3.0, 2.0, 1.0)";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    /// Best match first (default when searching text, otherwise `updated`).
    #[default]
    Relevance,
    /// Recently updated first.
    Updated,
    /// Recently created first.
    Created,
    /// Alphabetical.
    Name,
}

#[derive(Debug, Clone, Default)]
pub struct SearchRequest {
    pub query: String,
    pub sort: Option<Sort>,
    /// Opaque cursor returned as `next_cursor` by the previous page.
    pub cursor: Option<String>,
    pub limit: Option<u32>,
}

impl SearchRequest {
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            ..Default::default()
        }
    }
}

fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}

/// Builds the FTS5 `MATCH` expression for the free text part of a query:
/// every word must match, either as a prefix or as one of its close
/// vocabulary words. CJK text and quoted input are matched as phrases.
pub fn match_expression(parsed: &ParsedQuery, vocabulary: &[String]) -> Option<String> {
    let mut clauses = Vec::new();
    for term in &parsed.terms {
        let tokens = text::search_tokens(&term.text);
        if tokens.is_empty() {
            continue;
        }
        if term.phrase {
            let words: Vec<String> = tokens
                .iter()
                .flat_map(|t| match t {
                    SearchToken::Word(w) => vec![w.clone()],
                    SearchToken::Cjk(chars) => chars.iter().map(char::to_string).collect(),
                })
                .collect();
            clauses.push(quote(&words.join(" ")));
            continue;
        }
        for token in tokens {
            match token {
                SearchToken::Word(word) => {
                    let mut alternatives = vec![format!("{}*", quote(&word))];
                    alternatives.extend(
                        fuzzy::expand(&word, vocabulary, EXPANSIONS_PER_WORD)
                            .iter()
                            .map(|w| quote(w)),
                    );
                    clauses.push(if alternatives.len() == 1 {
                        alternatives.remove(0)
                    } else {
                        format!("({})", alternatives.join(" OR "))
                    });
                }
                SearchToken::Cjk(chars) => {
                    let phrase: Vec<String> = chars.iter().map(char::to_string).collect();
                    clauses.push(quote(&phrase.join(" ")));
                }
            }
        }
    }
    (!clauses.is_empty()).then(|| clauses.join(" AND "))
}

fn push_filters(qb: &mut QueryBuilder<Sqlite>, parsed: &ParsedQuery, match_expr: Option<&str>) {
    qb.push(" WHERE 1 = 1");
    if let Some(expr) = match_expr {
        qb.push(" AND projects_fts MATCH ").push_bind(expr.to_string());
    }
    let tag_clause = |qb: &mut QueryBuilder<Sqlite>, keys: &[String], negated: bool| {
        qb.push(if negated { " AND NOT EXISTS" } else { " AND EXISTS" });
        qb.push(
            " (SELECT 1 FROM project_tags pt JOIN tags t ON t.id = pt.tag_id
               WHERE pt.project_id = p.id AND t.key IN (",
        );
        let mut list = qb.separated(", ");
        for key in keys {
            list.push_bind(key.clone());
        }
        qb.push("))");
    };
    for group in &parsed.tag_groups {
        tag_clause(qb, group, false);
    }
    if !parsed.excluded_tags.is_empty() {
        tag_clause(qb, &parsed.excluded_tags, true);
    }
    if !parsed.extensions.is_empty() {
        qb.push(" AND EXISTS (SELECT 1 FROM files f WHERE f.project_id = p.id AND f.extension IN (");
        let mut list = qb.separated(", ");
        for ext in &parsed.extensions {
            list.push_bind(ext.clone());
        }
        qb.push("))");
    }
}

#[derive(FromRow)]
struct SummaryRow {
    id: i64,
    uid: String,
    slug: String,
    name: String,
    description: String,
    created_at: i64,
    updated_at: i64,
    file_count: i64,
    formats: Option<String>,
    cover_file_id: Option<i64>,
}

fn decode_cursor(cursor: Option<&str>) -> Result<i64> {
    match cursor.filter(|c| !c.is_empty()) {
        None => Ok(0),
        Some(c) => c
            .parse::<i64>()
            .ok()
            .filter(|n| *n >= 0)
            .ok_or_else(|| Error::bad_request("invalid cursor")),
    }
}

/// Runs a search request.
pub async fn run(
    pool: &SqlitePool,
    vocabulary: &[String],
    request: &SearchRequest,
) -> Result<Page<ProjectSummary>> {
    let parsed = query::parse(&request.query);
    let match_expr = match_expression(&parsed, vocabulary);
    let sort = match (request.sort, match_expr.is_some()) {
        (None | Some(Sort::Relevance), true) => Sort::Relevance,
        (None | Some(Sort::Relevance), false) => Sort::Updated,
        (Some(sort), _) => sort,
    };
    let offset = decode_cursor(request.cursor.as_deref())?;
    let limit = i64::from(request.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT));
    let from = if match_expr.is_some() {
        " FROM projects p JOIN projects_fts ON projects_fts.rowid = p.id"
    } else {
        " FROM projects p"
    };

    let mut count = QueryBuilder::<Sqlite>::new("SELECT COUNT(*)");
    count.push(from);
    push_filters(&mut count, &parsed, match_expr.as_deref());
    let total: i64 = count.build_query_scalar().fetch_one(pool).await?;

    let thumbnail_exts = file_kind::MESH_EXTENSIONS
        .iter()
        .map(|e| format!("'{e}'"))
        .collect::<Vec<_>>()
        .join(", ");
    let image = FileKind::Image.as_str();
    let mut select = QueryBuilder::<Sqlite>::new(format!(
        "SELECT p.id, p.uid, p.slug, p.name, p.description, p.created_at, p.updated_at,
            (SELECT COUNT(*) FROM files f WHERE f.project_id = p.id) AS file_count,
            (SELECT group_concat(DISTINCT f.extension) FROM files f WHERE f.project_id = p.id) AS formats,
            COALESCE(
              (SELECT f.id FROM files f WHERE f.project_id = p.id AND f.path = p.cover_path
                 AND (f.kind = '{image}' OR f.extension IN ({thumbnail_exts}))),
              (SELECT f.id FROM files f WHERE f.project_id = p.id AND f.kind = '{image}' ORDER BY f.path LIMIT 1),
              (SELECT f.id FROM files f WHERE f.project_id = p.id AND f.extension IN ({thumbnail_exts})
                 ORDER BY f.path LIMIT 1)
            ) AS cover_file_id"
    ));
    select.push(from);
    push_filters(&mut select, &parsed, match_expr.as_deref());
    select.push(match sort {
        Sort::Relevance => format!(" ORDER BY {RANK}, p.updated_at DESC, p.id DESC"),
        Sort::Updated => " ORDER BY p.updated_at DESC, p.id DESC".to_string(),
        Sort::Created => " ORDER BY p.created_at DESC, p.id DESC".to_string(),
        Sort::Name => " ORDER BY p.name COLLATE NOCASE ASC, p.id ASC".to_string(),
    });
    select
        .push(" LIMIT ")
        .push_bind(limit)
        .push(" OFFSET ")
        .push_bind(offset);
    let rows: Vec<SummaryRow> = select.build_query_as().fetch_all(pool).await?;

    let mut tags = page_tags(pool, &rows).await?;
    let items: Vec<ProjectSummary> = rows
        .into_iter()
        .map(|row| {
            let mut formats: Vec<String> = row
                .formats
                .unwrap_or_default()
                .split(',')
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect();
            formats.sort();
            ProjectSummary {
                tags: tags.remove(&row.id).unwrap_or_default(),
                id: row.uid,
                slug: row.slug,
                name: row.name,
                description: row.description,
                file_count: row.file_count,
                formats,
                cover_file_id: row.cover_file_id,
                created_at: from_ms(row.created_at),
                updated_at: from_ms(row.updated_at),
            }
        })
        .collect();

    let end = offset + items.len() as i64;
    Ok(Page {
        next_cursor: (end < total && !items.is_empty()).then(|| end.to_string()),
        items,
        total,
    })
}

async fn page_tags(pool: &SqlitePool, rows: &[SummaryRow]) -> Result<HashMap<i64, Vec<String>>> {
    let mut tags: HashMap<i64, Vec<String>> = HashMap::new();
    if rows.is_empty() {
        return Ok(tags);
    }
    let mut qb = QueryBuilder::<Sqlite>::new(
        "SELECT pt.project_id, t.name FROM project_tags pt JOIN tags t ON t.id = pt.tag_id WHERE pt.project_id IN (",
    );
    let mut list = qb.separated(", ");
    for row in rows {
        list.push_bind(row.id);
    }
    qb.push(") ORDER BY pt.project_id, pt.position");
    let pairs: Vec<(i64, String)> = qb.build_query_as().fetch_all(pool).await?;
    for (project_id, name) in pairs {
        tags.entry(project_id).or_default().push(name);
    }
    Ok(tags)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vocabulary() -> Vec<String> {
        ["moteur", "voiture", "engine"]
            .iter()
            .map(|s| s.to_string())
            .collect()
    }

    #[test]
    fn match_expression_for_words_with_typos() {
        let parsed = query::parse("motuer V8");
        assert_eq!(
            match_expression(&parsed, &vocabulary()).unwrap(),
            r#"("motuer"* OR "moteur") AND "v8"*"#
        );
    }

    #[test]
    fn match_expression_for_phrases_and_cjk() {
        let parsed = query::parse(r#""v8 engine" 发动机"#);
        assert_eq!(
            match_expression(&parsed, &[]).unwrap(),
            r#""v8 engine" AND "发 动 机""#
        );
    }

    #[test]
    fn filters_only_have_no_match_expression() {
        let parsed = query::parse("tags:car ext:stl");
        assert!(match_expression(&parsed, &vocabulary()).is_none());
        let parsed = query::parse("--- !!!");
        assert!(match_expression(&parsed, &vocabulary()).is_none());
    }

    #[test]
    fn cursors() {
        assert_eq!(decode_cursor(None).unwrap(), 0);
        assert_eq!(decode_cursor(Some("")).unwrap(), 0);
        assert_eq!(decode_cursor(Some("48")).unwrap(), 48);
        assert!(decode_cursor(Some("-1")).is_err());
        assert!(decode_cursor(Some("abc")).is_err());
    }
}
