//! Beheer › Studenten: the student list, the form for one student and adding students (specs 004,
//! 010, 011, 015 and 017).

mod choosing;
mod form;

use local_repository::Database;
use std::sync::Arc;
use std::time::{Duration, Instant};

use domain::{
    FetchError, Fetched, PortflowStudents, SharedStudent, ShownNames, StoreError,
    StudentDetailsStore, StudentTable, Token, sure_match,
};
use gpui::prelude::*;
use gpui::{
    Context, Div, Entity, EventEmitter, Point, ScrollHandle, SharedString, Task, Window, div, px,
};
use login::Connection;
use ui::{Emphasis, button};

use crate::parts::{ListChanged, confirmation, note_line, problem_line};
use crate::student_table::{TableEvent, TableView};
use choosing::Choosing;
use form::Form;

/// After this long the shared portfolios are fetched again for the form.
const KEEPS: Duration = Duration::from_secs(5 * 60);

enum View {
    List,
    /// The ways to add students (spec 004, F3).
    Ways,
    Choosing(Choosing),
    Form(Box<Form>),
}

/// The students who share a portfolio with the user.
enum Shared {
    NotConnected,
    Loading,
    Unreachable,
    There(Vec<SharedStudent>),
}

pub struct StudentsPage {
    store: Arc<dyn StudentDetailsStore>,
    table: Entity<TableView>,
    view: View,
    portflow: Arc<dyn PortflowStudents>,
    names: Arc<dyn ShownNames>,
    connection: Connection,
    shared: Shared,
    /// When and with which token.
    shared_since: Option<(Instant, Token)>,
    /// The user has to say once more that the student has to be hidden.
    is_hiding: bool,
    note: Option<SharedString>,
    problem: Option<SharedString>,
    scroll: ScrollHandle,
}

impl EventEmitter<ListChanged> for StudentsPage {}

impl StudentsPage {
    pub fn new(
        store: Arc<Database>,
        portflow: Arc<dyn PortflowStudents>,
        connection: Connection,
        cx: &mut Context<Self>,
    ) -> Self {
        let table = cx.new(|cx| TableView::new(StudentTable::List, store.clone(), cx));
        cx.subscribe(&table, |this, _, event: &TableEvent, cx| match event {
            TableEvent::Changed => {
                this.note = None;
                cx.emit(ListChanged);
                cx.notify();
            }
            TableEvent::Add => this.add(cx),
            TableEvent::Edit(id) => this.edit(*id, cx),
            // For the window, which knows the other pages.
            TableEvent::Open(_)
            | TableEvent::OpenEvaluation(_)
            | TableEvent::Read(_)
            | TableEvent::Settings(_)
            | TableEvent::Manage(_) => {}
        })
        .detach();
        cx.observe(&table, |_, _, cx| cx.notify()).detach();
        Self {
            names: store.clone(),
            store,
            table,
            view: View::List,
            portflow,
            connection,
            shared: Shared::NotConnected,
            shared_since: None,
            is_hiding: false,
            note: None,
            problem: None,
            scroll: ScrollHandle::new(),
        }
    }

    pub fn table(&self) -> &Entity<TableView> {
        &self.table
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.table.update(cx, TableView::reload);
        if let View::Choosing(choosing) = &mut self.view
            && let Ok(choices) = self.store.student_choices()
        {
            choosing.students = choices.students;
        }
        // The user logged in while this page was waiting for it (spec 004, F5).
        let is_waiting = matches!(self.view, View::Choosing(_) | View::Form(_))
            && matches!(self.shared, Shared::NotConnected);
        if is_waiting {
            self.load_shared(false, cx);
        }
        cx.notify();
    }

    /// Fetches who shares a portfolio, unless that is known already. `afresh` always does.
    fn load_shared(&mut self, afresh: bool, cx: &mut Context<Self>) {
        cx.notify();
        let Some(token) = self.connection.token() else {
            self.shared = Shared::NotConnected;
            return;
        };
        let is_known = matches!(self.shared, Shared::There(_))
            && self
                .shared_since
                .as_ref()
                .is_some_and(|(since, with)| since.elapsed() < KEEPS && *with == token);
        if matches!(self.shared, Shared::Loading) || (is_known && !afresh) {
            return;
        }
        self.shared = Shared::Loading;
        let since = Some((Instant::now(), token.clone()));
        let fetched = self.fetch_shared(token, cx);
        cx.spawn(async move |this, cx| {
            let fetched = fetched.await;
            let _ = this.update(cx, |this, cx| {
                this.shared = match fetched {
                    Ok(shared) => Shared::There(shared),
                    Err(FetchError::Unauthorized) => Shared::NotConnected,
                    Err(_) => Shared::Unreachable,
                };
                this.shared_since = since;
                if matches!(this.shared, Shared::NotConnected) {
                    this.connection.mark_unauthorized();
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn fetch_shared(
        &self,
        token: Token,
        cx: &mut Context<Self>,
    ) -> Task<Fetched<Vec<SharedStudent>>> {
        let portflow = self.portflow.clone();
        let names = self.names.clone();
        cx.background_spawn(async move {
            let mut shared = portflow.shared_students(&token)?;
            for student in &mut shared {
                student.name = names.shown(&student.name);
            }
            Ok(shared)
        })
    }

    /// The list, without a message of an earlier visit.
    pub fn open(&mut self, cx: &mut Context<Self>) {
        self.show(View::List, cx);
        self.reload(cx);
    }

    /// The ways to add students (spec 004, F2, F3).
    pub fn add(&mut self, cx: &mut Context<Self>) {
        self.show(View::Ways, cx);
    }

    fn add_by_hand(&mut self, cx: &mut Context<Self>) {
        let form = Form::new(&*self.store, cx);
        self.show_form(form.map(Some), cx);
    }

    pub fn edit(&mut self, id: i64, cx: &mut Context<Self>) {
        let form = Form::edit(id, &*self.store, cx);
        self.show_form(form, cx);
        self.load_shared(false, cx);
    }

    pub fn subpage(&self) -> Option<&'static str> {
        match &self.view {
            View::List => None,
            View::Ways => Some("Studenten toevoegen"),
            View::Choosing(_) => Some("Uit Portflow kiezen"),
            View::Form(form) if form.is_new() => Some("Student toevoegen"),
            View::Form(_) => Some("Student bewerken"),
        }
    }

    fn form_mut(&mut self) -> Option<&mut Form> {
        match &mut self.view {
            View::Form(form) => Some(form),
            _ => None,
        }
    }

    fn show_form(&mut self, form: Result<Option<Form>, StoreError>, cx: &mut Context<Self>) {
        match form {
            Ok(Some(form)) => self.show(View::Form(Box::new(form)), cx),
            Ok(None) => self.problem = Some("Deze student bestaat niet meer.".into()),
            Err(_) => self.problem = Some("De gegevens konden niet worden gelezen.".into()),
        }
        cx.notify();
    }

    fn show(&mut self, view: View, cx: &mut Context<Self>) {
        self.view = view;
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
        let View::Form(form) = &mut self.view else {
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
        let link = match form.changed_link(&self.shared) {
            Ok(link) => link,
            Err(problem) => return self.failed(problem, cx),
        };
        let saved = self.store.save_student(id, &details).and_then(|id| {
            if let Some(shared) = &link {
                self.store.set_link(id, shared.as_ref())?;
            }
            Ok(id)
        });
        match saved {
            Ok(new) if id.is_none() => self.link_new(new, &details.name, cx),
            Ok(_) => {
                let mut note = format!("Gegevens van {} opgeslagen.", details.name);
                if let Some(Some(_)) = link {
                    note += " Klik op Verversen om de evaluaties op te halen.";
                }
                self.done(note, cx);
            }
            Err(_) => self.failed("De wijziging kon niet worden bewaard.", cx),
        }
    }

    /// Links a new student to Portflow right away, when there is a connection (spec 017, F4).
    fn link_new(&mut self, id: i64, name: &str, cx: &mut Context<Self>) {
        let note = |text: &str| format!("{name} toegevoegd. {text}");
        let later = note("Klik op Verversen om de student aan Portflow te koppelen.");
        let Some(token) = self.connection.token() else {
            return self.done(later, cx);
        };
        let busy = note("De student wordt gekoppeld aan Portflow…");
        let linked =
            note("Gekoppeld aan Portflow. Klik op Verversen om de evaluaties op te halen.");
        let unknown = note("Niet gevonden in je gedeelde portfolio's.");
        self.done(busy.clone(), cx);
        let fetched = self.fetch_shared(token, cx);
        cx.spawn(async move |this, cx| {
            let fetched = fetched.await;
            let _ = this.update(cx, |this, cx| {
                if fetched == Err(FetchError::Unauthorized) {
                    this.connection.mark_unauthorized();
                }
                let text = match fetched.map(|shared| this.link_sure(id, &shared)) {
                    Ok(Ok(true)) => linked,
                    Ok(Ok(false)) => unknown,
                    Ok(Err(_)) | Err(_) => later,
                };
                // Unless the user went on with something else.
                if this.note.as_ref().is_some_and(|note| *note == busy) {
                    this.note = Some(text.into());
                }
                this.reload(cx);
                cx.emit(ListChanged);
            });
        })
        .detach();
    }

    fn link_sure(&self, id: i64, shared: &[SharedStudent]) -> Result<bool, StoreError> {
        let students = self.store.student_choices()?.students;
        let Some(shared) = sure_match(id, shared, &students) else {
            return Ok(false);
        };
        self.store.set_link(id, Some(shared))?;
        Ok(true)
    }

    /// Spec 011, F6.
    fn set_hidden(&mut self, is_hidden: bool, cx: &mut Context<Self>) {
        let Some((id, name)) = self.form_mut().and_then(|form| form.student()) else {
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
        let content = match &self.view {
            View::List => None,
            View::Ways => Some(self.ways(cx)),
            View::Choosing(choosing) => Some(self.choosing(choosing, cx)),
            View::Form(form) => Some(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(20.))
                    .children(self.hiding(form, cx))
                    .child(form.fields(&self.shared, cx)),
            ),
        };
        if let Some(content) = content {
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
                .child(content)
                .into_any_element();
        }
        // The table has a margin of its own.
        let has_message = note.is_some() || problem.is_some();
        let above = has_message.then(|| {
            div()
                .flex_none()
                .px(px(32.))
                .pt(px(24.))
                .flex()
                .flex_col()
                .gap(px(12.))
                .children(note)
                .children(problem)
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .children(above)
            .child(div().flex_1().min_h_0().child(self.table.clone()))
            .into_any_element()
    }
}
