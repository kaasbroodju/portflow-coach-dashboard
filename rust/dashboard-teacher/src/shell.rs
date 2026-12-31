//! The sidebar, the top bar and the page (spec 002, F5-F8; spec 003, F12; spec 005, F6-F8).

use std::time::Duration;

use domain::{ChoiceListKind, Column, ListKind, Role};
use gpui::prelude::*;
use gpui::{
    App, ClickEvent, Context, Div, Entity, FocusHandle, FontWeight, KeyBinding, KeyDownEvent,
    SharedString, Stateful, Window, actions, div, px,
};
use login::{Connection, State};
use sync::{Fetcher, Scope};
use ui::{FONT, Icon, Popover, icon, monospace, theme, tooltip};

use crate::Dashboard;
use crate::ai_parts::OpenAiSetup;
use crate::ai_settings::AiSettings;
use crate::ai_setup_page::{AiSetupPage, OpenEvaluations};
use crate::answer_form::DeskParts;
use crate::choice_lists_page::ChoiceListsPage;
use crate::columns_page::ColumnsPage;
use crate::connection_panel::{ConnectionPanel, TASKBAR, dot_colour};
use crate::evaluation_page::{EvaluationPage, OpenEvaluation};
use crate::evaluations_page::EvaluationsPage;
use crate::evidence_view::{EvidenceParts, LargeFile};
use crate::feedback_page::{FeedbackListPage, OpenFeedback};
use crate::feedback_request_page::{FeedbackRequestPage, FeedbackSent, ReadEvidence};
use crate::management_page::{self, ManagementPage};
use crate::my_assessments_page::{ChangePeriod, MyAssessmentsPage};
use crate::overview_page::OverviewPage;
use crate::parts::{ListChanged, OpenStudent, counted};
use crate::reading_panel::{Read, ReadingPanel};
use crate::review_sending::SendParts;
use crate::settings_page::{FeedbackSwitched, PeriodChanged, SettingsPage};
use crate::staff_page::{self, StaffPage};
use crate::student_page::{EditStudent, StudentPage};
use crate::student_table::{SettingsPlace, TableEvent, automatic_scope};
use crate::students_page::StudentsPage;

const TICK: Duration = Duration::from_secs(30);

actions!(dashboard, [Search]);

pub fn bind_keys(cx: &mut App) {
    let keys = if cfg!(target_os = "macos") {
        "cmd-k"
    } else {
        "ctrl-k"
    };
    cx.bind_keys([KeyBinding::new(keys, Search, None)]);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Overview,
    Evaluations,
    MyAssessments,
    /// One student, opened from the overview or from the evaluations.
    Student,
    /// One review request, opened from the evaluations or from the page of a student.
    Evaluation,
    Feedback,
    /// One feedback request to the user.
    FeedbackRequest,
    Students,
    Management(ListKind),
    Staff(Role),
    Columns,
    ChoiceLists,
    Settings,
    /// Opened from the settings or from an evaluation.
    AiSetup,
}

impl Page {
    /// Not in the menu: the top bar has the way back.
    fn is_opened_from_another(self) -> bool {
        matches!(
            self,
            Self::Student | Self::Evaluation | Self::FeedbackRequest | Self::AiSetup
        )
    }

    /// Under "Beheer", in this order.
    const MANAGEMENT: [Self; 8] = [
        Self::Students,
        Self::Management(ListKind::Semesters),
        Self::Management(ListKind::Guilds),
        Self::Staff(Role::GuildMaster),
        Self::Staff(Role::Coach),
        Self::Management(ListKind::Squads),
        Self::Columns,
        Self::ChoiceLists,
    ];

    fn title(self) -> &'static str {
        match self {
            Self::Overview => "Overzicht",
            Self::Evaluations => "Evaluaties",
            Self::MyAssessments => "Mijn beoordelingen",
            Self::Student => "Student",
            Self::Evaluation => "Evaluatie",
            Self::Feedback => "Feedback",
            Self::FeedbackRequest => "Feedbackverzoek",
            Self::Students => "Studenten",
            Self::Management(kind) => management_page::title(kind),
            Self::Staff(role) => staff_page::title(role),
            Self::Columns => "Kolommen",
            Self::ChoiceLists => "Keuzelijsten",
            Self::Settings => "Instellingen",
            Self::AiSetup => "AI-overzicht instellen",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::Overview => Icon::Home,
            Self::Evaluations => Icon::Clipboard,
            Self::MyAssessments => Icon::Sankey,
            Self::Evaluation => Icon::Clipboard,
            Self::Feedback | Self::FeedbackRequest => Icon::Message,
            Self::Student | Self::Students => Icon::Users,
            Self::Management(ListKind::Semesters) => Icon::Calendar,
            Self::Management(ListKind::Guilds) => Icon::Flag,
            Self::Management(ListKind::Squads) => Icon::Folder,
            Self::Staff(Role::Coach) => Icon::Coach,
            Self::Staff(Role::GuildMaster) => Icon::Guild,
            Self::Columns => Icon::Columns,
            Self::ChoiceLists => Icon::List,
            Self::Settings | Self::AiSetup => Icon::Sliders,
        }
    }
}

pub struct Shell {
    connection: Connection,
    fetcher: Fetcher,
    status: login::Status,
    fetching: sync::Status,
    page: Page,
    panel: Entity<ConnectionPanel>,
    overview: Entity<OverviewPage>,
    evaluations: Entity<EvaluationsPage>,
    my_assessments: Entity<MyAssessmentsPage>,
    student: Entity<StudentPage>,
    reading: Entity<ReadingPanel>,
    large: Entity<LargeFile>,
    evaluation: Entity<EvaluationPage>,
    feedback: Entity<FeedbackListPage>,
    feedback_request: Entity<FeedbackRequestPage>,
    /// The page from which the student or the request was opened.
    came_from: Page,
    /// The form was opened from the page of the student, and goes back to it.
    edits_shown_student: bool,
    students: Entity<StudentsPage>,
    management: Entity<ManagementPage>,
    staff: Entity<StaffPage>,
    columns: Entity<ColumnsPage>,
    choice_lists: Entity<ChoiceListsPage>,
    /// The pages under "Beheer" are in sight.
    is_management_open: bool,
    settings: Entity<SettingsPage>,
    ai_setup: Entity<AiSetupPage>,
    focus: FocusHandle,
    monospace: &'static str,
}

impl Shell {
    pub fn new(dashboard: Dashboard, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let Dashboard {
            store,
            portflow,
            connection,
            reviews,
            feedback: desk,
            fetcher,
            reader,
            ai,
            changes,
            ai_changes,
        } = dashboard;
        cx.spawn(async move |this, cx| {
            while ai_changes.recv().await.is_ok() {
                if this.update(cx, Self::ai_changed).is_err() {
                    break;
                }
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            while changes.recv().await.is_ok() {
                if this.update(cx, Self::reload).is_err() {
                    break;
                }
            }
        })
        .detach();
        let ticking = (store.clone(), connection.clone(), fetcher.clone());
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                let (store, connection, fetcher) = ticking.clone();
                cx.background_spawn(async move {
                    connection.tick();
                    fetcher.tick(|| automatic_scope(&*store));
                })
                .await;
                // Also without a change: "nog 3 u 12 min" has to go on.
                if this.update(cx, Self::reload_status).is_err() {
                    break;
                }
            }
        })
        .detach();
        let settings =
            cx.new(|cx| SettingsPage::new(store.clone(), connection.clone(), ai.clone(), cx));
        let ai_settings = settings.read(cx).ai().clone();
        cx.subscribe(&ai_settings, |this, _, _: &OpenAiSetup, cx| {
            this.open_ai_setup(cx);
        })
        .detach();
        let ai_setup = cx.new(|cx| AiSetupPage::new(ai.clone(), cx));
        cx.subscribe(&ai_setup, |this, _, _: &OpenEvaluations, cx| {
            this.open(Page::Evaluations, cx);
        })
        .detach();
        cx.subscribe(&settings, |this, _, _: &PeriodChanged, cx| {
            this.reload_students(cx);
        })
        .detach();
        cx.subscribe(&settings, |this, _, _: &FeedbackSwitched, cx| {
            this.feedback.update(cx, FeedbackListPage::reload);
        })
        .detach();
        let overview = cx.new(|cx| OverviewPage::new(store.clone(), cx));
        let table = overview.read(cx).table().clone();
        cx.subscribe(&table, |this, _, event: &TableEvent, cx| {
            this.table_event(event, cx);
        })
        .detach();
        let evaluations = cx.new(|cx| EvaluationsPage::new(store.clone(), cx));
        let table = evaluations.read(cx).table().clone();
        cx.subscribe(&table, |this, _, event: &TableEvent, cx| {
            this.table_event(event, cx);
        })
        .detach();
        cx.subscribe(&evaluations, |this, _, event: &OpenStudent, cx| {
            this.open_student(event.0, cx);
        })
        .detach();
        cx.subscribe(&evaluations, |this, _, event: &OpenEvaluation, cx| {
            this.open_evaluation(event.0, cx);
        })
        .detach();
        // The menu has their number.
        cx.observe(&evaluations, |_, _, cx| cx.notify()).detach();
        let my_assessments = cx.new(|_| MyAssessmentsPage::new(store.clone()));
        cx.subscribe(&my_assessments, |this, _, event: &ChangePeriod, cx| {
            this.open_settings(event.0, cx);
        })
        .detach();
        let student = cx.new(|_| StudentPage::new(store.clone(), reader.clone()));
        cx.subscribe(&student, |this, _, event: &EditStudent, cx| {
            this.open(Page::Students, cx);
            this.edits_shown_student = true;
            this.students
                .update(cx, |students, cx| students.edit(event.0, cx));
        })
        .detach();
        cx.subscribe(&student, |this, _, event: &OpenEvaluation, cx| {
            this.open_evaluation(event.0, cx);
        })
        .detach();
        cx.subscribe(&student, |this, _, asked: &Read, cx| {
            this.read(asked, cx);
        })
        .detach();
        cx.observe(&student, |_, _, cx| cx.notify()).detach();
        let students =
            cx.new(|cx| StudentsPage::new(store.clone(), portflow, connection.clone(), cx));
        cx.subscribe(&students, |this, _, _: &ListChanged, cx| {
            this.reload_evaluations(cx);
            this.overview.update(cx, OverviewPage::reload);
            this.management.update(cx, ManagementPage::reload);
        })
        .detach();
        let table = students.read(cx).table().clone();
        cx.subscribe(&table, |this, _, event: &TableEvent, cx| {
            let TableEvent::Manage(column) = event else {
                return;
            };
            let page = match column {
                Column::Semester => Page::Management(ListKind::Semesters),
                Column::Guild => Page::Management(ListKind::Guilds),
                Column::Coach | Column::CoachFull => Page::Staff(Role::Coach),
                Column::GuildMaster | Column::GuildMasterFull => Page::Staff(Role::GuildMaster),
                Column::Track => return this.open_choice_list(ChoiceListKind::Track, cx),
                Column::Role => return this.open_choice_list(ChoiceListKind::SquadRole, cx),
                Column::Tribe => return this.open_choice_list(ChoiceListKind::Tribe, cx),
                Column::Custom(id) if this.is_choice_column(*id, cx) => {
                    return this.open_choice_list(ChoiceListKind::Column(*id), cx);
                }
                Column::Custom(_) => Page::Columns,
                _ => Page::Management(ListKind::Squads),
            };
            this.open(page, cx);
        })
        .detach();
        cx.observe(&students, |this, students, cx| {
            if this.edits_shown_student && students.read(cx).subpage().is_none() {
                this.open(Page::Student, cx);
            }
            cx.notify();
        })
        .detach();
        let management = cx.new(|cx| ManagementPage::new(store.clone(), cx));
        cx.subscribe(&management, |this, _, _: &ListChanged, cx| {
            this.reload_students(cx);
        })
        .detach();
        let staff = cx.new(|cx| StaffPage::new(store.clone(), cx));
        cx.subscribe(&staff, |this, _, _: &ListChanged, cx| {
            this.reload_students(cx);
        })
        .detach();
        let columns = cx.new(|_| ColumnsPage::new(store.clone()));
        cx.subscribe(&columns, |this, _, _: &ListChanged, cx| {
            this.reload_students(cx);
        })
        .detach();
        let choice_lists = cx.new(|_| ChoiceListsPage::new(store.clone()));
        cx.subscribe(&choice_lists, |this, _, _: &ListChanged, cx| {
            this.reload_students(cx);
        })
        .detach();
        let large = cx.new(|_| LargeFile::default());
        let evidence = EvidenceParts {
            store: store.clone(),
            reader,
            large: large.clone(),
        };
        let sending = SendParts::new(
            reviews,
            &evidence.reader,
            store.clone(),
            connection.clone(),
            fetcher.clone(),
        );
        let evaluation = cx.new(|_| EvaluationPage::new(evidence.clone(), sending, ai));
        cx.subscribe(&evaluation, |this, _, _: &OpenAiSetup, cx| {
            this.open_ai_setup(cx);
        })
        .detach();
        cx.observe(&evaluation, |_, _, cx| cx.notify()).detach();
        let feedback = cx.new(|cx| FeedbackListPage::new(store.clone(), cx));
        cx.subscribe(&feedback, |this, _, event: &OpenFeedback, cx| {
            this.open_feedback(event.0, cx);
        })
        .detach();
        // The menu has their number.
        cx.observe(&feedback, |_, _, cx| cx.notify()).detach();
        let answering = DeskParts {
            desk,
            connection: connection.clone(),
        };
        let feedback_request = cx.new(|_| FeedbackRequestPage::new(evidence.clone(), answering));
        cx.subscribe(&feedback_request, |this, _, _: &FeedbackSent, cx| {
            this.feedback.update(cx, FeedbackListPage::reload);
        })
        .detach();
        cx.subscribe(&feedback_request, |this, _, event: &ReadEvidence, cx| {
            this.reading
                .update(cx, |panel, cx| panel.open_evidence(event.0, cx));
        })
        .detach();
        cx.observe(&feedback_request, |_, _, cx| cx.notify())
            .detach();
        // The top bar shows which part of the page is open.
        cx.observe(&management, |_, _, cx| cx.notify()).detach();
        cx.observe(&staff, |_, _, cx| cx.notify()).detach();
        cx.observe(&columns, |_, _, cx| cx.notify()).detach();
        cx.observe(&choice_lists, |_, _, cx| cx.notify()).detach();
        // Shortcuts only work on the way to what has the focus.
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            status: connection.status(),
            fetching: fetcher.status(),
            page: Page::Overview,
            panel: cx.new(|cx| ConnectionPanel::new(connection.clone(), cx)),
            overview,
            evaluations,
            my_assessments,
            student,
            reading: cx.new(|_| ReadingPanel::new(evidence)),
            large,
            evaluation,
            feedback,
            feedback_request,
            came_from: Page::Overview,
            edits_shown_student: false,
            students,
            management,
            staff,
            columns,
            choice_lists,
            is_management_open: false,
            settings,
            ai_setup,
            connection,
            fetcher,
            focus,
            monospace: monospace(cx),
        }
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        self.reload_status(cx);
        self.reload_students(cx);
        self.feedback.update(cx, FeedbackListPage::reload);
        if self.page == Page::FeedbackRequest {
            self.feedback_request
                .update(cx, FeedbackRequestPage::reload);
        }
        self.management.update(cx, ManagementPage::reload);
        if let Page::Staff(_) = self.page {
            self.staff.update(cx, StaffPage::reload);
        }
    }

    /// What a table with progress asks, on the overview or on the page with evaluations.
    fn table_event(&mut self, event: &TableEvent, cx: &mut Context<Self>) {
        match event {
            TableEvent::Changed => {
                self.students.update(cx, StudentsPage::reload);
                if self.page == Page::Evaluations {
                    self.overview.update(cx, OverviewPage::reload);
                } else {
                    self.reload_evaluations(cx);
                }
            }
            TableEvent::Add => {
                self.open(Page::Students, cx);
                self.students.update(cx, StudentsPage::add);
            }
            TableEvent::Open(student) => self.open_student(*student, cx),
            TableEvent::OpenEvaluation(request) => self.open_evaluation(*request, cx),
            TableEvent::Read(asked) => self.read(asked, cx),
            TableEvent::Settings(place) => self.open_settings(*place, cx),
            TableEvent::Edit(_) | TableEvent::Manage(_) => {}
        }
    }

    fn open_settings(&mut self, place: SettingsPlace, cx: &mut Context<Self>) {
        self.open(Page::Settings, cx);
        self.settings
            .update(cx, |settings, cx| settings.show(place, cx));
    }

    /// The agent did something: the overview of an evaluation or a download goes on.
    fn ai_changed(&mut self, cx: &mut Context<Self>) {
        match self.page {
            Page::Evaluation => self.evaluation.update(cx, EvaluationPage::ai_changed),
            Page::Settings => {
                let settings = self.settings.read(cx).ai().clone();
                settings.update(cx, AiSettings::changed);
            }
            Page::AiSetup => self.ai_setup.update(cx, AiSetupPage::changed),
            _ => {}
        }
    }

    fn go_back(&mut self, cx: &mut Context<Self>) {
        if self.page == Page::AiSetup {
            self.open_settings(SettingsPlace::Ai, cx);
        } else {
            self.open(self.came_from, cx);
        }
    }

    fn open_ai_setup(&mut self, cx: &mut Context<Self>) {
        self.came_from = Page::Settings;
        self.open(Page::AiSetup, cx);
    }

    fn reload_students(&mut self, cx: &mut Context<Self>) {
        self.overview.update(cx, OverviewPage::reload);
        self.students.update(cx, StudentsPage::reload);
        self.reload_evaluations(cx);
    }

    fn reload_evaluations(&mut self, cx: &mut Context<Self>) {
        self.evaluations.update(cx, EvaluationsPage::reload);
        if self.page == Page::MyAssessments {
            self.my_assessments.update(cx, MyAssessmentsPage::reload);
        }
        if self.page == Page::Student {
            self.student.update(cx, StudentPage::reload);
        }
        if self.page == Page::Evaluation {
            self.evaluation.update(cx, EvaluationPage::reload);
        }
    }

    fn reload_status(&mut self, cx: &mut Context<Self>) {
        self.status = self.connection.status();
        self.fetching = self.fetcher.status();
        self.panel.update(cx, ConnectionPanel::reload);
        self.settings.update(cx, SettingsPage::reload);
        cx.notify();
    }

    fn open(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.page == Page::Evaluation {
            self.evaluation.update(cx, EvaluationPage::leave);
        }
        if self.page == Page::FeedbackRequest {
            self.feedback_request.update(cx, FeedbackRequestPage::leave);
        }
        self.page = page;
        self.edits_shown_student = false;
        self.reading.update(cx, ReadingPanel::close);
        match page {
            Page::Student => self.student.update(cx, StudentPage::reload),
            Page::Students => self.students.update(cx, StudentsPage::open),
            Page::Management(kind) => self
                .management
                .update(cx, |management, cx| management.open(kind, cx)),
            Page::Staff(role) => self.staff.update(cx, |staff, cx| staff.open(role, cx)),
            Page::Columns => self.columns.update(cx, ColumnsPage::open),
            Page::ChoiceLists => {
                self.choice_lists
                    .update(cx, |lists, cx| lists.open(None, cx));
            }
            Page::Overview => self.overview.update(cx, OverviewPage::open),
            Page::Evaluations => self.evaluations.update(cx, EvaluationsPage::open),
            Page::MyAssessments => self.my_assessments.update(cx, MyAssessmentsPage::reload),
            Page::Evaluation | Page::Feedback | Page::FeedbackRequest => {}
            Page::Settings => {
                self.settings.update(cx, SettingsPage::open);
                let settings = self.settings.read(cx).ai().clone();
                settings.update(cx, AiSettings::check);
            }
            Page::AiSetup => self.ai_setup.update(cx, AiSetupPage::open),
        }
        self.is_management_open |= Page::MANAGEMENT.contains(&page);
        cx.notify();
    }

    fn read(&mut self, asked: &Read, cx: &mut Context<Self>) {
        self.reading.update(cx, |panel, cx| panel.open(asked, cx));
    }

    /// What is on top of the page, one thing at a time.
    fn close_top(&mut self, cx: &mut Context<Self>) {
        let had_question = match self.page {
            Page::Evaluation => self.evaluation.update(cx, EvaluationPage::close_question),
            Page::FeedbackRequest => self
                .feedback_request
                .update(cx, FeedbackRequestPage::close_question),
            _ => false,
        };
        if had_question {
            return;
        }
        if !self.large.update(cx, LargeFile::close) {
            self.reading.update(cx, ReadingPanel::close);
        }
    }

    fn open_student(&mut self, student: i64, cx: &mut Context<Self>) {
        self.remember_page();
        self.open(Page::Student, cx);
        self.student.update(cx, |page, cx| page.open(student, cx));
    }

    fn open_evaluation(&mut self, request: i64, cx: &mut Context<Self>) {
        self.remember_page();
        self.open(Page::Evaluation, cx);
        self.evaluation
            .update(cx, |page, cx| page.open(request, cx));
    }

    fn open_feedback(&mut self, request: i64, cx: &mut Context<Self>) {
        self.remember_page();
        self.open(Page::FeedbackRequest, cx);
        self.feedback_request
            .update(cx, |page, cx| page.open(request, cx));
    }

    /// The way back goes to a page of the menu, also from a request to its student.
    fn remember_page(&mut self) {
        if !self.page.is_opened_from_another() {
            self.came_from = self.page;
        }
    }

    /// With the list in sight (spec 024, G4).
    fn open_choice_list(&mut self, list: ChoiceListKind, cx: &mut Context<Self>) {
        self.open(Page::ChoiceLists, cx);
        self.choice_lists
            .update(cx, |lists, cx| lists.open(Some(list), cx));
    }

    fn is_choice_column(&self, id: i64, cx: &Context<Self>) -> bool {
        let table = self.students.read(cx).table();
        table.read(cx).is_choice_column(id)
    }

    fn search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The student list has its own search field.
        let is_in_list = self.page == Page::Students && self.students.read(cx).subpage().is_none();
        let table = if is_in_list {
            self.students.read(cx).table().clone()
        } else {
            self.open(Page::Overview, cx);
            let overview = self.overview.read(cx);
            if !overview.has_search() {
                return;
            }
            overview.table().clone()
        };
        table.update(cx, |table, cx| table.focus_search(window, cx));
    }

    /// On a page with a table only the students in it, elsewhere everyone (spec 041, F1, F4).
    fn refresh(&mut self, full: bool, cx: &mut Context<Self>) {
        let on_screen = match self.page {
            Page::Overview => self.overview.read(cx).students_on_screen(cx),
            Page::Evaluations => self.evaluations.read(cx).students_on_screen(cx),
            Page::Student => self.student.read(cx).student().map(|id| vec![id]),
            Page::Evaluation => self.evaluation.read(cx).student().map(|id| vec![id]),
            Page::Students => {
                let table = self.students.read(cx).table();
                table.read(cx).students_on_screen()
            }
            Page::MyAssessments
            | Page::Management(_)
            | Page::Staff(_)
            | Page::Columns
            | Page::ChoiceLists
            | Page::Feedback
            | Page::FeedbackRequest
            | Page::Settings
            | Page::AiSetup => None,
        };
        let scope = on_screen.map_or(Scope::Everyone, Scope::Screen);
        self.fetcher.start(scope, full);
        if self.page == Page::Student {
            self.student.update(cx, StudentPage::fetch_evidence);
        }
        self.reload_status(cx);
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> Div {
        let name = div()
            .flex()
            .text_size(px(21.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme::sidebar_text_strong())
            .child(div().text_color(theme::mint()).child(">_"))
            .child("\u{a0}portflow");
        let wordmark = div()
            .px(px(10.))
            .pb(px(28.))
            .font_family(self.monospace)
            .child(name)
            .child(
                div()
                    .pl(px(38.))
                    .text_size(px(13.))
                    .text_color(theme::sidebar_muted())
                    .child("coach dashboard"),
            );
        let item = |page: Page, cx: &mut Context<Self>| {
            let active = if self.page.is_opened_from_another() {
                self.came_from
            } else {
                self.page
            };
            menu_item(page.title(), page.icon(), page == active)
                .on_click(cx.listener(move |this, _, _, cx| this.open(page, cx)))
        };
        let arrow = if self.is_management_open {
            "▾"
        } else {
            "▸"
        };
        let management = menu_item("Beheer", Icon::Grid, false)
            .child(div().flex_1())
            .child(arrow)
            .on_click(cx.listener(|this, _, _, cx| {
                this.is_management_open = !this.is_management_open;
                cx.notify();
            }));
        let pages = self.is_management_open.then(|| {
            let pages = Page::MANAGEMENT.map(|page| item(page, cx));
            div().pl(px(16.)).children(pages)
        });
        let overview = item(Page::Overview, cx);
        let settings = item(Page::Settings, cx);
        let count = self.evaluations.read(cx).count();
        let evaluations = item(Page::Evaluations, cx).when(count > 0, |item| {
            let number = counter(count).debug_selector(|| format!("{count} te beoordelen"));
            item.child(div().flex_1()).child(number)
        });
        let feedback = self.feedback.read(cx);
        let count = feedback.count();
        let feedback = feedback.is_on().then(|| {
            item(Page::Feedback, cx).when(count > 0, |item| {
                let verb = if count == 1 { "wacht" } else { "wachten" };
                let requests = counted(count, "feedbackverzoek", "feedbackverzoeken");
                let hint = format!("{requests} {verb} op jouw antwoord");
                let number = counter(count).debug_selector(|| requests);
                item.child(div().flex_1())
                    .child(number)
                    .tooltip(tooltip([hint]))
            })
        });
        div()
            .w(px(260.))
            .h_full()
            .flex_none()
            .px(px(18.))
            .pt(px(28.))
            .bg(theme::sidebar())
            .child(wordmark)
            .child(overview)
            .child(evaluations)
            .child(item(Page::MyAssessments, cx))
            .children(feedback)
            .child(management)
            .children(pages)
            .child(settings)
    }

    fn top_bar(&self, width: gpui::Pixels, cx: &mut Context<Self>) -> Div {
        let title = self.title(cx);
        // The longest path has to fit in a small window.
        let size = if title.matches('›').count() > 1 {
            17.
        } else {
            22.
        };
        let title = div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_size(px(size))
            .font_weight(FontWeight::SEMIBOLD)
            .map(|bar| {
                if !self.page.is_opened_from_another() {
                    return bar.child(title);
                }
                let back = self.came_from;
                let link = div()
                    .id("back")
                    .debug_selector(|| "terug".into())
                    .flex_none()
                    .cursor_pointer()
                    .text_color(theme::text_muted())
                    .hover(|style| style.underline())
                    .child(back.title())
                    .on_click(cx.listener(move |this, _, _, cx| this.go_back(cx)));
                let student = self.path(cx).map(|path| self.student_link(path, cx));
                bar.flex()
                    .gap(px(8.))
                    .child(link)
                    .child("›")
                    .children(student.into_iter().flatten())
                    .child(div().min_w_0().truncate().child(title))
            });
        let avatar = div()
            .size(px(40.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(theme::sidebar())
            .text_color(theme::sidebar_text_strong())
            .text_size(px(14.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(self.status.user_initials.clone());
        div()
            .h(px(76.))
            .flex_none()
            .px(px(32.))
            .flex()
            .items_center()
            .gap(px(20.))
            .bg(theme::card())
            .border_b_1()
            .border_color(theme::border())
            .child(title)
            .child(self.portflow_button(width))
            .child(self.refresh_button(width, cx))
            .when(!self.status.user_initials.is_empty(), |bar| {
                bar.child(avatar)
            })
    }

    /// The student and the title of the request that is open.
    fn path(&self, cx: &Context<Self>) -> Option<(Option<i64>, SharedString, SharedString)> {
        match self.page {
            Page::Evaluation => Some(self.evaluation.read(cx).path()),
            Page::FeedbackRequest => Some(self.feedback_request.read(cx).path()),
            _ => None,
        }
    }

    /// The student of the request in the top bar (spec 039, F1).
    fn student_link(
        &self,
        (student, name, _): (Option<i64>, SharedString, SharedString),
        cx: &Context<Self>,
    ) -> [gpui::AnyElement; 2] {
        let link = div()
            .id("student")
            .debug_selector(|| "naar student".into())
            .flex_none()
            .text_color(theme::text_muted())
            .child(name)
            .when_some(student, |link, student| {
                link.cursor_pointer()
                    .hover(|style| style.underline())
                    .on_click(cx.listener(move |this, _, _, cx| this.open_student(student, cx)))
            });
        [link.into_any_element(), "›".into_any_element()]
    }

    /// "Beheer › Gildes › Gilde bewerken" (spec 002, F8).
    fn title(&self, cx: &Context<Self>) -> SharedString {
        if let Some((_, _, title)) = self.path(cx) {
            return title;
        }
        let title = self.page.title();
        let subpage = match self.page {
            Page::Students => self.students.read(cx).subpage(),
            Page::Management(_) => self.management.read(cx).subpage(),
            Page::Staff(_) => self.staff.read(cx).subpage(),
            Page::Columns => self.columns.read(cx).subpage(),
            Page::ChoiceLists => self.choice_lists.read(cx).subpage(),
            Page::Student => return self.student.read(cx).title(),
            Page::Feedback => return "Feedbackverzoeken".into(),
            Page::Overview
            | Page::Evaluations
            | Page::MyAssessments
            | Page::Evaluation
            | Page::FeedbackRequest
            | Page::Settings
            | Page::AiSetup => return title.into(),
        };
        let path = ["Beheer", title].into_iter();
        let path: Vec<_> = path.chain(subpage).collect();
        path.join(" › ").into()
    }

    fn portflow_button(&self, width: gpui::Pixels) -> Popover {
        let status = &self.status;
        let mut hint = format!("Portflow: {}", status.label);
        if !status.sub.is_empty() {
            hint += &format!(", {}", status.sub);
        }
        if status.state == State::LoggingIn {
            hint += &format!(". Zie je het venster niet? Kijk in {TASKBAR}.");
        }
        let dot = div()
            .size(px(10.))
            .flex_none()
            .rounded_full()
            .bg(dot_colour(status.dot));
        let button = top_button("Portflow", width)
            .child(dot)
            .child(two_lines(status.label, status.sub.clone(), true))
            .tooltip(tooltip([hint]));
        let panel = self.panel.clone();
        Popover::new("portflow", button, move |_, _, _| panel).right_aligned()
    }

    /// With how the last round went (spec 005, F6-F9, F12; spec 047, F4).
    fn refresh_button(&self, width: gpui::Pixels, cx: &mut Context<Self>) -> Stateful<Div> {
        let status = &self.fetching;
        let has_failed = !status.running && !status.failed.is_empty();
        let hint = if status.running {
            status.text.clone()
        } else if !status.can_start {
            "Verbind eerst met Portflow".into()
        } else if has_failed {
            format!("Niet gelukt: {}", status.failed.join(", "))
        } else {
            "Evaluaties ophalen uit Portflow · Shift+klik: alles opnieuw ophalen".into()
        };
        let sub: SharedString = match status.failed.len() {
            0 => status.text.clone().into(),
            _ if !has_failed => status.text.clone().into(),
            1 => "1 student niet gelukt".into(),
            count => format!("{count} studenten niet gelukt").into(),
        };
        let colour = if status.can_start {
            theme::text()
        } else {
            theme::text_muted()
        };
        top_button("Verversen", width)
            .child(icon(Icon::Refresh, px(20.)).text_color(colour))
            .child(two_lines("Verversen", sub, status.can_start))
            .when(has_failed, |button| {
                button.child(div().debug_selector(|| "failed".into()))
            })
            .tooltip(tooltip([hint]))
            .when(status.can_start, |button| {
                button.on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                    this.refresh(event.modifiers().shift, cx);
                }))
            })
    }
}

/// The number behind a menu item.
fn counter(count: usize) -> Div {
    div()
        .min_w(px(22.))
        .px(px(7.))
        .flex()
        .justify_center()
        .rounded_full()
        .bg(theme::accent())
        .text_color(theme::card())
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(count.to_string())
}

fn menu_item(name: &'static str, picture: Icon, is_active: bool) -> Stateful<Div> {
    let colour = if is_active {
        theme::sidebar_text_strong()
    } else {
        theme::sidebar_text()
    };
    div()
        .id(name)
        .debug_selector(|| name.into())
        .mb(px(4.))
        .px(px(12.))
        .py(px(10.))
        .flex()
        .items_center()
        .gap(px(12.))
        .rounded(px(8.))
        .text_size(px(16.))
        .text_color(colour)
        .cursor_pointer()
        .when(is_active, |item| item.bg(theme::sidebar_active()))
        .hover(|style| style.bg(theme::sidebar_active()))
        .child(icon(picture, px(20.)).text_color(colour))
        .child(name)
}

/// The two buttons in the top bar have the same size (spec 002, F23).
fn top_button(name: &'static str, width: gpui::Pixels) -> Stateful<Div> {
    div()
        .id(name)
        .debug_selector(|| name.into())
        .w(width)
        .h(px(52.))
        .flex_none()
        .px(px(16.))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(8.))
        .border_1()
        .border_color(theme::border())
        .bg(theme::card())
        .cursor_pointer()
        .hover(|style| style.bg(theme::page()))
}

/// Too long a text ends in "…"; the tooltip of the button has all of it.
fn two_lines(title: &'static str, sub: impl Into<SharedString>, is_enabled: bool) -> Div {
    let sub = sub.into();
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .line_height(px(18.))
        .child(
            div()
                .truncate()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .when(!is_enabled, |title| title.text_color(theme::text_muted()))
                .child(title),
        )
        .when(!sub.is_empty(), |lines| {
            lines.child(
                div()
                    .truncate()
                    .text_size(px(12.))
                    .text_color(theme::text_muted())
                    .child(sub),
            )
        })
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_wide = window.viewport_size().width > px(1400.);
        let button_width = if is_wide { px(260.) } else { px(200.) };
        let page = match self.page {
            Page::Overview => self.overview.clone().into_any_element(),
            Page::Evaluations => self.evaluations.clone().into_any_element(),
            Page::MyAssessments => self.my_assessments.clone().into_any_element(),
            Page::Student => self.student.clone().into_any_element(),
            Page::Evaluation => self.evaluation.clone().into_any_element(),
            Page::Feedback => self.feedback.clone().into_any_element(),
            Page::FeedbackRequest => self.feedback_request.clone().into_any_element(),
            Page::Students => self.students.clone().into_any_element(),
            Page::Management(_) => self.management.clone().into_any_element(),
            Page::Staff(_) => self.staff.clone().into_any_element(),
            Page::Columns => self.columns.clone().into_any_element(),
            Page::ChoiceLists => self.choice_lists.clone().into_any_element(),
            Page::Settings => self.settings.clone().into_any_element(),
            Page::AiSetup => self.ai_setup.clone().into_any_element(),
        };
        let main = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(self.top_bar(button_width, cx))
            .child(div().flex_1().min_h_0().child(page));
        div()
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &Search, window, cx| this.search(window, cx)))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    this.close_top(cx);
                }
            }))
            .relative()
            .size_full()
            .flex()
            .bg(theme::page())
            .text_color(theme::text())
            .text_size(px(15.))
            .font_family(FONT)
            .child(self.sidebar(cx))
            .child(main)
            .child(self.reading.clone())
            .child(self.large.clone())
    }
}
