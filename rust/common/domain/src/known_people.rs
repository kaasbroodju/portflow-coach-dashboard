//! The names that the dashboard knows, and replacing them by words that say nothing about who it
//! is (spec 033, F2; spec 040, F3 and F23).

#[cfg(test)]
mod tests;

use std::cmp::Reverse;

use crate::{Roles, name_key};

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

/// Every whole name in the text, in any case, by what stands for it: "Bas" does not change
/// "Basis".
pub fn replace_names(text: &str, names: &NameReplacements) -> String {
    let words = names.iter();
    let words = words.map(|(name, stands_for)| Word::new(name, stands_for, true));
    replaced(text, words.collect())
}

/// Puts the names back. "Student" has to be exactly that, so that "de student" stays.
pub fn restore_names(text: &str, names: &NameReplacements) -> String {
    let mut words: Vec<Word> = Vec::new();
    for (name, stands_for) in names {
        let known = words
            .iter_mut()
            .find(|word| word.original == stands_for.as_str());
        match known {
            // "Lotte Bakker" and not "Lotte", when both are "Student".
            Some(word) if name.len() > word.other.len() => word.other = name,
            Some(_) => {}
            None => {
                let ignores_case = stands_for.contains(char::is_whitespace);
                words.push(Word::new(stands_for, name, ignores_case));
            }
        }
    }
    replaced(text, words)
}

struct Word<'a> {
    original: &'a str,
    letters: Vec<char>,
    other: &'a str,
    ignores_case: bool,
}

impl<'a> Word<'a> {
    fn new(original: &'a str, other: &'a str, ignores_case: bool) -> Self {
        Self {
            original,
            letters: letters(original, ignores_case).map(|(_, c)| c).collect(),
            other,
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

fn replaced(text: &str, mut words: Vec<Word>) -> String {
    words.retain(|word| !word.letters.is_empty());
    // The longest first: "Anna Bakker" goes before "Anna".
    words.sort_by_key(|word| Reverse(word.letters.len()));
    let mut result = String::with_capacity(text.len());
    let mut before = ' ';
    let mut rest = text;
    while let Some(letter) = rest.chars().next() {
        let found = (!in_word(before))
            .then(|| {
                let mut words = words.iter();
                words.find_map(|word| Some((word.length_at(rest)?, word.other)))
            })
            .flatten();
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
