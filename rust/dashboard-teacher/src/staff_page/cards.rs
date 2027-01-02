//! A card per person, and the question before one is removed.

use domain::{Role, StaffMember};
use gpui::prelude::*;
use gpui::{Context, Div, SharedString, div, px};
use ui::theme::Label;
use ui::{Emphasis, button, theme, tooltip};

use super::{EXCLUDE, StaffPage, View, empty_card, is_other_too, texts};
use crate::parts::{
    avatars, block, card, confirmation, counted, item_card, muted, shown_count, small_heading,
    students_text,
};

impl StaffPage {
    pub(super) fn overview(&self, cx: &mut Context<Self>) -> Div {
        let texts = texts(self.role);
        let members: Vec<&StaffMember> = self.staff.with(self.role).collect();
        let add = button(texts.add, Emphasis::Primary)
            .on_click(cx.listener(|this, _, _, cx| this.show(View::Adding, cx)));
        let top = if members.is_empty() {
            empty_card(texts.nothing, texts.nothing_hint).child(add)
        } else {
            card()
                .px(px(20.))
                .py(px(14.))
                .flex()
                .items_center()
                .gap(px(28.))
                .children(self.staff.counts(self.role).map(shown_count))
                .child(div().flex_1())
                .child(add)
        };
        let cards: Vec<Div> = members
            .iter()
            .map(|member| self.member(member, cx))
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(px(20.))
            .children(self.question(cx))
            .child(top)
            .child(div().flex().flex_wrap().gap(px(20.)).children(cards))
    }

    /// Spec 006, F2.
    fn member(&self, member: &StaffMember, cx: &mut Context<Self>) -> Div {
        let id = member.id;
        let tag = |text: &'static str, colours: Label| {
            div()
                .px(px(8.))
                .rounded_full()
                .bg(colours.background)
                .text_color(colours.text)
                .text_size(px(12.))
                .child(text)
        };
        let other = match self.role {
            Role::Coach => "Ook gildemeester",
            Role::GuildMaster => "Ook coach",
        };
        let excluded = member.is_excluded.then(|| {
            div()
                .id(("excluded", id as usize))
                .debug_selector(|| "excluded".into())
                .tooltip(tooltip([EXCLUDE]))
                .child(tag("Telt niet mee", theme::no_evaluation()))
        });
        let tags = div()
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .when(member.is_user, |tags| {
                tags.child(tag("Jij", theme::two_evaluations()))
            })
            .when(is_other_too(member, self.role), |tags| {
                tags.child(tag(other, theme::role()))
            })
            .children(excluded);
        let texts = div()
            .child(small_heading(member.name.clone()))
            .child(tags)
            .when(self.role == Role::GuildMaster, |texts| {
                texts.child(self.guild_dots(member))
            });
        let students = member.students(self.role);
        let evaluations = counted(
            member.evaluations,
            "evaluatie telt mee",
            "evaluaties tellen mee",
        );
        let names: Vec<&str> = students.iter().map(String::as_str).collect();
        let (edit, remove) = (
            format!("Bewerken {}", member.name),
            format!("Verwijderen {}", member.name),
        );
        let edit = div().debug_selector(move || edit).child(
            button("Bewerken", Emphasis::Quiet)
                .on_click(cx.listener(move |this, _, _, cx| this.edit(id, cx))),
        );
        let remove = div().debug_selector(move || remove).child(
            button("Verwijderen", Emphasis::Quiet).on_click(cx.listener(move |this, _, _, cx| {
                this.show(View::Cards, cx);
                this.removing = Some(id);
            })),
        );
        // The buttons of all cards have the same id, so each card needs its own.
        let actions = div()
            .id(("actions", id as usize))
            // The texts of the buttons line up with the card.
            .ml(px(-9.))
            .flex()
            .gap(px(8.))
            .child(edit)
            .child(remove);
        let initials = block(domain::initials(&member.name), theme::initials()).rounded_full();
        item_card(initials, texts)
            .child(muted(format!(
                "{} · {evaluations}",
                students_text(students.len())
            )))
            .children(avatars(&names))
            .child(div().flex_1().flex().items_end().child(actions))
    }

    /// Spec 048, F3.
    fn guild_dots(&self, member: &StaffMember) -> Div {
        let guilds = member.guilds.iter().map(|guild| {
            let colour = theme::stored(&guild.colour).unwrap_or(theme::dot_grey());
            let name = guild.name.clone();
            div()
                .id(SharedString::from(format!("{}-{}", member.id, guild.code)))
                .flex()
                .items_center()
                .gap(px(5.))
                .text_size(px(13.))
                .child(div().size(px(9.)).rounded_full().bg(colour))
                .child(guild.code.clone())
                .tooltip(tooltip([name]))
        });
        div()
            .flex()
            .flex_wrap()
            .gap(px(10.))
            .children(guilds)
            .when(member.guilds.is_empty(), |dots| {
                dots.child(muted("Nog geen gilde").text_size(px(13.)))
            })
    }

    fn question(&self, cx: &mut Context<Self>) -> Option<Div> {
        let id = self.removing?;
        let member = self.staff.members.iter().find(|member| member.id == id)?;
        let (title, consequence) = removal(member, self.role);
        let cancel = button("Annuleren", Emphasis::Plain)
            .on_click(cx.listener(|this, _, _, cx| this.show(View::Cards, cx)));
        let remove = button("Definitief verwijderen", Emphasis::Caution).on_click(cx.listener(
            move |this, _, _, cx| {
                let removed = this.store.remove_role(id, this.role);
                this.changed(removed, cx);
            },
        ));
        Some(confirmation(title, consequence, cancel, remove))
    }
}

/// What is asked before removing, and what happens (spec 006, F8).
fn removal(member: &StaffMember, role: Role) -> (String, String) {
    let texts = texts(role);
    let name = &member.name;
    let mut sentences = Vec::new();
    let students = member.students(role).len();
    if students > 0 {
        sentences.push(format!(
            "{name} is bij {} ingevuld als {}. Daar wordt het veld leeg.",
            students_text(students),
            texts.one
        ));
    }
    sentences.push(if is_other_too(member, role) {
        let other = texts.other;
        if member.is_excluded {
            format!("{name} blijft {other}.")
        } else {
            format!("{name} blijft {other}; de evaluaties tellen dus nog mee.")
        }
    } else if member.is_user {
        "Je eigen evaluaties blijven meetellen.".into()
    } else {
        format!("De evaluaties van {name} tellen daarna niet meer mee.")
    });
    let title = format!("{name} verwijderen als {}?", texts.one);
    (title, sentences.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_removing_does() {
        let mut member = StaffMember {
            name: "A. de Vries".into(),
            is_coach: true,
            is_guild_master: true,
            mastered: vec!["Sem Bakker".into()],
            ..StaffMember::default()
        };
        let (title, text) = removal(&member, Role::GuildMaster);
        assert_eq!(title, "A. de Vries verwijderen als gildemeester?");
        assert_eq!(
            text,
            "A. de Vries is bij 1 student ingevuld als gildemeester. Daar wordt het veld leeg. \
             A. de Vries blijft coach; de evaluaties tellen dus nog mee."
        );
        member.is_guild_master = false;
        assert_eq!(
            removal(&member, Role::Coach).1,
            "De evaluaties van A. de Vries tellen daarna niet meer mee."
        );
        member.is_user = true;
        assert_eq!(
            removal(&member, Role::Coach).1,
            "Je eigen evaluaties blijven meetellen."
        );
    }
}
