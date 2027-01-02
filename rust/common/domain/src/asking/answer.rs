//! The text of the model, with the place of a card instead of each number (F5). No links or images
//! of its own (F10).

use crate::{Span, TextBlock, markdown, references};

/// Around the place of a card: letters that are in no text.
const OPEN: char = '\u{e000}';
const CLOSE: char = '\u{e001}';

/// `place` gives the place of the card of a number. A number without a card is left out.
pub fn shown_answer(answer: &str, place: impl Fn(&str) -> Option<usize>) -> Vec<TextBlock> {
    let answer = answer.replace([OPEN, CLOSE], "");
    let answer = without_links(&answer);
    let mut text = String::new();
    let mut end = 0;
    for found in references(&answer) {
        text += &answer[end..found.start];
        if let Some(place) = place(&answer[found.clone()]) {
            text += &format!("{OPEN}{place}{CLOSE}");
        }
        end = found.end;
    }
    text += &answer[end..];
    let text = without_empty_brackets(&text);
    let mut blocks = markdown(&text);
    for block in &mut blocks {
        block.spans = block.spans.iter().flat_map(with_places).collect();
    }
    blocks
}

/// "![label](address)" becomes "label".
fn without_links(text: &str) -> String {
    let mut shown = String::new();
    let mut rest = text;
    while let Some(middle) = rest.find("](") {
        let (before, after) = (&rest[..middle], &rest[middle + 2..]);
        let parts = before.rfind('[').zip(after.find(')'));
        let Some((start, end)) = parts else {
            shown += &rest[..middle + 2];
            rest = after;
            continue;
        };
        let lead = &before[..start];
        shown += lead.strip_suffix('!').unwrap_or(lead);
        shown += &before[start + 1..];
        rest = &after[end + 1..];
    }
    shown + rest
}

/// Brackets with only places in them go, and the space that is then too much.
fn without_empty_brackets(text: &str) -> String {
    let mut shown = String::new();
    let mut rest = text;
    while let Some(start) = rest.find(['[', '(']) {
        let (before, inside) = (&rest[..start], &rest[start + 1..]);
        shown += before;
        let end = inside.find([']', ')']);
        match end.filter(|end| is_only_places(&inside[..*end])) {
            Some(end) => {
                shown += &inside[..end];
                rest = &inside[end + 1..];
            }
            None => {
                shown += &rest[start..=start];
                rest = inside;
            }
        }
    }
    shown += rest;
    for sign in ['.', ',', ';', ')'] {
        while shown.contains(&format!(" {sign}")) {
            shown = shown.replace(&format!(" {sign}"), &sign.to_string());
        }
    }
    shown
}

fn is_only_places(text: &str) -> bool {
    let mut is_place = false;
    let outside: String = text
        .chars()
        .filter(|letter| {
            let was_place = is_place;
            is_place = match *letter {
                OPEN => true,
                CLOSE => false,
                _ => is_place,
            };
            !was_place && !is_place
        })
        .collect();
    let mut words = outside.split(|letter: char| letter.is_whitespace() || letter == ',');
    words.all(|word| word.is_empty() || word == "en")
}

/// A place becomes a span of its own; `evidence` holds the number of the card.
fn with_places(span: &Span) -> Vec<Span> {
    let plain = |text: &str| Span {
        text: text.into(),
        link: None,
        ..span.clone()
    };
    let mut spans = Vec::new();
    let mut parts = span.text.split(OPEN);
    spans.extend(parts.next().map(plain));
    for part in parts {
        let (place, after) = part.split_once(CLOSE).unwrap_or((part, ""));
        spans.push(Span {
            text: format!("[{place}]"),
            evidence: place.parse().ok(),
            ..Span::default()
        });
        spans.push(plain(after));
    }
    spans.retain(|span| !span.text.is_empty());
    spans
}
