//! A card per item, and the question before one is deleted.

use domain::{GuildDetails, ListKind, ListedStudent, Lists, Semester, SquadDetails, Stored};
use gpui::prelude::*;
use gpui::{Context, Div, FontWeight, SharedString, div, px};
use ui::theme::Label;
use ui::{Emphasis, button, theme, tooltip};

use super::{ManagementPage, View, card, counted, heading, muted};

/// More people than this become "+3".
const MOST_AVATARS: usize = 8;

impl ManagementPage {
    pub(super) fn cards(&self, cx: &mut Context<Self>) -> Div {
        let cards: Vec<Div> = match self.kind {
            ListKind::Semesters => {
                let semesters = self.lists.semesters.iter();
                semesters.map(|stored| self.semester(stored, cx)).collect()
            }
            ListKind::Guilds => {
                let guilds = self.lists.guilds.iter();
                guilds.map(|stored| self.guild(stored, cx)).collect()
            }
            ListKind::Squads => {
                let squads = self.lists.squads.iter();
                squads.map(|stored| self.squad(stored, cx)).collect()
            }
        };
        let is_squads = self.kind == ListKind::Squads && !cards.is_empty();
        let one_more = is_squads.then(|| {
            let hint = muted("Maak een nieuwe groep voor studenten");
            card()
                .id("one-more")
                .debug_selector(|| "one-more".into())
                .border_dashed()
                .border_color(theme::dot_grey())
                .w(px(300.))
                .min_h(px(160.))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(|style| style.bg(theme::page()))
                .child(heading("+"))
                .child(heading("Project toevoegen"))
                .child(hint)
                .on_click(cx.listener(|this, _, _, cx| this.show(View::Adding, cx)))
        });
        let without_squad = (self.kind == ListKind::Squads).then(|| self.without_squad());
        div()
            .flex()
            .flex_col()
            .gap(px(20.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(20.))
                    .children(cards)
                    .children(one_more),
            )
            .children(without_squad)
    }

    /// Spec 009, F3.
    fn semester(&self, stored: &Stored<Semester>, cx: &mut Context<Self>) -> Div {
        let semester = &stored.item;
        let students = self.lists.in_semester(semester.number);
        let colour = theme::phase(semester.phase());
        let label = Label {
            background: colour,
            text: theme::readable_on(colour),
        };
        let title = format!("Semester {}", semester.number);
        let fields = [
            ("Osiris-code", &semester.osiris_code),
            ("Minimum niveau toetsing (LEF)", &semester.min_level),
            ("Niveau KPM", &semester.kpm_level),
            ("Beheersingsniveau", &semester.mastery),
        ];
        let fields = fields.into_iter().filter(|(_, text)| !text.is_empty());
        let fields = fields.map(|(name, text)| {
            div()
                .text_size(px(14.))
                .child(muted(name).text_size(px(12.)))
                .child(text.clone())
        });
        let texts = div()
            .child(muted(semester.phase().name()).text_size(px(12.)))
            .child(heading(title.clone()));
        item_card(block(semester.number.to_string(), label), texts)
            .child(muted(students_text(students.len())))
            .children(fields)
            .children(avatars(&names(&students)))
            .child(self.actions(stored.id, &title, cx))
    }

    /// Spec 018, F3.
    fn guild(&self, stored: &Stored<GuildDetails>, cx: &mut Context<Self>) -> Div {
        let guild = &stored.item;
        let students = self.lists.in_guild(stored.id).len();
        let masters = self.lists.masters_of(stored.id);
        let colour = theme::stored(&guild.colour).unwrap_or(theme::dot_grey());
        let label = Label {
            background: colour,
            text: theme::readable_on(colour),
        };
        let counts = format!(
            "{} · {}",
            counted(masters.len(), "gildemeester", "gildemeesters"),
            students_text(students)
        );
        let description = guild.description.clone();
        let role = muted(guild.role_name.clone())
            .id(("role", stored.id as usize))
            .when(!description.is_empty(), |role| {
                role.tooltip(tooltip([description]))
            });
        let texts = div().child(heading(guild.name.clone())).child(role);
        item_card(block(guild.code.clone(), label), texts)
            .child(muted(counts))
            .children(avatars(&masters))
            .child(self.actions(stored.id, &guild.code, cx))
    }

    /// Spec 012, F3.
    fn squad(&self, stored: &Stored<SquadDetails>, cx: &mut Context<Self>) -> Div {
        let squad = &stored.item;
        let students = self.lists.in_squad(Some(stored.id));
        item_card(
            block(squad.initials(), theme::initials()),
            heading(squad.display_name.clone()),
        )
        .child(muted(students_text(students.len())))
        .children(avatars(&names(&students)))
        .child(self.actions(stored.id, &squad.full_name(), cx))
    }

    /// Spec 012, F4.
    fn without_squad(&self) -> Div {
        let students = self.lists.in_squad(None);
        let hint = "Studenten blijven hier zichtbaar nadat een project is verwijderd.";
        card()
            .debug_selector(|| "without-squad".into())
            .p(px(20.))
            .flex()
            .items_center()
            .gap(px(14.))
            .child(block("–", theme::initials()))
            .child(div().child(heading("Zonder project")).child(muted(hint)))
            .children(avatars(&names(&students)))
            .child(div().flex_1())
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(students_text(students.len())),
            )
    }

    fn actions(&self, id: i64, name: &str, cx: &mut Context<Self>) -> Div {
        let (edit, delete) = (format!("Bewerken {name}"), format!("Verwijderen {name}"));
        let edit = div().debug_selector(move || edit).child(
            button("Bewerken", Emphasis::Plain)
                .on_click(cx.listener(move |this, _, _, cx| this.open_form(Some(id), cx))),
        );
        let delete = div().debug_selector(move || delete).child(
            button("Verwijderen", Emphasis::Plain).on_click(cx.listener(move |this, _, _, cx| {
                this.show(View::Cards, cx);
                this.deleting = Some(id);
            })),
        );
        // The buttons of all cards have the same id, so each card needs its own.
        div().flex_1().flex().items_end().child(
            div()
                .id(("actions", id as usize))
                .flex()
                .gap(px(8.))
                .child(edit)
                .child(delete),
        )
    }

    pub(super) fn confirmation(&self, cx: &mut Context<Self>) -> Option<Div> {
        let id = self.deleting?;
        let (title, consequence) = deletion(&self.lists, self.kind, id)?;
        let cancel = button("Annuleren", Emphasis::Plain)
            .on_click(cx.listener(|this, _, _, cx| this.show(View::Cards, cx)));
        let delete = button("Definitief verwijderen", Emphasis::Primary)
            .on_click(cx.listener(move |this, _, _, cx| this.delete(id, cx)));
        let buttons = div().flex().gap(px(8.)).child(cancel).child(delete);
        Some(
            card()
                .debug_selector(|| "confirmation".into())
                .border_color(theme::accent())
                .p(px(20.))
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(heading(title))
                .child(consequence)
                .child(buttons),
        )
    }
}

fn students_text(count: usize) -> String {
    counted(count, "student", "studenten")
}

fn names<'a>(students: &[&'a ListedStudent]) -> Vec<&'a str> {
    students.iter().map(|student| &*student.name).collect()
}

/// What is asked before deleting, and what happens to whom. None when the item is gone.
fn deletion(lists: &Lists, kind: ListKind, id: i64) -> Option<(String, String)> {
    let moved = |place: &str, count: usize, to: &str| {
        let (are, they) = if count == 1 {
            ("zit", "die komt")
        } else {
            ("zitten", "zij komen")
        };
        format!(
            "In {place} {are} {}; {they} bij {to}.",
            students_text(count)
        )
    };
    match kind {
        ListKind::Semesters => {
            let semester = lists.semesters.iter().find(|stored| stored.id == id)?;
            let place = format!("semester {}", semester.item.number);
            let text = match lists.in_semester(semester.item.number).len() {
                0 => "Er zitten geen studenten in dit semester.".into(),
                count => moved(&place, count, "Nog in te delen"),
            };
            Some((
                format!("Semester {} verwijderen?", semester.item.number),
                text,
            ))
        }
        ListKind::Squads => {
            let squad = lists.squads.iter().find(|stored| stored.id == id)?;
            let place = squad.item.full_name();
            let mut text = match lists.in_squad(Some(id)).len() {
                0 => "Er zitten geen studenten in dit project.".into(),
                count => moved(&place, count, "Zonder project"),
            };
            // Spec 058, F9.
            match lists.squad_notes.iter().filter(|of| **of == id).count() {
                0 => {}
                1 => text += " Ook de notitie over dit project wordt verwijderd.",
                count => {
                    text +=
                        &format!(" Ook de {count} notities over dit project worden verwijderd.");
                }
            }
            Some((format!("{place} verwijderen?"), text))
        }
        ListKind::Guilds => {
            let guild = lists.guilds.iter().find(|stored| stored.id == id)?;
            let text = guild_deletion(lists, id);
            Some((format!("{} verwijderen?", guild.item.name), text))
        }
    }
}

/// Spec 018, F5.
fn guild_deletion(lists: &Lists, guild: i64) -> String {
    let students = lists.in_guild(guild);
    let mut sentences = Vec::new();
    if !students.is_empty() {
        let only = students.iter().filter(|s| s.guilds.len() == 1).count();
        let rest = match only {
            0 => String::new(),
            1 => "; 1 van hen heeft geen ander gilde en komt bij Nog in te delen".into(),
            _ => format!("; {only} van hen hebben geen ander gilde en komen bij Nog in te delen"),
        };
        let with = students_text(students.len());
        sentences.push(format!("Bij {with} verdwijnt dit gilde{rest}."));
    }
    match lists.masters_of(guild).len() {
        0 => {}
        1 => sentences.push(
            "Het gilde heeft 1 gildemeester; die houdt de rol, maar niet meer dit gilde.".into(),
        ),
        count => sentences.push(format!(
            "Het gilde heeft {count} gildemeesters; zij houden hun rol, maar niet meer dit gilde."
        )),
    }
    if sentences.is_empty() {
        return "Er zijn geen studenten of gildemeesters aan gekoppeld.".into();
    }
    sentences.join(" ")
}

/// The coloured square with a number, a code or initials.
fn block(text: impl Into<SharedString>, label: Label) -> Div {
    div()
        .size(px(48.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(10.))
        .bg(label.background)
        .text_color(label.text)
        .text_size(px(17.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

fn item_card(block: Div, texts: Div) -> Div {
    let head = div()
        .flex()
        .items_center()
        .gap(px(14.))
        .child(block)
        .child(texts.flex_1().min_w_0());
    card()
        .w(px(300.))
        .p(px(20.))
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(head)
}

fn avatars(names: &[&str]) -> Option<Div> {
    if names.is_empty() {
        return None;
    }
    let circle = |text: String| {
        let Label {
            background,
            text: colour,
        } = theme::initials();
        div()
            .size(px(28.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(background)
            .text_color(colour)
            .text_size(px(11.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(text)
    };
    let shown = names.iter().take(MOST_AVATARS).enumerate();
    let shown = shown.map(|(place, name)| {
        circle(domain::initials(name))
            .id(("avatar", place))
            .tooltip(tooltip([name.to_string()]))
    });
    let more = names.len().saturating_sub(MOST_AVATARS);
    Some(
        div()
            .flex()
            .gap(px(4.))
            .children(shown)
            .when(more > 0, |row| row.child(circle(format!("+{more}")))),
    )
}

#[cfg(test)]
mod tests {
    use domain::{ListItem, open_ict};

    use super::*;

    fn lists() -> Lists {
        let student = |name: &str, guilds: &[i64]| ListedStudent {
            name: name.into(),
            semester: Some(3),
            squad: Some(1),
            guilds: guilds.into(),
        };
        let mut lists = Lists {
            students: vec![
                student("Sem Bakker", &[1]),
                student("Noor Peters", &[1]),
                student("Lars Koster", &[1]),
                student("Iris Bouma", &[1, 2]),
            ],
            guild_masters: vec![("A. Gilde".into(), 1), ("B. Gilde".into(), 1)],
            ..Lists::default()
        };
        let kinds = [ListKind::Semesters, ListKind::Guilds, ListKind::Squads];
        for item in kinds.into_iter().flat_map(open_ict) {
            match item {
                ListItem::Semester(item) if item.number == 3 => {
                    lists.semesters.push(Stored { id: 1, item });
                }
                ListItem::Guild(item) if item.code == "FE" => {
                    lists.guilds.push(Stored { id: 1, item });
                }
                ListItem::Squad(item) if item.number.as_deref() == Some("02") => {
                    lists.squads.push(Stored { id: 1, item });
                }
                _ => {}
            }
        }
        lists
    }

    #[test]
    fn deleting_a_semester_or_squad() {
        let mut lists = lists();
        let text = |lists: &Lists, kind| deletion(lists, kind, 1).unwrap().1;
        assert_eq!(
            text(&lists, ListKind::Semesters),
            "In semester 3 zitten 4 studenten; zij komen bij Nog in te delen."
        );
        lists.students.truncate(1);
        lists.squad_notes = vec![1, 1, 5];
        let (title, consequence) = deletion(&lists, ListKind::Squads, 1).unwrap();
        assert_eq!(title, "02 Gamified Learning verwijderen?");
        assert_eq!(
            consequence,
            "In 02 Gamified Learning zit 1 student; die komt bij Zonder project. \
             Ook de 2 notities over dit project worden verwijderd."
        );
        lists.students.clear();
        assert_eq!(
            text(&lists, ListKind::Semesters),
            "Er zitten geen studenten in dit semester."
        );
        assert_eq!(deletion(&lists, ListKind::Squads, 9), None);
    }

    #[test]
    fn deleting_a_guild() {
        let mut lists = lists();
        let text = |lists: &Lists| deletion(lists, ListKind::Guilds, 1).unwrap().1;
        assert_eq!(
            text(&lists),
            "Bij 4 studenten verdwijnt dit gilde; 3 van hen hebben geen ander gilde en komen bij \
             Nog in te delen. Het gilde heeft 2 gildemeesters; zij houden hun rol, maar niet meer \
             dit gilde."
        );
        lists.students.clear();
        lists.guild_masters.clear();
        assert_eq!(
            text(&lists),
            "Er zijn geen studenten of gildemeesters aan gekoppeld."
        );
    }
}
