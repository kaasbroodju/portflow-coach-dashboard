//! What the places with the AI overview have in common (specs 040 and 042).

use std::sync::Arc;

use crate::theme_settings::ThemeParts;
use domain::{AiStore, LoggedLine, ShownNames, log_text};
use gpui::prelude::*;
use gpui::{
    ClipboardItem, Context, Div, FontWeight, SharedString, Stateful, Window, div, px, relative,
};
use jiff::tz::TimeZone;
use ollama_agent::{Agent, Download, system_name};
use ui::{Emphasis, button, fold_arrow, theme};

use crate::parts::{counted, muted};

/// Goes to the page "AI-overzicht instellen".
pub struct OpenAiSetup;

#[derive(Clone)]
pub struct AiParts {
    pub agent: Arc<Agent>,
    pub store: Arc<dyn AiStore>,
    pub names: Arc<dyn ShownNames>,
    pub themes: ThemeParts,
}

/// The title of a part that folds.
pub fn fold(title: impl Into<SharedString>, is_open: bool) -> Stateful<Div> {
    let title = title.into();
    let selector = title.to_string();
    div()
        .id(title.clone())
        .debug_selector(|| selector)
        .flex()
        .gap(px(8.))
        .cursor_pointer()
        .font_weight(FontWeight::SEMIBOLD)
        .items_center()
        .child(fold_arrow(is_open))
        .child(title)
}

pub fn progress_bar(percent: u8) -> Div {
    let done = div()
        .h_full()
        .rounded_full()
        .bg(theme::dot_green())
        .w(relative(f32::from(percent.min(100)) / 100.));
    div()
        .w_full()
        .h(px(8.))
        .rounded_full()
        .bg(theme::border())
        .child(done)
}

/// A line with "✓", or with what still has to be done.
pub fn check_line(is_ok: bool, text: impl Into<SharedString>) -> Div {
    let text = text.into();
    let selector = text.to_string();
    let (mark, colour) = if is_ok {
        ("✓", theme::dot_green())
    } else {
        ("!", theme::dot_orange())
    };
    let mark = div()
        .text_color(colour)
        .font_weight(FontWeight::SEMIBOLD)
        .child(mark);
    div()
        .debug_selector(|| selector)
        .flex()
        .gap(px(8.))
        .child(mark)
        .child(div().flex_1().min_w_0().child(text))
}

/// None when nothing was downloaded since the start.
pub fn download_progress(download: &Download) -> Option<Div> {
    if !download.is_running && download.problem.is_none() {
        return None;
    }
    let (done, total) = (download.progress.done, download.progress.total);
    let percent = (done * 100).checked_div(total).unwrap_or_default();
    let text = match &download.problem {
        Some(problem) => problem.clone(),
        None if total > 0 => {
            let gb = |bytes: u64| format!("{:.1}", bytes as f64 / 1e9).replace('.', ",");
            let (done, total) = (gb(done), gb(total));
            format!("{}: {percent}% ({done} van {total} GB)", download.model)
        }
        None => format!("{}: {}", download.model, download.progress.status),
    };
    let shown = div().flex().flex_col().gap(px(6.));
    Some(
        shown
            .when(download.is_running, |shown| {
                shown.child(progress_bar(u8::try_from(percent).unwrap_or(100)))
            })
            .child(muted(text).debug_selector(|| "downloaden".into())),
    )
}

/// What the dashboard did for the AI, the newest first (spec 042).
pub struct AiLog {
    parts: AiParts,
    lines: Vec<LoggedLine>,
    ollama: Option<String>,
    /// None until the user opens or closes it: then it is open after a failure.
    is_open: Option<bool>,
    is_copied: bool,
}

impl AiLog {
    pub fn new(parts: AiParts) -> Self {
        Self {
            parts,
            lines: Vec::new(),
            ollama: None,
            is_open: None,
            is_copied: false,
        }
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.lines = self.parts.store.log_lines().unwrap_or_default();
        self.is_copied = false;
        cx.notify();
    }

    pub fn checked(&mut self, ollama: Option<String>, cx: &mut Context<Self>) {
        self.ollama = ollama;
        self.reload(cx);
    }

    fn copy(&mut self, cx: &mut Context<Self>) {
        let ollama = self.ollama.as_deref().unwrap_or("niet bereikbaar");
        let about = [
            format!(
                "Portflow coach dashboard {} (Rust)",
                env!("CARGO_PKG_VERSION")
            ),
            format!("Systeem: {} ({})", system_name(), std::env::consts::ARCH),
            format!("Ollama: {ollama}"),
        ];
        let text = log_text(&about, &self.lines, &TimeZone::system());
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.is_copied = true;
        cx.notify();
    }

    fn clear(&mut self, cx: &mut Context<Self>) {
        // What stays visible is not cleared.
        let _ = self.parts.store.clear_log();
        self.reload(cx);
    }

    fn is_open(&self) -> bool {
        let has_failed = self.lines.first().is_some_and(|line| !line.is_ok);
        self.is_open.unwrap_or(has_failed)
    }

    fn content(&self, cx: &Context<Self>) -> Div {
        let about = "Wat het dashboard deed om met de AI te praten, en of dat lukte. Er staan \
                     geen namen, geen inhoud van evaluaties en geen sleutels in. Loopt er iets \
                     mis, kopieer dit dan en stuur het naar de beheerder.";
        let copy = if self.is_copied {
            "Gekopieerd"
        } else {
            "Kopiëren"
        };
        let copy = button(copy, Emphasis::Plain)
            .debug_selector(|| "logboek kopiëren".into())
            .on_click(cx.listener(|this, _, _, cx| this.copy(cx)));
        let clear = button("Logboek leegmaken", Emphasis::Plain)
            .on_click(cx.listener(|this, _, _, cx| this.clear(cx)));
        let zone = TimeZone::system();
        let lines = self.lines.iter().map(|line| {
            let times = match line.times {
                ..=1 => String::new(),
                times => format!(" ({times}×, laatst om deze tijd)"),
            };
            let text = div()
                .flex_1()
                .min_w_0()
                .child(format!("{}{times}", line.text))
                .when(!line.detail.is_empty(), |text| {
                    text.child(muted(line.detail.clone()).text_size(px(12.)))
                });
            let (mark, colour) = if line.is_ok {
                ("✓", theme::dot_green())
            } else {
                ("⚠", theme::accent())
            };
            let column = |width: f32| div().w(px(width)).flex_none();
            div()
                .py(px(5.))
                .flex()
                .gap(px(10.))
                .border_t_1()
                .border_color(theme::border())
                .text_size(px(13.))
                .child(column(110.).child(line.time(&zone)))
                .child(column(95.).child(line.topic.clone()))
                .child(column(16.).text_color(colour).child(mark))
                .child(text)
        });
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(muted(about))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(copy)
                    .when(!self.lines.is_empty(), |row| row.child(clear)),
            )
            .child(
                div()
                    .id("lines")
                    .max_h(px(360.))
                    .overflow_y_scroll()
                    .children(lines)
                    .when(self.lines.is_empty(), |shown| {
                        shown.child(muted("Nog niets vastgelegd."))
                    }),
            )
    }
}

impl Render for AiLog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_open = self.is_open();
        let count = counted(self.lines.len(), "regel", "regels");
        let failed = match self.lines.first() {
            Some(line) if !line.is_ok => ", laatste: ⚠",
            _ => "",
        };
        let head = fold(format!("Wat de app deed ({count}{failed})"), is_open)
            .debug_selector(|| "Wat de app deed".into())
            .on_click(cx.listener(move |this, _, _, cx| {
                this.is_open = Some(!is_open);
                cx.notify();
            }));
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(head)
            .when(is_open, |shown| shown.child(self.content(cx)))
    }
}
