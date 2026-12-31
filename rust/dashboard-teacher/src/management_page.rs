//! The pages Semesters, Gildes and Projecten (specs 009, 012, 018 and 027).

mod cards;
mod form;

use std::sync::Arc;

use domain::{Count, ListItem, ListKind, Lists, ManagementStore, StoreError, open_ict};
use gpui::prelude::*;
use gpui::{
    Context, Div, EventEmitter, FontWeight, Point, ScrollHandle, SharedString, Window, div, px,
};
use ui::{Emphasis, button, theme};

use form::Form;

/// The words of a page.
struct Texts {
    title: &'static str,
    one: &'static str,
    many: &'static str,
    add: &'static str,
    add_title: &'static str,
    edit_title: &'static str,
    nothing: &'static str,
    nothing_hint: &'static str,
    by_hand: &'static str,
    by_hand_hint: &'static str,
    /// Also the button, which is why the title is not a sentence.
    make: &'static str,
    open_ict: &'static str,
}

const SEMESTERS: Texts = Texts {
    title: "Semesters",
    one: "semester",
    many: "semesters",
    add: "+ Semester toevoegen",
    add_title: "Semester toevoegen",
    edit_title: "Semester bewerken",
    nothing: "Nog geen semesters.",
    nothing_hint: "Voeg de 8 semesters van Open-ICT in één keer toe, of maak er zelf een. \
                   Het semester van je studenten blijft gewoon staan.",
    by_hand: "Zelf een semester aanmaken",
    by_hand_hint: "Vul het semesternummer in en, als je wilt, de Osiris-code en de eisen uit het \
                   toetsprogramma.",
    make: "Semester aanmaken",
    open_ict: "Open-ICT-semesters toevoegen",
};

const GUILDS: Texts = Texts {
    title: "Gildes",
    one: "gilde",
    many: "gildes",
    add: "+ Gilde toevoegen",
    add_title: "Gilde toevoegen",
    edit_title: "Gilde bewerken",
    nothing: "Nog geen gildes.",
    nothing_hint: "Elk gilde hoort bij één beroepsrol. Voeg de gildes van Open-ICT in één keer \
                   toe, of maak er zelf een.",
    by_hand: "Zelf een gilde aanmaken",
    by_hand_hint: "Kies een code, een naam, de beroepsrol en een kleur.",
    make: "Gilde aanmaken",
    open_ict: "Open-ICT-gildes toevoegen",
};

const SQUADS: Texts = Texts {
    title: "Projecten",
    one: "project",
    many: "projecten",
    add: "+ Project toevoegen",
    add_title: "Project toevoegen",
    edit_title: "Project bewerken",
    nothing: "Nog geen projecten.",
    nothing_hint: "Voeg de Open-ICT-projecten van september 2026 in één keer toe, of maak er zelf \
                   een.",
    by_hand: "Handmatig toevoegen",
    by_hand_hint: "Vul een nummer, de naam en de opdrachtgever in.",
    make: "Project aanmaken",
    open_ict: "Open-ICT-projecten (sept 2026) toevoegen",
};

fn texts(kind: ListKind) -> &'static Texts {
    match kind {
        ListKind::Semesters => &SEMESTERS,
        ListKind::Guilds => &GUILDS,
        ListKind::Squads => &SQUADS,
    }
}

pub fn title(kind: ListKind) -> &'static str {
    texts(kind).title
}

/// "1 student", "2 studenten"
fn counted(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

/// Something changed that the overview shows too.
pub struct ListChanged;

enum View {
    Cards,
    /// The choice between one by hand and the list of Open-ICT.
    Adding,
    Form(Form),
}

pub struct ManagementPage {
    store: Arc<dyn ManagementStore>,
    kind: ListKind,
    lists: Lists,
    view: View,
    /// The item that is deleted after one more click.
    deleting: Option<i64>,
    note: Option<SharedString>,
    problem: Option<SharedString>,
    scroll: ScrollHandle,
}

impl EventEmitter<ListChanged> for ManagementPage {}

impl ManagementPage {
    pub fn new(store: Arc<dyn ManagementStore>, cx: &mut Context<Self>) -> Self {
        let mut page = Self {
            store,
            kind: ListKind::Semesters,
            lists: Lists::default(),
            view: View::Cards,
            deleting: None,
            note: None,
            problem: None,
            scroll: ScrollHandle::new(),
        };
        page.reload(cx);
        page
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        match self.store.lists() {
            Ok(lists) => self.lists = lists,
            Err(_) => self.problem = Some("De gegevens konden niet worden gelezen.".into()),
        }
        cx.notify();
    }

    pub fn open(&mut self, kind: ListKind, cx: &mut Context<Self>) {
        self.kind = kind;
        self.show(View::Cards, cx);
    }

    /// What is open on this page: "Gilde bewerken".
    pub fn subpage(&self) -> Option<&'static str> {
        let texts = texts(self.kind);
        match &self.view {
            View::Cards => None,
            View::Adding => Some(texts.add_title),
            View::Form(form) if form.is_new() => Some(texts.make),
            View::Form(_) => Some(texts.edit_title),
        }
    }

    fn show(&mut self, view: View, cx: &mut Context<Self>) {
        self.view = view;
        self.deleting = None;
        self.note = None;
        self.problem = None;
        // What is new is at the top.
        self.scroll.set_offset(Point::default());
        self.reload(cx);
    }

    /// Back to the cards when it worked.
    fn changed(
        &mut self,
        result: Result<Option<SharedString>, StoreError>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(note) => {
                self.show(View::Cards, cx);
                self.note = note;
                cx.emit(ListChanged);
            }
            Err(_) => {
                self.problem = Some("De wijziging kon niet worden bewaard.".into());
                cx.notify();
            }
        }
    }

    fn add_open_ict(&mut self, cx: &mut Context<Self>) {
        let Texts { one, many, .. } = texts(self.kind);
        let added = self.store.add_missing(&open_ict(self.kind));
        let note = added.map(|added| match added {
            0 => Some(format!("Geen {many} toegevoegd: ze stonden er al.").into()),
            _ => Some(format!("{} toegevoegd.", counted(added, one, many)).into()),
        });
        self.changed(note, cx);
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let View::Form(form) = &mut self.view else {
            return;
        };
        match form.checked(&self.lists, cx) {
            Ok(item) => {
                let saved = self.store.save_item(form.id(), &item);
                self.changed(saved.map(|()| None), cx);
            }
            Err(problem) => {
                self.problem = Some(problem.into());
                cx.notify();
            }
        }
    }

    fn delete(&mut self, id: i64, cx: &mut Context<Self>) {
        let deleted = self.store.delete_item(self.kind, id);
        self.changed(deleted.map(|()| None), cx);
    }

    fn open_form(&mut self, id: Option<i64>, cx: &mut Context<Self>) {
        let item = id.and_then(|id| self.lists.find(self.kind, id));
        let form = match (id, item) {
            (Some(id), Some(item)) => Form::edit(id, &item, cx),
            // It is gone in the meantime.
            (Some(_), None) => return self.show(View::Cards, cx),
            (None, _) => Form::new(self.kind, cx),
        };
        self.show(View::Form(form), cx);
    }

    fn add_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        button(texts(self.kind).add, Emphasis::Primary)
            .on_click(cx.listener(|this, _, _, cx| this.show(View::Adding, cx)))
    }

    /// Spec 027: the counts, with the button at the right.
    fn bar(&self, cx: &mut Context<Self>) -> Div {
        let counts = self.lists.counts(self.kind).map(shown_count);
        card()
            .px(px(20.))
            .py(px(14.))
            .flex()
            .items_center()
            .gap(px(28.))
            .children(counts)
            .child(div().flex_1())
            .child(self.add_button(cx))
    }

    fn nothing(&self, cx: &mut Context<Self>) -> Div {
        let texts = texts(self.kind);
        card()
            .debug_selector(|| "nothing".into())
            .p(px(28.))
            .flex()
            .flex_col()
            .items_start()
            .gap(px(12.))
            .child(heading(texts.nothing))
            .child(muted(texts.nothing_hint))
            .child(self.add_button(cx))
    }

    fn adding(&self, cx: &mut Context<Self>) -> Div {
        let texts = texts(self.kind);
        let preset = open_ict(self.kind);
        let all: Vec<String> = preset.iter().map(|item| self.preset_name(item)).collect();
        let hint = format!(
            "Voegt in één keer {} toe: {}. Wat er al is, wordt overgeslagen.",
            counted(preset.len(), texts.one, texts.many),
            all.join(", ")
        );
        let way = |title: &'static str, hint: SharedString| {
            card()
                .w(px(400.))
                .p(px(28.))
                .flex()
                .flex_col()
                .items_start()
                .gap(px(12.))
                .child(heading(title))
                .child(muted(hint))
                .child(div().flex_1())
        };
        let by_hand = button(texts.make, Emphasis::Primary)
            .on_click(cx.listener(|this, _, _, cx| this.open_form(None, cx)));
        let preset = button(texts.open_ict, Emphasis::Primary)
            .on_click(cx.listener(|this, _, _, cx| this.add_open_ict(cx)));
        let back = button("Annuleren", Emphasis::Plain)
            .on_click(cx.listener(|this, _, _, cx| this.show(View::Cards, cx)));
        let ways = div()
            .flex()
            .flex_wrap()
            .gap(px(20.))
            .child(way(texts.by_hand, texts.by_hand_hint.into()).child(by_hand))
            .child(way(texts.open_ict, hint.into()).child(preset));
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(20.))
            .child(ways)
            .child(back)
    }

    fn preset_name(&self, item: &ListItem) -> String {
        match item {
            ListItem::Semester(semester) => semester.number.to_string(),
            ListItem::Guild(guild) => format!("{} ({})", guild.code, guild.name),
            ListItem::Squad(squad) => squad.full_name(),
        }
    }
}

fn card() -> Div {
    div()
        .rounded(px(12.))
        .border_1()
        .border_color(theme::border())
        .bg(theme::card())
}

fn heading(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(17.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

fn muted(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(14.))
        .text_color(theme::text_muted())
        .child(text.into())
}

/// "**8** semesters, waarvan **3** actief"
fn shown_count(count: Count) -> Div {
    let number = |value: usize| {
        div()
            .font_weight(FontWeight::SEMIBOLD)
            .child(value.to_string())
    };
    let value = number(count.value).when(count.needs_attention, |value| {
        value.text_color(theme::attention())
    });
    let label = match count.active {
        Some(_) => format!("{}, waarvan", count.label),
        None => count.label.into(),
    };
    div()
        .flex()
        .gap(px(5.))
        .child(value)
        .child(label)
        .children(count.active.map(number))
        .when(count.active.is_some(), |shown| shown.child("actief"))
}

impl Render for ManagementPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match &self.view {
            View::Cards => {
                let top = if self.lists.is_empty(self.kind) {
                    self.nothing(cx)
                } else {
                    self.bar(cx)
                };
                div()
                    .flex()
                    .flex_col()
                    .gap(px(20.))
                    .children(self.confirmation(cx))
                    .child(top)
                    .child(self.cards(cx))
            }
            View::Adding => self.adding(cx),
            View::Form(form) => form.drawn(cx),
        };
        let note = self.note.clone().map(|note| {
            div()
                .debug_selector(|| "note".into())
                .px(px(16.))
                .py(px(10.))
                .rounded(px(8.))
                .bg(theme::chosen())
                .child(note)
        });
        let problem = self.problem.clone().map(|problem| {
            div()
                .debug_selector(|| "problem".into())
                .text_color(theme::accent())
                .child(problem)
        });
        div()
            .id("management")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(32.))
            .py(px(24.))
            .flex()
            .flex_col()
            .gap(px(20.))
            .children(note)
            .children(problem)
            .child(content)
    }
}
