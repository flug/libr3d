//! Text normalization shared by indexing, search, slugs and tags.

use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

/// Lowercases `s` and strips diacritics ("Électrique" -> "electrique").
pub fn fold(s: &str) -> String {
    s.nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect()
}

/// True for ideographic and syllabic scripts written without spaces
/// (Chinese, Japanese, Korean).
pub fn is_cjk(c: char) -> bool {
    matches!(c as u32,
        0x3040..=0x30FF     // Hiragana, Katakana
        | 0x3400..=0x4DBF   // CJK Extension A
        | 0x4E00..=0x9FFF   // CJK Unified Ideographs
        | 0xAC00..=0xD7AF   // Hangul syllables
        | 0xF900..=0xFAFF   // CJK Compatibility Ideographs
        | 0x20000..=0x2EBEF // CJK Extensions B-F
    )
}

/// Puts spaces around CJK characters so that the FTS tokenizer indexes them
/// one character per token. Queries then match CJK text with phrase queries,
/// which gives substring search for languages without word separators.
pub fn spaced_cjk(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + s.len() / 2);
    for c in s.chars() {
        if is_cjk(c) {
            out.push(' ');
            out.push(c);
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    out
}

/// A token produced from search input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchToken {
    /// A folded word (letters and digits).
    Word(String),
    /// A run of CJK characters, matched as a phrase of single characters.
    Cjk(Vec<char>),
}

/// Splits search input the same way the index tokenizer does: on anything
/// that is not a letter or a digit, with CJK runs kept apart.
pub fn search_tokens(s: &str) -> Vec<SearchToken> {
    let mut tokens = Vec::new();
    let mut word = String::new();
    let mut cjk = Vec::new();
    let flush_word = |word: &mut String, tokens: &mut Vec<SearchToken>| {
        if !word.is_empty() {
            tokens.push(SearchToken::Word(std::mem::take(word)));
        }
    };
    let flush_cjk = |cjk: &mut Vec<char>, tokens: &mut Vec<SearchToken>| {
        if !cjk.is_empty() {
            tokens.push(SearchToken::Cjk(std::mem::take(cjk)));
        }
    };
    for c in fold(s).chars() {
        if is_cjk(c) {
            flush_word(&mut word, &mut tokens);
            cjk.push(c);
        } else if c.is_alphanumeric() {
            flush_cjk(&mut cjk, &mut tokens);
            word.push(c);
        } else {
            flush_word(&mut word, &mut tokens);
            flush_cjk(&mut cjk, &mut tokens);
        }
    }
    flush_word(&mut word, &mut tokens);
    flush_cjk(&mut cjk, &mut tokens);
    tokens
}

/// Turns any text into a lowercase ASCII slug ("Moteur V8 électrique" ->
/// "moteur-v8-electrique"). Non Latin scripts are transliterated.
pub fn slugify(s: &str) -> String {
    let ascii = deunicode::deunicode(s);
    let mut slug = String::with_capacity(ascii.len());
    let mut pending_dash = false;
    for c in ascii.chars() {
        if c.is_ascii_alphanumeric() {
            if pending_dash && !slug.is_empty() {
                slug.push('-');
            }
            pending_dash = false;
            slug.push(c.to_ascii_lowercase());
        } else {
            pending_dash = true;
        }
    }
    if slug.len() > 80 {
        slug.truncate(80);
        while slug.ends_with('-') {
            slug.pop();
        }
    }
    slug
}

/// Normalizes a tag: trimmed, lowercase, inner whitespace replaced by `-`,
/// without a leading `#`. Characters used by the search syntax are removed.
/// Returns `None` for empty tags.
pub fn normalize_tag(s: &str) -> Option<String> {
    let cleaned: String = s
        .trim()
        .trim_start_matches('#')
        .chars()
        .filter(|c| !matches!(c, ',' | '|' | '"' | ':'))
        .flat_map(char::to_lowercase)
        .collect();
    let tag = cleaned.split_whitespace().collect::<Vec<_>>().join("-");
    let tag: String = tag.chars().take(48).collect();
    let tag = tag.trim_matches('-').to_string();
    (!tag.is_empty()).then_some(tag)
}

/// Key used to compare tags, insensitive to case and diacritics.
pub fn tag_key(tag: &str) -> String {
    fold(tag)
}

/// Normalizes a list of tags, dropping empty values and duplicates while
/// keeping the original order.
pub fn normalize_tags<I, S>(tags: I) -> Vec<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut seen = std::collections::HashSet::new();
    tags.into_iter()
        .filter_map(|t| normalize_tag(t.as_ref()))
        .filter(|t| seen.insert(tag_key(t)))
        .collect()
}

/// Splits a file name into a normalized `(stem, extension)` pair:
/// "Engine Block V2.STL" -> ("engine-block-v2", "stl").
/// Any directory part is dropped. Returns `None` without an extension.
pub fn normalize_file_name(name: &str) -> Option<(String, String)> {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name).trim();
    let (stem, ext) = base.rsplit_once('.')?;
    let ext = ext.trim().to_ascii_lowercase();
    if ext.is_empty() || !ext.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    let stem = slugify(stem);
    let stem = if stem.is_empty() { "file".to_string() } else { stem };
    Some((stem, ext))
}

/// Builds a readable name from a folder name: "v8-engine_block" -> "V8 engine block".
pub fn humanize(slug: &str) -> String {
    let words: Vec<&str> = slug
        .split(|c: char| c == '-' || c == '_' || c.is_whitespace())
        .filter(|w| !w.is_empty())
        .collect();
    let mut out = words.join(" ");
    if let Some(first) = out.chars().next() {
        let upper: String = first.to_uppercase().collect();
        out.replace_range(..first.len_utf8(), &upper);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fold_removes_case_and_diacritics() {
        assert_eq!(fold("Électrique Ça"), "electrique ca");
        assert_eq!(fold("汽车"), "汽车");
    }

    #[test]
    fn spaced_cjk_isolates_characters() {
        assert_eq!(spaced_cjk("V8发动机"), "V8 发  动  机 ");
        assert_eq!(spaced_cjk("plain"), "plain");
    }

    #[test]
    fn search_tokens_split_like_the_index() {
        assert_eq!(
            search_tokens("V8-Engine_block 汽车发动机!"),
            vec![
                SearchToken::Word("v8".into()),
                SearchToken::Word("engine".into()),
                SearchToken::Word("block".into()),
                SearchToken::Cjk(vec!['汽', '车', '发', '动', '机']),
            ]
        );
        assert_eq!(
            search_tokens("abc汽车"),
            vec![
                SearchToken::Word("abc".into()),
                SearchToken::Cjk(vec!['汽', '车'])
            ]
        );
        assert!(search_tokens(" -- ").is_empty());
    }

    #[test]
    fn slugify_produces_ascii_slugs() {
        assert_eq!(slugify("Moteur V8 électrique"), "moteur-v8-electrique");
        assert_eq!(slugify("  --Hello,   World!-- "), "hello-world");
        assert_eq!(slugify("汽车"), "qi-che");
        assert_eq!(slugify("!!!"), "");
        assert!(slugify(&"a".repeat(200)).len() <= 80);
    }

    #[test]
    fn tags_are_normalized() {
        assert_eq!(
            normalize_tag("  #Moteur   Électrique "),
            Some("moteur-électrique".into())
        );
        assert_eq!(normalize_tag("a,b|c"), Some("abc".into()));
        assert_eq!(normalize_tag("   "), None);
        assert_eq!(
            normalize_tags(["Car", "car", "véhicule", "vehicule", ""]),
            vec!["car".to_string(), "véhicule".to_string()]
        );
        assert_eq!(tag_key("Véhicule"), "vehicule");
    }

    #[test]
    fn file_names_are_normalized() {
        assert_eq!(
            normalize_file_name("Engine Block V2.STL"),
            Some(("engine-block-v2".into(), "stl".into()))
        );
        assert_eq!(
            normalize_file_name("../../etc/part.x_t"),
            Some(("part".into(), "x_t".into()))
        );
        assert_eq!(
            normalize_file_name("C:\\models\\pièce.3mf"),
            Some(("piece".into(), "3mf".into()))
        );
        assert_eq!(
            normalize_file_name("!!!.stl"),
            Some(("file".into(), "stl".into()))
        );
        assert_eq!(normalize_file_name("noextension"), None);
        assert_eq!(normalize_file_name("bad.ext!"), None);
    }

    #[test]
    fn humanize_builds_names() {
        assert_eq!(humanize("v8-engine_block"), "V8 engine block");
        assert_eq!(humanize("élan"), "Élan");
    }
}
