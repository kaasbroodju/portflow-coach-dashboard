//! The ways to add people: from Portflow, by name, or all guild masters of Open-ICT.

use std::collections::HashSet;

use domain::{Assessor, Role, names_from_lines, normalize_name, open_ict_guild_masters};
use gpui::prelude::*;
use gpui::{Context, Div, Entity, Focusable, KeyDownEvent, SharedString, Stateful, div, px};
use ui::{Emphasis, TextField, button, checkbox, theme};

use super::{StaffPage, View, empty_card, texts, toggle, warning};
use crate::parts::{card, counted, heading, muted};

const UNKNOWN: &str = "Nog geen evaluaties van deze naam gevonden; controleer of de naam precies \
                       zo in Portflow staat.";

impl StaffPage {
    /// Spec 006, F4 and F11.
    pub(super) fn ways(&self, cx: &mut Context<Self>) -> Div {
        let way = |title: &'static str, hint: SharedString, button: Stateful<Div>| {
            card()
                .w(px(300.))
                .p(px(24.))
                .flex()
                .flex_col()
                .items_start()
                .gap(px(12.))
                .child(heading(title))
                .child(muted(hint))
                .child(div().flex_1())
                .child(button)
        };
        let choose = button("Uit Portflow kiezen", Emphasis::Primary).on_click(cx.listener(
            |this, _, _, cx| {
                let search = cx.new(|cx| TextField::new("Zoek op naam", cx));
                cx.observe(&search, |_, _, cx| cx.notify()).detach();
                let chosen = HashSet::new();
                this.show(View::Choosing { search, chosen }, cx);
            },
        ));
        let write = button("Namen typen of plakken", Emphasis::Primary).on_click(cx.listener(
            |this, _, window, cx| {
                let field = cx.new(|cx| TextField::new("naam zoals in Portflow", cx));
                window.focus(&field.focus_handle(cx), cx);
                let names = Vec::new();
                this.show(View::Typing { field, names }, cx);
            },
        ));
        let open_ict = (self.role == Role::GuildMaster).then(|| {
            let masters = open_ict_guild_masters();
            let names: Vec<String> = masters
                .iter()
                .map(|m| format!("{} {} ({})", m.first_name, m.last_name, m.guild))
                .collect();
            let hint = format!(
                "Voegt in één keer {} gildemeesters toe, elk met hun gilde: {}. Wie er al staat, \
                 krijgt alleen de rol en het gilde erbij.",
                masters.len(),
                names.join(", ")
            );
            let add = button("Open-ICT-gildemeesters toevoegen", Emphasis::Primary).on_click(
                cx.listener(|this, _, _, cx| {
                    let added = this.store.add_open_ict_guild_masters();
                    this.added(added, cx);
                }),
            );
            way("Open-ICT-gildemeesters toevoegen", hint.into(), add)
        });
        let ways = div()
            .flex()
            .flex_wrap()
            .gap(px(20.))
            .child(way(
                "Uit Portflow kiezen",
                "Kies uit iedereen die evaluaties heeft beoordeeld in de opgehaalde portfolio's \
                 van je studenten."
                    .into(),
                choose,
            ))
            .child(way(
                "Namen typen of plakken",
                "Typ of plak één naam per regel, precies zoals de naam in Portflow staat.".into(),
                write,
            ))
            .children(open_ict);
        let back = button("Annuleren", Emphasis::Plain)
            .on_click(cx.listener(|this, _, _, cx| this.show(View::Cards, cx)));
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(20.))
            .child(ways)
            .child(back)
    }

    /// Back to the ways, and the button that adds the names.
    fn buttons(&self, names: Vec<String>, cx: &mut Context<Self>) -> Div {
        let back = button("Terug", Emphasis::Plain)
            .on_click(cx.listener(|this, _, _, cx| this.show(View::Adding, cx)));
        let add = (!names.is_empty()).then(|| {
            button(texts(self.role).add_all, Emphasis::Primary).on_click(cx.listener(
                move |this, _, _, cx| {
                    let added = this.store.add_staff(&names, this.role);
                    this.added(added, cx);
                },
            ))
        });
        div().flex().gap(px(8.)).child(back).children(add)
    }

    /// Spec 006, F5.
    pub(super) fn choosing(
        &self,
        search: &Entity<TextField>,
        chosen: &HashSet<String>,
        cx: &mut Context<Self>,
    ) -> Div {
        if self.staff.assessors.is_empty() {
            let hint = "Klik bovenaan op Verversen om de evaluaties van je studenten op te halen, \
                        en kom dan terug.";
            return empty_card("Nog geen beoordelaars gevonden", hint)
                .child(self.buttons(vec![], cx));
        }
        let query = normalize_name(search.read(cx).text());
        let candidates = self.staff.candidates(self.role);
        let shown: Vec<_> = candidates
            .into_iter()
            .filter(|(assessor, _)| normalize_name(&assessor.name).contains(&query))
            .collect();
        let free = shown.iter().filter(|(_, has_role)| !has_role);
        let free: Vec<String> = free.map(|(assessor, _)| assessor.name.clone()).collect();
        let select =
            |label: &'static str, is_on: bool, names: Vec<String>, cx: &mut Context<Self>| {
                button(label, Emphasis::Plain).on_click(cx.listener(move |this, _, _, cx| {
                    if let View::Choosing { chosen, .. } = &mut this.view {
                        for name in &names {
                            if is_on {
                                chosen.insert(name.clone());
                            } else {
                                chosen.remove(name);
                            }
                        }
                        cx.notify();
                    }
                }))
            };
        let toolbar = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(div().flex_1().child(search.clone()))
            .child(select("Selecteer alles", true, free.clone(), cx))
            .child(select("Selecteer niets", false, free, cx));
        let rows: Vec<Div> = shown
            .into_iter()
            .map(|(assessor, has_role)| self.candidate(assessor, has_role, chosen, cx))
            .collect();
        let mut names: Vec<String> = chosen.iter().cloned().collect();
        names.sort();
        let count = format!("{} gekozen", names.len());
        card()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(toolbar)
            .children(rows)
            .child(muted(count))
            .child(self.buttons(names, cx))
    }

    fn candidate(
        &self,
        assessor: &Assessor,
        has_role: bool,
        chosen: &HashSet<String>,
        cx: &mut Context<Self>,
    ) -> Div {
        let name = assessor.name.clone();
        let who = if has_role {
            div()
                .text_color(theme::text_faint())
                .child(format!("{name} · {}", texts(self.role).already))
        } else {
            let is_on = chosen.contains(&name);
            div().child(checkbox(name.clone(), is_on).on_click(cx.listener(
                move |this, _, _, cx| {
                    if let View::Choosing { chosen, .. } = &mut this.view {
                        toggle(chosen, name.clone());
                        cx.notify();
                    }
                },
            )))
        };
        let about = format!(
            "{} · {} product · {} coach · laatste {}",
            counted(assessor.total, "evaluatie", "evaluaties"),
            assessor.product,
            assessor.coach,
            shown_date(&assessor.last)
        );
        div()
            .py(px(6.))
            .flex()
            .items_center()
            .gap(px(12.))
            .border_b_1()
            .border_color(theme::border())
            .child(who.flex_1())
            .child(muted(about))
    }

    /// Spec 006, F6. A field has one line, so the names go below it one by one; a pasted text
    /// gives a name per line.
    pub(super) fn typing(
        &self,
        field: &Entity<TextField>,
        names: &[String],
        cx: &mut Context<Self>,
    ) -> Div {
        let on_enter = cx.listener(|this, event: &KeyDownEvent, _, cx| {
            if event.keystroke.key == "enter" {
                cx.stop_propagation();
                this.take_typed(cx);
            }
        });
        let input = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(div().flex_1().on_key_down(on_enter).child(field.clone()))
            .child(
                button("Naam erbij", Emphasis::Plain)
                    .on_click(cx.listener(|this, _, _, cx| this.take_typed(cx))),
            )
            .child(
                button("Plakken", Emphasis::Plain).on_click(cx.listener(|this, _, _, cx| {
                    let copied = cx.read_from_clipboard().and_then(|item| item.text());
                    this.take(&copied.unwrap_or_default(), cx);
                })),
            );
        let lines = names.iter().enumerate().map(|(place, name)| {
            let remove = div().debug_selector(|| format!("Weg {name}")).child(
                button("Weg", Emphasis::Plain).on_click(cx.listener(move |this, _, _, cx| {
                    if let View::Typing { names, .. } = &mut this.view {
                        names.remove(place);
                        cx.notify();
                    }
                })),
            );
            let is_unknown = self.staff.is_unknown(name);
            let texts = div()
                .flex_1()
                .child(name.clone())
                .when(is_unknown, |texts| {
                    texts.child(warning(UNKNOWN).debug_selector(|| "unknown".into()))
                });
            div()
                .id(("name", place))
                .py(px(6.))
                .flex()
                .items_center()
                .gap(px(12.))
                .border_b_1()
                .border_color(theme::border())
                .child(texts)
                .child(remove)
        });
        let lines: Vec<_> = lines.collect();
        card()
            .max_w(px(720.))
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(muted(
                "Typ een naam en druk op Enter, of kopieer een lijst met één naam per regel en \
                 klik op Plakken.",
            ))
            .child(input)
            .children(lines)
            .child(self.buttons(names.to_vec(), cx))
    }

    fn take_typed(&mut self, cx: &mut Context<Self>) {
        let View::Typing { field, .. } = &self.view else {
            return;
        };
        let field = field.clone();
        let text = field.read(cx).text().to_string();
        self.take(&text, cx);
        field.update(cx, TextField::clear);
    }

    fn take(&mut self, text: &str, cx: &mut Context<Self>) {
        if let View::Typing { names, .. } = &mut self.view {
            let all = [names.join("\n"), text.into()].join("\n");
            *names = names_from_lines(&all);
            cx.notify();
        }
    }
}

/// "2026-10-27…" is "27-10-2026".
fn shown_date(stored: &str) -> String {
    let date: Option<jiff::civil::Date> = stored.get(..10).and_then(|day| day.parse().ok());
    date.map_or_else(
        || "onbekend".into(),
        |date| date.strftime("%d-%m-%Y").to_string(),
    )
}
