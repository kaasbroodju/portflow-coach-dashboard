//! What the user always looks for in an evaluation, and whether it is there (spec 089). A theme is
//! of the user, and not a demand of LEF.

#[cfg(test)]
mod tests;

use jiff::Timestamp;

use crate::{
    AiRequest, AiStore, Kind, Skill, StoreError, WrittenEvaluation, mentions, name_key, plain_text,
    rich_text,
};

const TITLE: usize = 120;
const DESCRIPTION: usize = 2000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Theme {
    pub id: i64,
    pub title: String,
    /// In the words of the user. The model reads it.
    pub description: String,
    /// The codes, in the order of the skills.
    pub skills: Vec<String>,
    /// A theme that is off is kept, but not checked.
    pub is_active: bool,
    pub updated_at: String,
}

/// What the user filled in, or what the AI proposes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThemeDraft {
    pub title: String,
    pub description: String,
    pub skills: Vec<String>,
    pub is_active: bool,
}

impl ThemeDraft {
    /// As it can be saved. The error is for the user.
    pub fn checked(&self, skills: &[Skill]) -> Result<Self, &'static str> {
        let short = |text: &str, size| text.trim().chars().take(size).collect::<String>();
        let chosen = skills.iter().filter(|skill| {
            let mut codes = self.skills.iter();
            codes.any(|code| code == skill.code)
        });
        let draft = Self {
            title: short(&self.title, TITLE),
            description: short(&self.description, DESCRIPTION),
            skills: chosen.map(|skill| skill.code.into()).collect(),
            is_active: self.is_active,
        };
        if draft.title.is_empty() {
            Err("Geef het thema een titel.")
        } else if draft.description.is_empty() {
            Err("Beschrijf waar je naar kijkt; die tekst gebruikt de AI.")
        } else if draft.skills.is_empty() {
            Err("Kies minstens één vaardigheid.")
        } else {
            Ok(draft)
        }
    }
}

/// A theme that the AI proposes in a conversation. Only the user can save it (F5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeProposal {
    pub draft: ThemeDraft,
    /// The theme that it changes or removes.
    pub replaces: Option<i64>,
    pub is_removal: bool,
    /// The user accepted it.
    pub is_saved: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeOutcome {
    Found,
    Missing,
    /// Something could not be read (F3).
    Unknown,
}

impl ThemeOutcome {
    const KEYS: [(Self, &str); 3] = [
        (Self::Found, "gevonden"),
        (Self::Missing, "niet gevonden"),
        (Self::Unknown, "niet te zeggen"),
    ];

    /// As it is stored.
    pub fn key(self) -> &'static str {
        let known = Self::KEYS.iter().find(|(outcome, _)| *outcome == self);
        known.map_or("", |(_, key)| key)
    }

    pub fn of(key: &str) -> Self {
        let known = Self::KEYS.iter().find(|(_, known)| *known == key);
        known.map_or(Self::Unknown, |(outcome, _)| *outcome)
    }
}

/// Whether a theme was found in what belongs to one skill of a request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeResult {
    pub theme: i64,
    pub skill: String,
    pub outcome: ThemeOutcome,
    /// Literally from the text, when it was found.
    pub quote: String,
    /// Where it was found, or what was read.
    pub source: String,
    /// What could not be read.
    pub unreadable: Vec<String>,
    pub model: String,
    /// `updated_at` of the theme.
    pub theme_version: String,
    /// `version` of the material.
    pub material_version: String,
}

/// What the student handed in for one skill: the self-evaluation and the evidence that it names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeMaterial {
    pub student: i64,
    pub skill: Skill,
    pub text: String,
    pub evidence: Vec<(i64, String)>,
    /// The text, and the moment of the last change of each piece of evidence that is known.
    pub version: String,
}

/// FNV-1a: always the same, unlike the hash of the standard library.
fn fingerprint(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

impl ThemeMaterial {
    /// For each skill that the student evaluated, in the order of the skills.
    pub fn of_request(request: &AiRequest, skills: &[Skill]) -> Vec<Self> {
        let of_skill = |skill: &Skill| {
            let own = request.texts.evaluations.iter().filter(|written| {
                let evaluation = &written.evaluation;
                evaluation.request_id == Some(request.id)
                    && evaluation.kind == Kind::SelfEvaluation
                    && evaluation.skill == skill.code
            });
            let last = |written: &&WrittenEvaluation| {
                (written.evaluation.date.clone(), written.evaluation.id)
            };
            let own = own.max_by_key(last)?;
            let evidence = mentions([&*own.text]);
            let mut version = format!("{:x}", fingerprint(&own.text));
            for (id, _) in &evidence {
                if let Some(item) = request.evidence.item(*id) {
                    version += &format!(";{id}={}", item.updated_at);
                }
            }
            Some(Self {
                student: request.student,
                skill: *skill,
                text: plain_text(&rich_text(&own.text)),
                evidence,
                version,
            })
        };
        skills.iter().filter_map(of_skill).collect()
    }

    /// Evidence of which the last change was or is not known, did not change as far as we know.
    fn is_same(&self, version: &str) -> bool {
        let parts = |version: &str| -> Vec<(String, String)> {
            let parts = version.split(';');
            let parts = parts.map(|part| part.split_once('=').unwrap_or(("", part)));
            parts.map(|(id, at)| (id.into(), at.into())).collect()
        };
        let then = parts(version);
        parts(&self.version).iter().all(|(id, at)| {
            let known = then.iter().find(|(known, _)| known == id);
            known.is_none_or(|(_, known)| known == at)
        })
    }
}

/// None when it was not checked, or when the theme or the texts changed since (F4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedTheme {
    pub theme: Theme,
    pub result: Option<ThemeResult>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillThemes {
    pub material: ThemeMaterial,
    pub themes: Vec<CheckedTheme>,
}

impl SkillThemes {
    pub fn with(&self, outcome: ThemeOutcome) -> impl Iterator<Item = (&Theme, &ThemeResult)> {
        let results = self.themes.iter();
        let results =
            results.filter_map(|checked| Some((&checked.theme, checked.result.as_ref()?)));
        results.filter(move |(_, result)| result.outcome == outcome)
    }

    pub fn unchecked(&self) -> impl Iterator<Item = &Theme> {
        let unchecked = self
            .themes
            .iter()
            .filter(|checked| checked.result.is_none());
        unchecked.map(|checked| &checked.theme)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RequestThemes {
    /// Whether there is a theme that is on.
    pub has_themes: bool,
    /// Only the skills with a theme.
    pub skills: Vec<SkillThemes>,
}

impl RequestThemes {
    pub fn unchecked(&self) -> usize {
        self.skills
            .iter()
            .map(|skill| skill.unchecked().count())
            .sum()
    }
}

/// The active themes of a request, with what was found.
pub fn request_themes<S: ThemeStore + ?Sized>(
    store: &S,
    skills: &[Skill],
    request: i64,
) -> Result<RequestThemes, StoreError> {
    let themes: Vec<Theme> = store.themes()?;
    let themes: Vec<Theme> = themes.into_iter().filter(|theme| theme.is_active).collect();
    let Some(stored) = store.ai_request(request)?.filter(|_| !themes.is_empty()) else {
        return Ok(RequestThemes {
            has_themes: !themes.is_empty(),
            skills: Vec::new(),
        });
    };
    let results = store.theme_results(request)?;
    let materials = ThemeMaterial::of_request(&stored, skills).into_iter();
    let shown = materials.map(|material| {
        let code = material.skill.code;
        let of_skill = |theme: &&Theme| theme.skills.iter().any(|skill| skill == code);
        let themes = themes.iter().filter(of_skill).map(|theme| CheckedTheme {
            theme: theme.clone(),
            result: results
                .iter()
                .find(|result| {
                    result.theme == theme.id
                        && result.skill == code
                        && result.theme_version == theme.updated_at
                        && material.is_same(&result.material_version)
                })
                .cloned(),
        });
        SkillThemes {
            themes: themes.collect(),
            material,
        }
    });
    Ok(RequestThemes {
        has_themes: true,
        skills: shown.filter(|skill| !skill.themes.is_empty()).collect(),
    })
}

/// A long text in parts that overlap a little, so that a sentence on the border is whole in one.
pub fn text_parts(text: &str, size: usize) -> Vec<String> {
    let letters: Vec<char> = text.chars().collect();
    let step = (size - size / 10).max(1);
    let mut parts = Vec::new();
    let mut start = 0;
    while start < letters.len() {
        let end = letters.len().min(start + size);
        parts.push(letters[start..end].iter().collect());
        if end == letters.len() {
            break;
        }
        start += step;
    }
    parts
}

/// Whether the quote is really in the text, apart from capitals and white space.
pub fn is_literal(quote: &str, text: &str) -> bool {
    !quote.trim().is_empty() && name_key(text).contains(&name_key(quote))
}

/// A request in which the part of the user is still to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WaitingRequest {
    pub id: i64,
    pub title: String,
    pub has_overview: bool,
}

pub trait ThemeStore: AiStore {
    /// On title. For the window the names of students can be hidden.
    fn themes(&self) -> Result<Vec<Theme>, StoreError>;
    /// As the user wrote it, to change it.
    fn theme_as_written(&self, id: i64) -> Result<Option<Theme>, StoreError>;
    /// A new one without an id. What was found with an earlier version no longer counts.
    fn save_theme(
        &self,
        id: Option<i64>,
        draft: &ThemeDraft,
        now: Timestamp,
    ) -> Result<i64, StoreError>;
    /// With what was found.
    fn delete_theme(&self, id: i64) -> Result<(), StoreError>;
    fn theme_results(&self, request: i64) -> Result<Vec<ThemeResult>, StoreError>;
    /// Replaces the one of the same theme and skill.
    fn save_theme_result(&self, request: i64, result: &ThemeResult) -> Result<(), StoreError>;
    /// Does what this proposal of a question says, because the user wants it. The error is for the
    /// user.
    fn accept_proposal(
        &self,
        question: i64,
        place: usize,
        skills: &[Skill],
        now: Timestamp,
    ) -> Result<(), StoreError>;
    /// The oldest first.
    fn waiting_requests(&self) -> Result<Vec<WaitingRequest>, StoreError>;
}
