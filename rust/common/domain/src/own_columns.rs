//! The user's own columns and the choice lists (specs 024, 026, 049 and 072).

use crate::management::one_line;
use crate::{Choice, Count, LEF, StoreError};

/// A longer code does not fit above the column.
const LONGEST_COLUMN_CODE: usize = 12;
const LONGEST_CHOICE_CODE: usize = 40;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColumnKind {
    Percentage,
    #[default]
    Text,
    /// One item of the list that belongs to the column.
    Choice,
}

impl ColumnKind {
    pub const ALL: [Self; 3] = [Self::Percentage, Self::Text, Self::Choice];

    pub fn name(self) -> &'static str {
        match self {
            Self::Percentage => "Percentage",
            Self::Text => "Vrije tekst",
            Self::Choice => "Keuzelijst",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Percentage => "Een heel getal van 0 tot en met 100.",
            Self::Text => "Een tekst die je zelf typt.",
            Self::Choice => {
                "Een keuze uit een eigen lijst; de keuzes beheer je op de pagina Keuzelijsten."
            }
        }
    }
}

/// What the user fills in about a column.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ColumnDetails {
    pub code: String,
    pub name: String,
    pub description: String,
    /// Does not change once the column is there (spec 024, K3).
    pub kind: ColumnKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomColumn {
    pub id: i64,
    pub details: ColumnDetails,
    /// Only for a choice column, in the order of the list.
    pub choices: Vec<Choice>,
}

impl CustomColumn {
    /// The value to store for what the user filled in. Empty clears it. The error is for the user
    /// (spec 001, F8; spec 024, G1; spec 026, F3).
    pub fn check_value(&self, typed: &str) -> Result<String, String> {
        let value = typed.trim();
        if value.is_empty() {
            return Ok(String::new());
        }
        let name = &self.details.name;
        match self.details.kind {
            ColumnKind::Text => Ok(value.into()),
            ColumnKind::Percentage => {
                let number = value.trim_end_matches('%').trim();
                let is_whole = number.chars().all(|digit| digit.is_ascii_digit());
                let number = number.parse::<u8>().ok();
                let number = number.filter(|number| is_whole && *number <= 100);
                number
                    .map(|number| number.to_string())
                    .ok_or_else(|| format!("{name}: vul een heel getal van 0 tot en met 100 in."))
            }
            ColumnKind::Choice => {
                let id = value.parse::<i64>().ok();
                let is_known = self.choices.iter().any(|choice| Some(choice.id) == id);
                let problem = || format!("{name}: kies een waarde uit de lijst.");
                is_known.then(|| value.to_string()).ok_or_else(problem)
            }
        }
    }
}

/// What a student has in one of the user's own columns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CustomValue {
    /// Free text, or the number of a percentage.
    Text(String),
    Choice(Choice),
}

impl CustomValue {
    pub fn text(&self) -> &str {
        match self {
            Self::Text(text) => text,
            Self::Choice(choice) => &choice.code,
        }
    }

    pub fn choice(&self) -> Option<&Choice> {
        match self {
            Self::Text(_) => None,
            Self::Choice(choice) => Some(choice),
        }
    }
}

/// A column, with how many students have a value in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedColumn {
    pub column: CustomColumn,
    pub students: usize,
}

/// Spec 027.
pub fn column_counts(columns: &[ListedColumn]) -> [Count; 1] {
    [Count::new(columns.len(), "eigen kolom", "eigen kolommen")]
}

/// Cleans what the user filled in, or says what is wrong with it (spec 024, K2, K3).
pub fn check_column(
    columns: &[ListedColumn],
    id: Option<i64>,
    details: &ColumnDetails,
) -> Result<ColumnDetails, String> {
    let (code, name) = (one_line(&details.code), one_line(&details.name));
    if code.is_empty() {
        return Err("Vul een code in.".into());
    }
    if code.chars().count() > LONGEST_COLUMN_CODE {
        return Err(format!(
            "Houd de code kort (hooguit {LONGEST_COLUMN_CODE} tekens); hij staat boven de kolom."
        ));
    }
    if name.is_empty() {
        return Err("Vul een naam in.".into());
    }
    if LEF.iter().any(|skill| is_same(skill.code, &code)) {
        return Err(format!(
            "{code} is al een vaardigheid. Kies een andere code."
        ));
    }
    let mut others = columns.iter().map(|listed| &listed.column);
    if others.any(|column| Some(column.id) != id && is_same(&column.details.code, &code)) {
        return Err(format!("Er is al een kolom met de code {code}."));
    }
    Ok(ColumnDetails {
        code,
        name,
        description: details.description.trim().into(),
        kind: details.kind,
    })
}

fn is_same(code: &str, other: &str) -> bool {
    code.to_lowercase() == other.to_lowercase()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChoiceListKind {
    Track,
    SquadRole,
    Tribe,
    /// Of the own column with this id.
    Column(i64),
}

impl ChoiceListKind {
    /// The items of Open-ICT, with their descriptions (spec 024, L5; spec 049, F1). From
    /// docs/gegevensmodel.md and docs/begrippen.md.
    pub fn standard(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Track => &[
                ("Open projecten", "Open Projecten (jaar 2)"),
                (
                    "Open innovatieproject",
                    "Open Innovatieproject (semester 5, 6 of 7)",
                ),
                ("Stage", "Stage (semester 5, 6 of 7)"),
                ("Minor", "Minor (semester 6)"),
                ("Afstuderen", "Afstuderen (semester 8)"),
                ("Duaal", "Duaal"),
            ],
            Self::SquadRole => &[
                ("PO", "product owner"),
                ("SM", "scrum master"),
                ("2ePO", "tweede product owner"),
                ("2eSM", "tweede scrum master"),
            ],
            Self::Tribe | Self::Column(_) => &[],
        }
    }
}

/// A choice, with how many students have it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedChoice {
    pub choice: Choice,
    pub students: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChoiceList {
    pub id: i64,
    pub kind: ChoiceListKind,
    /// "Invulling", or the name of the column.
    pub name: String,
    pub choices: Vec<ListedChoice>,
}

impl ChoiceList {
    /// The code and the description, cleaned, or what is wrong (spec 024, L2).
    pub fn check(
        &self,
        id: Option<i64>,
        code: &str,
        description: &str,
    ) -> Result<(String, String), String> {
        let (code, description) = (one_line(code), one_line(description));
        if code.is_empty() {
            return Err("Vul een code in.".into());
        }
        if code.chars().count() > LONGEST_CHOICE_CODE {
            return Err(format!(
                "Houd de code kort (hooguit {LONGEST_CHOICE_CODE} tekens)."
            ));
        }
        let mut others = self.choices.iter().map(|listed| &listed.choice);
        if others.any(|choice| Some(choice.id) != id && is_same(&choice.code, &code)) {
            return Err(format!("De code {code} staat al in deze lijst."));
        }
        Ok((code, description))
    }

    /// What the standard of Open-ICT has and this list has not, compared on code.
    pub fn missing_standard(&self) -> Vec<(&'static str, &'static str)> {
        let standard = self.kind.standard().iter().copied();
        let is_missing = |(code, _): &(&str, &str)| {
            let mut choices = self.choices.iter();
            !choices.any(|listed| is_same(&listed.choice.code, code))
        };
        standard.filter(is_missing).collect()
    }
}

/// Spec 027.
pub fn choice_counts(lists: &[ChoiceList]) -> [Count; 2] {
    let choices = lists.iter().map(|list| list.choices.len()).sum();
    [
        Count::new(lists.len(), "keuzelijst", "keuzelijsten"),
        Count::new(choices, "keuze", "keuzes"),
    ]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
}

pub trait ColumnStore: Send + Sync {
    /// In the order of the user.
    fn own_columns(&self) -> Result<Vec<ListedColumn>, StoreError>;
    /// Without an id it adds the column at the end. The kind of an existing column stays.
    fn save_column(&self, id: Option<i64>, details: &ColumnDetails) -> Result<(), StoreError>;
    /// One place. Nothing happens at the end of the order.
    fn move_column(&self, id: i64, direction: Direction) -> Result<(), StoreError>;
    /// With its values and its choice list.
    fn delete_column(&self, id: i64) -> Result<(), StoreError>;

    /// Track, role in the squad and tribe, and then those of the own columns.
    fn choice_lists(&self) -> Result<Vec<ChoiceList>, StoreError>;
    fn add_choice(&self, list: i64, code: &str, description: &str) -> Result<(), StoreError>;
    fn change_choice(&self, id: i64, code: &str, description: &str) -> Result<(), StoreError>;
    fn move_choice(&self, id: i64, direction: Direction) -> Result<(), StoreError>;
    /// Whoever had it has no value any more.
    fn delete_choice(&self, id: i64) -> Result<(), StoreError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(id: i64, code: &str) -> Choice {
        Choice {
            id,
            code: code.into(),
            description: String::new(),
            position: id,
        }
    }

    fn column(kind: ColumnKind) -> CustomColumn {
        CustomColumn {
            id: 3,
            details: ColumnDetails {
                code: "WP".into(),
                name: "Werkplek".into(),
                description: String::new(),
                kind,
            },
            choices: vec![choice(7, "Thuis")],
        }
    }

    #[test]
    fn checks_the_code_and_name_of_a_column() {
        let columns = [ListedColumn {
            column: column(ColumnKind::Text),
            students: 0,
        }];
        let check = |id, code: &str, name: &str| {
            let details = ColumnDetails {
                code: code.into(),
                name: name.into(),
                description: " uitleg ".into(),
                kind: ColumnKind::Choice,
            };
            check_column(&columns, id, &details)
        };
        for (code, name, problem) in [
            (" ", "X", "Vul een code in."),
            ("wp", "Ander", "Er is al een kolom met de code wp."),
            ("oc", "X", "oc is al een vaardigheid. Kies een andere code."),
            ("AB", "", "Vul een naam in."),
            (
                "1234567890123",
                "X",
                "Houd de code kort (hooguit 12 tekens); hij staat boven de kolom.",
            ),
        ] {
            assert_eq!(check(None, code, name).unwrap_err(), problem);
        }
        let checked = check(Some(3), " wp ", "Vaste   plek").unwrap();
        assert_eq!((&*checked.code, &*checked.name), ("wp", "Vaste plek"));
        assert_eq!(checked.description, "uitleg");
    }

    #[test]
    fn checks_a_value() {
        let percentage = column(ColumnKind::Percentage);
        for (typed, stored) in [("75", "75"), (" 080 % ", "80"), ("0", "0"), (" ", "")] {
            assert_eq!(percentage.check_value(typed).as_deref(), Ok(stored));
        }
        for typed in ["101", "-1", "+5", "7,5", "veel", "%"] {
            let problem = percentage.check_value(typed).unwrap_err();
            let expected = "Werkplek: vul een heel getal van 0 tot en met 100 in.";
            assert_eq!(problem, expected, "{typed}");
        }
        let text = column(ColumnKind::Text);
        assert_eq!(text.check_value(" Let op ").as_deref(), Ok("Let op"));
        let list = column(ColumnKind::Choice);
        assert_eq!(list.check_value("7").as_deref(), Ok("7"));
        assert_eq!(list.check_value("").as_deref(), Ok(""));
        assert_eq!(
            list.check_value("999").unwrap_err(),
            "Werkplek: kies een waarde uit de lijst."
        );
    }

    fn roles(codes: &[&str]) -> ChoiceList {
        let choices = (1..).zip(codes).map(|(id, code)| ListedChoice {
            choice: choice(id, code),
            students: 0,
        });
        ChoiceList {
            id: 1,
            kind: ChoiceListKind::SquadRole,
            name: "Rol in de squad".into(),
            choices: choices.collect(),
        }
    }

    #[test]
    fn a_code_is_once_in_a_list() {
        let list = roles(&["PO", "SM"]);
        assert_eq!(
            list.check(None, "sm", "").unwrap_err(),
            "De code sm staat al in deze lijst."
        );
        assert_eq!(list.check(None, " ", "x").unwrap_err(), "Vul een code in.");
        assert!(
            list.check(None, &"x".repeat(41), "")
                .unwrap_err()
                .contains("40 tekens")
        );
        let changed = list.check(Some(2), " sm ", " scrum  master ").unwrap();
        assert_eq!(changed, ("sm".into(), "scrum master".into()));
    }

    #[test]
    fn knows_what_is_missing_from_the_standard() {
        let missing = roles(&["po", "TL", "2eSM"]).missing_standard();
        assert_eq!(
            missing,
            [("SM", "scrum master"), ("2ePO", "tweede product owner")]
        );
        assert!(ChoiceListKind::Tribe.standard().is_empty());
        assert_eq!(ChoiceListKind::Track.standard()[5].0, "Duaal");
    }

    #[test]
    fn counts_lists_and_choices() {
        let counts = choice_counts(&[roles(&["PO"]), roles(&[])]);
        let counts = counts.map(|count| format!("{} {}", count.value, count.label));
        assert_eq!(counts, ["2 keuzelijsten", "1 keuze"]);
    }
}
