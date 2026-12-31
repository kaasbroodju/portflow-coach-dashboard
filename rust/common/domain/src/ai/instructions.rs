//! What the user asks of the AI: one general text and an addition per skill (spec 040, F18 and
//! F19; spec 067, F3 and F13; spec 075, F5 and F7).

#[cfg(test)]
mod tests;

use crate::{Settings, Skill, StoreError};

const OWN: &str = "ai_prompt";
/// What an update of the dashboard replaced.
pub const PREVIOUS_INSTRUCTION: &str = "ai_prompt_previous";

const STANDARD: &str = include_str!("instructions/standard.md");
/// Up to spec 075, without the chapter about evidence that was used before.
const STANDARD_067: &str = include_str!("instructions/standard-067.md");
/// Up to spec 067: it asked for a level.
const STANDARD_040: &str = include_str!("instructions/standard-040.md");

pub fn standard_instruction() -> &'static str {
    STANDARD
}

/// The own one of the user, or else the standard one.
pub fn instruction(settings: &(impl Settings + ?Sized)) -> String {
    let own = settings.setting(OWN).unwrap_or_default();
    let own = own.trim();
    if own.is_empty() { STANDARD } else { own }.into()
}

/// An unchanged standard text is not an own one, so that a newer one arrives by itself.
pub fn save_instruction(settings: &(impl Settings + ?Sized), text: &str) -> Result<(), StoreError> {
    let is_standard = text.split_whitespace().eq(STANDARD.split_whitespace());
    let own = if is_standard { "" } else { text.trim() };
    settings.set_setting(OWN, own)
}

pub fn reset_instruction(settings: &(impl Settings + ?Sized)) -> Result<(), StoreError> {
    settings.set_setting(OWN, "")
}

fn addition_key(skill: &Skill) -> String {
    format!("ai_prompt_{}", skill.code)
}

/// What the AI has to pay attention to for each skill; only what is filled in.
pub fn additions(
    settings: &(impl Settings + ?Sized),
    skills: &[Skill],
) -> Vec<(&'static str, String)> {
    let texts = skills.iter().filter_map(|skill| {
        let text = settings.setting(&addition_key(skill))?;
        let text = text.trim();
        (!text.is_empty()).then(|| (skill.code, text.into()))
    });
    texts.collect()
}

pub fn save_addition(
    settings: &(impl Settings + ?Sized),
    skill: &Skill,
    text: &str,
) -> Result<(), StoreError> {
    settings.set_setting(&addition_key(skill), text.trim())
}

/// Whether an own instruction is based on the standard one from before spec 067.
pub fn asks_for_a_level(own: &str) -> bool {
    rest_after(own, STANDARD_040).is_some()
}

/// An own instruction that starts with the standard one of spec 067, with the present one in its
/// place. Empty when there was nothing else in it.
pub fn extended_instruction(own: &str) -> Option<String> {
    let rest = rest_after(own.trim(), STANDARD_067)?;
    Some(if rest.trim().is_empty() {
        String::new()
    } else {
        format!("{STANDARD}{rest}")
    })
}

/// What follows the start. Spaces and line breaks may differ.
fn rest_after<'a>(text: &'a str, start: &str) -> Option<&'a str> {
    let mut rest = text;
    for letter in start.chars().filter(|letter| !letter.is_whitespace()) {
        rest = rest.trim_start().strip_prefix(letter)?;
    }
    Some(rest)
}
