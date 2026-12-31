//! The Portflow connection, below its button in the top bar (spec 003, F12, F13, F15).

use gpui::prelude::*;
use gpui::{Context, Div, Entity, FontWeight, Rgba, SharedString, Window, div, px};
use login::{Connection, Dot, State, Status};
use ui::{Emphasis, TextField, button, theme};

pub struct ConnectionPanel {
    connection: Connection,
    status: Status,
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

impl ConnectionPanel {
    pub fn new(connection: Connection, cx: &mut Context<Self>) -> Self {
        Self {
            status: connection.status(),
            connection,
            confirm_disconnect: false,
            problem: None,
            paste: Paste::Closed,
            token: cx.new(|cx| TextField::new(TOKEN_HINT, cx)),
            portfolio_id: cx.new(|cx| TextField::new("bijvoorbeeld 23588", cx)),
        }
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.status = self.connection.status();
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
            .bg(dot_colour(self.status.dot));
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
}

const TOKEN_HINT: &str = "eyJ…";
pub const TASKBAR: &str = if cfg!(target_os = "macos") {
    "het Dock"
} else {
    "de taakbalk"
};

pub fn dot_colour(dot: Dot) -> Rgba {
    match dot {
        Dot::Grey => theme::dot_grey(),
        Dot::Blue => theme::dot_blue(),
        Dot::Green => theme::dot_green(),
        Dot::Orange => theme::dot_orange(),
        Dot::Red => theme::accent(),
    }
}

impl Render for ConnectionPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let message = self
            .problem
            .clone()
            .or(self.status.message.clone().map(Into::into));
        div()
            .w(px(460.))
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(20.))
            .text_size(px(14.))
            .child(self.state())
            .children(message.map(|message| {
                div()
                    .debug_selector(|| "message".into())
                    .text_color(theme::accent())
                    .child(message)
            }))
            .child(self.details())
            .child(self.actions(cx))
            .when(!self.status.busy, |panel| panel.child(self.paste(cx)))
    }
}
