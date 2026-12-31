//! The Portflow connection (spec 003, F12, F13, F15; spec 045). For now this is the whole window.

use std::time::Duration;

use async_channel::Receiver;
use gpui::prelude::*;
use gpui::{ClickEvent, Context, Div, Entity, FontWeight, Rgba, SharedString, Window, div, px};
use login::{Browser, Connection, Dot, State, Status};
use sync::{Fetcher, Scope};
use ui::{Emphasis, TextField, button, checkbox, theme};

const TICK: Duration = Duration::from_secs(30);

pub struct ConnectionPage {
    connection: Connection,
    fetcher: Fetcher,
    fetching: sync::Status,
    status: Status,
    installed: Vec<Browser>,
    chosen: Option<Browser>,
    keep_open: bool,
    /// "Verbinding verbreken" was clicked once and asks for a second click.
    confirm_disconnect: bool,
    problem: Option<SharedString>,
    paste: Paste,
    token: Entity<TextField>,
    portfolio_id: Entity<TextField>,
}

/// The reserve route: a token from another browser (spec 003, F5).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Paste {
    Closed,
    Open,
    Checking,
}

impl ConnectionPage {
    pub fn new(
        connection: Connection,
        fetcher: Fetcher,
        changes: Receiver<()>,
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
        let ticking = (connection.clone(), fetcher.clone());
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                let (connection, fetcher) = ticking.clone();
                cx.background_spawn(async move {
                    connection.tick();
                    fetcher.tick(|| Scope::Everyone);
                })
                .await;
                // Also without a change: "nog 3 u 12 min" has to go on.
                if this.update(cx, Self::reload).is_err() {
                    break;
                }
            }
        })
        .detach();
        Self {
            status: connection.status(),
            installed: connection.installed_browsers(),
            chosen: connection.chosen_browser(),
            keep_open: connection.keep_open(),
            connection,
            fetching: fetcher.status(),
            fetcher,
            confirm_disconnect: false,
            problem: None,
            paste: Paste::Closed,
            token: cx.new(|cx| TextField::new(TOKEN_HINT, cx)),
            portfolio_id: cx.new(|cx| TextField::new("bijvoorbeeld 23588", cx)),
        }
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        self.status = self.connection.status();
        self.fetching = self.fetcher.status();
        self.installed = self.connection.installed_browsers();
        self.chosen = self.connection.chosen_browser();
        self.keep_open = self.connection.keep_open();
        cx.notify();
    }

    fn connect(&mut self, cx: &mut Context<Self>) {
        self.confirm_disconnect = false;
        self.problem = None;
        self.connection.connect();
        cx.notify();
    }

    fn disconnect(&mut self, cx: &mut Context<Self>) {
        if self.confirm_disconnect && self.connection.disconnect().is_err() {
            self.problem = Some("Het token kon niet worden verwijderd.".into());
        }
        self.confirm_disconnect = !self.confirm_disconnect;
        cx.notify();
    }

    fn choose(&mut self, browser: Option<Browser>, cx: &mut Context<Self>) {
        if self.connection.choose_browser(browser).is_err() {
            self.problem = Some("De keuze kon niet worden bewaard.".into());
        }
        cx.notify();
    }

    fn toggle_keep_open(&mut self, cx: &mut Context<Self>) {
        if self.connection.set_keep_open(!self.keep_open).is_err() {
            self.problem = Some("De keuze kon niet worden bewaard.".into());
        }
        cx.notify();
    }

    fn paste_token(&mut self, cx: &mut Context<Self>) {
        let connection = self.connection.clone();
        let token = self.token.read(cx).text().to_string();
        let portfolio_id = self.portfolio_id.read(cx).text().to_string();
        self.paste = Paste::Checking;
        self.problem = None;
        cx.notify();
        let checked =
            cx.background_spawn(async move { connection.paste_token(&token, Some(&portfolio_id)) });
        cx.spawn(async move |this, cx| {
            let checked = checked.await;
            let _ = this.update(cx, |this, cx| {
                match checked {
                    Ok(()) => this.close_paste(cx),
                    Err(problem) => {
                        this.paste = Paste::Open;
                        this.problem = Some(problem.into());
                    }
                }
                this.reload(cx);
            });
        })
        .detach();
    }

    /// Does not leave the token on the screen.
    fn close_paste(&mut self, cx: &mut Context<Self>) {
        self.paste = Paste::Closed;
        self.token.update(cx, TextField::clear);
        self.portfolio_id.update(cx, TextField::clear);
        cx.notify();
    }

    fn state(&self) -> Div {
        let sub = match self.status.state {
            State::LoggingIn => format!("{}. Zie je het niet? Kijk in {TASKBAR}.", self.status.sub),
            _ => self.status.sub.clone(),
        };
        let dot = div()
            .size(px(12.))
            .rounded_full()
            .bg(colour(self.status.dot));
        let label = div()
            .text_size(px(20.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(self.status.label);
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(dot)
                    .child(label),
            )
            .when(!sub.is_empty(), |state| {
                state.child(div().text_color(theme::text_muted()).child(sub))
            })
    }

    fn details(&self) -> Div {
        let status = &self.status;
        let valid = status.valid_until.as_ref().zip(status.remaining.as_ref());
        let last = status
            .last_refresh
            .as_ref()
            .zip(status.last_refresh_kind.as_ref());
        let lines = [
            ("Ingelogd als", status.user_name.clone()),
            ("Eigen portfolio", status.portfolio_id.clone()),
            (
                "Geldig tot",
                valid.map(|(until, left)| format!("{until} ({left})")),
            ),
            (
                "Laatst ververst",
                last.map(|(time, kind)| format!("{time} · {kind}")),
            ),
        ];
        let lines = lines.into_iter().filter_map(|(name, value)| {
            let name = div()
                .w(px(140.))
                .flex_none()
                .text_color(theme::text_muted())
                .child(name);
            Some(div().flex().child(name).child(value?))
        });
        div().flex().flex_col().gap(px(4.)).children(lines)
    }

    fn actions(&self, cx: &mut Context<Self>) -> Div {
        let row = div().flex().flex_wrap().gap(px(8.));
        if self.status.busy {
            return row.child(
                button("Annuleren", Emphasis::Plain)
                    .on_click(cx.listener(|this, _, _, _| this.connection.cancel())),
            );
        }
        let (label, emphasis) = match self.status.state {
            State::Disconnected => ("Verbinden met Portflow", Emphasis::Primary),
            State::NeedsLogin | State::Expired => ("Opnieuw inloggen", Emphasis::Primary),
            _ => ("Opnieuw verbinden", Emphasis::Plain),
        };
        let connect =
            button(label, emphasis).on_click(cx.listener(|this, _, _, cx| this.connect(cx)));
        let label = if self.confirm_disconnect {
            "Klik nog een keer om te verbreken"
        } else {
            "Verbinding verbreken"
        };
        let disconnect = button(label, Emphasis::Plain)
            .on_click(cx.listener(|this, _, _, cx| this.disconnect(cx)));
        row.child(connect)
            .when(self.status.state != State::Disconnected, |row| {
                row.child(disconnect)
            })
    }

    /// Verversen, with how the last round went (spec 005, F6-F8, F12; spec 047, F4).
    fn fetching(&self, cx: &mut Context<Self>) -> Div {
        let status = &self.fetching;
        let refresh = button("Verversen", Emphasis::Primary).on_click(cx.listener(
            |this, event: &ClickEvent, _, cx| {
                this.fetcher.start(Scope::Everyone, event.modifiers().shift);
                this.reload(cx);
            },
        ));
        let failed = (!status.running && !status.failed.is_empty())
            .then(|| format!("Niet gelukt: {}", status.failed.join(", ")));
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(8.))
            .when(status.can_start, |fetching| fetching.child(refresh))
            .child(
                div()
                    .text_color(theme::text_muted())
                    .child(status.text.clone()),
            )
            .children(failed.map(|failed| {
                div()
                    .debug_selector(|| "failed".into())
                    .text_color(theme::accent())
                    .child(failed)
            }))
            .when(status.can_start, |fetching| {
                fetching.child(
                    div()
                        .text_color(theme::text_muted())
                        .child("Shift+klik: alles opnieuw ophalen"),
                )
            })
    }

    fn paste(&self, cx: &mut Context<Self>) -> Div {
        let form = div().flex().flex_col().gap(px(8.));
        if self.paste == Paste::Closed {
            return form.items_start().child(
                button("Lukt het niet? Token plakken", Emphasis::Plain).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.paste = Paste::Open;
                        cx.notify();
                    },
                )),
            );
        }
        let hint = |text| div().text_color(theme::text_muted()).child(text);
        let row = div().flex().gap(px(8.));
        let row = if self.paste == Paste::Checking {
            row.child(hint("Token controleren…"))
        } else {
            row.child(
                button("Token gebruiken", Emphasis::Primary)
                    .on_click(cx.listener(|this, _, _, cx| this.paste_token(cx))),
            )
            .child(
                button("Sluiten", Emphasis::Plain)
                    .on_click(cx.listener(|this, _, _, cx| this.close_paste(cx))),
            )
        };
        form.child("Token")
            .child(self.token.clone())
            .child(hint("Uit de ontwikkelaarstools van je browser: Network → een verzoek naar drieam.app → Authorization, zonder het woord Bearer."))
            .child("Eigen portfolio-id")
            .child(self.portfolio_id.clone())
            .child(hint("Alleen nodig als de app het nog niet kent."))
            .child(row)
    }

    /// Spec 074, F12.
    fn keep_open(&self, cx: &mut Context<Self>) -> Div {
        let hint = format!(
            "Er draait dan een extra {}-venster op de achtergrond (zichtbaar in {TASKBAR}).",
            self.status.browser
        );
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                checkbox(KEEP_OPEN, self.keep_open)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_keep_open(cx))),
            )
            .child(
                div()
                    .pl(px(28.))
                    .text_color(theme::text_muted())
                    .child(hint),
            )
    }

    fn browsers(&self, cx: &mut Context<Self>) -> Div {
        let choices = [
            None,
            Some(Browser::Chrome),
            Some(Browser::Edge),
            Some(Browser::Firefox),
        ];
        // A browser that was chosen but is gone stays visible.
        let shown = choices.into_iter().filter(|choice| {
            choice.is_none_or(|browser| self.installed.contains(&browser)) || *choice == self.chosen
        });
        let buttons = shown.map(|choice| {
            let emphasis = if choice == self.chosen {
                Emphasis::Primary
            } else {
                Emphasis::Plain
            };
            button(choice.map_or("Automatisch", Browser::name), emphasis)
                .on_click(cx.listener(move |this, _, _, cx| this.choose(choice, cx)))
        });
        let now = match self.chosen {
            None if self.installed.is_empty() => String::new(),
            None => format!("Automatisch gebruikt nu: {}.", self.status.browser),
            Some(_) => "Geldt vanaf de volgende keer inloggen.".into(),
        };
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("In welke browser log je in?"),
            )
            .child(div().flex().flex_wrap().gap(px(8.)).children(buttons))
            .when(!now.is_empty(), |browsers| {
                browsers.child(div().text_color(theme::text_muted()).child(now))
            })
    }
}

const KEEP_OPEN: &str = "Inlogbrowser openhouden om evaluaties direct in Portflow te openen";
const TOKEN_HINT: &str = "eyJ…";
const TASKBAR: &str = if cfg!(target_os = "macos") {
    "het Dock"
} else {
    "de taakbalk"
};

fn colour(dot: Dot) -> Rgba {
    match dot {
        Dot::Grey => theme::dot_grey(),
        Dot::Blue => theme::dot_blue(),
        Dot::Green => theme::dot_green(),
        Dot::Orange => theme::dot_orange(),
        Dot::Red => theme::accent(),
    }
}

impl Render for ConnectionPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let message = self
            .problem
            .clone()
            .or(self.status.message.clone().map(Into::into));
        let card = div()
            .w(px(560.))
            .flex_none()
            .p(px(32.))
            .flex()
            .flex_col()
            .gap(px(24.))
            .rounded(px(12.))
            .border_1()
            .border_color(theme::border())
            .bg(theme::card())
            .child(self.state())
            .children(message.map(|message| {
                div()
                    .debug_selector(|| "message".into())
                    .text_color(theme::accent())
                    .child(message)
            }))
            .child(self.details())
            .child(self.actions(cx))
            .when(self.status.state != State::Disconnected, |card| {
                card.child(self.fetching(cx))
            })
            // The form takes their place, so that it fits in the window.
            .when(self.paste == Paste::Closed, |card| {
                card.child(self.browsers(cx)).child(self.keep_open(cx))
            })
            .when(!self.status.busy, |card| card.child(self.paste(cx)));
        let page = div()
            .min_h_full()
            .py(px(32.))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(24.))
            .child(div().text_size(px(22.)).child(">_ portflow"))
            .child(card);
        div()
            .id("page")
            .size_full()
            .overflow_y_scroll()
            .bg(theme::page())
            .text_color(theme::text())
            .text_size(px(15.))
            .child(page)
    }
}
