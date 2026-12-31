//! Beheer › Studenten: the student list, and the form for one student (specs 010, 011, 017).

mod form;

use std::sync::Arc;

use domain::{StoreError, StudentDetailsStore, StudentTable};
use gpui::prelude::*;
use gpui::{
    Context, Div, Entity, EventEmitter, Point, ScrollHandle, SharedString, Window, div, px,
};
use ui::{Emphasis, button};

use crate::overview_page::{OverviewPage, TableEvent};
use crate::parts::{ListChanged, card, confirmation, note_line, problem_line, shown_count};
use form::Form;

pub struct StudentsPage {
    store: Arc<dyn StudentDetailsStore>,
    table: Entity<OverviewPage>,
    /// None shows the list.
    form: Option<Form>,
    /// The user has to say once more that the student has to be hidden.
    is_hiding: bool,
    note: Option<SharedString>,
    problem: Option<SharedString>,
    scroll: ScrollHandle,
}

impl EventEmitter<ListChanged> for StudentsPage {}

impl StudentsPage {
    pub fn new(store: Arc<dyn StudentDetailsStore>, cx: &mut Context<Self>) -> Self {
        let table = cx.new(|cx| OverviewPage::new(StudentTable::List, store.clone(), cx));
        cx.subscribe(&table, |this, _, event: &TableEvent, cx| match event {
            TableEvent::Changed => {
                this.note = None;
                cx.emit(ListChanged);
                cx.notify();
            }
            TableEvent::Add => this.add(cx),
            TableEvent::Edit(id) => this.edit(*id, cx),
            // For the window, which knows the other pages.
            TableEvent::Manage(_) => {}
        })
        .detach();
        cx.observe(&table, |_, _, cx| cx.notify()).detach();
        Self {
            store,
            table,
            form: None,
            is_hiding: false,
            note: None,
            problem: None,
            scroll: ScrollHandle::new(),
        }
    }

    pub fn table(&self) -> &Entity<OverviewPage> {
        &self.table
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.table.update(cx, OverviewPage::reload);
    }

    /// The list, without a message of an earlier visit.
    pub fn open(&mut self, cx: &mut Context<Self>) {
        self.show(None, cx);
        self.reload(cx);
    }

    pub fn add(&mut self, cx: &mut Context<Self>) {
        let form = Form::new(&*self.store, cx);
        self.show_form(form.map(Some), cx);
    }

    fn edit(&mut self, id: i64, cx: &mut Context<Self>) {
        let form = Form::edit(id, &*self.store, cx);
        self.show_form(form, cx);
    }

    pub fn subpage(&self) -> Option<&'static str> {
        let form = self.form.as_ref()?;
        Some(if form.is_new() {
            "Student toevoegen"
        } else {
            "Student bewerken"
        })
    }

    fn show_form(&mut self, form: Result<Option<Form>, StoreError>, cx: &mut Context<Self>) {
        match form {
            Ok(Some(form)) => self.show(Some(form), cx),
            Ok(None) => self.problem = Some("Deze student bestaat niet meer.".into()),
            Err(_) => self.problem = Some("De gegevens konden niet worden gelezen.".into()),
        }
        cx.notify();
    }

    fn show(&mut self, form: Option<Form>, cx: &mut Context<Self>) {
        self.form = form;
        self.is_hiding = false;
        self.note = None;
        self.problem = None;
        self.scroll.set_offset(Point::default());
        cx.notify();
    }

    /// Back to the list, which kept its filters (spec 011, F4).
    fn done(&mut self, note: String, cx: &mut Context<Self>) {
        self.open(cx);
        self.note = Some(note.into());
        cx.emit(ListChanged);
    }

    fn failed(&mut self, problem: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.problem = Some(problem.into());
        self.scroll.set_offset(Point::default());
        cx.notify();
    }

    /// Spec 011, F4, F5; spec 017, F3, F4.
    fn save(&mut self, cx: &mut Context<Self>) {
        let Some(form) = &mut self.form else {
            return;
        };
        let id = form.id();
        let details = match form.check(cx) {
            Ok(details) => details,
            Err(problem) => return self.failed(problem, cx),
        };
        if form.has_unanswered_duplicate(&details.name) {
            self.problem = None;
            self.scroll.set_offset(Point::default());
            return cx.notify();
        }
        match self.store.save_student(id, &details) {
            Ok(_) if id.is_none() => self.done(
                format!(
                    "{} toegevoegd. Klik op Verversen om de student aan Portflow te koppelen.",
                    details.name
                ),
                cx,
            ),
            Ok(_) => self.done(format!("Gegevens van {} opgeslagen.", details.name), cx),
            Err(_) => self.failed("De wijziging kon niet worden bewaard.", cx),
        }
    }

    /// Spec 011, F6.
    fn set_hidden(&mut self, is_hidden: bool, cx: &mut Context<Self>) {
        let Some((id, name)) = self.form.as_ref().and_then(Form::student) else {
            return;
        };
        let note = if is_hidden {
            format!("{name} is verborgen.")
        } else {
            format!("{name} is weer zichtbaar.")
        };
        match self.store.set_hidden(id, is_hidden) {
            Ok(()) => self.done(note, cx),
            Err(_) => self.failed("De wijziging kon niet worden bewaard.", cx),
        }
    }

    fn hiding(&self, form: &Form, cx: &mut Context<Self>) -> Option<Div> {
        let (_, name) = form.student().filter(|_| self.is_hiding)?;
        let cancel =
            button("Niet verbergen", Emphasis::Plain).on_click(cx.listener(|this, _, _, cx| {
                this.is_hiding = false;
                cx.notify();
            }));
        let hide = button("Verbergen", Emphasis::Primary)
            .on_click(cx.listener(|this, _, _, cx| this.set_hidden(true, cx)));
        let consequence = "De student verdwijnt uit het Overzicht en Verversen haalt de \
                           evaluaties niet meer op. De gegevens blijven bewaard; je haalt de \
                           student terug via Beheer › Studenten met \"Studenten die ik heb \
                           verborgen\".";
        let title = format!("{name} verbergen?");
        Some(confirmation(title, consequence.into(), cancel, hide))
    }
}

impl Render for StudentsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let note = self.note.clone().map(note_line);
        let problem = self.problem.clone().map(problem_line);
        if let Some(form) = &self.form {
            return div()
                .id("student-form")
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .px(px(32.))
                .py(px(24.))
                .flex()
                .flex_col()
                .gap(px(20.))
                .children(problem)
                .children(self.hiding(form, cx))
                .child(form.fields(cx))
                .into_any_element();
        }
        let counts = self.table.read(cx).counts().map(|counts| {
            card()
                .flex_none()
                .px(px(20.))
                .py(px(14.))
                .flex()
                .items_center()
                .gap(px(28.))
                .children(counts.map(shown_count))
        });
        let above = div()
            .flex_none()
            .px(px(32.))
            .pt(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .children(note)
            .children(problem)
            .children(counts);
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(above)
            .child(div().flex_1().min_h_0().child(self.table.clone()))
            .into_any_element()
    }
}
