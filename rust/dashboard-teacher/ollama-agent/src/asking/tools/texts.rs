//! Making texts short enough for the model.

use serde_json::Value;

/// Letters of a text in a list.
const EXCERPT: usize = 280;
/// Letters of a text that is read completely.
const MOST_TEXT: usize = 6000;

pub fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn first_letters(text: &str, count: usize) -> &str {
    let end = text
        .char_indices()
        .nth(count)
        .map_or(text.len(), |(end, _)| end);
    &text[..end]
}

/// The beginning of a text, or the part around the first of these words.
pub fn excerpt(text: &str, words: &[String]) -> String {
    excerpt_of(text, words, EXCERPT)
}

pub fn excerpt_of(text: &str, words: &[String], size: usize) -> String {
    let text = one_line(text);
    let letters: Vec<char> = text.chars().collect();
    if letters.len() <= size {
        return text;
    }
    let lower = letters
        .iter()
        .map(|letter| letter.to_lowercase().next().unwrap_or(*letter));
    let lower: String = lower.collect();
    let places = words.iter().filter_map(|word| lower.find(&**word));
    let place = places
        .min()
        .map_or(0, |place| lower[..place].chars().count());
    let start = place.saturating_sub(size / 3).min(letters.len() - size);
    let end = start + size;
    let part: String = letters[start..end].iter().collect();
    let before = if start > 0 { "…" } else { "" };
    let after = if end < letters.len() { "…" } else { "" };
    format!("{before}{}{after}", part.trim())
}

pub fn cut(text: &str) -> String {
    let short = first_letters(text, MOST_TEXT);
    if short.len() == text.len() {
        text.into()
    } else {
        format!("{short}… (ingekort)")
    }
}

/// The result as JSON of at most so many letters: the last items are left out first.
pub fn short_enough(mut result: Value, most: usize) -> String {
    const LISTS: [&str; 4] = ["verwant", "mogelijk", "resultaten", "voldoet"];
    let mut dropped = 0;
    loop {
        let text = result.to_string();
        if text.chars().count() <= most {
            return text;
        }
        let list = LISTS.iter().find(|list| {
            let items = result.get(**list).and_then(Value::as_array);
            items.is_some_and(|items| !items.is_empty())
        });
        let Some(list) = list else {
            return format!("{}… (ingekort)", first_letters(&text, most));
        };
        if let Some(items) = result[*list].as_array_mut() {
            items.pop();
        }
        dropped += 1;
        let left_out =
            format!("{dropped} resultaten weggelaten omdat ze niet pasten; zoek gerichter.");
        result["ingekort"] = left_out.into();
    }
}
