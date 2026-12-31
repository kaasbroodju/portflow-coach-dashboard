//! Where the AI is with its answer (spec 040, F20, F34 and F35).

#[cfg(test)]
mod tests;

use std::time::Instant;

use crate::{NameReplacements, restore_names};

/// About the length of an overview of one skill, and of an answer to a question.
const LETTERS_PER_SKILL: usize = 1800;
const LETTERS_PER_ANSWER: usize = 800;
const PREVIEW_LINES: usize = 6;
const PREVIEW_LETTERS: usize = 420;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AiPhase {
    Collecting {
        step: String,
        done: usize,
        total: usize,
    },
    /// The model says nothing yet.
    Reading { since: Instant },
    Writing {
        /// As the model gives it.
        text: String,
        last_word: Instant,
    },
}

/// An overview or an answer that is being made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiWork {
    pub started: Instant,
    /// 0 for the answer to a question.
    pub skills: usize,
    pub wait_minutes: u64,
    /// Why it started again.
    pub note: Option<&'static str>,
    pub phase: AiPhase,
    pub names: NameReplacements,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiProgress {
    /// An estimate. Never 100.
    pub percent: u8,
    pub label: &'static str,
    pub detail: String,
    pub total: String,
    /// The last lines that the model wrote.
    pub preview: String,
}

impl AiWork {
    pub fn progress(&self, now: Instant) -> AiProgress {
        let seconds = |since: Instant| now.saturating_duration_since(since).as_secs();
        let mut preview = String::new();
        let (percent, label, detail) = match &self.phase {
            AiPhase::Collecting { step, done, total } => {
                let part = *done as f64 / (*total).max(1) as f64;
                (2. + 8. * part, "Materiaal verzamelen", step.clone())
            }
            AiPhase::Reading { since } => {
                let waited = seconds(*since);
                let note = self.note.map_or(String::new(), |note| format!("{note} "));
                let detail = format!(
                    "{note}bezig sinds {}; het dashboard wacht hoogstens {} min op een teken van \
                     leven",
                    duration(waited),
                    self.wait_minutes
                );
                let part = 1. - (-(waited as f64) / 90.).exp();
                (10. + 30. * part, "Het model leest het materiaal", detail)
            }
            AiPhase::Writing { text, last_word } => {
                preview = readable(text, &self.names);
                let (label, expected) = match self.skills {
                    0 => ("Antwoord schrijven", LETTERS_PER_ANSWER),
                    skills => ("Overzicht schrijven", LETTERS_PER_SKILL * skills),
                };
                let letters = text.chars().count();
                let silent = seconds(*last_word);
                let last = if silent >= 2 {
                    format!("laatste woord {} geleden", duration(silent))
                } else {
                    "schrijft nu".into()
                };
                let detail = format!(
                    "ongeveer {} tekens geschreven, {last}",
                    in_thousands(letters)
                );
                let part = (letters as f64 / expected as f64).min(1.);
                (40. + 58. * part, label, detail)
            }
        };
        AiProgress {
            percent: percent.min(98.).round() as u8,
            label,
            detail,
            total: duration(seconds(self.started)),
            preview,
        }
    }
}

/// "45 s", "1 min 12 s"
pub fn duration(seconds: u64) -> String {
    match (seconds / 60, seconds % 60) {
        (0, seconds) => format!("{seconds} s"),
        (minutes, seconds) => format!("{minutes} min {seconds} s"),
    }
}

/// "12.345"
fn in_thousands(number: usize) -> String {
    let digits = number.to_string();
    let mut text = String::new();
    for (place, digit) in digits.chars().enumerate() {
        if place > 0 && (digits.len() - place).is_multiple_of(3) {
            text.push('.');
        }
        text.push(digit);
    }
    text
}

/// The last lines of an answer that is not finished, without the JSON around it.
fn readable(answer: &str, names: &NameReplacements) -> String {
    let text = if answer.trim_start().starts_with('{') {
        texts_in_json(answer)
    } else {
        answer.into()
    };
    let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    let lines: Vec<&str> = lines.collect();
    let last = lines[lines.len().saturating_sub(PREVIEW_LINES)..].join("\n");
    let shown = restore_names(&last, names);
    let letters = shown.chars().count();
    if letters <= PREVIEW_LETTERS {
        return shown;
    }
    let end: String = shown.chars().skip(letters - PREVIEW_LETTERS).collect();
    // From a whole word on.
    let end = end.split_once(' ').map_or(&*end, |(_, words)| words);
    format!("…{end}")
}

/// "PL: " and then its text, for each skill so far. The last text may have no end yet.
fn texts_in_json(json: &str) -> String {
    let mut found = String::new();
    let mut key = String::new();
    let mut rest = json;
    while let Some(start) = rest.find('"') {
        let (text, after) = json_text(&rest[start + 1..]);
        rest = after;
        if rest.trim_start().starts_with(':') {
            key = text;
        } else {
            match &*key {
                "code" => found += &format!("\n{text}: "),
                "tekst" => found += &text,
                _ => {}
            }
        }
    }
    found
}

/// The text up to its closing quote, and what follows.
fn json_text(json: &str) -> (String, &str) {
    let mut text = String::new();
    let mut letters = json.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '"' => return (text, letters.as_str()),
            '\\' => match letters.next() {
                Some('n') => text.push('\n'),
                Some('t') => text.push('\t'),
                Some('r') | None => {}
                Some('u') => {
                    let digits: String = letters.by_ref().take(4).collect();
                    let code = u32::from_str_radix(&digits, 16).ok();
                    text.extend(code.and_then(char::from_u32));
                }
                Some(other) => text.push(other),
            },
            other => text.push(other),
        }
    }
    (text, "")
}
