//! The pages Coaches and Gildemeesters (specs 006, 007 and 019): one page, the role decides.

mod adding;
mod cards;

use std::collections::HashSet;
use std::sync::Arc;

use domain::{LEF, MemberDetails, Role, Staff, StaffMember, StaffStore, StoreError};
use gpui::prelude::*;
use gpui::{
    Context, Div, Entity, EventEmitter, FontWeight, Point, ScrollHandle, SharedString, Window, div,
    px,
};
use ui::{Emphasis, TextField, button, checkbox, theme};

use crate::overview_page::current_period;
use crate::parts::{ListChanged, card, counted, heading, muted, note_line, problem_line};

const EXCLUDE: &str = "Evaluaties van deze beoordelaar tellen niet mee";

/// The words of a page.
struct Texts {
    title: &'static str,
    one: &'static str,
    many: &'static str,
    /// The other role.
    other: &'static str,
    add: &'static str,
    add_title: &'static str,
    edit_title: &'static str,
    nothing: &'static str,
    nothing_hint: &'static str,
    /// The button after choosing or typing names.
    add_all: &'static str,
    already: &'static str,
}

const COACHES: Texts = Texts {
    title: "Coaches",
    one: "coach",
    many: "coaches",
    other: "gildemeester",
    add: "+ Coach toevoegen",
    add_title: "Coach toevoegen",
    edit_title: "Coach bewerken",
    nothing: "Nog geen coaches",
    nothing_hint: "Beoordelaars uit Portflow komen hier vanzelf bij als je ververst.",
    add_all: "Coaches toevoegen",
    already: "Al coach",
};

const GUILD_MASTERS: Texts = Texts {
    title: "Gildemeesters",
    one: "gildemeester",
    many: "gildemeesters",
    other: "coach",
    add: "+ Gildemeester toevoegen",
    add_title: "Gildemeester toevoegen",
    edit_title: "Gildemeester bewerken",
    nothing: "Nog geen gildemeesters",
    nothing_hint: "Beoordelaars van productvaardigheden uit Portflow komen hier vanzelf bij als je \
                   ververst.",
    add_all: "Gildemeesters toevoegen",
    already: "Al gildemeester",
};

fn texts(role: Role) -> &'static Texts {
    match role {
        Role::Coach => &COACHES,
        Role::GuildMaster => &GUILD_MASTERS,
    }
}

pub fn title(role: Role) -> &'static str {
    texts(role).title
}

enum View {
    Cards,
    /// The choice between the ways to add someone.
    Adding,
    /// From the assessors in the fetched evaluations.
    Choosing {
        search: Entity<TextField>,
        chosen: HashSet<String>,
    },
    Typing {
        field: Entity<TextField>,
        names: Vec<String>,
    },
    Editing(Editing),
}

struct Editing {
    id: i64,
    first_name: Entity<TextField>,
    last_name: Entity<TextField>,
    guilds: HashSet<i64>,
    is_excluded: bool,
}

pub struct StaffPage {
    store: Arc<dyn StaffStore>,
    role: Role,
    staff: Staff,
    view: View,
    /// The person who is removed after one more click.
    removing: Option<i64>,
    note: Option<SharedString>,
    problem: Option<SharedString>,
    scroll: ScrollHandle,
}

impl EventEmitter<ListChanged> for StaffPage {}

impl StaffPage {
    pub fn new(store: Arc<dyn StaffStore>, _: &mut Context<Self>) -> Self {
        // Reads the people when the page opens: that takes all evaluations.
        Self {
            store,
            role: Role::Coach,
            staff: Staff::default(),
            view: View::Cards,
            removing: None,
            note: None,
            problem: None,
            scroll: ScrollHandle::new(),
        }
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        match self.store.staff(&LEF, current_period(&*self.store)) {
            Ok(staff) => self.staff = staff,
            Err(_) => self.problem = Some("De gegevens konden niet worden gelezen.".into()),
        }
        cx.notify();
    }

    pub fn open(&mut self, role: Role, cx: &mut Context<Self>) {
        self.role = role;
        self.show(View::Cards, cx);
    }

    /// What is open on this page: "Coach bewerken".
    pub fn subpage(&self) -> Option<&'static str> {
        match self.view {
            View::Cards => None,
            View::Adding => Some(texts(self.role).add_title),
            View::Choosing { .. } => Some("Uit Portflow kiezen"),
            View::Typing { .. } => Some("Namen typen of plakken"),
            View::Editing(_) => Some(texts(self.role).edit_title),
        }
    }

    fn show(&mut self, view: View, cx: &mut Context<Self>) {
        self.view = view;
        self.removing = None;
        self.note = None;
        self.problem = None;
        // What is new is at the top.
        self.scroll.set_offset(Point::default());
        self.reload(cx);
    }

    /// Back to the cards when it worked.
    fn changed(&mut self, result: Result<(), StoreError>, cx: &mut Context<Self>) {
        match result {
            Ok(()) => {
                self.show(View::Cards, cx);
                cx.emit(ListChanged);
            }
            Err(_) => {
                self.problem = Some("De wijziging kon niet worden bewaard.".into());
                cx.notify();
            }
        }
    }

    fn added(&mut self, added: Result<usize, StoreError>, cx: &mut Context<Self>) {
        let Texts { one, many, .. } = texts(self.role);
        let note = match &added {
            Ok(0) => Some("Niemand toegevoegd: die namen stonden er al.".into()),
            Ok(added) => Some(format!("{} toegevoegd.", counted(*added, one, many)).into()),
            Err(_) => None,
        };
        self.changed(added.map(|_| ()), cx);
        self.note = note;
    }

    fn edit(&mut self, id: i64, cx: &mut Context<Self>) {
        let Some(member) = self.staff.members.iter().find(|member| member.id == id) else {
            return;
        };
        let field = |hint: &'static str, text: &str, cx: &mut Context<Self>| {
            let text = text.to_string();
            cx.new(|cx| {
                let mut field = TextField::new(hint, cx);
                field.set_text(text, cx);
                field
            })
        };
        let editing = Editing {
            id,
            first_name: field("voornaam", &member.first_name, cx),
            last_name: field("achternaam, met tussenvoegsel", &member.last_name, cx),
            guilds: member.guilds.iter().map(|guild| guild.id).collect(),
            is_excluded: member.is_excluded,
        };
        self.show(View::Editing(editing), cx);
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let View::Editing(editing) = &self.view else {
            return;
        };
        let details = MemberDetails {
            first_name: editing.first_name.read(cx).text().into(),
            last_name: editing.last_name.read(cx).text().into(),
            guilds: (self.role == Role::GuildMaster)
                .then(|| editing.guilds.iter().copied().collect()),
            is_excluded: editing.is_excluded,
        };
        match self.staff.check(editing.id, &details) {
            Ok(details) => {
                let saved = self.store.save_member(editing.id, &details);
                self.changed(saved, cx);
            }
            Err(problem) => {
                self.problem = Some(problem.into());
                cx.notify();
            }
        }
    }

    /// Spec 006, F7 and F20; spec 019, F12.
    fn form(&self, editing: &Editing, cx: &mut Context<Self>) -> Div {
        let field = |label: &'static str, field: &Entity<TextField>| {
            div()
                .flex_1()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(label))
                .child(field.clone())
        };
        let names = div()
            .flex()
            .gap(px(16.))
            .child(field("Voornaam", &editing.first_name))
            .child(field("Achternaam", &editing.last_name));
        let guilds = (self.role == Role::GuildMaster).then(|| self.guilds(editing, cx));
        let exclude =
            checkbox(EXCLUDE, editing.is_excluded).on_click(cx.listener(|this, _, _, cx| {
                if let View::Editing(editing) = &mut this.view {
                    editing.is_excluded = !editing.is_excluded;
                    cx.notify();
                }
            }));
        let cancel = button("Annuleren", Emphasis::Plain)
            .on_click(cx.listener(|this, _, _, cx| this.show(View::Cards, cx)));
        let save = button("Opslaan", Emphasis::Primary)
            .on_click(cx.listener(|this, _, _, cx| this.save(cx)));
        card()
            .max_w(px(640.))
            .p(px(28.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(names)
            .child(muted(
                "Voornaam en achternaam samen precies zoals in Portflow; een tussenvoegsel hoort \
                 bij de achternaam.",
            ))
            .children(guilds)
            .child(exclude)
            .child(muted(
                "Bijvoorbeeld voor een ouderejaars student die evaluaties afnam. Die evaluaties \
                 verdwijnen dan uit het overzicht.",
            ))
            .child(div().flex().gap(px(8.)).child(cancel).child(save))
    }

    fn guilds(&self, editing: &Editing, cx: &mut Context<Self>) -> Div {
        let guilds = self.staff.guilds.iter().map(|guild| {
            let id = guild.id;
            let label = format!("{} · {}", guild.code, guild.name);
            checkbox(label, editing.guilds.contains(&id)).on_click(cx.listener(
                move |this, _, _, cx| {
                    if let View::Editing(editing) = &mut this.view {
                        toggle(&mut editing.guilds, id);
                        cx.notify();
                    }
                },
            ))
        });
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(div().font_weight(FontWeight::SEMIBOLD).child("Gilde(s)"))
            .children(guilds)
            .when(self.staff.guilds.is_empty(), |list| {
                list.child(muted(
                    "Er zijn nog geen gildes. Voeg ze eerst toe bij Beheer › Gildes.",
                ))
            })
    }
}

/// Puts it in, or takes it out.
fn toggle<T: Eq + std::hash::Hash>(set: &mut HashSet<T>, item: T) {
    if !set.remove(&item) {
        set.insert(item);
    }
}

fn is_other_too(member: &StaffMember, role: Role) -> bool {
    match role {
        Role::Coach => member.is_guild_master,
        Role::GuildMaster => member.is_coach,
    }
}

impl Render for StaffPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match &self.view {
            View::Cards => self.overview(cx),
            View::Adding => self.ways(cx),
            View::Choosing { search, chosen } => self.choosing(search, chosen, cx),
            View::Typing { field, names } => self.typing(field, names, cx),
            View::Editing(editing) => self.form(editing, cx),
        };
        div()
            .id("staff")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(32.))
            .py(px(24.))
            .flex()
            .flex_col()
            .gap(px(20.))
            .children(self.note.clone().map(note_line))
            .children(self.problem.clone().map(problem_line))
            .child(content)
    }
}

fn warning(text: impl Into<SharedString>) -> Div {
    muted(text).text_color(theme::attention())
}

fn empty_card(title: &'static str, hint: &'static str) -> Div {
    card()
        .debug_selector(|| "nothing".into())
        .p(px(28.))
        .flex()
        .flex_col()
        .items_start()
        .gap(px(12.))
        .child(heading(title))
        .child(muted(hint))
}
