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

/// "Anna van der Berg" becomes "AB": the first and the last name, without "van der".
pub fn initials(name: &str) -> String {
    // A hidden name (spec 033, F3).
    if let Some(number) = name.strip_prefix("Student ")
        && number.chars().all(|letter| letter.is_ascii_digit())
    {
        return number.into();
    }
    const SKIP: [&str; 8] = ["van", "de", "der", "den", "ten", "ter", "te", "het"];
    let parts = name.split(|c: char| c == '-' || c.is_whitespace());
    let letters: Vec<char> = parts
        .filter(|part| !SKIP.contains(&part.to_lowercase().as_str()))
        .filter_map(|part| part.chars().next())
        .filter(|letter| letter.is_alphabetic())
        .collect();
    let last = letters.iter().skip(1).last();
    letters
        .first()
        .into_iter()
        .chain(last)
        .flat_map(|letter| letter.to_uppercase())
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

    #[test]
    fn first_and_last_letter() {
        assert_eq!(initials("Anna van der Berg"), "AB");
        assert_eq!(initials("Anna"), "A");
        assert_eq!(initials(""), "");
    }
}
