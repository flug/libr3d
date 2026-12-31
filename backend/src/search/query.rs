//! Parser for the search bar syntax.
//!
//! | Input                     | Meaning                                          |
//! | ------------------------- | ------------------------------------------------ |
//! | `v8 engine`               | projects matching both words (typo tolerant)     |
//! | `"v8 engine"`             | exact phrase                                     |
//! | `tags:car,engine`         | tagged `car` **and** `engine`                    |
//! | `tags:car|truck`          | tagged `car` **or** `truck`                      |
//! | `#car`                    | shorthand for `tags:car`                         |
//! | `-tags:wip`, `-#wip`      | not tagged `wip`                                 |
//! | `ext:stl,3mf`             | containing at least one `.stl` or `.3mf` file    |
//!
//! `tag:` is accepted for `tags:`, and values can be quoted
//! (`tags:"moteur électrique"`).

use crate::text;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedQuery {
    /// Free text terms; every term must match.
    pub terms: Vec<Term>,
    /// Tag keys. Groups are combined with AND, tags inside a group with OR.
    pub tag_groups: Vec<Vec<String>>,
    /// Tag keys that must not be present.
    pub excluded_tags: Vec<String>,
    /// Lowercase extensions; at least one must be present.
    pub extensions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Term {
    pub text: String,
    /// Quoted input, matched as an exact phrase.
    pub phrase: bool,
}

impl ParsedQuery {
    pub fn has_text(&self) -> bool {
        !self.terms.is_empty()
    }
}

pub fn parse(input: &str) -> ParsedQuery {
    let mut query = ParsedQuery::default();
    for token in split_tokens(input) {
        let (negated, body) = match token.strip_prefix('-') {
            Some(rest) if has_filter_prefix(rest) => (true, rest),
            _ => (false, token.as_str()),
        };
        if let Some(value) = strip_filter(body, &["tags:", "tag:"]) {
            let groups = parse_tag_groups(value);
            if negated {
                query.excluded_tags.extend(groups.into_iter().flatten());
            } else {
                query.tag_groups.extend(groups);
            }
        } else if let Some(value) = strip_filter(body, &["ext:", "format:"]) {
            if !negated {
                query.extensions.extend(
                    split_outside_quotes(value, &[',', '|'])
                        .into_iter()
                        .map(|e| unquote(&e).trim().trim_start_matches('.').to_ascii_lowercase())
                        .filter(|e| !e.is_empty()),
                );
            }
        } else if let Some(tag) = token.strip_prefix("-#").filter(|t| !t.is_empty()) {
            if let Some(tag) = text::normalize_tag(&unquote(tag)) {
                query.excluded_tags.push(text::tag_key(&tag));
            }
        } else if let Some(tag) = token.strip_prefix('#').filter(|t| !t.is_empty()) {
            if let Some(tag) = text::normalize_tag(&unquote(tag)) {
                query.tag_groups.push(vec![text::tag_key(&tag)]);
            }
        } else if token.len() >= 2 && token.starts_with('"') && token.ends_with('"') {
            let phrase = token[1..token.len() - 1].trim();
            if !phrase.is_empty() {
                query.terms.push(Term {
                    text: phrase.to_string(),
                    phrase: true,
                });
            }
        } else {
            let cleaned = token.trim_matches('"');
            if !cleaned.is_empty() {
                query.terms.push(Term {
                    text: cleaned.to_string(),
                    phrase: false,
                });
            }
        }
    }
    query
}

fn has_filter_prefix(s: &str) -> bool {
    strip_filter(s, &["tags:", "tag:", "ext:", "format:"]).is_some()
}

fn strip_filter<'a>(token: &'a str, prefixes: &[&str]) -> Option<&'a str> {
    prefixes.iter().find_map(|p| {
        token
            .get(..p.len())
            .filter(|head| head.eq_ignore_ascii_case(p))
            .map(|_| &token[p.len()..])
    })
}

/// `a,b|c` -> `[[a], [b, c]]`, as normalized tag keys.
fn parse_tag_groups(value: &str) -> Vec<Vec<String>> {
    split_outside_quotes(value, &[','])
        .into_iter()
        .map(|group| {
            split_outside_quotes(&group, &['|'])
                .into_iter()
                .filter_map(|tag| text::normalize_tag(&unquote(&tag)))
                .map(|tag| text::tag_key(&tag))
                .collect::<Vec<_>>()
        })
        .filter(|group| !group.is_empty())
        .collect()
}

fn unquote(s: &str) -> String {
    s.trim().trim_matches('"').to_string()
}

/// Splits on whitespace, keeping quoted sections together.
fn split_tokens(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    for c in input.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                current.push(c);
            }
            c if c.is_whitespace() && !quoted => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

fn split_outside_quotes(input: &str, separators: &[char]) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    for c in input.chars() {
        if c == '"' {
            quoted = !quoted;
            current.push(c);
        } else if separators.contains(&c) && !quoted {
            parts.push(std::mem::take(&mut current));
        } else {
            current.push(c);
        }
    }
    parts.push(current);
    parts.into_iter().filter(|p| !p.trim().is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn term(text: &str) -> Term {
        Term {
            text: text.into(),
            phrase: false,
        }
    }

    #[test]
    fn plain_text() {
        let q = parse("  v8   engine ");
        assert_eq!(q.terms, vec![term("v8"), term("engine")]);
        assert!(q.tag_groups.is_empty());
    }

    #[test]
    fn tags_with_and_or() {
        let q = parse("tags:voiture,moteur");
        assert_eq!(
            q.tag_groups,
            vec![vec!["voiture".to_string()], vec!["moteur".to_string()]]
        );
        let q = parse("tag:car|Truck,engine piston");
        assert_eq!(
            q.tag_groups,
            vec![
                vec!["car".to_string(), "truck".to_string()],
                vec!["engine".to_string()]
            ]
        );
        assert_eq!(q.terms, vec![term("piston")]);
    }

    #[test]
    fn tags_are_folded_and_can_be_quoted() {
        let q = parse(r#"TAGS:"Moteur Électrique",Véhicule"#);
        assert_eq!(
            q.tag_groups,
            vec![
                vec!["moteur-electrique".to_string()],
                vec!["vehicule".to_string()]
            ]
        );
    }

    #[test]
    fn hash_shorthand_and_exclusions() {
        let q = parse("#car -tags:wip,broken -tag:old -#Draft gear");
        assert_eq!(q.tag_groups, vec![vec!["car".to_string()]]);
        assert_eq!(q.excluded_tags, vec!["wip", "broken", "old", "draft"]);
        assert_eq!(q.terms, vec![term("gear")]);
    }

    #[test]
    fn extensions() {
        let q = parse("ext:STL,.3mf|step bracket");
        assert_eq!(q.extensions, vec!["stl", "3mf", "step"]);
        assert_eq!(q.terms, vec![term("bracket")]);
    }

    #[test]
    fn phrases_and_stray_quotes() {
        let q = parse(r#""v8 engine" block "unclosed"#);
        assert_eq!(
            q.terms,
            vec![
                Term {
                    text: "v8 engine".into(),
                    phrase: true
                },
                term("block"),
                term("unclosed"),
            ]
        );
    }

    #[test]
    fn empty_filters_and_negated_words() {
        let q = parse("tags: ext: -gear #");
        assert!(q.tag_groups.is_empty());
        assert!(q.extensions.is_empty());
        assert_eq!(q.terms, vec![term("-gear"), term("#")]);
    }
}
