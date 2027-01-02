//! What can be looked up to answer a question of the user (spec 088, F8, F9).

use std::collections::HashSet;
use std::ops::Range;

use jiff::civil::Date;

use crate::{
    GeneralComment, Overview, Period, Skill, Source, StoreError, Theme, WrittenEvaluation,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchedEvaluation {
    pub student: i64,
    pub student_name: String,
    pub written: WrittenEvaluation,
}

/// A question, a remark or a reply at a piece of evidence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchedComment {
    pub id: i64,
    pub student: i64,
    pub student_name: String,
    /// The name of the evidence, if that is known.
    pub evidence: String,
    pub date: String,
    pub author: String,
    pub text: String,
    /// What it replies to.
    pub question: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchedNote {
    pub id: i64,
    /// The name of the student, or of the project.
    pub about: String,
    /// Every name of who or what it is about.
    pub names: String,
    pub date: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchedEvidence {
    pub id: i64,
    pub student: i64,
    pub student_name: String,
    pub name: String,
    /// As Portflow calls it: "file", "free_text" or "url".
    pub kind: String,
    /// The names of its collections.
    pub collections: String,
    /// Codes with a comma in between.
    pub skills: String,
    pub date: String,
}

/// An assessment of the user that was not submitted yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchedDraft {
    pub request: i64,
    pub skill: String,
    /// None when the evaluation is not known.
    pub student: Option<(i64, String)>,
    pub level: Option<i64>,
    pub text: String,
}

/// Only for reading: nothing here can change anything, and nothing gives a secret or the attendance.
pub trait SearchStore: Send + Sync {
    /// The semester of the user, or else the running one.
    fn period(&self, today: Date) -> Period;
    /// Whether the user has notes turned on (spec 058, F17).
    fn uses_notes(&self) -> bool;
    fn overview(&self, skills: &[Skill], period: Period) -> Result<Overview, StoreError>;
    /// The oldest first.
    fn evaluations(&self) -> Result<Vec<SearchedEvaluation>, StoreError>;
    /// The requests in which the part of the user is still to do.
    fn waiting(&self) -> Result<HashSet<i64>, StoreError>;
    /// What the student wrote with the request, as HTML.
    fn request_note(&self, request: i64) -> Result<Option<String>, StoreError>;
    /// The oldest first.
    fn general_comments(&self, request: i64) -> Result<Vec<GeneralComment>, StoreError>;
    /// The newest first, like the notes, the evidence and the drafts.
    fn comments(&self) -> Result<Vec<SearchedComment>, StoreError>;
    fn notes(&self) -> Result<Vec<SearchedNote>, StoreError>;
    fn evidence(&self) -> Result<Vec<SearchedEvidence>, StoreError>;
    /// The students whose evidence was ever fetched.
    fn with_evidence(&self) -> Result<HashSet<i64>, StoreError>;
    fn drafts(&self) -> Result<Vec<SearchedDraft>, StoreError>;
    fn themes(&self) -> Result<Vec<Theme>, StoreError>;
    /// Whether the index has vectors of this model.
    fn has_vectors(&self, model: &str) -> Result<bool, StoreError>;
    /// The numbers of the texts in the index, the best first (F13). `vector` is the one of the
    /// query, with its model; without it only the words count.
    fn ranked(
        &self,
        query: &str,
        vector: Option<(&str, &[f32])>,
        sources: &[Source],
    ) -> Result<Vec<String>, StoreError>;
}

/// Without its ending, so that "testen" also finds "test".
pub fn stem(word: &str) -> &str {
    let is_long = |rest: &str| {
        let last: Vec<char> = rest.chars().rev().take(4).collect();
        last.len() == 4 && last.iter().all(|letter| letter.is_alphabetic())
    };
    let mut rests = ["en", "e", "s"]
        .iter()
        .filter_map(|end| word.strip_suffix(end));
    rests.find(|rest| is_long(rest)).unwrap_or(word)
}

/// The places of the numbers of results in a text: E12-RE, L7, B3-45, F8, N4 and S2.
pub fn references(text: &str) -> Vec<Range<usize>> {
    let is_word = |letter: char| letter.is_alphanumeric() || letter == '_';
    let mut found = Vec::new();
    let mut before = None;
    let mut end = 0;
    for (start, letter) in text.char_indices() {
        if start >= end
            && !before.is_some_and(is_word)
            && let Some(length) = reference(&text[start..])
            && !text[start + length..].chars().next().is_some_and(is_word)
        {
            end = start + length;
            found.push(start..end);
        }
        before = Some(letter);
    }
    found
}

/// How long the number is that the text starts with.
fn reference(text: &str) -> Option<usize> {
    let count = |text: &str, test: fn(&u8) -> bool| text.bytes().take_while(test).count();
    let kind = text.bytes().next()?;
    let digits = count(text.get(1..)?, u8::is_ascii_digit);
    if digits == 0 {
        return None;
    }
    let first = 1 + digits;
    let second = text[first..].strip_prefix('-').unwrap_or_default();
    match kind {
        b'E' => {
            let letters = count(second, u8::is_ascii_uppercase);
            matches!(letters, 2 | 3).then_some(first + 1 + letters)
        }
        b'B' => {
            let digits = count(second, u8::is_ascii_digit);
            (digits > 0).then_some(first + 1 + digits)
        }
        b'L' | b'F' | b'N' | b'S' => Some(first),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_without_its_ending() {
        let stems = [
            "testen",
            "testers",
            "normalisatie",
            "lopen",
            "jas",
            "api's",
            "één",
        ];
        let expected = [
            "test",
            "tester",
            "normalisati",
            "lopen",
            "jas",
            "api's",
            "één",
        ];
        assert_eq!(stems.map(stem), expected);
    }

    #[test]
    fn the_numbers_in_a_text() {
        let found = |text: &'static str| -> Vec<&str> {
            let places = references(text).into_iter();
            places.map(|place| &text[place]).collect()
        };
        assert_eq!(
            found("Zie [E12-RE], [B3-45] en N4; ook S2, F8 en L7."),
            ["E12-RE", "B3-45", "N4", "S2", "F8", "L7"]
        );
        assert!(found("E12 E12-R E12-ABCD B3 xN4 N4x N 4 É1 _S2 é").is_empty());
        assert_eq!(found("E12-KPM-N4"), ["E12-KPM", "N4"]);
    }
}
