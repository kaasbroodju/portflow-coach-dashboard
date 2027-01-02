//! The colours of `docs/design-system.md`.

use gpui::{Rgba, rgb, rgba};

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

/// The text on a button that cannot be undone.
pub fn caution() -> Rgba {
    rgb(0x9a4f3b)
}

pub fn caution_hover() -> Rgba {
    rgb(0xfbf1ed)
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

/// Behind the part of a text that it is about.
pub fn marked() -> Rgba {
    rgb(0xf2ebc4)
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

/// White or dark text on a colour that the user chose, whichever is easier to read (spec 048, F4).
pub fn readable_on(background: Rgba) -> Rgba {
    fn luminance(colour: Rgba) -> f32 {
        let part = |c: f32| {
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(colour.r) + 0.7152 * part(colour.g) + 0.0722 * part(colour.b)
    }
    let dark = rgb(0x1f1f1f);
    let luminance_behind = luminance(background) + 0.05;
    let on_white = 1.05 / luminance_behind;
    let on_dark = luminance_behind / (luminance(dark) + 0.05);
    if on_white >= on_dark {
        rgb(0xffffff)
    } else {
        dark
    }
}

/// The number of a semester.
pub fn phase(phase: domain::Phase) -> Rgba {
    match phase {
        domain::Phase::Propaedeutic => rgb(0x5b76a8),
        domain::Phase::Main => rgb(0x4f6f62),
        domain::Phase::Graduation => rgb(0x7d6ba8),
    }
}

/// Behind the first letters of a squad or a person.
pub fn initials() -> Label {
    label(0xe4e7e2, 0x3d4a45)
}

/// A count that the user may want to do something about.
pub fn attention() -> Rgba {
    rgb(0xb56a1f)
}

/// The LEF categories, above the columns of the skills.
pub fn category(category: domain::Category) -> Rgba {
    match category {
        domain::Category::Product => rgb(0x909db9),
        domain::Category::Social => rgb(0xa6b392),
        domain::Category::Personal => rgb(0xcba084),
    }
}

/// The block of an evaluation, in the weeks of a student.
pub fn achieved_block(category: domain::Category) -> Rgba {
    match category {
        domain::Category::Product => rgb(0xc3cbdc),
        domain::Category::Social => rgb(0xcdd6bf),
        domain::Category::Personal => rgb(0xe3c7b3),
    }
}

/// Assessed evaluations of a group of students, per week.
pub fn achieved_bar() -> Rgba {
    rgb(0x8da47a)
}

/// The requests to the user that came in, per week.
pub fn came_in() -> Rgba {
    rgb(0xb4d3bd)
}

/// The requests that were assessed, per week.
pub fn assessed_area() -> Rgba {
    rgb(0xe7b6aa)
}

pub fn hovered_week() -> Rgba {
    rgba(0x223b3310)
}

/// What stands back for something else, such as the dots of other students.
pub fn dimmed() -> Rgba {
    rgb(0xdde0da)
}

/// The marks in the timeline of evidence: files, and feedback requests.
pub fn file_mark() -> Rgba {
    rgb(0x5b76a8)
}

/// Texts, and the replies of fellow students.
pub fn text_mark() -> Rgba {
    rgb(0xe2a33b)
}

pub fn link_mark() -> Rgba {
    rgb(0x5e8c74)
}

/// More than one kind on one day.
pub fn mixed_mark() -> Rgba {
    rgb(0x8c7aa8)
}

pub fn coach_mark() -> Rgba {
    rgb(0x4f6f62)
}

pub fn guild_master_mark() -> Rgba {
    rgb(0xc0504d)
}

pub fn other_mark() -> Rgba {
    rgb(0x9aa29e)
}

/// Over the window, behind something that has all the attention.
pub fn shade() -> Rgba {
    rgba(0x1f2a26b0)
}

/// The code of a skill (spec 062, F1).
pub fn skill_code(category: domain::Category) -> Label {
    match category {
        domain::Category::Product => label(0xe1e5ee, 0x3d4a68),
        domain::Category::Social => label(0xe6eadf, 0x4a5636),
        domain::Category::Personal => label(0xf2e5da, 0x74482b),
    }
}

/// The level that the assessor gave is not the one that the student chose.
pub fn different_level() -> Label {
    label(0xf7e7e1, 0x8e4a37)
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
    label(0xf8f1ed, 0x8e5a49)
}

pub fn one_evaluation() -> Label {
    label(0xf6f0d3, 0x75632a)
}

pub fn two_evaluations() -> Label {
    label(0xdae9dd, 0x406b52)
}

/// The first moment of assessment. The second and the third have the colours of one and two
/// evaluations (spec 044, F1).
pub fn first_moment() -> Label {
    label(0xf6d9e6, 0x8a3b62)
}

pub fn fourth_moment() -> Label {
    label(0xf8dfc8, 0x8a4f1c)
}

/// Mixed with white, for a bar or a block with the colour of a text (spec 046, F6).
pub fn lighter(colour: Rgba) -> Rgba {
    let part = |part: f32| part + (1. - part) * 0.45;
    Rgba {
        r: part(colour.r),
        g: part(colour.g),
        b: part(colour.b),
        a: colour.a,
    }
}

/// Empty, and that is fine.
pub fn empty() -> Label {
    label(0xeceeea, 0x6b7570)
}

/// With whom a request is, when that is a colleague.
pub fn with_colleague() -> Rgba {
    rgb(0x4f3a80)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bar_is_lighter_than_the_text() {
        let difference = lighter(rgb(0x1f4a9a)).r - rgb(0x849bc7).r;
        assert!(difference.abs() < 0.005);
        assert_eq!(lighter(rgb(0xffffff)), rgb(0xffffff));
    }

    #[test]
    fn text_on_a_guild_colour() {
        let on = |colour| readable_on(stored(colour).unwrap());
        let (white, dark) = (rgb(0xffffff), rgb(0x1f1f1f));
        // CI and the standard colour.
        assert_eq!((on("#59C759"), on("#909DB9")), (dark, dark));
        let others = [
            "#880E4F", "#9A7300", "#085308", "#D35400", "#B71C1C", "#4B0082", "#8950C7", "#001F3F",
        ];
        for colour in others {
            assert_eq!(on(colour), white, "{colour}");
        }
    }
}
