//! The tab "Thema's" of an evaluation: first what was not found of what the user always looks for
//! (spec 089, F2 and F3).

use domain::{
    LEF, RequestThemes, ShownNames, SkillThemes, StoreError, Theme, ThemeOutcome, ThemeResult,
    request_themes,
};
use gpui::prelude::*;
use gpui::{Context, Div, EventEmitter, FontWeight, SharedString, Stateful, Window, div, px};
use ui::{Emphasis, button, theme};

use crate::ai_parts::{fold, progress_bar};
use crate::evaluation_parts::skill_code;
use crate::parts::{heading, muted, problem_line, text_link};
use crate::theme_settings::ThemeParts;

/// Opens the settings where the themes are.
pub struct OpenThemes;

pub struct ThemeCard {
    parts: ThemeParts,
    request: i64,
    shown: Option<Result<RequestThemes, SharedString>>,
    /// The skills of which what was found is unfolded.
    open: Vec<&'static str>,
}

impl EventEmitter<OpenThemes> for ThemeCard {}

impl ThemeCard {
    pub fn new(parts: ThemeParts, request: i64, cx: &mut Context<Self>) -> Self {
        let mut card = Self {
            parts,
            request,
            shown: None,
            open: Vec::new(),
        };
        card.reload(cx);
        card
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let (store, request) = (self.parts.store.clone(), self.request);
        let loading = cx.background_spawn(async move { request_themes(&*store, &LEF, request) });
        cx.spawn(async move |this, cx| {
            let loaded: Result<_, StoreError> = loading.await;
            let _ = this.update(cx, |this, cx| {
                this.shown = Some(loaded.map_err(|error| {
                    format!("De thema's kunnen niet worden gelezen: {error}").into()
                }));
                cx.notify();
            });
        })
        .detach();
    }

    /// The checker did something.
    pub fn changed(&mut self, cx: &mut Context<Self>) {
        if self.parts.checker.state().request == Some(self.request) {
            self.reload(cx);
        }
        cx.notify();
    }

    fn start(&mut self, again: bool, cx: &mut Context<Self>) {
        self.parts.checker.start(self.request, again);
        cx.notify();
    }

    /// What can be done now.
    fn checking(&self, shown: &RequestThemes, cx: &Context<Self>) -> Div {
        let state = self.parts.checker.state();
        let is_here = state.request == Some(self.request);
        let line = div().flex().flex_col().items_start().gap(px(10.));
        if state.is_running && is_here {
            let stop = button("Stoppen", Emphasis::Plain)
                .on_click(cx.listener(|this, _, _, _| this.parts.checker.stop()));
            let count = match state.total {
                0 => String::new(),
                total => format!(" · {} van {total}", state.done),
            };
            let percent = state.done * 100 / state.total.max(1);
            return line
                .debug_selector(|| "toetsen bezig".into())
                .child(format!("{}{count}", self.parts.store.shown(&state.step)))
                .child(progress_bar(u8::try_from(percent).unwrap_or(100)))
                .child(stop);
        }
        let problem = state.problem.filter(|_| is_here);
        let line = line.children(problem.map(|problem| problem_line(problem.into())));
        let unchecked = shown.unchecked();
        let (label, emphasis) = if unchecked > 0 {
            ("Toetsen", Emphasis::Primary)
        } else {
            ("Opnieuw toetsen", Emphasis::Plain)
        };
        let check = button(label, emphasis).map(|check| {
            if state.is_running {
                return check.opacity(0.5);
            }
            check.on_click(cx.listener(move |this, _, _, cx| this.start(unchecked == 0, cx)))
        });
        let about = if state.is_running {
            Some("De AI toetst nu een ander verzoek.")
        } else if unchecked > 0 {
            Some(
                "De AI leest de zelfevaluatie en de genoemde bewijsstukken. Dat kan een paar \
                 minuten duren.",
            )
        } else {
            None
        };
        line.children(about.map(muted)).child(check)
    }

    fn skill(&self, shown: &SkillThemes, cx: &Context<Self>) -> Div {
        let skill = shown.material.skill;
        let code = skill.code;
        let head = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(skill_code(0, &skill))
            .child(skill.name);
        let missing = shown.with(ThemeOutcome::Missing).map(|(theme, result)| {
            let read = format!("Gelezen: {}.", result.source);
            found_line("Niet gevonden", theme, read).border_color(theme::accent())
        });
        let unknown = shown.with(ThemeOutcome::Unknown).map(|(theme, result)| {
            found_line("Niet te zeggen", theme, unreadable(result)).border_color(theme::dot_grey())
        });
        let unchecked = shown.unchecked().map(|theme| {
            let text = format!("Nog niet getoetst: {}", theme.title);
            let selector = text.clone();
            muted(text).debug_selector(|| selector)
        });
        let found: Vec<_> = shown.with(ThemeOutcome::Found).collect();
        let is_open = self.open.contains(&code);
        let fold: Option<Stateful<Div>> = (!found.is_empty()).then(|| {
            fold(format!("Gevonden · {}", found.len()), is_open).on_click(cx.listener(
                move |this, _, _, cx| {
                    if this.open.contains(&code) {
                        this.open.retain(|open| *open != code);
                    } else {
                        this.open.push(code);
                    }
                    cx.notify();
                },
            ))
        });
        let found = found.into_iter().filter(|_| is_open);
        let found = found.map(|(theme, result)| {
            let quote = format!("\"{}\"", result.quote);
            found_line("Gevonden", theme, format!("In: {}.", result.source))
                .border_color(theme::dot_green())
                .child(quote)
        });
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(head)
            .children(missing)
            .children(unknown)
            .children(unchecked)
            .child(
                // The same title can be at more than one skill.
                div()
                    .id(SharedString::from(format!("gevonden {code}")))
                    .children(fold),
            )
            .children(found)
    }
}

fn unreadable(result: &ThemeResult) -> String {
    let mut lines = Vec::new();
    if !result.unreadable.is_empty() {
        let names = result.unreadable.join(", ");
        lines.push(format!("Kon niet worden gelezen: {names}."));
    }
    if !result.source.is_empty() {
        lines.push(format!("Wel gelezen: {}.", result.source));
    }
    lines.join(" ")
}

fn found_line(outcome: &str, shown: &Theme, about: String) -> Div {
    let title = format!("{outcome}: {}", shown.title);
    let selector = title.clone();
    div()
        .debug_selector(|| selector)
        .pl(px(14.))
        .border_l_3()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
        .child(muted(about).text_size(px(13.)))
}

impl Render for ThemeCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let card = div()
            .flex()
            .flex_col()
            .gap(px(20.))
            .child(heading("Thema's"));
        let shown = match &self.shown {
            None => return card,
            Some(Err(problem)) => return card.child(problem_line(problem.clone())),
            Some(Ok(shown)) => shown,
        };
        let manage = |label, cx: &Context<Self>| {
            let link = text_link(label).underline();
            let link = link.on_click(cx.listener(|_, _, _, cx| cx.emit(OpenThemes)));
            div().flex().child(link)
        };
        if !shown.has_themes {
            let none = "Je hebt nog geen thema's: dingen waar je altijd naar kijkt, zoals een \
                        reflectiemethode of bronvermelding.";
            return card
                .child(muted(none))
                .child(manage("Thema's opstellen", cx));
        }
        if shown.skills.is_empty() {
            let none = "Geen van je thema's hoort bij de vaardigheden van dit verzoek.";
            return card.child(muted(none)).child(manage("Thema's beheren", cx));
        }
        let skills: Vec<Div> = shown.skills.iter().map(|one| self.skill(one, cx)).collect();
        let note = muted("Een signaal van de AI, geen oordeel.").text_size(px(13.));
        card.child(self.checking(shown, cx)).children(skills).child(
            div()
                .flex()
                .gap(px(8.))
                .child(note)
                .child(manage("Thema's beheren", cx)),
        )
    }
}
