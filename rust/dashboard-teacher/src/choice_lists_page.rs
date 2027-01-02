//! Beheer › Keuzelijsten: the choices of Invulling, Rol, Tribe and the own choice columns
//! (spec 024, L1-L5; spec 049, F1; spec 072, F1; spec 027).

use std::collections::HashMap;
use std::sync::Arc;

use domain::{
    ChoiceList, ChoiceListKind, ColumnStore, Direction, ListedChoice, StoreError, choice_counts,
};
use gpui::prelude::*;
use gpui::{
    Context, Div, Entity, EventEmitter, KeyDownEvent, Point, ScrollHandle, SharedString, Stateful,
    Window, div, px,
};
use ui::{Emphasis, TextField, button};

use crate::parts::{
    ListChanged, card, confirmation, counted, counts_bar, heading, labelled, line_button,
    list_line, move_button, muted, note_line, problem_line, students_text,
};

struct Fields {
    code: Entity<TextField>,
    description: Entity<TextField>,
}

/// Changing one choice.
struct Form {
    list: ChoiceListKind,
    id: i64,
    fields: Fields,
}

enum Message {
    Note(SharedString),
    Problem(SharedString),
}

pub struct ChoiceListsPage {
    store: Arc<dyn ColumnStore>,
    lists: Vec<ChoiceList>,
    /// For a new choice, by the id of the list.
    adding: HashMap<i64, Fields>,
    /// None shows the lists.
    form: Option<Form>,
    /// The choice that is deleted after one more click.
    deleting: Option<i64>,
    /// At the list it is about.
    message: Option<(ChoiceListKind, Message)>,
    could_not_read: bool,
    scroll: ScrollHandle,
}

impl EventEmitter<ListChanged> for ChoiceListsPage {}

impl ChoiceListsPage {
    pub fn new(store: Arc<dyn ColumnStore>) -> Self {
        Self {
            store,
            lists: Vec::new(),
            adding: HashMap::new(),
            form: None,
            deleting: None,
            message: None,
            could_not_read: false,
            scroll: ScrollHandle::new(),
        }
    }

    /// With this list in sight, or from the top.
    pub fn open(&mut self, list: Option<ChoiceListKind>, cx: &mut Context<Self>) {
        self.show_lists(cx);
        self.adding.clear();
        self.add_fields(cx);
        let mut lists = self.lists.iter();
        let place = list.and_then(|kind| lists.position(|list| list.kind == kind));
        match place {
            // The counts are above the lists.
            Some(place) => self.scroll.scroll_to_top_of_item(place + 1),
            None => self.scroll.set_offset(Point::default()),
        }
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let lists = self.store.choice_lists();
        self.could_not_read = lists.is_err();
        if let Ok(lists) = lists {
            self.lists = lists;
        }
        self.add_fields(cx);
        cx.notify();
    }

    fn add_fields(&mut self, cx: &mut Context<Self>) {
        for list in &self.lists {
            self.adding.entry(list.id).or_insert_with(|| Fields {
                code: cx.new(|cx| TextField::new(format!("code voor {}", list.name), cx)),
                description: cx.new(|cx| TextField::new("omschrijving, niet verplicht", cx)),
            });
        }
    }

    pub fn subpage(&self) -> Option<&'static str> {
        self.form.as_ref().map(|_| "Keuze bewerken")
    }

    fn show_lists(&mut self, cx: &mut Context<Self>) {
        self.form = None;
        self.deleting = None;
        self.message = None;
        self.reload(cx);
    }

    /// Whether it worked. The page stays where it was.
    fn changed(
        &mut self,
        list: ChoiceListKind,
        result: Result<(), StoreError>,
        cx: &mut Context<Self>,
    ) -> bool {
        let is_saved = result.is_ok();
        if is_saved {
            self.show_lists(cx);
            cx.emit(ListChanged);
        } else {
            self.problem(list, "De wijziging kon niet worden bewaard.", cx);
        }
        is_saved
    }

    fn problem(
        &mut self,
        list: ChoiceListKind,
        problem: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        self.message = Some((list, Message::Problem(problem.into())));
        cx.notify();
    }

    fn find(&self, kind: ChoiceListKind) -> Option<&ChoiceList> {
        self.lists.iter().find(|list| list.kind == kind)
    }

    fn add(&mut self, kind: ChoiceListKind, cx: &mut Context<Self>) {
        let Some(list) = self.find(kind) else {
            return;
        };
        let id = list.id;
        let Some(fields) = self.adding.get(&id) else {
            return;
        };
        let (code, description) = (fields.code.clone(), fields.description.clone());
        match list.check(None, code.read(cx).text(), description.read(cx).text()) {
            Ok((new, text)) => {
                let added = self.store.add_choice(id, &new, &text);
                if self.changed(kind, added, cx) {
                    code.update(cx, TextField::clear);
                    description.update(cx, TextField::clear);
                }
            }
            Err(problem) => self.problem(kind, problem, cx),
        }
    }

    /// Spec 024, L5.
    fn add_standard(&mut self, kind: ChoiceListKind, cx: &mut Context<Self>) {
        let Some(list) = self.find(kind) else {
            return;
        };
        let (id, missing) = (list.id, list.missing_standard());
        let mut missing_ones = missing.iter();
        let added = missing_ones
            .try_for_each(|(code, description)| self.store.add_choice(id, code, description));
        if self.changed(kind, added, cx) {
            let note = match missing.len() {
                0 => "Alle Open-ICT-keuzes stonden er al.".into(),
                count => format!("{} toegevoegd.", counted(count, "keuze", "keuzes")),
            };
            self.message = Some((kind, Message::Note(note.into())));
        }
    }

    fn edit(&mut self, list: ChoiceListKind, listed: &ListedChoice, cx: &mut Context<Self>) {
        let mut field = |hint: &'static str, text: &str| {
            let text = text.to_string();
            cx.new(|cx| {
                let mut field = TextField::new(hint, cx);
                field.set_text(text, cx);
                field
            })
        };
        let choice = &listed.choice;
        let fields = Fields {
            code: field("kort, staat in de tabel", &choice.code),
            description: field("staat in de filters", &choice.description),
        };
        self.message = None;
        self.form = Some(Form {
            list,
            id: choice.id,
            fields,
        });
        cx.notify();
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let Some(form) = &self.form else {
            return;
        };
        let (kind, id, fields) = (form.list, form.id, &form.fields);
        let Some(list) = self.find(kind) else {
            return self.show_lists(cx);
        };
        let (code, description) = (&fields.code.read(cx), &fields.description.read(cx));
        match list.check(Some(id), code.text(), description.text()) {
            Ok((code, description)) => {
                let changed = self.store.change_choice(id, &code, &description);
                self.changed(kind, changed, cx);
            }
            Err(problem) => self.problem(kind, problem, cx),
        }
    }

    fn message_at(&self, list: ChoiceListKind) -> Option<Div> {
        let (_, message) = self.message.as_ref().filter(|(at, _)| *at == list)?;
        Some(match message {
            Message::Note(note) => note_line(note.clone()),
            Message::Problem(problem) => problem_line(problem.clone()),
        })
    }

    fn list(&self, list: &ChoiceList, cx: &mut Context<Self>) -> Stateful<Div> {
        let kind = list.kind;
        let standard = (!kind.standard().is_empty()).then(|| {
            line_button("Open-ICT-standaard toevoegen", &list.name)
                .on_click(cx.listener(move |this, _, _, cx| this.add_standard(kind, cx)))
        });
        let of_column = matches!(kind, ChoiceListKind::Column(_));
        let head = div()
            .pb(px(12.))
            .flex()
            .items_center()
            .gap(px(12.))
            .child(heading(list.name.clone()).flex_1())
            .children(standard)
            .when(of_column, |head| {
                head.child(muted("Keuzelijst van een eigen kolom"))
            });
        let count = list.choices.len();
        let lines = list.choices.iter().enumerate();
        let lines = lines.map(|(place, listed)| self.line(list, listed, place, count, cx));
        let lines: Vec<_> = lines.collect();
        let selector = format!("lijst {}", list.name);
        card()
            // The lists have buttons with the same names.
            .id(("list", list.id as usize))
            .debug_selector(|| selector)
            .flex_none()
            .p(px(20.))
            .child(head)
            .when(lines.is_empty(), |card| {
                card.child(muted("Nog geen keuzes."))
            })
            .children(lines)
            .children(self.message_at(kind))
            .children(self.add_line(list, cx))
    }

    fn line(
        &self,
        list: &ChoiceList,
        listed: &ListedChoice,
        place: usize,
        count: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (kind, choice) = (list.kind, &listed.choice);
        let id = choice.id;
        let step = |direction, is_possible, cx: &mut Context<Self>| {
            move_button(direction, &choice.code, is_possible).on_click(cx.listener(
                move |this, _, _, cx| {
                    let moved = this.store.move_choice(id, direction);
                    this.changed(kind, moved, cx);
                },
            ))
        };
        let current = listed.clone();
        let edit = line_button("Bewerken", &choice.code)
            .on_click(cx.listener(move |this, _, _, cx| this.edit(kind, &current, cx)));
        let delete = line_button("Verwijderen", &choice.code).on_click(cx.listener(
            move |this, _, _, cx| {
                this.deleting = Some(id);
                cx.notify();
            },
        ));
        let description = match choice.description.as_str() {
            "" => "–".to_string(),
            description => description.into(),
        };
        let line = list_line(&choice.code)
            .child(div().flex_1().min_w_0().child(description))
            .child(
                div()
                    .w(px(110.))
                    .flex_none()
                    .child(students_text(listed.students)),
            )
            .child(step(Direction::Up, place > 0, cx))
            .child(step(Direction::Down, place + 1 < count, cx))
            .child(edit)
            .child(delete);
        div()
            .id(("choice", id as usize))
            .child(line)
            .children(self.confirmation(list, listed, cx))
    }

    /// Spec 024, L4.
    fn confirmation(
        &self,
        list: &ChoiceList,
        listed: &ListedChoice,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let (kind, id) = (list.kind, listed.choice.id);
        if self.deleting != Some(id) {
            return None;
        }
        let consequence = match listed.students {
            0 => "Geen enkele student heeft deze keuze.".into(),
            1 => "1 student heeft deze keuze; de waarde wordt leeg.".into(),
            count => format!("{count} studenten hebben deze keuze; hun waarde wordt leeg."),
        };
        let cancel =
            button("Niet verwijderen", Emphasis::Plain).on_click(cx.listener(|this, _, _, cx| {
                this.deleting = None;
                cx.notify();
            }));
        let delete = button("Definitief verwijderen", Emphasis::Caution).on_click(cx.listener(
            move |this, _, _, cx| {
                let deleted = this.store.delete_choice(id);
                this.changed(kind, deleted, cx);
            },
        ));
        let title = format!("{} verwijderen uit {}?", listed.choice.code, list.name);
        let question = confirmation(title, consequence, cancel, delete);
        Some(div().pb(px(12.)).child(question))
    }

    fn add_line(&self, list: &ChoiceList, cx: &mut Context<Self>) -> Option<Div> {
        let (kind, fields) = (list.kind, self.adding.get(&list.id)?);
        let add = line_button("+ Toevoegen", &list.name)
            .flex_none()
            .on_click(cx.listener(move |this, _, _, cx| this.add(kind, cx)));
        let on_enter = cx.listener(move |this, event: &KeyDownEvent, _, cx| {
            if event.keystroke.key == "enter" {
                this.add(kind, cx);
                cx.stop_propagation();
            }
        });
        Some(
            div()
                .pt(px(12.))
                .mt(px(4.))
                .border_t_1()
                .border_color(ui::theme::border())
                .flex()
                .items_center()
                .gap(px(10.))
                .on_key_down(on_enter)
                .child(div().w(px(250.)).flex_none().child(fields.code.clone()))
                .child(div().flex_1().min_w_0().child(fields.description.clone()))
                .child(add),
        )
    }

    fn form(&self, form: &Form, cx: &mut Context<Self>) -> Div {
        let cancel = button("Annuleren", Emphasis::Plain)
            .on_click(cx.listener(|this, _, _, cx| this.show_lists(cx)));
        let save = button("Opslaan", Emphasis::Primary)
            .on_click(cx.listener(|this, _, _, cx| this.save(cx)));
        card()
            .max_w(px(640.))
            .p(px(28.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .children(self.message_at(form.list))
            .child(labelled("Code", form.fields.code.clone()))
            .child(labelled(
                "Omschrijving (niet verplicht)",
                form.fields.description.clone(),
            ))
            .child(div().flex().gap(px(8.)).child(cancel).child(save))
    }
}

impl Render for ChoiceListsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = div()
            .size_full()
            .px(px(32.))
            .py(px(24.))
            .flex()
            .flex_col()
            .gap(px(20.));
        if let Some(form) = &self.form {
            // Not in the part that scrolls, so that the lists stay where they were.
            return page.child(self.form(form, cx)).into_any_element();
        }
        let lists: Vec<_> = self.lists.iter().map(|list| self.list(list, cx)).collect();
        let problem = self
            .could_not_read
            .then(|| problem_line("De gegevens konden niet worden gelezen.".into()));
        page.id("choice-lists")
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(counts_bar(choice_counts(&self.lists)).children(problem))
            .children(lists)
            .into_any_element()
    }
}
