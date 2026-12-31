//! The ways to add students, and the list of who shares a portfolio (spec 004, F3-F12).

use std::collections::HashSet;

use domain::{Added, Followed, KnownStudent, SharedStudent, followed, initials, normalize_name};
use gpui::prelude::*;
use gpui::{Context, Div, Entity, SharedString, div, px};
use login::State;
use ui::{Emphasis, TextField, button, checkbox, theme};

use super::{Shared, StudentsPage, View};
use crate::connection_panel::TASKBAR;
use crate::parts::{avatar, card, counted, heading, muted, way_card};

pub(super) struct Choosing {
    search: Entity<TextField>,
    /// Their ids in Portflow.
    chosen: HashSet<i64>,
    is_coach: bool,
    /// Who is in the dashboard already.
    pub students: Vec<KnownStudent>,
}

/// "2 studenten toegevoegd. Ze staan bij Nog in te delen. 1 bestaande student gekoppeld."
fn result_text(result: Added) -> String {
    let mut text = Vec::new();
    if result.added > 0 {
        let who = if result.added == 1 {
            "Die staat"
        } else {
            "Ze staan"
        };
        let count = counted(result.added, "student", "studenten");
        text.push(format!("{count} toegevoegd. {who} bij Nog in te delen."));
    }
    if result.linked > 0 {
        let count = counted(result.linked, "bestaande student", "bestaande studenten");
        text.push(format!("{count} gekoppeld."));
    }
    if text.is_empty() {
        return "Deze studenten volg je al.".into();
    }
    text.push("Klik op Verversen om de evaluaties op te halen.".into());
    text.join(" ")
}

impl StudentsPage {
    pub(super) fn ways(&self, cx: &mut Context<Self>) -> Div {
        let choose = button("Uit Portflow kiezen", Emphasis::Primary)
            .on_click(cx.listener(|this, _, _, cx| this.choose(cx)));
        let write = button("Handmatig invoeren", Emphasis::Primary)
            .on_click(cx.listener(|this, _, _, cx| this.add_by_hand(cx)));
        let ways = div()
            .flex()
            .flex_wrap()
            .gap(px(20.))
            .child(way_card(
                "Uit Portflow kiezen",
                "Kies uit de portfolio's die studenten al met je gedeeld hebben in Portflow.",
                choose,
            ))
            .child(way_card(
                "Handmatig invoeren",
                "Voeg één student toe en vul meteen de gegevens in.",
                write,
            ));
        let back = button("Annuleren", Emphasis::Plain)
            .on_click(cx.listener(|this, _, _, cx| this.show(View::List, cx)));
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(20.))
            .child(ways)
            .child(back)
    }

    /// Logs in first when that is needed (F5).
    fn choose(&mut self, cx: &mut Context<Self>) {
        let Ok(choices) = self.store.student_choices() else {
            return self.failed("De gegevens konden niet worden gelezen.", cx);
        };
        let search = cx.new(|cx| TextField::new("Zoek op naam", cx));
        cx.observe(&search, |_, _, cx| cx.notify()).detach();
        let choosing = Choosing {
            search,
            chosen: HashSet::new(),
            is_coach: true,
            students: choices.students,
        };
        self.show(View::Choosing(choosing), cx);
        if self.connection.token().is_none() && !self.connection.status().busy {
            self.connection.connect();
        }
        self.load_shared(true, cx);
    }

    fn change_choice(&mut self, change: impl FnOnce(&mut Choosing), cx: &mut Context<Self>) {
        if let View::Choosing(choosing) = &mut self.view {
            change(choosing);
        }
        cx.notify();
    }

    fn add_chosen(&mut self, cx: &mut Context<Self>) {
        let (View::Choosing(choosing), Shared::There(shared)) = (&self.view, &self.shared) else {
            return;
        };
        let shared = shared.iter();
        let chosen = shared.filter(|shared| choosing.chosen.contains(&shared.portflow_id));
        let chosen: Vec<SharedStudent> = chosen.cloned().collect();
        match self.store.add_shared(&chosen, choosing.is_coach) {
            Ok(result) => self.done(result_text(result), cx),
            Err(_) => self.failed("De studenten konden niet worden toegevoegd.", cx),
        }
    }

    pub(super) fn choosing(&self, choosing: &Choosing, cx: &mut Context<Self>) -> Div {
        let again = |label: &'static str, cx: &mut Context<Self>| {
            button(label, Emphasis::Primary)
                .on_click(cx.listener(|this, _, _, cx| this.load_shared(true, cx)))
        };
        let message = |title: &'static str, hint: SharedString| {
            card()
                .p(px(24.))
                .flex()
                .flex_col()
                .items_start()
                .gap(px(12.))
                .child(heading(title))
                .child(muted(hint))
        };
        let content = match &self.shared {
            Shared::There(shared) if shared.is_empty() => message(
                "Nog geen gedeelde portfolio's",
                "Je hebt nog geen gedeelde portfolio's. Vraag je studenten om hun portfolio in \
                 Portflow met je te delen."
                    .into(),
            )
            .child(again("Opnieuw ophalen", cx)),
            Shared::There(shared) => return self.candidates(choosing, shared, cx),
            Shared::Loading => card()
                .p(px(24.))
                .child(muted("Bezig met ophalen van je gedeelde portfolio's…")),
            Shared::Unreachable => message(
                "Niet gelukt",
                "Portflow is niet bereikbaar. Probeer het later opnieuw.".into(),
            )
            .child(again("Opnieuw proberen", cx)),
            Shared::NotConnected => {
                let status = self.connection.status();
                let (title, hint) = match status.state {
                    State::LoggingIn => (
                        "Verbinden met Portflow",
                        format!(
                            "{}. Zie je het niet? Kijk in {TASKBAR}. Daarna verschijnen hier de \
                             studenten die hun portfolio met je delen.",
                            status.sub
                        ),
                    ),
                    State::Expired => (
                        "Opnieuw inloggen nodig",
                        "Je Portflow-verbinding is verlopen. Log opnieuw in om je gedeelde \
                         portfolio's te zien."
                            .into(),
                    ),
                    _ => (
                        "Verbinden met Portflow",
                        "Zodra je verbonden bent, zie je hier de studenten die hun portfolio al \
                         met je gedeeld hebben."
                            .into(),
                    ),
                };
                let log_in = (!status.busy).then(|| {
                    button("Inloggen bij Portflow", Emphasis::Primary).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.connection.connect();
                            cx.notify();
                        },
                    ))
                });
                let problem = status.message;
                message(title, hint.into())
                    .children(problem.map(|text| div().text_color(theme::accent()).child(text)))
                    .children(log_in)
            }
        };
        let back = self.back_to_ways(cx);
        div()
            .flex()
            .flex_col()
            .gap(px(20.))
            .child(content)
            .child(div().flex().child(back))
    }

    fn back_to_ways(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        button("Terug", Emphasis::Plain)
            .on_click(cx.listener(|this, _, _, cx| this.show(View::Ways, cx)))
    }

    /// F9-F11.
    fn candidates(
        &self,
        choosing: &Choosing,
        shared: &[SharedStudent],
        cx: &mut Context<Self>,
    ) -> Div {
        let query = normalize_name(choosing.search.read(cx).text());
        let shown = shared.iter();
        let shown = shown.filter(|shared| normalize_name(&shared.name).contains(&query));
        let mut shown: Vec<_> = shown
            .map(|shared| (shared, followed(shared, &choosing.students)))
            .collect();
        shown.sort_by_key(|(shared, _)| shared.name.to_lowercase());
        let free = shown.iter().filter(|(_, state)| *state != Followed::Yes);
        let free: Vec<i64> = free.map(|(shared, _)| shared.portflow_id).collect();
        let to_unselect = free.clone();
        let all = button("Selecteer alles", Emphasis::Plain).on_click(cx.listener(
            move |this, _, _, cx| {
                this.change_choice(|choosing| choosing.chosen.extend(&free), cx);
            },
        ));
        let none = button("Selecteer niets", Emphasis::Plain).on_click(cx.listener(
            move |this, _, _, cx| {
                let is_kept = |id: &i64| !to_unselect.contains(id);
                this.change_choice(|choosing| choosing.chosen.retain(is_kept), cx);
            },
        ));
        let toolbar = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(div().flex_1().child(choosing.search.clone()))
            .child(all)
            .child(none);
        let rows: Vec<Div> = shown
            .into_iter()
            .map(|(shared, state)| candidate(choosing, shared, state, cx))
            .collect();
        let coach = checkbox("Ik ben hun coach", choosing.is_coach).on_click(cx.listener(
            |this, _, _, cx| {
                this.change_choice(|choosing| choosing.is_coach = !choosing.is_coach, cx);
            },
        ));
        let count = choosing.chosen.len();
        let add = if count == 0 {
            muted("Vink aan wie je wilt toevoegen.")
        } else {
            let label = format!("{} toevoegen", counted(count, "student", "studenten"));
            let add = button(label, Emphasis::Primary)
                .on_click(cx.listener(|this, _, _, cx| this.add_chosen(cx)));
            div().child(add)
        };
        card()
            .max_w(px(820.))
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(toolbar)
            .child(div().flex().flex_col().children(rows))
            .child(coach)
            .child(muted(
                "Vult jou in als coach bij nieuwe studenten; de gildemeester blijft leeg.",
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(self.back_to_ways(cx))
                    .child(add),
            )
    }
}

/// F9, F10: whoever is followed already cannot be chosen.
fn candidate(
    choosing: &Choosing,
    shared: &SharedStudent,
    state: Followed,
    cx: &mut Context<StudentsPage>,
) -> Div {
    let id = shared.portflow_id;
    let name = shared.name.clone();
    let who = if state == Followed::Yes {
        div().text_color(theme::text_faint()).child(name)
    } else {
        let is_on = choosing.chosen.contains(&id);
        let choose = checkbox(name, is_on).on_click(cx.listener(move |this, _, _, cx| {
            this.change_choice(
                |choosing| {
                    if !choosing.chosen.remove(&id) {
                        choosing.chosen.insert(id);
                    }
                },
                cx,
            );
        }));
        // Two people can have the same name.
        div().child(div().id(("shared", id as u64)).child(choose))
    };
    let about = match state {
        Followed::Yes => "Al gevolgd",
        Followed::SameName => "Mogelijk al gevolgd (zelfde naam)",
        Followed::No => "",
    };
    div()
        .py(px(6.))
        .flex()
        .items_center()
        .gap(px(12.))
        .border_b_1()
        .border_color(theme::border())
        .child(avatar(initials(&shared.name)))
        .child(who.flex_1())
        .child(muted(about))
}
