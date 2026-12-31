//! Typo tolerance: expands a search word into close words of the index
//! vocabulary, using the Damerau-Levenshtein distance.

use strsim::damerau_levenshtein;

/// Number of typos allowed for a word of `len` characters.
pub fn max_typos(len: usize) -> usize {
    match len {
        0..=3 => 0,
        4..=7 => 1,
        _ => 2,
    }
}

/// Vocabulary words within the allowed distance of `word` (already folded),
/// closest first. Words starting with `word` are not returned since prefix
/// search already covers them. Words longer than `word` are also compared on
/// their prefix, so that a typo is tolerated while the user is still typing
/// (`moteru` finds `moteurs`).
pub fn expand(word: &str, vocabulary: &[String], limit: usize) -> Vec<String> {
    let len = word.chars().count();
    let typos = max_typos(len);
    if typos == 0 {
        return Vec::new();
    }
    let mut candidates: Vec<(usize, &String)> = vocabulary
        .iter()
        .filter(|candidate| !candidate.starts_with(word))
        .filter_map(|candidate| {
            let candidate_len = candidate.chars().count();
            if candidate_len + typos < len {
                return None;
            }
            let mut best = usize::MAX;
            if candidate_len <= len + typos {
                best = damerau_levenshtein(word, candidate);
            }
            if candidate_len > len && len >= 5 {
                let prefix: String = candidate.chars().take(len).collect();
                best = best.min(damerau_levenshtein(word, &prefix));
            }
            (best <= typos).then_some((best, candidate))
        })
        .collect();
    candidates.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.len().cmp(&b.1.len()))
            .then_with(|| a.1.cmp(b.1))
    });
    candidates
        .into_iter()
        .take(limit)
        .map(|(_, w)| w.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vocabulary() -> Vec<String> {
        [
            "moteur", "moteurs", "voiture", "engine", "gear", "gears", "year", "bracket", "motor",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect()
    }

    #[test]
    fn typo_budget_grows_with_length() {
        assert_eq!(max_typos(3), 0);
        assert_eq!(max_typos(4), 1);
        assert_eq!(max_typos(7), 1);
        assert_eq!(max_typos(8), 2);
    }

    #[test]
    fn finds_words_with_typos() {
        let v = vocabulary();
        assert_eq!(expand("motuer", &v, 10), vec!["moteur", "moteurs"]);
        assert_eq!(expand("voitrue", &v, 10), vec!["voiture"]);
        assert_eq!(expand("enigne", &v, 10), vec!["engine"]);
        assert_eq!(expand("brakcet", &v, 10), vec!["bracket"]);
    }

    #[test]
    fn short_words_are_exact() {
        let v = vocabulary();
        assert!(expand("gea", &v, 10).is_empty());
    }

    #[test]
    fn prefix_matches_are_left_to_prefix_search() {
        let v = vocabulary();
        let gear = expand("gear", &v, 10);
        assert!(!gear.contains(&"gears".to_string()));
        assert_eq!(gear, vec!["year"]);
    }

    #[test]
    fn respects_the_limit() {
        let v = vocabulary();
        assert_eq!(expand("motuer", &v, 1), vec!["moteur"]);
    }
}
