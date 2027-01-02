//! What was looked up, in plain words (F3 and F6).

use super::QuestionState;

/// The names of the functions of the model, what the dashboard does now, and what it did.
const FUNCTIONS: [(&str, &str, &str); 13] = [
    ("zoek_studenten", "Studenten zoeken", "Studenten gezocht"),
    ("zoek_evaluaties", "Evaluaties zoeken", "Evaluaties gezocht"),
    (
        "beoordeel_teksten",
        "Zelfevaluaties lezen",
        "Zelfevaluaties gelezen",
    ),
    ("lees_evaluatie", "Evaluatie lezen", "Evaluatie gelezen"),
    ("zoek_feedback", "Feedback zoeken", "Feedback gezocht"),
    ("zoek_notities", "Notities zoeken", "Notities gezocht"),
    (
        "zoek_bewijsstukken",
        "Bewijsstukken zoeken",
        "Bewijsstukken gezocht",
    ),
    ("lees_bewijsstuk", "Bewijsstuk lezen", "Bewijsstuk gelezen"),
    ("lees_voortgang", "Voortgang bekijken", "Voortgang bekeken"),
    ("lees_lef", "LEF-tekst lezen", "LEF-tekst gelezen"),
    ("zoek_concepten", "Concepten zoeken", "Concepten gezocht"),
    ("lees_themas", "Thema's lezen", "Thema's gelezen"),
    (
        "stel_thema_voor",
        "Een thema voorstellen",
        "Thema voorgesteld",
    ),
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchStep {
    pub function: String,
    /// What the model asked for.
    pub values: Vec<(String, String)>,
    pub total: Option<usize>,
    /// Of how many texts the model read every word.
    pub read: Option<usize>,
    pub without_text: usize,
    pub not_looked_at: Option<String>,
    pub has_failed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepText {
    /// "Evaluaties gezocht"
    pub what: &'static str,
    /// "RE, beoordeeld door jou"
    pub how: String,
    /// "48 gevonden"
    pub count: String,
}

pub fn busy_text(function: &str) -> &'static str {
    let known = FUNCTIONS.iter().find(|(name, ..)| *name == function);
    known.map_or("Zoeken", |(_, busy, _)| busy)
}

impl SearchStep {
    pub fn text(&self) -> StepText {
        let known = FUNCTIONS.iter().find(|(name, ..)| *name == self.function);
        let how = self
            .values
            .iter()
            .filter_map(|(key, value)| how(key, value));
        StepText {
            what: known.map_or("Iets gevraagd dat niet kan", |(_, _, done)| done),
            how: how.collect::<Vec<_>>().join(", "),
            count: match (self.has_failed, self.read, self.total) {
                (true, ..) => "niet gelukt".into(),
                (_, Some(read), total) => format!("{read} van {} gelezen", total.unwrap_or(0)),
                (_, None, Some(total)) => format!("{total} gevonden"),
                _ => String::new(),
            },
        }
    }
}

fn how(key: &str, value: &str) -> Option<String> {
    let is_user = matches!(value.to_lowercase().as_str(), "ik" | "mij");
    let who = if is_user { "jou" } else { value };
    Some(match key {
        "beoordelaar" => format!("beoordeeld door {who}"),
        "schrijver" => format!("geschreven door {who}"),
        "coach" if is_user => "coach ben jij".into(),
        "coach" | "niveau" | "semester" | "bladzijde" | "vanaf" => format!("{key} {value}"),
        "tot_en_met" => format!("tot en met {value}"),
        "zoekwoorden" | "criterium" => format!("\"{value}\""),
        "nummer" | "beschrijving" | "verwijderen" | "vervangt" => return None,
        _ => value.into(),
    })
}

pub fn scope(steps: &[SearchStep], state: QuestionState) -> Vec<String> {
    if state == QuestionState::Running {
        return Vec::new();
    }
    let mut lines: Vec<String> = Vec::new();
    for step in steps {
        if let (Some(read), Some(total @ 1..)) = (step.read, step.total) {
            let without = step.without_text;
            let texts = total.saturating_sub(without);
            lines.push(if read < texts {
                let start = if state == QuestionState::Done {
                    "Gelezen zijn"
                } else {
                    "Gestopt na"
                };
                format!("{start} {read} van {texts} teksten; de rest is niet bekeken.")
            } else if read == 1 {
                "De enige tekst is gelezen.".into()
            } else {
                format!("Alle {read} teksten zijn gelezen.")
            });
            if without > 0 {
                let have = if without == 1 { " heeft" } else { "s hebben" };
                lines.push(format!(
                    "{without} evaluatie{have} geen tekst van de student."
                ));
            }
        }
        lines.extend(step.not_looked_at.clone());
    }
    let mut once: Vec<String> = Vec::new();
    for line in lines {
        if !once.contains(&line) {
            once.push(line);
        }
    }
    once
}
