//! Which model, and how much of the laptop it may use (spec 040, F11 and F27-F33).

#[cfg(test)]
mod tests;

use std::time::Duration;

use crate::{Settings, StoreError};

const URL: &str = "ai_ollama_url";
const MODEL: &str = "ai_model";
const THREADS: &str = "ai_threads";
const MATERIAL: &str = "ai_context";
const UNLOAD: &str = "ai_unload";
const WAIT: &str = "ai_wait_minutes";

pub const OLLAMA_URL: &str = "http://127.0.0.1:11434";
pub const RECOMMENDED_MODEL: &str = "gemma4:12b-it-qat";
const DEFAULT_WAIT: u64 = 15;

/// A model that was tried for the overview.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TestedModel {
    pub name: &'static str,
    pub size: &'static str,
    pub memory: &'static str,
    pub note: &'static str,
}

pub const TESTED_MODELS: [TestedModel; 3] = [
    TestedModel {
        name: RECOMMENDED_MODEL,
        size: "7,2 GB",
        memory: "16 GB of meer",
        note: "Aangeraden: de beste balans tussen kwaliteit en snelheid.",
    },
    TestedModel {
        name: "gemma4:e4b",
        size: "9,6 GB",
        memory: "16 GB",
        note: "Lichter: ongeveer twee keer zo snel, het overzicht is iets minder goed. \
               Voor een laptop waarop het aangeraden model zwaar is.",
    },
    TestedModel {
        name: "gemma4:26b",
        size: "18 GB",
        memory: "32 GB of meer",
        note: "Zwaarder: het zorgvuldigst, maar traag en alleen voor een laptop met veel geheugen.",
    },
];

/// How much the model gets to read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MaterialSize {
    Little,
    Normal,
    #[default]
    Much,
}

impl MaterialSize {
    pub const ALL: [Self; 3] = [Self::Little, Self::Normal, Self::Much];

    /// The question and the answer together. It decides how much memory the model takes.
    pub fn tokens(self) -> usize {
        match self {
            Self::Little => 8192,
            Self::Normal => 16384,
            Self::Much => 32768,
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            Self::Little => "Weinig",
            Self::Normal => "Normaal",
            Self::Much => "Veel",
        }
    }

    /// As it is stored.
    fn key(self) -> &'static str {
        match self {
            Self::Little => "weinig",
            Self::Normal => "normaal",
            Self::Much => "veel",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LaptopLimits {
    /// The cores of the processor that the model may use.
    pub threads: usize,
    pub material: MaterialSize,
    /// Out of the memory, right after the answer.
    pub unloads: bool,
    /// How long the model may be silent.
    pub wait_minutes: u64,
}

impl LaptopLimits {
    pub const WAIT: std::ops::RangeInclusive<u64> = 5..=60;

    /// What is stored, or else a value that suits a laptop with this many cores.
    pub fn stored(settings: &(impl Settings + ?Sized), cores: usize) -> Self {
        let number = |key| settings.setting(key)?.trim().parse::<u64>().ok();
        let threads = number(THREADS).filter(|threads| *threads >= 1);
        let threads = threads.map(|threads| (threads as usize).min(cores));
        let size = settings.setting(MATERIAL);
        let mut sizes = MaterialSize::ALL.into_iter();
        Self {
            // All but one, so that the laptop keeps responding.
            threads: threads.unwrap_or(cores.saturating_sub(1)).max(1),
            material: sizes
                .find(|known| size.as_deref() == Some(known.key()))
                .unwrap_or_default(),
            unloads: settings.setting(UNLOAD).as_deref() == Some("1"),
            wait_minutes: number(WAIT)
                .filter(|minutes| Self::WAIT.contains(minutes))
                .unwrap_or(DEFAULT_WAIT),
        }
    }

    pub fn save(&self, settings: &(impl Settings + ?Sized)) -> Result<(), StoreError> {
        settings.set_setting(THREADS, &self.threads.to_string())?;
        settings.set_setting(MATERIAL, self.material.key())?;
        settings.set_setting(UNLOAD, if self.unloads { "1" } else { "0" })?;
        settings.set_setting(WAIT, &self.wait_minutes.to_string())
    }

    pub fn wait(&self) -> Duration {
        Duration::from_secs(self.wait_minutes * 60)
    }

    /// In the log: "7 kernen, 32768 tokens"
    pub fn about(&self) -> String {
        let unloads = if self.unloads {
            ", daarna uit het geheugen"
        } else {
            ""
        };
        let tokens = self.material.tokens();
        format!("{} kernen, {tokens} tokens{unloads}", self.threads)
    }

    /// When the question still does not fit, after leaving out more.
    pub fn too_large_message(&self) -> String {
        let advice = match self.material {
            MaterialSize::Much => "Probeer een ander model.",
            _ => {
                "Kies Veel bij Instellingen › AI-overzicht › De laptop ontlasten, of probeer een \
                 ander model."
            }
        };
        let size = self.material.text();
        format!("Het materiaal van dit verzoek past niet bij de instelling {size}. {advice}")
    }
}

pub fn ollama_url(settings: &(impl Settings + ?Sized)) -> String {
    filled_in(settings, URL).unwrap_or_else(|| OLLAMA_URL.into())
}

/// The caller checks that it is on this laptop.
pub fn save_ollama_url(settings: &(impl Settings + ?Sized), url: &str) -> Result<(), StoreError> {
    settings.set_setting(URL, url.trim())
}

pub fn default_model(settings: &(impl Settings + ?Sized)) -> String {
    filled_in(settings, MODEL).unwrap_or_else(|| RECOMMENDED_MODEL.into())
}

pub fn save_default_model(
    settings: &(impl Settings + ?Sized),
    model: &str,
) -> Result<(), StoreError> {
    settings.set_setting(MODEL, model.trim())
}

fn filled_in(settings: &(impl Settings + ?Sized), key: &str) -> Option<String> {
    settings.setting(key).filter(|text| !text.trim().is_empty())
}

/// The name, and whether it is the recommended one.
pub fn model_label(model: &str) -> String {
    let recommended = if model == RECOMMENDED_MODEL {
        " (aangeraden)"
    } else {
        ""
    };
    format!("{model}{recommended}")
}

/// Whether Ollama can download something by this name: "gemma4:e4b".
pub fn is_model_name(name: &str) -> bool {
    let is_part = |part: &str, others: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || others.contains(c))
    };
    let (model, tag) = match name.split_once(':') {
        Some((model, tag)) => (model, Some(tag)),
        None => (name, None),
    };
    name.len() <= 100
        && model.starts_with(|c: char| c.is_ascii_alphanumeric())
        && is_part(model, "._-/")
        && tag.is_none_or(|tag| is_part(tag, "._-"))
}
