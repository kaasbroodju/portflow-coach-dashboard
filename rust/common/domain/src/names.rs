//! Comparing the names of people.

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// Without capitals and extra spaces.
pub fn normalize_name(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    words.join(" ").to_lowercase()
}

/// Also without accents: "André" is "Andre" (specs 013 and 015).
pub fn name_key(name: &str) -> String {
    let name = normalize_name(name);
    name.nfkd()
        .filter(|letter| !is_combining_mark(*letter))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_names() {
        assert_eq!(normalize_name("  Kevin   BRANDSMA "), "kevin brandsma");
        assert_ne!(normalize_name("André"), normalize_name("Andre"));
        assert_eq!(name_key("André  de Wit"), name_key("andre de wit"));
    }
}
