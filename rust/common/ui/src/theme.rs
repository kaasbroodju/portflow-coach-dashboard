//! The colours of `docs/design-system.md`.

use gpui::{Rgba, rgb};

pub fn sidebar() -> Rgba {
    rgb(0x223b33)
}

pub fn sidebar_text() -> Rgba {
    rgb(0xc9d6d0)
}

pub fn sidebar_text_strong() -> Rgba {
    rgb(0xffffff)
}

pub fn sidebar_active() -> Rgba {
    rgb(0x3b584e)
}

pub fn sidebar_muted() -> Rgba {
    rgb(0x8fa69c)
}

pub fn mint() -> Rgba {
    rgb(0xa7cbb1)
}

pub fn page() -> Rgba {
    rgb(0xf5f6f2)
}

pub fn card() -> Rgba {
    rgb(0xffffff)
}

pub fn border() -> Rgba {
    rgb(0xe6e8e2)
}

pub fn text() -> Rgba {
    rgb(0x1d2723)
}

pub fn text_muted() -> Rgba {
    rgb(0x6b7570)
}

pub fn accent() -> Rgba {
    rgb(0xc17661)
}

pub fn primary() -> Rgba {
    rgb(0x223b33)
}

pub fn primary_hover() -> Rgba {
    rgb(0x3b584e)
}

pub fn dot_grey() -> Rgba {
    rgb(0xb9bfbb)
}

pub fn dot_blue() -> Rgba {
    rgb(0x5b7fb8)
}

pub fn dot_green() -> Rgba {
    rgb(0x4f9a6c)
}

pub fn dot_orange() -> Rgba {
    rgb(0xd69a3c)
}

/// Behind selected text.
pub fn selection() -> Rgba {
    gpui::rgba(0x5b7fb840)
}

/// Behind the chosen option in a list.
pub fn chosen() -> Rgba {
    rgb(0xe6f0e8)
}

/// Behind the header of a group in a table.
pub fn group_header() -> Rgba {
    rgb(0xfafbf8)
}

/// Text that stands back, such as "n/b".
pub fn text_faint() -> Rgba {
    rgb(0x9aa29e)
}

/// "#909DB9", as colours are stored. None when it is something else.
pub fn stored(colour: &str) -> Option<Rgba> {
    let number = colour
        .strip_prefix('#')
        .filter(|digits| digits.len() == 6)?;
    u32::from_str_radix(number, 16).ok().map(rgb)
}

/// The LEF categories, above the columns of the skills.
pub fn category(category: domain::Category) -> Rgba {
    match category {
        domain::Category::Product => rgb(0x909db9),
        domain::Category::Social => rgb(0xa6b392),
        domain::Category::Personal => rgb(0xcba084),
    }
}

/// The background and the text of a label.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Label {
    pub background: Rgba,
    pub text: Rgba,
}

fn label(background: u32, text: u32) -> Label {
    Label {
        background: rgb(background),
        text: rgb(text),
    }
}

/// Without an evaluation, in a semester in which there should be one.
pub fn no_evaluation() -> Label {
    label(0xebd5cb, 0x8e5a49)
}

pub fn one_evaluation() -> Label {
    label(0xf2eac1, 0x837031)
}

pub fn two_evaluations() -> Label {
    label(0xdae9dd, 0x406b52)
}

/// Empty, and that is fine.
pub fn empty() -> Label {
    label(0xeceeea, 0x6b7570)
}

/// An open request to the user.
pub fn waits_for_me() -> Label {
    label(0xd6e2f5, 0x2f4f86)
}

pub fn waits_for_me_mark() -> Rgba {
    rgb(0x1f4a9a)
}

/// An open request to a colleague.
pub fn waits_for_colleague() -> Label {
    label(0xe4daf3, 0x4f3a80)
}

pub fn waits_for_colleague_mark() -> Rgba {
    rgb(0x5b2fa0)
}

pub fn role() -> Label {
    label(0xe6ecf5, 0x3f5578)
}

pub fn assessment() -> Label {
    label(0xede9f6, 0x5a4a8a)
}

/// A cell of which the user turned the colour off (spec 001, F23).
pub fn plain() -> Label {
    label(0xffffff, 0x000000)
}
