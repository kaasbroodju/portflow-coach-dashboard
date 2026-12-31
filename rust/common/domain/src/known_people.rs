//! The names that the dashboard knows, and replacing them by words that say nothing about who it
//! is (spec 033, F2; spec 040, F3 and F23).

#[cfg(test)]
mod tests;

use std::cmp::Reverse;
use std::collections::HashMap;

use crate::{Draft, DraftSkill, Roles, StoreError, name_key};

/// A name, and what stands for it.
pub type NameReplacements = Vec<(String, String)>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KnownPeople {
    pub user: Option<String>,
    /// The followed students, in the order in which they were added.
    pub students: Vec<String>,
    /// In the order of the list.
    pub staff: Vec<Roles>,
    /// Who sent the user something, gave feedback or was asked to. Often a student who is not
    /// followed, but it can be anyone.
    pub others: Vec<String>,
}

impl KnownPeople {
    /// "Student 1" and further, for everyone who is not the user or in the lists of coaches and
    /// guild masters. A followed student always has a number.
    pub fn numbers(&self) -> NameReplacements {
        let me = self.user.as_deref().map(name_key).unwrap_or_default();
        let staff: Vec<String> = self.staff.iter().map(|one| name_key(&one.name)).collect();
        let students = self.students.iter().map(|name| (name, false));
        let others = self.others.iter().map(|name| (name, true));
        let mut numbers = NameReplacements::new();
        for (name, may_be_staff) in students.chain(others) {
            let key = name_key(name);
            let is_known = key.is_empty()
                || key == me
                || (may_be_staff && staff.contains(&key))
                || numbers.iter().any(|(known, _)| known == name);
            if !is_known {
                numbers.push((name.clone(), format!("Student {}", numbers.len() + 1)));
            }
        }
        numbers
    }

    /// Whoever has a number keeps it, so that a text with "Student 5" stays about the same person.
    pub fn number_new_ones(&self, numbers: &mut NameReplacements) {
        for (name, _) in self.numbers() {
            if numbers.iter().all(|(known, _)| *known != name) {
                numbers.push((name, format!("Student {}", numbers.len() + 1)));
            }
        }
    }

    /// For the AI: the student of the request is "Student", others are "Coach 1",
    /// "Gildemeester 1" or "Medestudent 1", and the user is "de beoordelaar".
    pub fn for_ai(&self, student: &str) -> NameReplacements {
        let mut names = NameReplacements::new();
        let mut add = |name: &str, stands_for: String| {
            let is_new = !name.trim().is_empty() && names.iter().all(|(known, _)| known != name);
            if is_new {
                names.push((name.into(), stands_for));
            }
            is_new
        };
        let user = self.user.as_deref().unwrap_or_default();
        add(student, "Student".into());
        add(user, "de beoordelaar".into());
        if let Some(first) = student.split_whitespace().next()
            && first.chars().count() >= 3
        {
            add(first, "Student".into());
        }
        let (mut coaches, mut guild_masters, mut others) = (0, 0, 0);
        for person in &self.staff {
            if name_key(&person.name) == name_key(user) {
                continue;
            }
            let (label, count) = if person.is_guild_master && !person.is_coach {
                ("Gildemeester", &mut guild_masters)
            } else {
                ("Coach", &mut coaches)
            };
            *count += usize::from(add(&person.name, format!("{label} {}", *count + 1)));
        }
        for (name, _) in self.numbers() {
            others += usize::from(add(&name, format!("Medestudent {}", others + 1)));
        }
        names
    }
}

/// Hides the names of students in the window (spec 033). Only what is shown changes: whatever is
/// stored or goes to Portflow has the real names.
pub trait ShownNames: Send + Sync {
    fn are_hidden(&self) -> bool;
    fn hide(&self, on: bool) -> Result<(), StoreError>;
    /// The text as the window may show it.
    fn shown(&self, text: &str) -> String;
    /// What the user typed, with the real names in it.
    fn real(&self, text: &str) -> String;

    fn real_draft(&self, draft: &Draft) -> Draft {
        let skills = draft.skills.iter().map(|(code, part)| {
            let part = DraftSkill {
                level: part.level,
                text: self.real(&part.text),
            };
            (code.clone(), part)
        });
        Draft {
            general: self.real(&draft.general),
            skills: skills.collect(),
        }
    }
}

/// Every whole name in the text, in any case, by what stands for it: "Bas" does not change
/// "Basis".
pub fn replace_names(text: &str, names: &NameReplacements) -> String {
    Replacer::new(names).replace(text)
}

/// Puts the names back. "Student" has to be exactly that, so that "de student" stays.
pub fn restore_names(text: &str, names: &NameReplacements) -> String {
    let mut words: Vec<Word> = Vec::new();
    for (name, stands_for) in names {
        let known = words.iter_mut().find(|word| word.original == *stands_for);
        match known {
            // "Lotte Bakker" and not "Lotte", when both are "Student".
            Some(word) if name.len() > word.other.len() => word.other = name.clone(),
            Some(_) => {}
            None => {
                let ignores_case = stands_for.contains(char::is_whitespace);
                words.push(Word::new(stands_for, name, ignores_case));
            }
        }
    }
    Replacer::with(words).replace(text)
}

struct Word {
    original: String,
    letters: Vec<char>,
    other: String,
    ignores_case: bool,
}

impl Word {
    fn new(original: &str, other: &str, ignores_case: bool) -> Self {
        Self {
            letters: letters(original, ignores_case).map(|(_, c)| c).collect(),
            original: original.into(),
            other: other.into(),
            ignores_case,
        }
    }

    /// How many bytes it takes at the start of the text.
    fn length_at(&self, text: &str) -> Option<usize> {
        let mut found = letters(text, self.ignores_case);
        let mut end = 0;
        for letter in &self.letters {
            let (after, other) = found.next()?;
            if other != *letter {
                return None;
            }
            end = after;
        }
        let ends = text[end..].chars().next().is_none_or(|next| !in_word(next));
        ends.then_some(end)
    }
}

/// Each letter with the place after it.
fn letters(text: &str, in_lower_case: bool) -> impl Iterator<Item = (usize, char)> {
    text.char_indices().flat_map(move |(place, letter)| {
        let after = place + letter.len_utf8();
        let (lower, same) = if in_lower_case {
            (Some(letter.to_lowercase()), None)
        } else {
            (None, Some(letter))
        };
        let letters = lower.into_iter().flatten().chain(same);
        letters.map(move |letter| (after, letter))
    })
}

fn in_word(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

/// Replaces names in many texts.
#[derive(Default)]
pub struct Replacer {
    /// By their first letter in lower case, the longest first: "Anna Bakker" goes before "Anna".
    words: HashMap<char, Vec<Word>>,
}

impl Replacer {
    pub fn new(names: &NameReplacements) -> Self {
        let words = names.iter();
        let words = words.map(|(name, stands_for)| Word::new(name, stands_for, true));
        Self::with(words.collect())
    }

    fn with(mut words: Vec<Word>) -> Self {
        words.sort_by_key(|word| Reverse(word.letters.len()));
        let mut by_letter: HashMap<char, Vec<Word>> = HashMap::new();
        for word in words {
            if let Some(first) = word.original.chars().next() {
                by_letter.entry(lower(first)).or_default().push(word);
            }
        }
        Self { words: by_letter }
    }

    pub fn replace(&self, text: &str) -> String {
        let mut result = String::with_capacity(text.len());
        let mut before = ' ';
        let mut rest = text;
        while let Some(letter) = rest.chars().next() {
            let words = self.words.get(&lower(letter));
            let found = words.filter(|_| !in_word(before)).and_then(|words| {
                let mut words = words.iter();
                words.find_map(|word| Some((word.length_at(rest)?, &word.other)))
            });
            let length = match found {
                Some((length, other)) => {
                    result += other;
                    length
                }
                None => {
                    result.push(letter);
                    letter.len_utf8()
                }
            };
            before = rest[..length].chars().next_back().unwrap_or(letter);
            rest = &rest[length..];
        }
        result
    }
}

fn lower(letter: char) -> char {
    letter.to_lowercase().next().unwrap_or(letter)
}
