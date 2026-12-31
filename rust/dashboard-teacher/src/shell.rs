//! The sidebar, the top bar and the page (spec 002, F5-F8; spec 003, F12; spec 005, F6-F8).

use std::sync::Arc;
use std::time::Duration;

use async_channel::Receiver;
use domain::OverviewStore;
use gpui::prelude::*;
use gpui::{
    App, ClickEvent, Context, Div, Entity, FocusHandle, FontWeight, KeyBinding, SharedString,
    Stateful, Window, actions, div, px,
};
use login::{Connection, State};
use sync::{Fetcher, Scope};
use ui::{FONT, Icon, Popover, icon, monospace, theme, tooltip};

use crate::connection_panel::{ConnectionPanel, TASKBAR, dot_colour};
use crate::overview_page::{OverviewPage, automatic_scope};
use crate::settings_page::{PeriodChanged, SettingsPage};

const TICK: Duration = Duration::from_secs(30);

actions!(dashboard, [Search]);

pub fn bind_keys(cx: &mut App) {
    let keys = if cfg!(target_os = "macos") {
        "cmd-k"
    } else {
        "ctrl-k"
    };
    cx.bind_keys([KeyBinding::new(keys, Search, None)]);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Overview,
    Settings,
}

impl Page {
    /// In the order of the sidebar.
    const ALL: [Self; 2] = [Self::Overview, Self::Settings];

    fn title(self) -> &'static str {
        match self {
            Self::Overview => "Overzicht",
            Self::Settings => "Instellingen",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::Overview => Icon::Home,
            Self::Settings => Icon::Sliders,
        }
    }
}

pub struct Shell {
    connection: Connection,
    fetcher: Fetcher,
    status: login::Status,
    fetching: sync::Status,
    page: Page,
    panel: Entity<ConnectionPanel>,
    overview: Entity<OverviewPage>,
    settings: Entity<SettingsPage>,
    focus: FocusHandle,
    monospace: &'static str,
}

impl Shell {
    pub fn new(
        store: Arc<dyn OverviewStore>,
        connection: Connection,
        fetcher: Fetcher,
        changes: Receiver<()>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.spawn(async move |this, cx| {
            while changes.recv().await.is_ok() {
                if this.update(cx, Self::reload).is_err() {
                    break;
                }
            }
        })
        .detach();
        let ticking = (store.clone(), connection.clone(), fetcher.clone());
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                let (store, connection, fetcher) = ticking.clone();
                cx.background_spawn(async move {
                    connection.tick();
                    fetcher.tick(|| automatic_scope(&*store));
                })
                .await;
                // Also without a change: "nog 3 u 12 min" has to go on.
                if this.update(cx, Self::reload_status).is_err() {
                    break;
                }
            }
        })
        .detach();
        let settings = cx.new(|cx| SettingsPage::new(store.clone(), connection.clone(), cx));
        cx.subscribe(&settings, |this, _, _: &PeriodChanged, cx| {
            this.overview.update(cx, OverviewPage::reload);
        })
        .detach();
        // Shortcuts only work on the way to what has the focus.
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            status: connection.status(),
            fetching: fetcher.status(),
            page: Page::Overview,
            panel: cx.new(|cx| ConnectionPanel::new(connection.clone(), cx)),
            overview: cx.new(|cx| OverviewPage::new(store, cx)),
            settings,
            connection,
            fetcher,
            focus,
            monospace: monospace(cx),
        }
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        self.reload_status(cx);
        self.overview.update(cx, OverviewPage::reload);
    }

    fn reload_status(&mut self, cx: &mut Context<Self>) {
        self.status = self.connection.status();
        self.fetching = self.fetcher.status();
        self.panel.update(cx, ConnectionPanel::reload);
        self.settings.update(cx, SettingsPage::reload);
        cx.notify();
    }

    fn open(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
        cx.notify();
    }

    fn search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open(Page::Overview, cx);
        self.overview
            .update(cx, |overview, cx| overview.focus_search(window, cx));
    }

    /// On the overview only the students in the table, elsewhere everyone (spec 041, F1, F4).
    fn refresh(&mut self, full: bool, cx: &mut Context<Self>) {
        let on_screen = match self.page {
            Page::Overview => self.overview.read(cx).students_on_screen(),
            Page::Settings => None,
        };
        let scope = on_screen.map_or(Scope::Everyone, Scope::Screen);
        self.fetcher.start(scope, full);
        self.reload_status(cx);
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> Div {
        let name = div()
            .flex()
            .text_size(px(21.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme::sidebar_text_strong())
            .child(div().text_color(theme::mint()).child(">_"))
            .child("\u{a0}portflow");
        let wordmark = div()
            .px(px(10.))
            .pb(px(28.))
            .font_family(self.monospace)
            .child(name)
            .child(
                div()
                    .pl(px(38.))
                    .text_size(px(13.))
                    .text_color(theme::sidebar_muted())
                    .child("coach dashboard"),
            );
        let items = Page::ALL.map(|page| {
            let is_active = page == self.page;
            let colour = if is_active {
                theme::sidebar_text_strong()
            } else {
                theme::sidebar_text()
            };
            div()
                .id(page.title())
                .debug_selector(|| page.title().into())
                .mb(px(4.))
                .px(px(12.))
                .py(px(10.))
                .flex()
                .items_center()
                .gap(px(12.))
                .rounded(px(8.))
                .text_size(px(16.))
                .text_color(colour)
                .cursor_pointer()
                .when(is_active, |item| item.bg(theme::sidebar_active()))
                .hover(|style| style.bg(theme::sidebar_active()))
                .child(icon(page.icon(), px(20.)).text_color(colour))
                .child(page.title())
                .on_click(cx.listener(move |this, _, _, cx| this.open(page, cx)))
        });
        div()
            .w(px(260.))
            .h_full()
            .flex_none()
            .px(px(18.))
            .pt(px(28.))
            .bg(theme::sidebar())
            .child(wordmark)
            .children(items)
    }

    fn top_bar(&self, width: gpui::Pixels, cx: &mut Context<Self>) -> Div {
        let title = div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_size(px(22.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(self.page.title());
        let avatar = div()
            .size(px(40.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(theme::sidebar())
            .text_color(theme::sidebar_text_strong())
            .text_size(px(14.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(self.status.user_initials.clone());
        div()
            .h(px(76.))
            .flex_none()
            .px(px(32.))
            .flex()
            .items_center()
            .gap(px(20.))
            .bg(theme::card())
            .border_b_1()
            .border_color(theme::border())
            .child(title)
            .child(self.portflow_button(width))
            .child(self.refresh_button(width, cx))
            .when(!self.status.user_initials.is_empty(), |bar| {
                bar.child(avatar)
            })
    }

    fn portflow_button(&self, width: gpui::Pixels) -> Popover {
        let status = &self.status;
        let mut hint = format!("Portflow: {}", status.label);
        if !status.sub.is_empty() {
            hint += &format!(", {}", status.sub);
        }
        if status.state == State::LoggingIn {
            hint += &format!(". Zie je het venster niet? Kijk in {TASKBAR}.");
        }
        let dot = div()
            .size(px(10.))
            .flex_none()
            .rounded_full()
            .bg(dot_colour(status.dot));
        let button = top_button("Portflow", width)
            .child(dot)
            .child(two_lines(status.label, status.sub.clone(), true))
            .tooltip(tooltip([hint]));
        let panel = self.panel.clone();
        Popover::new("portflow", button, move |_, _, _| panel).right_aligned()
    }

    /// With how the last round went (spec 005, F6-F9, F12; spec 047, F4).
    fn refresh_button(&self, width: gpui::Pixels, cx: &mut Context<Self>) -> Stateful<Div> {
        let status = &self.fetching;
        let has_failed = !status.running && !status.failed.is_empty();
        let hint = if status.running {
            status.text.clone()
        } else if !status.can_start {
            "Verbind eerst met Portflow".into()
        } else if has_failed {
            format!("Niet gelukt: {}", status.failed.join(", "))
        } else {
            "Evaluaties ophalen uit Portflow · Shift+klik: alles opnieuw ophalen".into()
        };
        let sub: SharedString = match status.failed.len() {
            0 => status.text.clone().into(),
            _ if !has_failed => status.text.clone().into(),
            1 => "1 student niet gelukt".into(),
            count => format!("{count} studenten niet gelukt").into(),
        };
        let colour = if status.can_start {
            theme::text()
        } else {
            theme::text_muted()
        };
        top_button("Verversen", width)
            .child(icon(Icon::Refresh, px(20.)).text_color(colour))
            .child(two_lines("Verversen", sub, status.can_start))
            .when(has_failed, |button| {
                button.child(div().debug_selector(|| "failed".into()))
            })
            .tooltip(tooltip([hint]))
            .when(status.can_start, |button| {
                button.on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                    this.refresh(event.modifiers().shift, cx);
                }))
            })
    }
}

/// The two buttons in the top bar have the same size (spec 002, F23).
fn top_button(name: &'static str, width: gpui::Pixels) -> Stateful<Div> {
    div()
        .id(name)
        .debug_selector(|| name.into())
        .w(width)
        .h(px(52.))
        .flex_none()
        .px(px(16.))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(8.))
        .border_1()
        .border_color(theme::border())
        .bg(theme::card())
        .cursor_pointer()
        .hover(|style| style.bg(theme::page()))
}

/// Too long a text ends in "…"; the tooltip of the button has all of it.
fn two_lines(title: &'static str, sub: impl Into<SharedString>, is_enabled: bool) -> Div {
    let sub = sub.into();
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .line_height(px(18.))
        .child(
            div()
                .truncate()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .when(!is_enabled, |title| title.text_color(theme::text_muted()))
                .child(title),
        )
        .when(!sub.is_empty(), |lines| {
            lines.child(
                div()
                    .truncate()
                    .text_size(px(12.))
                    .text_color(theme::text_muted())
                    .child(sub),
            )
        })
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_wide = window.viewport_size().width > px(1400.);
        let button_width = if is_wide { px(260.) } else { px(200.) };
        let page = match self.page {
            Page::Overview => self.overview.clone().into_any_element(),
            Page::Settings => self.settings.clone().into_any_element(),
        };
        let main = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(self.top_bar(button_width, cx))
            .child(div().flex_1().min_h_0().child(page));
        div()
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &Search, window, cx| this.search(window, cx)))
            .size_full()
            .flex()
            .bg(theme::page())
            .text_color(theme::text())
            .text_size(px(15.))
            .font_family(FONT)
            .child(self.sidebar(cx))
            .child(main)
    }
}
