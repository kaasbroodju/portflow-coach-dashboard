//! The section "Kleuren in de tabellen" in the settings (spec 044, F1; spec 046, F9).

use std::sync::Arc;

use domain::{
    BlockKind, ColourScheme, LevelKind, OverviewStore, StoreError, SubmittedColour,
    SubmittedColours,
};
use gpui::prelude::*;
use gpui::{Context, Div, FontWeight, Stateful, Window, div, hsla, px};
use ui::{Emphasis, Popover, button, theme};

use crate::ai_parts::fold;
use crate::level_colours::{LevelColours, example};
use crate::parts::{muted, problem_line};

const HUES: usize = 12;
/// The lightness and the saturation of each row of the palette.
const SHADES: [(f32, f32); 5] = [
    (0.92, 0.7),
    (0.82, 0.6),
    (0.6, 0.45),
    (0.36, 0.5),
    (0.24, 0.5),
];

/// A part of a colour that can be chosen.
#[derive(Clone, Copy)]
enum Part {
    Background,
    Text,
    Mark,
}

const PARTS: [(Part, &str); 3] = [
    (Part::Background, "achtergrond"),
    (Part::Text, "tekst"),
    (Part::Mark, "vette ?"),
];

pub struct ColourSettings {
    store: Arc<dyn OverviewStore>,
    shows_submitted: bool,
    problem: Option<&'static str>,
}

fn of(colours: &mut SubmittedColours, kind: LevelKind, part: Part) -> &mut String {
    let SubmittedColour {
        background,
        text,
        mark,
    } = match kind {
        LevelKind::WithMe => &mut colours.me,
        _ => &mut colours.colleague,
    };
    match part {
        Part::Background => background,
        Part::Text => text,
        Part::Mark => mark,
    }
}

/// The colours to choose from, as they are stored. The first column is grey.
fn palette() -> Vec<Vec<String>> {
    let row = |(lightness, saturation)| {
        let shade = |hue: usize| {
            let saturation = if hue == 0 { 0. } else { saturation };
            let colour = gpui::Rgba::from(hsla(
                (hue.saturating_sub(1)) as f32 / HUES as f32,
                saturation,
                lightness,
                1.,
            ));
            let part = |part: f32| (part * 255.).round() as u8;
            let [red, green, blue] = [colour.r, colour.g, colour.b].map(part);
            format!("#{red:02x}{green:02x}{blue:02x}")
        };
        (0..=HUES).map(shade).collect()
    };
    SHADES.into_iter().map(row).collect()
}

impl ColourSettings {
    pub fn new(store: Arc<dyn OverviewStore>) -> Self {
        Self {
            store,
            shows_submitted: false,
            problem: None,
        }
    }

    pub fn summary(&self) -> &'static str {
        ColourScheme::load(&*self.store).label()
    }

    fn saved(&mut self, result: Result<(), StoreError>, cx: &mut Context<Self>) {
        self.problem = result
            .is_err()
            .then_some("De keuze kon niet worden bewaard.");
        cx.notify();
    }

    fn scheme(&self, scheme: ColourScheme, colours: &LevelColours, cx: &Context<Self>) -> Div {
        let is_chosen = scheme == colours.scheme;
        let round = div()
            .size(px(16.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .border_1()
            .border_color(theme::text_muted())
            .when(is_chosen, |round| {
                round.child(div().size(px(8.)).rounded_full().bg(theme::primary()))
            });
        let kinds = scheme.kinds().iter();
        let examples = kinds.map(|kind| example(*kind, Some(colours.of(*kind))));
        // What has no colour in this scheme.
        let plain = match scheme {
            ColourScheme::None => &[LevelKind::TwoEvaluations, LevelKind::WithMe][..],
            ColourScheme::Submitted => &[LevelKind::TwoEvaluations],
            ColourScheme::OpenIct | ColourScheme::Hcai => &[],
        };
        let plain = plain.iter().map(|kind| example(*kind, None));
        let note = "1e peilmoment roze, 2e geel, 3e groen, 4e oranje; een peilmoment zonder \
                    niveau als –";
        let line = div()
            .id(scheme.key())
            .debug_selector(|| scheme.label().into())
            .py(px(5.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(10.))
            .cursor_pointer()
            .child(round)
            .child(div().w(px(310.)).child(scheme.label()))
            .child(
                div()
                    .flex()
                    .gap(px(4.))
                    .text_size(px(13.))
                    .children(plain)
                    .children(examples),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                let result = scheme.save(&*this.store);
                this.saved(result, cx);
            }));
        div()
            .child(line)
            .when(scheme == ColourScheme::Hcai, |choice| {
                choice.child(muted(note).pl(px(26.)).text_size(px(12.)))
            })
    }

    fn choose(&mut self, kind: LevelKind, part: Part, colour: String, cx: &mut Context<Self>) {
        let mut colours = SubmittedColours::load(&*self.store);
        *of(&mut colours, kind, part) = colour;
        let result = colours.save(&*self.store);
        self.saved(result, cx);
    }

    /// The colour, which opens the palette.
    fn picker(&self, kind: LevelKind, part: Part, name: &str, cx: &Context<Self>) -> Popover {
        let mut chosen = SubmittedColours::load(&*self.store);
        let chosen = std::mem::take(of(&mut chosen, kind, part));
        let selector = format!("{name} van {}", kind.label());
        let square = |colour: &str| {
            div()
                .rounded(px(5.))
                .border_1()
                .border_color(theme::border())
                .bg(theme::stored(colour).unwrap_or(theme::text()))
        };
        let settings = cx.entity();
        let id = selector.clone();
        let button = square(&chosen)
            .id("colour")
            .debug_selector(|| selector)
            .w(px(44.))
            .h(px(26.))
            .cursor_pointer();
        Popover::new(id, button, move |close, _, _| {
            let rows = palette().into_iter().enumerate().map(|(place, row)| {
                let squares = row.into_iter().enumerate().map(|(place, colour)| {
                    let (settings, close) = (settings.clone(), close.clone());
                    square(&colour)
                        .id(("square", place))
                        .debug_selector(|| format!("kleur {colour}"))
                        .size(px(22.))
                        .cursor_pointer()
                        .hover(|style| style.border_color(theme::text()))
                        .on_click(move |_, _, cx| {
                            let colour = colour.clone();
                            settings.update(cx, |this, cx| this.choose(kind, part, colour, cx));
                            close.close(cx);
                        })
                });
                let squares: Vec<Stateful<Div>> = squares.collect();
                div()
                    .id(("row", place))
                    .flex()
                    .gap(px(4.))
                    .children(squares)
            });
            div()
                .p(px(12.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .children(rows)
        })
    }

    fn submitted(&self, colours: &LevelColours, cx: &Context<Self>) -> Div {
        let kinds = [
            (LevelKind::WithMe, BlockKind::WithMe),
            (LevelKind::WithColleague, BlockKind::WithColleague),
        ];
        let title = |text: &'static str| {
            div()
                .w(px(96.))
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::text_muted())
                .child(text)
        };
        let header = div()
            .flex()
            .child(title("").w(px(170.)))
            .children(PARTS.map(|(_, name)| title(name)))
            .child(title("voorbeeld"))
            .child(title("grafiek"));
        let lines = kinds.map(|(kind, block)| {
            let pickers =
                PARTS.map(|(part, name)| div().w(px(96.)).child(self.picker(kind, part, name, cx)));
            let bar = colours.waiting_block(block);
            div()
                .py(px(4.))
                .flex()
                .items_center()
                .child(div().w(px(170.)).child(kind.label()))
                .children(pickers)
                .child(
                    div()
                        .w(px(96.))
                        .flex()
                        .child(example(kind, Some(colours.of(kind)))),
                )
                .child(
                    div()
                        .size(px(18.))
                        .rounded(px(3.))
                        .bg(bar.unwrap_or(theme::card())),
                )
        });
        let standard =
            button("Standaardkleuren", Emphasis::Plain).on_click(cx.listener(|this, _, _, cx| {
                let result = SubmittedColours::default().save(&*this.store);
                this.saved(result, cx);
            }));
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(muted(
                "Een evaluatie die is ingediend maar nog niet beoordeeld (?), bij jou of bij een \
                 collega. Geldt voor de tabellen, de legenda en de grafieken.",
            ))
            .child(header)
            .children(lines)
            .child(div().flex().child(standard))
    }
}

impl Render for ColourSettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colours = LevelColours::load(&*self.store);
        let submitted = fold("Kleuren voor ingediend", self.shows_submitted).on_click(cx.listener(
            |this, _, _, cx| {
                this.shows_submitted = !this.shows_submitted;
                cx.notify();
            },
        ));
        let schemes = ColourScheme::ALL.map(|scheme| self.scheme(scheme, &colours, cx));
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .children(self.problem.map(|problem| problem_line(problem.into())))
            .child(muted(
                "Geldt voor de tabellen met vaardigheden op Overzicht, Evaluaties en de pagina \
                 van een student.",
            ))
            .child(div().children(schemes))
            .child(submitted)
            .when(self.shows_submitted, |settings| {
                settings.child(self.submitted(&colours, cx))
            })
    }
}
