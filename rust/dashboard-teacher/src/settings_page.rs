//! Settings, in sections that fold (spec 053): logging in (spec 045; spec 074, F12), refreshing by
//! itself (spec 063, F7), the semester period (spec 001, F22) and what the pages show.

use std::sync::Arc;

use domain::{
    LaidOutPage, OverviewStore, Period, SettingsItem, StoreError, date_text, hide_unready_requests,
    hides_unready_requests, use_feedback_requests, uses_feedback_requests,
};
use gpui::prelude::*;
use gpui::{
    Context, Div, Entity, EventEmitter, FontWeight, Pixels, Point, ScrollHandle, SharedString,
    Window, div, px,
};
use login::{Browser, Connection};
use sync::{AutoRefresh, INTERVALS};
use ui::{Emphasis, Select, TextField, button, checkbox, fold_arrow, theme};

use crate::ahead_settings::AheadSettings;
use crate::ai_parts::AiParts;
use crate::ai_settings::AiSettings;
use crate::colour_settings::ColourSettings;
use crate::connection_panel::TASKBAR;
use crate::evaluation_parts::tag;
use crate::index_settings::{IndexParts, IndexSettings};
use crate::layout_settings::LayoutSettings;
use crate::parts::{card, radio_line};
use crate::student_table::{SettingsPlace, current_period};
use crate::theme_settings::ThemeSettings;

const WIDTH: Pixels = px(860.);
const KEEP_OPEN: &str = "Inlogbrowser openhouden om evaluaties direct in Portflow te openen";
const FEEDBACK: &str = "Feedbackverzoeken gebruiken";
const HIDE_UNREADY: &str = "Verzoeken zonder zelfevaluatie verbergen";
const AUTO_REFRESH: &str = "Evaluaties automatisch verversen zolang het dashboard open is";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Section {
    Login,
    Refreshing,
    Feedback,
    Colours,
    Period,
    Overview,
    Evaluations,
    Menu,
    Ai,
    /// The search index of the page Vragen.
    Index,
    Themes,
    Ahead,
}

/// Every section, in groups (spec 053, F5).
const GROUPS: [(&str, &[Section]); 3] = [
    (
        "Verbinding",
        &[Section::Login, Section::Refreshing, Section::Feedback],
    ),
    (
        "Weergave",
        &[
            Section::Colours,
            Section::Period,
            Section::Overview,
            Section::Evaluations,
            Section::Menu,
        ],
    ),
    (
        "AI",
        &[Section::Ai, Section::Index, Section::Themes, Section::Ahead],
    ),
];

impl Section {
    fn title(self) -> &'static str {
        match self {
            Self::Login => "Inloggen bij Portflow",
            Self::Refreshing => "Automatisch verversen",
            Self::Feedback => "Feedbackverzoeken",
            Self::Colours => "Kleuren in de tabellen",
            Self::Period => "Semesterperiode",
            Self::Overview => "Overzicht",
            Self::Evaluations => "Evaluaties",
            Self::Menu => "Menu",
            Self::Ai => "AI-overzicht",
            Self::Index => "Zoeken op betekenis",
            Self::Themes => "Thema's",
            Self::Ahead => "Vooruit werken",
        }
    }
}

fn all_sections() -> impl Iterator<Item = Section> {
    GROUPS
        .into_iter()
        .flat_map(|(_, sections)| sections.iter().copied())
}

/// Other evaluations count now.
pub struct PeriodChanged;

/// The menu item for feedback requests comes or goes.
pub struct FeedbackSwitched;

/// The menu item "Instellingen" has another place.
pub struct MenuChanged;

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
    index: Entity<IndexSettings>,
    themes: Entity<ThemeSettings>,
    ahead: Entity<AheadSettings>,
    layout: Entity<LayoutSettings>,
    colours: Entity<ColourSettings>,
    open: Vec<Section>,
    scroll: ScrollHandle,
    start: Entity<TextField>,
    end: Entity<TextField>,
    is_period_saved: bool,
    /// Below the period: what went wrong, or that it is saved.
    period_note: Option<Result<SharedString, SharedString>>,
    problem: Option<SharedString>,
}

impl EventEmitter<PeriodChanged> for SettingsPage {}
impl EventEmitter<MenuChanged> for SettingsPage {}
impl EventEmitter<FeedbackSwitched> for SettingsPage {}

impl SettingsPage {
    pub fn new(
        store: Arc<dyn OverviewStore>,
        connection: Connection,
        ai: AiParts,
        index: IndexParts,
        cx: &mut Context<Self>,
    ) -> Self {
        let period = current_period(&*store);
        let field = |date: jiff::civil::Date, name: &'static str, cx: &mut Context<Self>| {
            cx.new(|cx| {
                let mut field = TextField::new(name, cx);
                field.set_text(date_text(date), cx);
                field
            })
        };
        let layout = cx.new(|_| LayoutSettings::new(store.clone()));
        cx.observe(&layout, |_, _, cx| cx.notify()).detach();
        let themes = cx.new(|_| ThemeSettings::new(ai.themes.store.clone()));
        cx.observe(&themes, |_, _, cx| cx.notify()).detach();
        let colours = cx.new(|_| ColourSettings::new(store.clone()));
        cx.observe(&colours, |_, _, cx| cx.notify()).detach();
        Self {
            layout,
            colours,
            open: Vec::new(),
            scroll: ScrollHandle::new(),
            installed: connection.installed_browsers(),
            chosen: connection.chosen_browser(),
            used: connection.status().browser,
            keep_open: connection.keep_open(),
            auto_refresh: AutoRefresh::load(&*store),
            uses_feedback: uses_feedback_requests(&*store),
            themes,
            ahead: cx.new(|_| AheadSettings::new(&ai.themes, index.indexer.clone())),
            ai: cx.new(|cx| AiSettings::new(ai, cx)),
            index: cx.new(|_| IndexSettings::new(index)),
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

    /// Asks Ollama what it has.
    pub fn check_ai(&self, cx: &mut Context<Self>) {
        self.ai.update(cx, AiSettings::check);
        self.index.update(cx, IndexSettings::check);
        self.ahead.update(cx, AheadSettings::open);
    }

    pub fn ai_changed(&self, cx: &mut Context<Self>) {
        self.ai.update(cx, AiSettings::changed);
        self.index.update(cx, IndexSettings::changed);
        self.ahead.update(cx, AheadSettings::changed);
        // The lines below the titles.
        cx.notify();
    }

    /// Everything is folded, except where something has to be done (spec 053, F2, F8).
    pub fn open(&mut self, cx: &mut Context<Self>) {
        self.open = all_sections()
            .filter(|section| self.needs_action(*section))
            .collect();
        self.scroll.set_offset(Point::default());
        self.layout.update(cx, LayoutSettings::reload);
        self.themes.update(cx, ThemeSettings::open);
        self.reload(cx);
    }

    /// With this part unfolded and in sight (spec 053, F9).
    pub fn show(&mut self, place: SettingsPlace, cx: &mut Context<Self>) {
        let section = match place {
            SettingsPlace::Period => Section::Period,
            SettingsPlace::Overview => Section::Overview,
            SettingsPlace::Evaluations => Section::Evaluations,
            SettingsPlace::Ai => Section::Ai,
            SettingsPlace::Index => Section::Index,
            SettingsPlace::Themes => Section::Themes,
        };
        self.open.push(section);
        self.scroll.scroll_to_top_of_item(child_of(section));
        cx.notify();
    }

    /// The chosen browser is gone (spec 045, F10).
    fn needs_action(&self, section: Section) -> bool {
        let is_gone = |browser: &Browser| !self.installed.contains(browser);
        section == Section::Login && self.chosen.as_ref().is_some_and(is_gone)
    }

    /// How a section is set, below its title (spec 053, F4).
    fn summary(&self, section: Section, cx: &Context<Self>) -> SharedString {
        match section {
            Section::Login if self.needs_action(section) => {
                let chosen = self.chosen.map_or("De browser", Browser::name);
                format!("{chosen} is niet gevonden").into()
            }
            Section::Login => format!("Inloggen met {}", self.used).into(),
            Section::Refreshing if self.auto_refresh.on => {
                let mut intervals = INTERVALS.iter();
                let label = intervals.find(|(minutes, _)| *minutes == self.auto_refresh.minutes);
                label.map_or("Aan", |(_, label)| *label).into()
            }
            Section::Refreshing => "Uit".into(),
            Section::Feedback if self.uses_feedback => "Aan".into(),
            Section::Feedback => "Uit".into(),
            Section::Colours => self.colours.read(cx).summary().into(),
            Section::Period => {
                let period = current_period(&*self.store).text();
                let note = if self.is_period_saved {
                    ""
                } else {
                    " · nog niet opgeslagen"
                };
                format!("{period}{note}").into()
            }
            Section::Overview => self.layout.read(cx).summary(LaidOutPage::Overview).into(),
            Section::Evaluations => {
                let layout = self.layout.read(cx);
                layout.summary(LaidOutPage::Evaluations).into()
            }
            Section::Menu => {
                format!("Instellingen {}", SettingsItem::load(&*self.store).label()).into()
            }
            Section::Ai => self.ai.read(cx).summary(),
            Section::Index => self.index.read(cx).summary(),
            Section::Themes => self.themes.read(cx).summary(),
            Section::Ahead => self.ahead.read(cx).summary(),
        }
    }

    /// The title, which folds the section (spec 053, F1, F4, F8).
    fn section(&self, section: Section, cx: &mut Context<Self>) -> Div {
        let is_open = self.open.contains(&section);
        let needs_action = self.needs_action(section);
        let title = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(
                div()
                    .text_size(px(18.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(section.title()),
            )
            .when(needs_action, |title| {
                let text = "Actie nodig";
                title.child(tag(text, theme::different_level()).debug_selector(|| text.into()))
            });
        let summary = self.summary(section, cx);
        let selector = summary.to_string();
        let head = div()
            .id(section.title())
            .debug_selector(|| format!("sectie {}", section.title()))
            .px(px(32.))
            .py(px(18.))
            .flex()
            .items_center()
            .gap(px(12.))
            .cursor_pointer()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(title)
                    .when(!is_open, |head| {
                        head.child(
                            muted(summary)
                                .text_size(px(14.))
                                .debug_selector(|| selector),
                        )
                    }),
            )
            .child(fold_arrow(is_open))
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.open.contains(&section) {
                    this.open.retain(|open| *open != section);
                } else {
                    this.open.push(section);
                }
                cx.notify();
            }));
        let content = is_open.then(|| match section {
            Section::Login => self.login(cx),
            Section::Refreshing => self.refreshing(cx),
            Section::Feedback => self.feedback(cx),
            Section::Colours => div().child(self.colours.clone()),
            Section::Period => self.period(cx),
            Section::Overview => LayoutSettings::section(&self.layout, LaidOutPage::Overview, cx),
            Section::Evaluations => {
                LayoutSettings::section(&self.layout, LaidOutPage::Evaluations, cx)
                    .child(self.unready(cx))
            }
            Section::Menu => self.menu(cx),
            Section::Ai => div().child(self.ai.clone()),
            Section::Index => div().child(self.index.clone()),
            Section::Themes => div().child(self.themes.clone()),
            Section::Ahead => div().child(self.ahead.clone()),
        });
        card()
            .flex_none()
            .max_w(WIDTH)
            .child(head)
            .children(content.map(|content| div().px(px(32.)).pb(px(28.)).child(content)))
    }

    /// Spec 069, F1.
    fn menu(&self, cx: &Context<Self>) -> Div {
        let chosen = SettingsItem::load(&*self.store);
        let lines = SettingsItem::ALL.map(|place| {
            radio_line(place.label(), place == chosen).on_click(cx.listener(
                move |this, _, _, cx| {
                    let saved = place.save(&*this.store);
                    this.saved(saved, cx);
                    cx.emit(MenuChanged);
                },
            ))
        });
        div()
            .flex()
            .flex_col()
            .child(div().pb(px(6.)).child("Positie van menuitem Instellingen"))
            .children(lines)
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
        content()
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
        content()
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

    /// Spec 091, F6.
    fn unready(&self, cx: &mut Context<Self>) -> Div {
        let is_on = hides_unready_requests(&*self.store);
        let choice = checkbox(HIDE_UNREADY, is_on).on_click(cx.listener(move |this, _, _, cx| {
            let result = hide_unready_requests(&*this.store, !is_on);
            this.saved(result, cx);
            cx.emit(PeriodChanged);
        }));
        let hint = "Zo'n verzoek kun je nog niet nakijken. Het telt dan ook niet mee in het menu \
                    en in je werkvoorraad.";
        content().child(choice).child(muted(hint).pl(px(28.)))
    }

    /// Spec 080, F1.
    fn feedback(&self, cx: &mut Context<Self>) -> Div {
        let choice = checkbox(FEEDBACK, self.uses_feedback);
        let hint = "Uitgezet verdwijnt het menu-item en haalt het dashboard geen \
                    feedbackverzoeken meer op. Concepten blijven bewaard.";
        content()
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
        content()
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

fn muted(text: impl Into<SharedString>) -> Div {
    div().text_color(theme::text_muted()).child(text.into())
}

fn content() -> Div {
    div().flex().flex_col().gap(px(8.))
}

/// The place among everything that scrolls: a group has its name in front of it.
fn child_of(section: Section) -> usize {
    // The buttons and the problem come first.
    let mut place = 2;
    for (_, sections) in GROUPS {
        match sections.iter().position(|known| *known == section) {
            Some(found) => return place + 1 + found,
            None => place += 1 + sections.len(),
        }
    }
    place
}

impl Render for SettingsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Spec 053, F6.
        let fold = |label: &'static str, open: fn() -> Vec<Section>, cx: &mut Context<Self>| {
            div()
                .id(label)
                .debug_selector(|| label.into())
                .text_size(px(14.))
                .text_color(theme::text_muted())
                .underline()
                .cursor_pointer()
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open = open();
                    cx.notify();
                }))
        };
        let buttons = div()
            .flex_none()
            .max_w(WIDTH)
            .flex()
            .justify_end()
            .gap(px(16.))
            .child(fold("Alles openklappen", || all_sections().collect(), cx))
            .child(fold("Alles dichtklappen", Vec::new, cx));
        let problem = div()
            .text_color(theme::accent())
            .children(self.problem.clone());
        let mut children = vec![buttons, problem];
        for (group, sections) in GROUPS {
            let name = div()
                .flex_none()
                .pt(px(16.))
                .mb(px(-12.))
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::text_muted())
                .child(group.to_uppercase());
            children.push(name);
            children.extend(sections.iter().map(|section| self.section(*section, cx)));
        }
        div()
            .id("settings")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(32.))
            .py(px(24.))
            .flex()
            .flex_col()
            .gap(px(24.))
            .children(children)
    }
}
