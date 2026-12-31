//! What the colours of the levels in the tables mean, and those of what was handed in
//! (specs 044 and 046).

#[cfg(test)]
mod tests;

use crate::{OverviewStore, StoreError};

const SCHEME: &str = "level_colour_scheme";
const SUBMITTED: &str = "submitted_colours";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColourScheme {
    None,
    /// Only what waits for an answer has a colour.
    Submitted,
    /// By the number of evaluations.
    #[default]
    OpenIct,
    /// A place per moment of assessment, each with its own colour.
    Hcai,
}

/// A kind of cell, or of place in a cell, with a colour of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LevelKind {
    NoEvaluation,
    OneEvaluation,
    TwoEvaluations,
    /// 1 to 4. A later one has the colour of the fourth (spec 044, F5).
    Moment(u8),
    WithMe,
    WithColleague,
}

impl ColourScheme {
    pub const ALL: [Self; 4] = [Self::None, Self::Submitted, Self::OpenIct, Self::Hcai];

    /// As it is stored.
    pub fn key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Submitted => "blue",
            Self::OpenIct => "openict",
            Self::Hcai => "hcai",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "Geen kleuren",
            Self::Submitted => "Geen kleuren, alleen ingediend gekleurd",
            Self::OpenIct => "Open-ICT: aantal evaluaties",
            Self::Hcai => "HCAI: peilmomenten",
        }
    }

    /// What has a colour, for the legend (spec 044, F3).
    pub fn kinds(self) -> &'static [LevelKind] {
        const HCAI: [LevelKind; 6] = [
            LevelKind::Moment(1),
            LevelKind::Moment(2),
            LevelKind::Moment(3),
            LevelKind::Moment(4),
            LevelKind::WithMe,
            LevelKind::WithColleague,
        ];
        const OPEN_ICT: [LevelKind; 5] = [
            LevelKind::NoEvaluation,
            LevelKind::OneEvaluation,
            LevelKind::TwoEvaluations,
            LevelKind::WithMe,
            LevelKind::WithColleague,
        ];
        match self {
            Self::None => &[],
            Self::Submitted => &OPEN_ICT[3..],
            Self::OpenIct => &OPEN_ICT,
            Self::Hcai => &HCAI,
        }
    }

    pub fn load(store: &(impl OverviewStore + ?Sized)) -> Self {
        let stored = store.setting(SCHEME);
        let mut schemes = Self::ALL.into_iter();
        let chosen = schemes.find(|scheme| Some(scheme.key()) == stored.as_deref());
        chosen.unwrap_or_default()
    }

    pub fn save(self, store: &(impl OverviewStore + ?Sized)) -> Result<(), StoreError> {
        store.set_setting(SCHEME, self.key())
    }
}

impl LevelKind {
    /// As it is stored when its colour is off (spec 001, F23).
    pub fn key(self) -> &'static str {
        match self {
            Self::NoEvaluation => "n0",
            Self::OneEvaluation => "n1",
            Self::TwoEvaluations => "n2",
            Self::Moment(1) => "pm1",
            Self::Moment(2) => "pm2",
            Self::Moment(3) => "pm3",
            Self::Moment(_) => "pm4",
            Self::WithMe => "pending",
            Self::WithColleague => "pending_other",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::NoEvaluation => "0 evaluaties",
            Self::OneEvaluation => "1 evaluatie",
            Self::TwoEvaluations => "2 evaluaties",
            Self::Moment(1) => "1e peilmoment",
            Self::Moment(2) => "2e peilmoment",
            Self::Moment(3) => "3e peilmoment",
            Self::Moment(_) => "4e peilmoment",
            Self::WithMe => "ingediend bij mij",
            Self::WithColleague => "ingediend bij collega",
        }
    }
}

/// The colours of what waits for an answer, as "#D6E2F5" (spec 046, F9).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubmittedColours {
    pub me: SubmittedColour,
    pub colleague: SubmittedColour,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubmittedColour {
    pub background: String,
    pub text: String,
    /// Of the bold "?".
    pub mark: String,
}

impl Default for SubmittedColours {
    /// docs/design-system.md#niveaulabels.
    fn default() -> Self {
        let colour = |background: &str, text: &str, mark: &str| SubmittedColour {
            background: background.into(),
            text: text.into(),
            mark: mark.into(),
        };
        Self {
            me: colour("#d6e2f5", "#2f4f86", "#1f4a9a"),
            colleague: colour("#e4daf3", "#4f3a80", "#5b2fa0"),
        }
    }
}

impl SubmittedColours {
    /// With the names under which they are stored.
    fn parts(&mut self) -> [(&'static str, &mut String); 6] {
        let Self { me, colleague } = self;
        [
            ("me_bg", &mut me.background),
            ("me_text", &mut me.text),
            ("me_q", &mut me.mark),
            ("other_bg", &mut colleague.background),
            ("other_text", &mut colleague.text),
            ("other_q", &mut colleague.mark),
        ]
    }

    /// What is missing or not a colour gets its standard colour.
    pub fn load(store: &(impl OverviewStore + ?Sized)) -> Self {
        let mut stored = store.saved_map(SUBMITTED);
        let mut colours = Self::default();
        for (key, colour) in colours.parts() {
            if let Some(chosen) = stored.remove(key).filter(|chosen| is_colour(chosen)) {
                *colour = chosen.to_lowercase();
            }
        }
        colours
    }

    pub fn save(mut self, store: &(impl OverviewStore + ?Sized)) -> Result<(), StoreError> {
        let colours = self.parts();
        let colours = colours.map(|(key, colour)| (key.to_string(), std::mem::take(colour)));
        store.save_map(SUBMITTED, &colours.into())
    }
}

pub(crate) fn is_colour(text: &str) -> bool {
    let digits = text.strip_prefix('#').unwrap_or_default();
    digits.len() == 6 && digits.bytes().all(|digit| digit.is_ascii_hexdigit())
}
