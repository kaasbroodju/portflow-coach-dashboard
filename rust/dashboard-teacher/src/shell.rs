//! The sidebar, the top bar and the page (spec 002, F5-F8; spec 003, F12; spec 005, F6-F8).

use std::sync::Arc;
use std::time::{Duration, Instant};

use domain::{
    ChoiceListKind, Column, ListKind, Role, Settings, SettingsItem, ShownNames, uses_agent,
};
use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt, AnyElement, App, ClickEvent, Context, Div, Entity, FocusHandle,
    FontWeight, Image, ImageFormat, KeyBinding, KeyDownEvent, Rgba, SharedString, Stateful,
    Transformation, Window, actions, div, percentage, px,
};
use local_repository::Database;
use login::{Connection, State};
use sync::{Fetcher, Scope};
use ui::{FONT, Icon, Popover, icon, monospace, theme, tooltip};

use crate::Dashboard;
use crate::ai_parts::{OpenAiSetup, progress_bar};
use crate::ai_settings::AgentSwitched;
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
use crate::parts::{ListChanged, OpenStudent};
use crate::questions_page::{FromQuestions, QuestionsPage};
use crate::reading_panel::{Read, ReadingPanel};
use crate::review_sending::SendParts;
use crate::settings_page::{FeedbackSwitched, MenuChanged, PeriodChanged, SettingsPage};
use crate::sidebar::Sidebar;
use crate::staff_page::{self, StaffPage};
use crate::student_page::{EditStudent, StudentPage};
use crate::student_table::{SettingsPlace, TableEvent, TableView, automatic_scope};
use crate::students_page::StudentsPage;
use crate::theme_card::OpenThemes;

const TICK: Duration = Duration::from_secs(30);
/// How often the students on the page follow a running round.
const ROWS_EVERY: Duration = Duration::from_secs(3);
/// The same while a round runs, so that nothing beside it moves.
const REFRESH_WIDTH: f32 = 232.;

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
pub(crate) enum Page {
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
    /// Questions about the data, for the AI.
    Questions,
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
    pub(crate) fn is_opened_from_another(self) -> bool {
        matches!(
            self,
            Self::Student | Self::Evaluation | Self::FeedbackRequest | Self::AiSetup
        )
    }

    /// Under "Beheer", in this order.
    pub(crate) const MANAGEMENT: [Self; 8] = [
        Self::Students,
        Self::Management(ListKind::Semesters),
        Self::Management(ListKind::Guilds),
        Self::Staff(Role::GuildMaster),
        Self::Staff(Role::Coach),
        Self::Management(ListKind::Squads),
        Self::Columns,
        Self::ChoiceLists,
    ];

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Overview => "Overzicht",
            Self::Evaluations => "Evaluaties",
            Self::MyAssessments => "Statistieken",
            Self::Student => "Student",
            Self::Evaluation => "Evaluatie",
            Self::Feedback => "Feedback",
            Self::FeedbackRequest => "Feedbackverzoek",
            Self::Questions => "Agent",
            Self::Students => "Studenten",
            Self::Management(kind) => management_page::title(kind),
            Self::Staff(role) => staff_page::title(role),
            Self::Columns => "Kolommen",
            Self::ChoiceLists => "Keuzelijsten",
            Self::Settings => "Instellingen",
            Self::AiSetup => "AI-overzicht instellen",
        }
    }

    pub(crate) fn icon(self) -> Icon {
        match self {
            Self::Overview => Icon::Home,
            Self::Evaluations => Icon::Clipboard,
            Self::MyAssessments => Icon::Sankey,
            Self::Evaluation => Icon::Clipboard,
            Self::Feedback | Self::FeedbackRequest => Icon::Message,
            Self::Questions => Icon::Robot,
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
    pub(crate) store: Arc<Database>,
    pub(crate) sidebar: Sidebar,
    /// The photo from Portflow (spec 060, F3).
    pub(crate) picture: Option<Arc<Image>>,
    /// Why the names could not be hidden.
    pub(crate) hiding_problem: Option<SharedString>,
    pub(crate) connection: Connection,
    fetcher: Fetcher,
    pub(crate) status: login::Status,
    fetching: sync::Status,
    /// When a running round last renewed the students on the page.
    rows_since: Option<Instant>,
    pub(crate) page: Page,
    pub(crate) menu: MenuChoices,
    panel: Entity<ConnectionPanel>,
    overview: Entity<OverviewPage>,
    pub(crate) evaluations: Entity<EvaluationsPage>,
    my_assessments: Entity<MyAssessmentsPage>,
    student: Entity<StudentPage>,
    reading: Entity<ReadingPanel>,
    large: Entity<LargeFile>,
    evaluation: Entity<EvaluationPage>,
    pub(crate) feedback: Entity<FeedbackListPage>,
    feedback_request: Entity<FeedbackRequestPage>,
    questions: Entity<QuestionsPage>,
    /// The page from which the student or the request was opened.
    pub(crate) came_from: Page,
    /// The form was opened from the page of the student, and goes back to it.
    edits_shown_student: bool,
    students: Entity<StudentsPage>,
    management: Entity<ManagementPage>,
    staff: Entity<StaffPage>,
    columns: Entity<ColumnsPage>,
    choice_lists: Entity<ChoiceListsPage>,
    /// The pages under "Beheer" are in sight.
    pub(crate) is_management_open: bool,
    settings: Entity<SettingsPage>,
    ai_setup: Entity<AiSetupPage>,
    focus: FocusHandle,
    pub(crate) monospace: &'static str,
}

/// What the user chose about the menus. Kept here, because the sidebar is drawn for each step of
/// its animations and of the arrow, and a running round keeps the database busy.
pub(crate) struct MenuChoices {
    pub(crate) settings: SettingsItem,
    pub(crate) has_agent: bool,
}

impl MenuChoices {
    fn load(store: &dyn Settings) -> Self {
        Self {
            settings: SettingsItem::load(store),
            has_agent: uses_agent(store),
        }
    }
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
            questions,
            changes,
            progress,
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
        cx.spawn(async move |this, cx| {
            while progress.recv().await.is_ok() {
                if this.update(cx, Self::show_progress).is_err() {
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
        let settings = cx.new(|cx| {
            SettingsPage::new(
                store.clone(),
                connection.clone(),
                ai.clone(),
                questions.index.clone(),
                cx,
            )
        });
        let ai_settings = settings.read(cx).ai().clone();
        cx.subscribe(&ai_settings, |this, _, _: &OpenAiSetup, cx| {
            this.open_ai_setup(cx);
        })
        .detach();
        cx.subscribe(&ai_settings, |this, _, _: &AgentSwitched, cx| {
            this.menu = MenuChoices::load(&*this.store);
            cx.notify();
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
        cx.subscribe(&settings, |this, _, _: &MenuChanged, cx| {
            this.menu = MenuChoices::load(&*this.store);
            cx.notify();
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
            names: store.clone(),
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
        cx.subscribe(&evaluation, |this, _, _: &OpenThemes, cx| {
            this.open_settings(SettingsPlace::Themes, cx);
        })
        .detach();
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
            store: store.clone(),
            names: store.clone(),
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
        let questions = cx.new(|cx| QuestionsPage::new(questions, cx));
        cx.subscribe(
            &questions,
            |this, _, event: &FromQuestions, cx| match event {
                FromQuestions::Evaluation(request) => this.open_evaluation(*request, cx),
                FromQuestions::Student(student) => this.open_student(*student, cx),
                FromQuestions::Read(asked) => this.read(asked, cx),
                FromQuestions::Setup => this.open_ai_setup(cx),
                FromQuestions::Themes => this.open_settings(SettingsPlace::Themes, cx),
                FromQuestions::Index => this.open_settings(SettingsPlace::Index, cx),
            },
        )
        .detach();
        // The top bar shows which part of the page is open.
        cx.observe(&management, |_, _, cx| cx.notify()).detach();
        cx.observe(&staff, |_, _, cx| cx.notify()).detach();
        cx.observe(&columns, |_, _, cx| cx.notify()).detach();
        cx.observe(&choice_lists, |_, _, cx| cx.notify()).detach();
        // Shortcuts only work on the way to what has the focus.
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let mut this = Self {
            status: connection.status(),
            fetching: fetcher.status(),
            rows_since: None,
            menu: MenuChoices::load(&*store),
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
            questions,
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
            sidebar: Sidebar::load(&*store, cx),
            picture: None,
            hiding_problem: None,
            store,
        };
        this.load_picture();
        this
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        self.load_picture();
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

    /// A step of a fetch round. The arrow turns on the thread that runs this, so it only draws the
    /// button; what was fetched follows now and then, and everything at the end (spec 047, F7).
    fn show_progress(&mut self, cx: &mut Context<Self>) {
        let before = self.fetching.fetched;
        self.fetching = self.fetcher.status();
        cx.notify();
        let is_time = self
            .rows_since
            .is_none_or(|since| since.elapsed() >= ROWS_EVERY);
        if self.fetching.fetched > before && is_time {
            self.rows_since = Some(Instant::now());
            self.reload_rows(cx);
        }
    }

    /// The students on the page in sight, without reading anything here.
    fn reload_rows(&mut self, cx: &mut Context<Self>) {
        let table = match self.page {
            Page::Overview => self.overview.read(cx).table().clone(),
            Page::Evaluations => {
                self.evaluations.update(cx, EvaluationsPage::load);
                self.evaluations.read(cx).table().clone()
            }
            Page::Students => self.students.read(cx).table().clone(),
            _ => return,
        };
        table.update(cx, TableView::reload_rows);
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

    fn load_picture(&mut self) {
        let picture = self.connection.user_picture();
        let picture = picture.and_then(|(mime, bytes)| {
            let format = ImageFormat::from_mime_type(&mime)?;
            Some(Arc::new(Image::from_bytes(format, bytes)))
        });
        // The same one is drawn already.
        if picture != self.picture {
            self.picture = picture;
        }
    }

    /// Spec 033. What the user typed is saved first, with the real names.
    pub(crate) fn hide_names(&mut self, on: bool, cx: &mut Context<Self>) {
        match self.page {
            Page::Evaluation => self.evaluation.update(cx, EvaluationPage::leave),
            Page::FeedbackRequest => self.feedback_request.update(cx, FeedbackRequestPage::leave),
            _ => {}
        }
        let hidden = self.store.hide(on);
        self.hiding_problem = hidden
            .err()
            .map(|error| format!("Namen verbergen lukte niet: {error}").into());
        self.large.update(cx, |large, cx| {
            large.close(cx);
        });
        self.reading.update(cx, ReadingPanel::close);
        match self.page {
            Page::Evaluation => self.evaluation.update(cx, EvaluationPage::reopen),
            Page::FeedbackRequest => self
                .feedback_request
                .update(cx, FeedbackRequestPage::reopen),
            // Nothing is being filled in there.
            Page::Student | Page::Settings | Page::AiSetup => {}
            page => self.open(page, cx),
        }
        self.reload(cx);
    }

    /// The agent did something: the overview of an evaluation or a download goes on.
    fn ai_changed(&mut self, cx: &mut Context<Self>) {
        match self.page {
            Page::Evaluation => self.evaluation.update(cx, EvaluationPage::ai_changed),
            Page::Settings => self
                .settings
                .update(cx, |settings, cx| settings.ai_changed(cx)),
            Page::AiSetup => self.ai_setup.update(cx, AiSetupPage::changed),
            Page::Questions => self.questions.update(cx, QuestionsPage::changed),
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

    pub(crate) fn open(&mut self, page: Page, cx: &mut Context<Self>) {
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
            Page::Questions => self.questions.update(cx, QuestionsPage::open),
            Page::Evaluation | Page::Feedback | Page::FeedbackRequest => {}
            Page::Settings => {
                self.settings.update(cx, SettingsPage::open);
                self.settings
                    .update(cx, |settings, cx| settings.check_ai(cx));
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
            | Page::Questions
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

    fn top_bar(&self, cx: &mut Context<Self>) -> Div {
        let title = self.title(cx);
        let title = div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_size(px(20.))
            .font_weight(FontWeight::SEMIBOLD)
            .map(|bar| {
                if !self.page.is_opened_from_another() {
                    let parents = self.management_path(cx);
                    return bar
                        .flex()
                        .gap(px(8.))
                        .children(parents)
                        .child(div().min_w_0().truncate().child(title));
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
        div()
            .h(px(76.))
            .flex_none()
            .px(px(32.))
            .flex()
            .items_center()
            .gap(px(12.))
            .bg(theme::card())
            .border_b_1()
            .border_color(theme::border())
            .child(title)
            .child(self.portflow_button())
            .child(self.refresh_button(cx))
            .child(self.user_menu(cx))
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

    /// What is open on a page of Beheer: "Gilde bewerken".
    fn subpage(&self, cx: &Context<Self>) -> Option<&'static str> {
        match self.page {
            Page::Students => self.students.read(cx).subpage(),
            Page::Management(_) => self.management.read(cx).subpage(),
            Page::Staff(_) => self.staff.read(cx).subpage(),
            Page::Columns => self.columns.read(cx).subpage(),
            Page::ChoiceLists => self.choice_lists.read(cx).subpage(),
            _ => None,
        }
    }

    /// "Beheer › Gildes ›" in front of "Gilde bewerken" (spec 002, F8). Beheer has no page of its
    /// own; the other one goes back to the list.
    fn management_path(&self, cx: &Context<Self>) -> Vec<gpui::AnyElement> {
        if !Page::MANAGEMENT.contains(&self.page) {
            return Vec::new();
        }
        let parent = |name: &'static str| {
            div()
                .id(name)
                .flex_none()
                .text_color(theme::text_muted())
                .child(name)
        };
        let page = self.page;
        let list = self.subpage(cx).map(|_| {
            parent(page.title())
                .debug_selector(|| "naar de lijst".into())
                .cursor_pointer()
                .hover(|style| style.underline())
                .on_click(cx.listener(move |this, _, _, cx| this.open(page, cx)))
        });
        let parents = [Some(parent("Beheer")), list].into_iter().flatten();
        let parents = parents.flat_map(|shown| [shown.into_any_element(), "›".into_any_element()]);
        parents.collect()
    }

    fn title(&self, cx: &Context<Self>) -> SharedString {
        if let Some((_, _, title)) = self.path(cx) {
            return title;
        }
        match self.page {
            Page::Student => self.student.read(cx).title(),
            Page::Feedback => "Feedbackverzoeken".into(),
            page => self.subpage(cx).unwrap_or(page.title()).into(),
        }
    }

    /// A dot when all is well; more as soon as the user has to know or do something (spec 087, R9).
    fn portflow_button(&self) -> Popover {
        let status = &self.status;
        let hint = (status.state == State::LoggingIn).then(|| {
            let window = &status.sub;
            format!("{window}. Zie je het venster niet? Kijk in {TASKBAR}.")
        });
        let dot = div()
            .size(px(10.))
            .flex_none()
            .rounded_full()
            .bg(dot_colour(status.dot));
        let (title, sub) = match status.state {
            State::Connected | State::Refreshing => ("Portflow", SharedString::default()),
            _ => (status.label, status.sub.clone().into()),
        };
        let button = top_button("Portflow")
            .child(dot)
            .child(one_line(title, sub, true))
            .when_some(hint, |button, hint| button.tooltip(tooltip([hint])));
        let panel = self.panel.clone();
        Popover::new("portflow", button, move |_, _, _| panel).right_aligned()
    }

    /// With how the last round went (spec 005, F6-F9, F12; spec 047, F4).
    fn refresh_button(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let status = &self.fetching;
        let has_failed = !status.running && !status.failed.is_empty();
        let hint = if status.running {
            vec![]
        } else if has_failed {
            let failed = format!("Niet gelukt: {}", status.failed.join(", "));
            vec![self.store.shown(&failed)]
        } else if !status.can_start {
            vec![status.text.clone(), "Verbind eerst met Portflow".into()]
        } else {
            let everything = "Shift+klik: alles opnieuw ophalen";
            vec![status.text.clone(), everything.into()]
        };
        let sub: SharedString = match status.failed.len() {
            _ if status.running => status.text.clone().into(),
            0 => status.moment.clone().into(),
            count => format!("{count} niet gelukt").into(),
        };
        let title = if status.running { "" } else { "Verversen" };
        let colour = if status.can_start {
            theme::text()
        } else {
            theme::text_muted()
        };
        let bar = status.running.then(|| {
            let selector = format!("voortgang {}%", status.percent);
            progress_bar(status.percent)
                .debug_selector(|| selector)
                .absolute()
                .bottom(px(4.))
                .left(px(14.))
                .w(px(REFRESH_WIDTH - 30.))
                .h(px(3.))
        });
        top_button("Verversen")
            .relative()
            .w(px(REFRESH_WIDTH))
            .children(bar)
            .child(refresh_icon(status.running, colour))
            .child(one_line(title, sub, status.can_start))
            .when(has_failed, |button| {
                button.child(div().debug_selector(|| "failed".into()))
            })
            .when(!hint.is_empty(), |button| button.tooltip(tooltip(hint)))
            .when(status.can_start, |button| {
                button.on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                    this.refresh(event.modifiers().shift, cx);
                }))
            })
    }
}

/// The arrow turns as long as a round runs (spec 047, F7), the way it points.
fn refresh_icon(is_turning: bool, colour: Rgba) -> AnyElement {
    let arrow = icon(Icon::Refresh, px(18.)).text_color(colour);
    if !is_turning {
        return arrow.into_any_element();
    }
    let turn = Animation::new(Duration::from_secs(1)).repeat();
    let arrow = arrow.with_animation("refresh", turn, |arrow, part| {
        arrow.with_transformation(Transformation::rotate(percentage(1. - part)))
    });
    div()
        .debug_selector(|| "pijl draait".into())
        .child(arrow)
        .into_any_element()
}

fn top_button(name: &'static str) -> Stateful<Div> {
    div()
        .id(name)
        .debug_selector(|| name.into())
        .max_w(px(320.))
        .h(px(40.))
        .flex_none()
        .px(px(14.))
        .flex()
        .items_center()
        .gap(px(9.))
        .rounded(px(8.))
        .border_1()
        .border_color(theme::border())
        .bg(theme::card())
        .cursor_pointer()
        .hover(|style| style.bg(theme::page()))
}

/// What the button is, and behind it how things are.
fn one_line(title: &'static str, sub: SharedString, is_enabled: bool) -> Div {
    let sub = (!sub.is_empty()).then(|| {
        div()
            .min_w_0()
            .truncate()
            .text_size(px(13.))
            .text_color(theme::text_muted())
            .child(sub)
    });
    let title = (!title.is_empty()).then(|| {
        div()
            .flex_none()
            .text_size(px(14.))
            .font_weight(FontWeight::SEMIBOLD)
            .when(!is_enabled, |title| title.text_color(theme::text_muted()))
            .child(title)
    });
    div()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(7.))
        .children(title)
        .children(sub)
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = match self.page {
            Page::Overview => self.overview.clone().into_any_element(),
            Page::Evaluations => self.evaluations.clone().into_any_element(),
            Page::MyAssessments => self.my_assessments.clone().into_any_element(),
            Page::Student => self.student.clone().into_any_element(),
            Page::Evaluation => self.evaluation.clone().into_any_element(),
            Page::Feedback => self.feedback.clone().into_any_element(),
            Page::FeedbackRequest => self.feedback_request.clone().into_any_element(),
            Page::Questions => self.questions.clone().into_any_element(),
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
            .children(self.hidden_names_bar(cx))
            .child(self.top_bar(cx))
            .child(div().flex_1().min_h_0().child(page));
        let sidebar = self.draw_sidebar(window, cx);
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
            .child(self.sidebar.place())
            .child(main)
            .child(sidebar)
            .child(self.reading.clone())
            .child(self.large.clone())
    }
}
