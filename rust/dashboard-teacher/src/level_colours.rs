//! The colours of the levels, as the user chose them (specs 044 and 046; spec 001, F23).

use domain::{
    BlockKind, ColourScheme, LevelKind, OverviewStore, SubmittedColour, SubmittedColours,
};
use gpui::prelude::*;
use gpui::{Div, Rgba, div, px};
use ui::theme::{self, Label};

/// Of what waits for an answer.
#[derive(Clone, Copy)]
struct Submitted {
    label: Label,
    /// Of the bold "?".
    mark: Rgba,
}

#[derive(Clone)]
pub struct LevelColours {
    pub scheme: ColourScheme,
    /// The kinds without a colour.
    off: Vec<String>,
    me: Submitted,
    colleague: Submitted,
}

impl Submitted {
    fn new(colour: &SubmittedColour) -> Self {
        let part = |colour: &str| theme::stored(colour).unwrap_or(theme::text());
        Self {
            label: Label {
                background: part(&colour.background),
                text: part(&colour.text),
            },
            mark: part(&colour.mark),
        }
    }
}

impl LevelColours {
    pub fn load(store: &(impl OverviewStore + ?Sized)) -> Self {
        let submitted = SubmittedColours::load(store);
        Self {
            scheme: ColourScheme::load(store),
            off: store.colours_off(),
            me: Submitted::new(&submitted.me),
            colleague: Submitted::new(&submitted.colleague),
        }
    }

    pub fn is_off(&self, kind: LevelKind) -> bool {
        self.off.iter().any(|off| off == kind.key())
    }

    /// Only the choice for this kind changes, also when the scheme does not use it.
    pub fn toggled(&self, kind: LevelKind) -> Vec<String> {
        let mut off = self.off.clone();
        if self.is_off(kind) {
            off.retain(|off| off != kind.key());
        } else {
            off.push(kind.key().into());
        }
        off
    }

    /// The colours of a kind, and that of its "?".
    pub fn of(&self, kind: LevelKind) -> (Label, Rgba) {
        let label = match kind {
            LevelKind::NoEvaluation => theme::no_evaluation(),
            LevelKind::OneEvaluation | LevelKind::Moment(2) => theme::one_evaluation(),
            LevelKind::TwoEvaluations | LevelKind::Moment(3) => theme::two_evaluations(),
            LevelKind::Moment(1) => theme::first_moment(),
            LevelKind::Moment(_) => theme::fourth_moment(),
            LevelKind::WithMe => return (self.me.label, self.me.mark),
            LevelKind::WithColleague => return (self.colleague.label, self.colleague.mark),
        };
        (label, label.text)
    }

    /// The same, or None when the user wants no colour for it.
    pub fn shown(&self, kind: LevelKind) -> Option<(Label, Rgba)> {
        let is_shown = self.scheme.kinds().contains(&kind) && !self.is_off(kind);
        is_shown.then(|| self.of(kind))
    }

    /// The bars and blocks of what waits for an answer. None for what is achieved.
    pub fn waiting_block(&self, kind: BlockKind) -> Option<Rgba> {
        match kind {
            BlockKind::Achieved => None,
            BlockKind::WithColleague => Some(theme::lighter(self.colleague.mark)),
            BlockKind::WithMe => Some(theme::lighter(self.me.mark)),
        }
    }

    /// The width of the cell of a skill: places next to each other need more.
    pub fn cell_width(&self) -> f32 {
        match self.scheme {
            ColourScheme::Hcai => 68.,
            _ => 46.,
        }
    }
}

/// A label with a level, or without a colour a white one with a border.
pub fn coloured(colour: Option<Label>) -> Div {
    let is_plain = colour.is_none();
    let colour = colour.unwrap_or(theme::plain());
    div()
        .bg(colour.background)
        .text_color(colour.text)
        .when(is_plain, |label| {
            label.border_1().border_color(theme::border())
        })
}

/// An example of a kind, for the legend and the settings.
pub fn example(kind: LevelKind, colour: Option<(Label, Rgba)>) -> Div {
    let (levels, has_mark) = match kind {
        LevelKind::NoEvaluation => ("-/-", false),
        LevelKind::OneEvaluation => ("1", false),
        LevelKind::TwoEvaluations => ("1/2", false),
        LevelKind::Moment(1) => ("–", false),
        LevelKind::Moment(4) => ("4", false),
        LevelKind::Moment(_) => ("3", false),
        LevelKind::WithMe | LevelKind::WithColleague => ("1/", true),
    };
    let mark = colour.map_or(theme::plain().text, |(_, mark)| mark);
    coloured(colour.map(|(label, _)| label))
        .flex_none()
        .px(px(6.))
        .flex()
        .rounded(px(6.))
        .child(levels)
        .when(has_mark, |example| {
            let mark = div()
                .text_color(mark)
                .font_weight(gpui::FontWeight::EXTRA_BOLD);
            example.child(mark.child("?"))
        })
}
