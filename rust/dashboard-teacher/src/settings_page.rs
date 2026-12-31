//! Settings: logging in (spec 045; spec 074, F12), refreshing by itself (spec 063, F7) and the
//! semester period (spec 001, F22).

use std::sync::Arc;

use domain::{OverviewStore, Period, StoreError, use_feedback_requests, uses_feedback_requests};
use gpui::prelude::*;
use gpui::{Context, Div, Entity, EventEmitter, FontWeight, SharedString, Window, div, px};
use jiff::civil::Date;
use login::{Browser, Connection};
use sync::{AutoRefresh, INTERVALS};
use ui::{Emphasis, Select, TextField, button, checkbox, theme};

use crate::ai_parts::AiParts;
use crate::ai_settings::AiSettings;
use crate::connection_panel::TASKBAR;
use crate::overview_page::current_period;

const KEEP_OPEN: &str = "Inlogbrowser openhouden om evaluaties direct in Portflow te openen";
const FEEDBACK: &str = "Feedbackverzoeken gebruiken";
const AUTO_REFRESH: &str = "Evaluaties automatisch verversen zolang het dashboard open is";

/// Other evaluations count now.
pub struct PeriodChanged;

/// The menu item for feedback requests comes or goes.
pub struct FeedbackSwitched;

pub struct SettingsPage {
    store: Arc<dyn OverviewStore>,
    connection: Connection,
    installed: Vec<Browser>,
    chosen: Option<Browser>,
    /// The browser that logs in, also when the user did not choose.
    used: &'static str,
    keep_open: bool,
    auto_refresh: AutoRefresh,
    uses_feedback: bool,
    ai: Entity<AiSettings>,
    start: Entity<TextField>,
    end: Entity<TextField>,
    is_period_saved: bool,
    /// Below the period: what went wrong, or that it is saved.
    period_note: Option<Result<SharedString, SharedString>>,
    problem: Option<SharedString>,
}

impl EventEmitter<PeriodChanged> for SettingsPage {}
impl EventEmitter<FeedbackSwitched> for SettingsPage {}

impl SettingsPage {
    pub fn new(
        store: Arc<dyn OverviewStore>,
        connection: Connection,
        ai: AiParts,
        cx: &mut Context<Self>,
    ) -> Self {
        let period = current_period(&*store);
        let field = |date: Date, name: &'static str, cx: &mut Context<Self>| {
            cx.new(|cx| {
                let mut field = TextField::new(name, cx);
                field.set_text(shown(date), cx);
                field
            })
        };
        Self {
            installed: connection.installed_browsers(),
            chosen: connection.chosen_browser(),
            used: connection.status().browser,
            keep_open: connection.keep_open(),
            auto_refresh: AutoRefresh::load(&*store),
            uses_feedback: uses_feedback_requests(&*store),
            ai: cx.new(|cx| AiSettings::new(ai, cx)),
            start: field(period.start, "begindatum", cx),
            end: field(period.end, "einddatum", cx),
            is_period_saved: Period::saved(&*store).is_some(),
            period_note: None,
            problem: None,
            connection,
            store,
        }
    }

    pub fn ai(&self) -> &Entity<AiSettings> {
        &self.ai
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.installed = self.connection.installed_browsers();
        self.chosen = self.connection.chosen_browser();
        self.used = self.connection.status().browser;
        self.keep_open = self.connection.keep_open();
        self.auto_refresh = AutoRefresh::load(&*self.store);
        self.uses_feedback = uses_feedback_requests(&*self.store);
        cx.notify();
    }

    fn saved(&mut self, result: Result<(), StoreError>, cx: &mut Context<Self>) {
        self.problem = result
            .is_err()
            .then(|| "De keuze kon niet worden bewaard.".into());
        self.reload(cx);
    }

    fn save_auto_refresh(&mut self, setting: AutoRefresh, cx: &mut Context<Self>) {
        let result = setting.save(&*self.store);
        self.saved(result, cx);
    }

    fn save_period(&mut self, cx: &mut Context<Self>) {
        let start = self.start.read(cx).text().to_string();
        let end = self.end.read(cx).text().to_string();
        let saved = Period::from_text(&start, &end)
            .map_err(SharedString::from)
            .and_then(|period| {
                let failed = |_| "De periode kon niet worden bewaard.".into();
                period.save(&*self.store).map_err(failed)
            });
        if saved.is_ok() {
            self.is_period_saved = true;
            cx.emit(PeriodChanged);
        }
        self.period_note = Some(saved.map(|()| "Opgeslagen.".into()));
        cx.notify();
    }

    /// Spec 045, and spec 074, F12.
    fn login(&self, cx: &mut Context<Self>) -> Div {
        let choices = [
            None,
            Some(Browser::Chrome),
            Some(Browser::Edge),
            Some(Browser::Firefox),
        ];
        // A browser that was chosen but is gone stays visible.
        let choices = choices.into_iter().filter(|choice| {
            choice.is_none_or(|browser| self.installed.contains(&browser)) || *choice == self.chosen
        });
        let choices: Vec<Option<Browser>> = choices.collect();
        let labels = choices.iter().map(|choice| -> SharedString {
            match choice {
                None if self.chosen.is_none() && !self.installed.is_empty() => {
                    format!("Automatisch (nu {})", self.used).into()
                }
                None => "Automatisch".into(),
                Some(browser) => browser.name().into(),
            }
        });
        let place = choices.iter().position(|choice| *choice == self.chosen);
        let page = cx.entity();
        let select = Select::new(
            "inlogbrowser",
            labels.collect::<Vec<SharedString>>(),
            place.unwrap_or_default(),
            move |place, _, cx| {
                page.update(cx, |this, cx| {
                    let result = this.connection.choose_browser(choices[place]);
                    this.saved(result, cx);
                });
            },
        );
        let hint = format!(
            "Er draait dan een extra {}-venster op de achtergrond (zichtbaar in {TASKBAR}).",
            self.used
        );
        section("Inloggen bij Portflow")
            .child("In welke browser log je in?")
            .child(div().flex().child(select))
            .child(muted("Geldt vanaf de volgende keer inloggen."))
            .child(
                checkbox(KEEP_OPEN, self.keep_open)
                    .pt(px(8.))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let result = this.connection.set_keep_open(!this.keep_open);
                        this.saved(result, cx);
                    })),
            )
            .child(muted(hint).pl(px(28.)))
    }

    /// Spec 063, F7.
    fn refreshing(&self, cx: &mut Context<Self>) -> Div {
        let setting = self.auto_refresh;
        let mut places = INTERVALS.iter();
        let place = places.position(|(minutes, _)| *minutes == setting.minutes);
        let labels = INTERVALS
            .iter()
            .map(|(_, label)| SharedString::from(*label));
        let page = cx.entity();
        let select = Select::new(
            "interval",
            labels.collect::<Vec<SharedString>>(),
            place.unwrap_or_default(),
            move |place, _, cx| {
                let minutes = INTERVALS[place].0;
                page.update(cx, |this, cx| {
                    this.save_auto_refresh(AutoRefresh { minutes, ..setting }, cx);
                });
            },
        );
        let turned = AutoRefresh {
            on: !setting.on,
            ..setting
        };
        section("Automatisch verversen")
            .child(
                checkbox(AUTO_REFRESH, setting.on).on_click(
                    cx.listener(move |this, _, _, cx| this.save_auto_refresh(turned, cx)),
                ),
            )
            .when(setting.on, |section| {
                section.child(div().pl(px(28.)).flex().child(select)).child(
                    muted("Haalt de studenten op die met je filters op Overzicht staan.")
                        .pl(px(28.)),
                )
            })
    }

    /// Spec 080, F1.
    fn feedback(&self, cx: &mut Context<Self>) -> Div {
        let choice = checkbox(FEEDBACK, self.uses_feedback);
        let hint = "Uitgezet verdwijnt het menu-item en haalt het dashboard geen \
                    feedbackverzoeken meer op. Concepten blijven bewaard.";
        section("Feedbackverzoeken")
            .child(choice.on_click(cx.listener(|this, _, _, cx| {
                let result = use_feedback_requests(&*this.store, !this.uses_feedback);
                this.saved(result, cx);
                cx.emit(FeedbackSwitched);
            })))
            .child(muted(hint).pl(px(28.)))
    }

    /// Spec 001, F22.
    fn period(&self, cx: &mut Context<Self>) -> Div {
        let field = |label: &'static str, field: &Entity<TextField>| {
            div()
                .w(px(160.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(muted(label))
                .child(field.clone())
        };
        let fields = div()
            .flex()
            .items_end()
            .gap(px(12.))
            .child(field("Begindatum", &self.start))
            .child(field("Einddatum", &self.end))
            .child(
                button("Periode opslaan", Emphasis::Primary)
                    .on_click(cx.listener(|this, _, _, cx| this.save_period(cx))),
            );
        let note = self.period_note.clone().map(|note| {
            let (name, text, colour) = match note {
                Ok(text) => ("period-saved", text, theme::text_muted()),
                Err(text) => ("period-problem", text, theme::accent()),
            };
            div()
                .debug_selector(|| name.into())
                .text_color(colour)
                .child(text)
        });
        section("Semesterperiode")
            .child("Alleen evaluaties binnen deze periode tellen mee.")
            .child(fields)
            .children(note)
            .when(!self.is_period_saved, |section| {
                section.child(muted(
                    "Het lopende semester is vooringevuld; je hebt nog niets opgeslagen.",
                ))
            })
    }
}

/// "01-09-2026"
fn shown(date: Date) -> String {
    date.strftime("%d-%m-%Y").to_string()
}

fn muted(text: impl Into<SharedString>) -> Div {
    div().text_color(theme::text_muted()).child(text.into())
}

fn section(title: &'static str) -> Div {
    div()
        .px(px(32.))
        .py(px(28.))
        .flex()
        .flex_col()
        .gap(px(8.))
        .rounded(px(12.))
        .border_1()
        .border_color(theme::border())
        .bg(theme::card())
        .child(
            div()
                .text_size(px(18.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
}

impl Render for SettingsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let problem = self.problem.clone();
        let sections = div()
            .max_w(px(860.))
            .flex()
            .flex_col()
            .gap(px(20.))
            .children(problem.map(|problem| div().text_color(theme::accent()).child(problem)))
            .child(self.login(cx))
            .child(self.refreshing(cx))
            .child(self.feedback(cx))
            .child(self.period(cx))
            .child(section("AI-overzicht").child(self.ai.clone()));
        div()
            .id("settings")
            .size_full()
            .overflow_y_scroll()
            .px(px(32.))
            .py(px(24.))
            .child(sections)
    }
}
