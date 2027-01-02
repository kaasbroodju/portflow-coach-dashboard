//! Uses the window as people do, with a real database but no real browser or Portflow.

mod ai;
mod indexing;
mod layout;
mod questions;
mod themes;

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use domain::{
    AskedComment, AskedGoal, AssessmentStore, ChoiceListKind, CollectedEvidence, ColumnStore,
    ConnectionStore, Criterion, CriterionEvaluation, DownloadError, EvidenceComment,
    EvidenceDetail, EvidenceFile, FeedbackAnswer, FeedbackInvitation, FeedbackItem, FeedbackStore,
    FetchError, Fetched, FileLinks, FoundComment, Goal, Invitee, Kind, LEF, LevelId, Lists,
    ManagementStore, NewEvaluation, Outcome, OverviewStore, OwnReview, Ownership, Period,
    PortflowAccount, PortflowEvidence, PortflowFeedback, PortflowIds, PortflowReviews,
    PortflowStudents, ReceivedRequest, RequestResults, Review, ReviewError, ReviewRequest, Role,
    Settings, SharedStudent, Staff, StaffStore, StudentDetailsStore, StudentStore, StudentTable,
    SubmitRole, Token, TokenCheck,
};
use gpui::{
    ClipboardItem, Modifiers, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, point,
    px, size,
};
use jiff::Timestamp;
use local_repository::Database;
use login::{Browser, CaptureRequest, Captured, LoginBrowser, LoginError, LoginErrorKind};
use sync::{AutoRefresh, Scope};
use tempfile::TempDir;

use crate::Dashboard;
use crate::student_table::automatic_scope;
use layout::{LISTS, show_parts};

/// Not signed; expires in 2100.
const TOKEN: &str = "e30.eyJleHAiOjQxMDI0NDQ4MDB9.x";

/// Three students, each with one evaluation of today on Overzicht creëren.
#[derive(Default)]
struct FakePortflow {
    /// The portfolios that were fetched.
    fetched: Mutex<Vec<i64>>,
    /// Who shares a portfolio besides the three.
    others: Mutex<Vec<(i64, &'static str)>>,
    /// The requests to the user.
    received: Mutex<Vec<ReceivedRequest>>,
    /// The feedback requests to the user.
    feedback: Mutex<Vec<FeedbackInvitation>>,
    /// Portflow refuses answers.
    refuses: AtomicBool,
    /// What went to Portflow: "start", "save <p>…</p>", "submit beoordelaar".
    sent: Mutex<Vec<String>>,
}

const STUDENTS: [(i64, &str); 3] = [
    (101, "Sem Bakker"),
    (102, "Noor Peters"),
    (103, "Lars Koster"),
];

impl PortflowAccount for FakePortflow {
    fn check_token(&self, _: &Token) -> TokenCheck {
        TokenCheck::Accepted
    }
    fn own_name(&self, _: &Token, _: &str) -> Option<String> {
        Some("Anna Bakker".into())
    }
    fn own_picture(&self, _: &Token, _: &str) -> Option<(String, Vec<u8>)> {
        None
    }
    fn ownership(&self, _: &Token, _: &str) -> Ownership {
        Ownership::Own
    }
}

impl PortflowStudents for FakePortflow {
    fn shared_students(&self, _: &Token) -> Fetched<Vec<SharedStudent>> {
        let others = self.others.lock().unwrap();
        let students = STUDENTS.iter().chain(others.iter());
        let students = students.map(|(portfolio, name)| SharedStudent {
            portflow_id: *portfolio,
            name: (*name).into(),
            portfolios: vec![*portfolio],
        });
        Ok(students.collect())
    }
    fn goals(&self, _: &Token, portfolio: i64) -> Fetched<Vec<Goal>> {
        self.fetched.lock().unwrap().push(portfolio);
        let name = "Overzicht creëren".into();
        Ok(vec![Goal { id: 1, name }])
    }
    fn feedback_items(&self, _: &Token, _: i64, _: i64) -> Fetched<Vec<FeedbackItem>> {
        Ok(vec![FeedbackItem {
            kind: Kind::Assessed,
            level: Some("2".into()),
            date: Timestamp::now().to_string(),
            assessor: Some("Gerrit Gildemeester".into()),
            request_id: None,
            request_title: None,
            request_scored: true,
            text: None,
        }])
    }
    fn reviews(&self, _: &Token, _: i64) -> Fetched<Vec<Review>> {
        Ok(vec![])
    }
    fn review_requests(&self, _: &Token, _: i64) -> Fetched<Vec<ReviewRequest>> {
        Ok(vec![])
    }
    fn request_results(&self, _: &Token, _: i64, _: i64) -> Fetched<RequestResults> {
        Err(FetchError::NotFound)
    }
    fn received_requests(&self, _: &Token, _: &str) -> Fetched<Vec<ReceivedRequest>> {
        Ok(self.received.lock().unwrap().clone())
    }
}

/// A review about BD, with a comment that is there already.
impl PortflowReviews for FakePortflow {
    fn start_review(&self, _: &Token, _: i64) -> Result<OwnReview, ReviewError> {
        self.sent.lock().unwrap().push("start".into());
        let level = |level: u8| (LevelId::Text(level.to_string()), level.to_string());
        Ok(OwnReview {
            id: 900,
            comment: String::new(),
            criteria: vec![Criterion {
                id: 32,
                name: "Boodschap delen".into(),
                is_excluded: false,
                levels: (1..=4).map(level).collect(),
            }],
            evaluations: vec![CriterionEvaluation {
                id: Some(42),
                criterion: Some(32),
                level: None,
                comment: "<p>Oud</p>".into(),
            }],
            sub_evaluations: Vec::new(),
        })
    }
    fn save_review(&self, _: &Token, _: i64, review: &OwnReview) -> Result<(), ReviewError> {
        let saved = format!("save {}", review.evaluations[0].comment);
        self.sent.lock().unwrap().push(saved);
        Ok(())
    }
    fn submit_review(
        &self,
        _: &Token,
        _: i64,
        _: &OwnReview,
        role: SubmitRole,
    ) -> Result<(), ReviewError> {
        let submitted = format!("submit {}", role.text());
        self.sent.lock().unwrap().push(submitted);
        Ok(())
    }
}

/// The questions are about evidence 501; a colleague answered the first one.
impl PortflowFeedback for FakePortflow {
    fn feedback_invitations(&self, _: &Token, done: bool) -> Fetched<Vec<FeedbackInvitation>> {
        let mut feedback = self.feedback.lock().unwrap().clone();
        feedback.retain(|invitation| invitation.is_completed == done);
        Ok(feedback)
    }
    fn evidence_of_comment(&self, _: &Token, _: i64, _: i64) -> Fetched<Option<i64>> {
        Ok(Some(501))
    }
    fn comments_on_evidence(&self, _: &Token, _: i64, _: i64) -> Fetched<Vec<AskedComment>> {
        let invitee = |id, name: &str| Invitee {
            id,
            name: name.into(),
            role: "coach".into(),
            is_completed: false,
        };
        let question = |id| AskedComment {
            found: FoundComment {
                comment: EvidenceComment {
                    id,
                    evidence_id: 501,
                    kind: "feedback_request".into(),
                    text: "<p><span data-type=\"mention\" data-id=\"503\" \
                           data-label=\"Verslag\" data-mention-type=\"evidence\">@Verslag\
                           </span> Is dit helder?</p>"
                        .into(),
                    created_at: "2026-10-08T09:00:00Z".into(),
                    ..EvidenceComment::default()
                },
                has_replies: id == 710,
            },
            goals: vec![AskedGoal {
                id: 5,
                name: "Boodschap delen".into(),
                sub_goals: vec![],
            }],
            invitees: vec![invitee(500, "Anna Bakker"), invitee(50, "Joost Visser")],
        };
        Ok(vec![question(710), question(720), question(730)])
    }
    fn comments_on_collection(&self, _: &Token, _: i64, _: i64) -> Fetched<Vec<AskedComment>> {
        Err(FetchError::Forbidden)
    }
    fn answer_feedback(&self, _: &Token, answer: &FeedbackAnswer) -> Result<(), ReviewError> {
        if self.refuses.load(Ordering::Relaxed) {
            return Err(ReviewError::Refused(500));
        }
        let role = answer.role.text();
        let sent = format!("answer {} {} {role}", answer.text, answer.goals[0].text);
        self.sent.lock().unwrap().push(sent);
        Ok(())
    }
    fn complete_feedback(&self, _: &Token, invitation: i64) -> Result<(), ReviewError> {
        let sent = format!("complete {invitation}");
        self.sent.lock().unwrap().push(sent);
        Ok(())
    }
}

/// Evidence 501 is a text and 502 has files; a third is only named in a text.
impl PortflowEvidence for FakePortflow {
    fn collections(&self, _: &Token, _: i64) -> Fetched<Vec<(i64, String)>> {
        Ok(vec![(1, "Semester 3".into())])
    }
    fn collected(&self, _: &Token, _: i64, _: i64) -> Fetched<Vec<CollectedEvidence>> {
        let evidence = |id, name: &str, kind: &str| CollectedEvidence {
            id,
            name: name.into(),
            kind: kind.into(),
            created_at: "2026-10-07T09:00:00Z".into(),
            updated_at: "2026-10-07T09:00:00Z".into(),
            goals: vec!["Plannen".into()],
        };
        let presentation = CollectedEvidence {
            created_at: "2026-10-20T09:00:00Z".into(),
            ..evidence(502, "Presentatie", "file")
        };
        Ok(vec![evidence(501, "Retro", "free_text"), presentation])
    }
    fn comments(&self, _: &Token, _: i64, evidence: i64) -> Fetched<Vec<FoundComment>> {
        if evidence != 501 {
            return Ok(vec![]);
        }
        let comment = EvidenceComment {
            id: 100,
            evidence_id: 501,
            kind: "feedback_request".into(),
            text: "<p>Klopt dit?</p>".into(),
            created_at: "2026-10-08T09:00:00Z".into(),
            author_id: Some(11),
            author_name: "Lotte Bakker".into(),
            ..EvidenceComment::default()
        };
        Ok(vec![FoundComment {
            comment,
            has_replies: true,
        }])
    }
    fn replies(&self, _: &Token, _: i64, to: &EvidenceComment) -> Fetched<Vec<EvidenceComment>> {
        Ok(vec![EvidenceComment {
            id: 101,
            parent_id: Some(to.id),
            kind: "comment".into(),
            created_at: "2026-10-09T09:00:00Z".into(),
            author_id: Some(50),
            author_name: "Joost Visser".into(),
            author_role: "coach".into(),
            ..to.clone()
        }])
    }
    fn evidence_detail(&self, _: &Token, portfolio: i64, id: i64) -> Fetched<EvidenceDetail> {
        let detail = EvidenceDetail {
            portfolio,
            ..EvidenceDetail::default()
        };
        let file = |id, name: &str, mime: &str| EvidenceFile {
            id,
            name: name.into(),
            mime: mime.into(),
        };
        Ok(match id {
            501 => EvidenceDetail {
                kind: "free_text".into(),
                text: "<p>Ging goed</p>".into(),
                ..detail
            },
            502 => EvidenceDetail {
                kind: "file".into(),
                files: vec![
                    file(21, "bord.png", "image/png"),
                    file(22, "demo.mp4", "video/mp4"),
                    file(23, "model.zip", "application/zip"),
                ],
                ..detail
            },
            _ => EvidenceDetail {
                name: "Oud verslag".into(),
                kind: "free_text".into(),
                ..detail
            },
        })
    }
    fn file_links(&self, _: &Token, _: i64, _: i64) -> Fetched<FileLinks> {
        Ok(FileLinks {
            shown: Some("getoond".into()),
            original: Some("https://voorbeeld.nl/origineel".into()),
        })
    }
    fn download(&self, _: &str, to: &Path) -> Result<String, DownloadError> {
        std::fs::write(to, "geen echt plaatje").unwrap();
        Ok("image/png".into())
    }
}

/// Logs in, or not, and remembers with which browser.
struct FakeBrowser {
    works: AtomicBool,
    used: Mutex<Vec<Browser>>,
    closed: Mutex<usize>,
    /// The invitations of the reviews that were opened.
    reviews: Mutex<Vec<i64>>,
}

impl LoginBrowser for FakeBrowser {
    fn installed(&self) -> Vec<Browser> {
        vec![Browser::Chrome, Browser::Firefox]
    }
    fn capture(&self, request: &CaptureRequest) -> Result<Captured, LoginError> {
        self.used.lock().unwrap().push(request.browser);
        if !self.works.load(Ordering::Relaxed) {
            return Err(LoginError::new(LoginErrorKind::Closed, "Niet afgerond."));
        }
        Ok(Captured {
            token: Token::new(TOKEN),
            portfolio_id: Some("23588".into()),
        })
    }
    fn open_review(&self, _: &CaptureRequest, ids: PortflowIds) -> Result<(), LoginError> {
        self.reviews.lock().unwrap().push(ids.invitation);
        Ok(())
    }
    fn idle(&self) -> bool {
        false
    }
    fn close(&self) {
        *self.closed.lock().unwrap() += 1;
    }
}

fn open<'a>(
    data: &Path,
    works: bool,
    cx: &'a mut TestAppContext,
) -> (Arc<FakeBrowser>, &'a mut VisualTestContext) {
    open_with(data, works, Arc::default(), cx)
}

fn open_with<'a>(
    data: &Path,
    works: bool,
    portflow: Arc<FakePortflow>,
    cx: &'a mut TestAppContext,
) -> (Arc<FakeBrowser>, &'a mut VisualTestContext) {
    let browser = Arc::new(FakeBrowser {
        works: works.into(),
        used: Mutex::default(),
        closed: Mutex::default(),
        reviews: Mutex::default(),
    });
    let models = Arc::new(ai::FakeModels::default());
    let dashboard = Dashboard::with(data, portflow, browser.clone(), models, |work| work());
    (browser, show(dashboard.unwrap(), cx))
}

fn show(dashboard: Dashboard, cx: &mut TestAppContext) -> &mut VisualTestContext {
    cx.update(|cx| dashboard.open(cx));
    cx.run_until_parked();
    // A test that starts again has an older window too.
    let window = *cx.windows().last().unwrap();
    let cx = VisualTestContext::from_window(window, cx).into_mut();
    cx.run_until_parked();
    cx
}

fn click(cx: &mut VisualTestContext, button: &'static str) {
    if button == "Instellingen" && !is_there(cx, button) {
        click(cx, "gebruikersmenu");
    }
    let place = cx
        .debug_bounds(button)
        .unwrap_or_else(|| panic!("no button {button}"));
    cx.simulate_click(place.center(), Modifiers::none());
    cx.run_until_parked();
}

fn own_database(data: &Path) -> Database {
    Database::open(&data.join("dashboard.sqlite3")).unwrap()
}

#[gpui::test]
fn logs_in_at_the_start_and_can_disconnect(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (browser, cx) = open(data.path(), true, cx);
    assert_eq!(*browser.used.lock().unwrap(), [Browser::Chrome]);
    assert_eq!(own_database(data.path()).token(), Some(Token::new(TOKEN)));

    click(cx, "Portflow");
    click(cx, "Verbinding verbreken");
    assert!(own_database(data.path()).token().is_some(), "it asks first");
    click(cx, "Klik nog een keer om te verbreken");
    assert!(own_database(data.path()).token().is_none());
    assert!(cx.debug_bounds("Verbinding verbreken").is_none());
}

#[gpui::test]
fn a_failed_login_shows_why_and_can_be_done_again(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (browser, cx) = open(data.path(), false, cx);
    click(cx, "Portflow");
    assert!(cx.debug_bounds("message").is_some());
    click(cx, "Verbinden met Portflow");
    assert_eq!(browser.used.lock().unwrap().len(), 2);
}

#[gpui::test]
fn logs_in_with_the_chosen_browser(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (browser, cx) = open(data.path(), true, cx);
    click(cx, "Instellingen");
    click(cx, "sectie Inloggen bij Portflow");
    click(cx, "inlogbrowser");
    assert!(cx.debug_bounds("Edge").is_none(), "Edge is not installed");
    click(cx, "Firefox");
    click(cx, "Portflow");
    click(cx, "Opnieuw verbinden");
    assert_eq!(
        *browser.used.lock().unwrap(),
        [Browser::Chrome, Browser::Firefox]
    );
}

#[gpui::test]
fn works_on_the_database_of_the_python_app(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let shared = own_database(data.path());
    shared.set_setting("of_python", "1").unwrap();
    let old = data.path().join("rust/dashboard.sqlite3");
    let copy = Database::open(&old).unwrap();
    copy.set_setting("of_rust", "1").unwrap();
    drop(copy);

    open(data.path(), true, cx);
    for setting in ["of_python", "of_rust"] {
        assert_eq!(shared.setting(setting).as_deref(), Some("1"));
    }
    assert_eq!(shared.token(), Some(Token::new(TOKEN)));
    assert!(!old.exists(), "only once");
}

#[gpui::test]
fn a_token_can_be_pasted(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), false, cx);
    click(cx, "Portflow");
    click(cx, "Lukt het niet? Token plakken");
    click(cx, "eyJ…");
    cx.simulate_input("geen token");
    click(cx, "Token gebruiken");
    assert!(cx.debug_bounds("message").is_some());
    assert!(own_database(data.path()).token().is_none());

    click(cx, "eyJ…");
    cx.write_to_clipboard(ClipboardItem::new_string(format!("{TOKEN}\n")));
    cx.simulate_keystrokes("secondary-a secondary-v tab");
    cx.simulate_input("23588");
    click(cx, "Token gebruiken");
    assert_eq!(own_database(data.path()).token(), Some(Token::new(TOKEN)));
    assert!(
        cx.debug_bounds("Token gebruiken").is_none(),
        "the form is closed"
    );
    assert!(cx.debug_bounds("message").is_none());
}

#[gpui::test]
fn the_browser_stays_open_unless_turned_off(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (browser, cx) = open(data.path(), true, cx);
    assert_eq!(*browser.closed.lock().unwrap(), 0);
    click(cx, "Instellingen");
    click(cx, "sectie Inloggen bij Portflow");
    click(
        cx,
        "Inlogbrowser openhouden om evaluaties direct in Portflow te openen",
    );
    assert_eq!(*browser.closed.lock().unwrap(), 1);
    let stored = own_database(data.path()).setting("portflow_keep_login_browser");
    assert_eq!(stored.as_deref(), Some("0"));
}

#[gpui::test]
fn the_first_connection_fetches_the_students(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), true, cx);
    let own = own_database(data.path());
    let students = own.tracked_students().unwrap();
    assert_eq!(students.len(), STUDENTS.len());
    assert!(students.iter().all(|student| student.was_fetched));
    assert!(cx.debug_bounds("failed").is_none());

    // Nothing changed since; with Shift everything is fetched again.
    let changed = || own.setting("fetch_last_changed").unwrap();
    click(cx, "Verversen");
    assert_eq!(changed(), "0");
    let place = cx.debug_bounds("Verversen").unwrap().center();
    cx.simulate_click(place, Modifiers::shift());
    cx.run_until_parked();
    assert_eq!(changed(), "");
}

/// The names in the table, from top to bottom.
fn shown(cx: &mut VisualTestContext) -> Vec<&'static str> {
    let mut lines: Vec<_> = STUDENTS
        .iter()
        .filter_map(|(_, name)| {
            let selector: &'static str = format!("student {name}").leak();
            Some((cx.debug_bounds(selector)?.top(), *name))
        })
        .collect();
    lines.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    lines.into_iter().map(|(_, name)| name).collect()
}

#[gpui::test]
fn the_overview_shows_the_students_with_their_levels(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), true, cx);
    assert_eq!(shown(cx), ["Lars Koster", "Noor Peters", "Sem Bakker"]);
    assert!(cx.debug_bounds("3 van 3 studenten").is_some());
    click(cx, "sorteer Student");
    assert_eq!(shown(cx), ["Sem Bakker", "Noor Peters", "Lars Koster"]);

    let cell = cx.debug_bounds("cel 0 OC").unwrap().center();
    cx.simulate_mouse_move(cell, None, Modifiers::none());
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
    assert!(cx.debug_bounds("tooltip").is_some(), "the details");
}

#[gpui::test]
fn without_a_connection_there_are_no_students_yet(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), false, cx);
    assert!(cx.debug_bounds("no-students").is_some());
}

#[gpui::test]
fn hides_a_student_and_shows_them_again(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), true, cx);
    click(cx, "verberg Noor Peters");
    assert_eq!(shown(cx), ["Lars Koster", "Sem Bakker"]);
    assert!(cx.debug_bounds("2 van 3 studenten").is_some());
    click(cx, "wie");
    click(cx, "Alle studenten");
    assert_eq!(shown(cx).len(), 3);
    click(cx, "verberg Noor Peters");
    click(cx, "wie");
    click(cx, "Alle studenten die ik niet heb verborgen");
    assert_eq!(shown(cx).len(), 3);

    for (_, name) in STUDENTS {
        click(cx, format!("verberg {name}").leak());
    }
    assert!(cx.debug_bounds("empty-table").is_some());
    click(cx, "Toon alle studenten van wie je het portfolio kunt zien");
    assert_eq!(shown(cx).len(), 3);
}

#[gpui::test]
fn searches_while_typing(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), true, cx);
    cx.simulate_keystrokes("secondary-k");
    cx.simulate_input("noor");
    cx.run_until_parked();
    assert_eq!(shown(cx), ["Noor Peters"]);
    assert!(cx.debug_bounds("1 van 3 studenten").is_some());
    cx.simulate_input("x");
    cx.run_until_parked();
    assert!(cx.debug_bounds("empty-table").is_some());
    // The shortcut selects what was there, also from another page.
    click(cx, "Instellingen");
    cx.simulate_keystrokes("secondary-k");
    cx.simulate_input("lars");
    cx.run_until_parked();
    assert_eq!(shown(cx), ["Lars Koster"]);
}

#[gpui::test]
fn refreshes_only_the_students_on_the_screen(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let portflow = Arc::new(FakePortflow::default());
    let (_, cx) = open_with(data.path(), true, portflow.clone(), cx);
    let refresh = |cx: &mut VisualTestContext| {
        portflow.fetched.lock().unwrap().clear();
        let place = cx.debug_bounds("Verversen").unwrap().center();
        cx.simulate_click(place, Modifiers::shift());
        cx.run_until_parked();
        portflow.fetched.lock().unwrap().clone()
    };
    click(cx, "sorteer Student");
    assert_eq!(refresh(cx), [101, 102, 103], "in the order of the table");
    click(cx, "verberg Sem Bakker");
    cx.simulate_keystrokes("secondary-k");
    cx.simulate_input("o");
    cx.run_until_parked();
    assert_eq!(refresh(cx), [102, 103]);
    cx.simulate_keystrokes("secondary-k");
    cx.simulate_input("noor");
    cx.run_until_parked();
    assert_eq!(refresh(cx), [102]);
    click(cx, "Instellingen");
    let mut everyone = refresh(cx);
    everyone.sort_unstable();
    assert_eq!(everyone, [102, 103], "everyone who is not hidden");
}

#[gpui::test]
fn remembers_the_choices_in_the_overview(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), true, cx);
    assert!(cx.debug_bounds("semester").is_none(), "folded at first");
    click(cx, "Filters");
    click(cx, "semester");
    click(cx, "Semester 3");
    assert!(cx.debug_bounds("empty-table").is_some());
    let own = own_database(data.path());
    assert_eq!(own.saved_filters(StudentTable::Overview)["semester"], "3");
    click(cx, "Filters wissen");
    assert!(own.saved_filters(StudentTable::Overview).is_empty());
    assert_eq!(shown(cx).len(), 3);

    assert!(cx.debug_bounds("sorteer Coach").is_none());
    click(cx, "kolommen kiezen");
    click(cx, "kolom Coach");
    assert!(cx.debug_bounds("sorteer Coach").is_some());
    assert!(own.column_choices(StudentTable::Overview)["coach"]);
    click(cx, "kolommen kiezen");
    click(cx, "1 evaluatie");
    assert_eq!(own.colours_off(), ["n1"]);
    click(cx, "1 evaluatie");
    assert!(own.colours_off().is_empty());
    assert_eq!(
        own.setting("filters_compact_overview").as_deref(),
        Some("0")
    );
}

#[gpui::test]
fn the_semester_period_decides_what_counts(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), true, cx);
    heighten(cx);
    click(cx, "Instellingen");
    click(cx, "sectie Semesterperiode");
    let fill = |cx: &mut VisualTestContext, start: &str, end: &str| {
        click(cx, "begindatum");
        cx.simulate_keystrokes("secondary-a");
        cx.simulate_input(start);
        cx.simulate_keystrokes("tab secondary-a");
        cx.simulate_input(end);
        click(cx, "Periode opslaan");
    };
    let own = own_database(data.path());
    fill(cx, "1-2-2021", "1-9-2020");
    assert!(cx.debug_bounds("period-problem").is_some());
    assert_eq!(Period::saved(&own), None);
    fill(cx, "01-09-2020", "31-01-2021");
    assert!(cx.debug_bounds("period-saved").is_some());
    assert!(Period::saved(&own).is_some());

    // The evaluation of today does not count any more, so there are no details.
    click(cx, "Overzicht");
    let cell = cx.debug_bounds("cel 0 OC").unwrap().center();
    cx.simulate_mouse_move(cell, None, Modifiers::none());
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
    assert!(cx.debug_bounds("tooltip").is_none());
}

#[gpui::test]
fn refreshing_by_itself_follows_the_filters(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), true, cx);
    let own = own_database(data.path());
    let everyone = own.tracked_students().unwrap();
    let hidden = everyone.iter().find(|student| student.name == "Sem Bakker");
    own.set_hidden(hidden.unwrap().id, true).unwrap();
    let Scope::Screen(students) = automatic_scope(&own) else {
        panic!("not everyone");
    };
    assert_eq!(students.len(), 2);

    click(cx, "Instellingen");
    click(cx, "sectie Automatisch verversen");
    click(cx, "interval");
    click(cx, "elke 4 uur");
    let setting = AutoRefresh::load(&own);
    assert_eq!((setting.on, setting.minutes), (true, 240));
    click(
        cx,
        "Evaluaties automatisch verversen zolang het dashboard open is",
    );
    assert!(!AutoRefresh::load(&own).on);
}

fn lists(data: &Path) -> Lists {
    own_database(data).lists().unwrap()
}

#[gpui::test]
fn adds_the_open_ict_lists(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), true, cx);
    assert!(cx.debug_bounds("Gildes").is_none(), "Beheer is closed");
    click(cx, "Beheer");
    for (page, add, preset) in [
        (
            "Semesters",
            "+ Semester toevoegen",
            "Open-ICT-semesters toevoegen",
        ),
        ("Gildes", "+ Gilde toevoegen", "Open-ICT-gildes toevoegen"),
        (
            "Projecten",
            "+ Project toevoegen",
            "Open-ICT-projecten (sept 2026) toevoegen",
        ),
    ] {
        click(cx, page);
        assert!(cx.debug_bounds("nothing").is_some(), "{page}");
        click(cx, add);
        click(cx, preset);
        assert!(cx.debug_bounds("note").is_some(), "{page}");
        assert!(cx.debug_bounds("nothing").is_none(), "{page}");
    }
    let lists = lists(data.path());
    let counts = [
        lists.semesters.len(),
        lists.guilds.len(),
        lists.squads.len(),
    ];
    assert_eq!(counts, [8, 9, 19]);
}

#[gpui::test]
fn makes_changes_and_deletes_a_guild(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), true, cx);
    click(cx, "Beheer");
    click(cx, "Gildes");
    click(cx, "+ Gilde toevoegen");
    click(cx, "Gilde aanmaken");
    click(cx, "bijvoorbeeld FE of BIT");
    cx.simulate_input("fe");
    click(cx, "bijvoorbeeld Front-end gilde");
    cx.simulate_input("Front-end gilde");
    click(cx, "Opslaan");
    assert!(cx.debug_bounds("problem").is_some(), "the role is missing");
    assert!(lists(data.path()).guilds.is_empty());
    click(cx, "bijvoorbeeld Front-end developer");
    cx.simulate_input("Front-end developer");
    click(cx, "#D35400");
    click(cx, "Opslaan");
    let guild = lists(data.path()).guilds[0].item.clone();
    let shown = (&*guild.code, &*guild.name, &*guild.colour);
    assert_eq!(shown, ("FE", "Front-end gilde", "#D35400"));

    click(cx, "Bewerken FE");
    click(cx, "bijvoorbeeld Front-end gilde");
    cx.simulate_keystrokes("secondary-a");
    cx.simulate_input("Gilde front-end");
    click(cx, "Opslaan");
    assert_eq!(lists(data.path()).guilds[0].item.name, "Gilde front-end");

    click(cx, "Verwijderen FE");
    assert!(cx.debug_bounds("confirmation").is_some());
    click(cx, "Annuleren");
    assert!(cx.debug_bounds("confirmation").is_none());
    assert_eq!(lists(data.path()).guilds.len(), 1);
    click(cx, "Verwijderen FE");
    click(cx, "Definitief verwijderen");
    assert!(lists(data.path()).guilds.is_empty());
}

#[gpui::test]
fn the_display_name_follows_until_the_user_changes_it(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), true, cx);
    click(cx, "Beheer");
    click(cx, "Projecten");
    let display_name = "Opdrachtgever - Projectnaam (nummer)";
    let ways = ["+ Project toevoegen", "one-more"];
    for (add, own_name) in ways.into_iter().zip([None, Some("Eigen naam")]) {
        click(cx, add);
        click(cx, "Project aanmaken");
        click(cx, "naam van het project");
        cx.simulate_input("Spel");
        if let Some(name) = own_name {
            click(cx, display_name);
            cx.simulate_keystrokes("secondary-a");
            cx.simulate_input(name);
        }
        click(cx, "naam van de opdrachtgever");
        cx.simulate_input("Acme");
        cx.run_until_parked();
        click(cx, "Opslaan");
    }
    let squads = lists(data.path()).squads;
    let names: Vec<_> = squads.iter().map(|s| &*s.item.display_name).collect();
    assert_eq!(names, ["Acme - Spel", "Eigen naam"]);
}

#[gpui::test]
fn the_question_before_deleting_is_in_sight(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), true, cx);
    click(cx, "Beheer");
    click(cx, "Semesters");
    click(cx, "+ Semester toevoegen");
    click(cx, "Open-ICT-semesters toevoegen");
    let place = cx.debug_bounds("Bewerken Semester 1").unwrap().center();
    cx.simulate_event(ScrollEvent {
        position: place,
        delta: ScrollDelta::Pixels(point(px(0.), px(-5000.))),
        ..ScrollEvent::default()
    });
    cx.run_until_parked();
    let scrolled = cx.debug_bounds("Bewerken Semester 1").unwrap().center();
    assert!(scrolled.y < place.y, "{scrolled:?}");
    click(cx, "Verwijderen Semester 8");
    let question = cx.debug_bounds("confirmation").unwrap();
    assert!(question.top() > px(76.), "below the top bar: {question:?}");
}

fn staff(data: &Path) -> Staff {
    let period = Period {
        start: jiff::civil::date(2000, 1, 1),
        end: jiff::civil::date(2100, 1, 1),
    };
    own_database(data).staff(&LEF, period).unwrap()
}

#[gpui::test]
fn excludes_and_removes_an_assessor(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), true, cx);
    click(cx, "Beheer");
    click(cx, "Gildes");
    click(cx, "+ Gilde toevoegen");
    click(cx, "Open-ICT-gildes toevoegen");
    click(cx, "Gildemeesters");
    // Found in the fetched evaluations.
    click(cx, "Bewerken Gerrit Gildemeester");
    click(cx, "BE · Back-end gilde");
    click(cx, "Evaluaties van deze beoordelaar tellen niet mee");
    click(cx, "voornaam");
    cx.simulate_keystrokes("secondary-a backspace");
    click(cx, "Opslaan");
    assert!(cx.debug_bounds("problem").is_some(), "no first name");
    click(cx, "voornaam");
    cx.simulate_input("Gerrit");
    click(cx, "Opslaan");
    assert!(cx.debug_bounds("excluded").is_some());
    let found = staff(data.path());
    let gerrit = found.with(Role::GuildMaster).next().unwrap();
    assert!(gerrit.is_excluded);
    assert_eq!(
        (gerrit.guilds[0].code.as_str(), gerrit.evaluations),
        ("BE", 0)
    );

    click(cx, "Verwijderen Gerrit Gildemeester");
    assert!(cx.debug_bounds("confirmation").is_some());
    click(cx, "Definitief verwijderen");
    assert_eq!(staff(data.path()).with(Role::GuildMaster).count(), 0);
    assert!(cx.debug_bounds("nothing").is_some());
}

#[gpui::test]
fn chooses_a_guild_master_from_portflow(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), true, cx);
    click(cx, "Beheer");
    click(cx, "Gildemeesters");
    click(cx, "Verwijderen Gerrit Gildemeester");
    click(cx, "Definitief verwijderen");
    click(cx, "+ Gildemeester toevoegen");
    click(cx, "Uit Portflow kiezen");
    let add = "Gildemeesters toevoegen";
    assert!(cx.debug_bounds(add).is_none(), "nobody is chosen yet");
    click(cx, "Zoek op naam");
    cx.simulate_input("anders");
    cx.run_until_parked();
    assert!(cx.debug_bounds("Gerrit Gildemeester").is_none());
    cx.simulate_keystrokes("secondary-a backspace");
    cx.run_until_parked();
    click(cx, "Gerrit Gildemeester");
    click(cx, add);
    assert!(cx.debug_bounds("note").is_some());
    assert_eq!(staff(data.path()).with(Role::GuildMaster).count(), 1);
}

#[gpui::test]
fn types_and_pastes_the_names_of_coaches(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), true, cx);
    let before = staff(data.path()).with(Role::Coach).count();
    click(cx, "Beheer");
    click(cx, "Coaches");
    click(cx, "+ Coach toevoegen");
    click(cx, "Namen typen of plakken");
    cx.simulate_input("Rosa van Ree");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.debug_bounds("unknown").is_some());
    let copied = "rosa van ree\nBas Appel\n\nKees Peer\n";
    cx.write_to_clipboard(ClipboardItem::new_string(copied.into()));
    click(cx, "Plakken");
    click(cx, "Weg Kees Peer");
    click(cx, "Coaches toevoegen");
    let staff = staff(data.path());
    let names: Vec<_> = staff.with(Role::Coach).map(|m| &*m.name).collect();
    assert_eq!(names.len(), before + 2, "{names:?}");
    assert!(names.contains(&"Rosa van Ree") && names.contains(&"Bas Appel"));
}

/// The fields of the student with this name.
fn details(data: &Path, name: &str) -> domain::StudentDetails {
    let database = own_database(data);
    let known = database.student_choices().unwrap().students;
    let student = known.iter().find(|student| student.name == name).unwrap();
    database.student_details(student.id).unwrap().unwrap().0
}

#[gpui::test]
fn changes_students_in_the_list(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), true, cx);
    click(cx, "Beheer");
    click(cx, "Studenten");
    click(cx, "semester Sem Bakker");
    click(cx, "Sem 3");
    let sem = details(data.path(), "Sem Bakker");
    assert_eq!(sem.semester, Some(3));
    assert!(sem.track.is_some(), "it follows from the semester");
    click(cx, "semester Sem Bakker");
    click(cx, "–");
    assert_eq!(details(data.path(), "Sem Bakker").semester, None);

    // The guild master comes after the guild. All columns fit in this window.
    cx.simulate_resize(size(px(2200.), px(900.)));
    cx.run_until_parked();
    assert!(cx.debug_bounds("guildmaster BE Sem Bakker").is_none());
    click(cx, "Filters");
    click(cx, "beheer guild");
    click(cx, "+ Gilde toevoegen");
    click(cx, "Open-ICT-gildes toevoegen");
    click(cx, "Studenten");
    click(cx, "guild Sem Bakker");
    click(cx, "BE");
    click(cx, "guildmaster BE Sem Bakker");
    click(cx, "Gerrit");
    let guilds = details(data.path(), "Sem Bakker").guilds;
    assert!(guilds.len() == 1 && guilds[0].1.is_some());
}

#[gpui::test]
fn edits_and_hides_a_student(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), true, cx);
    heighten(cx);
    click(cx, "Beheer");
    click(cx, "Studenten");
    click(cx, "open Sem Bakker");
    click(cx, "coach");
    click(cx, "Gerrit Gildemeester");
    click(cx, "startdatum, zoals 1-9-2026");
    cx.simulate_input("31-02-2026");
    click(cx, "Opslaan");
    assert!(cx.debug_bounds("problem").is_some());
    click(cx, "startdatum, zoals 1-9-2026");
    cx.simulate_keystrokes("secondary-a backspace");
    cx.simulate_input("02-02-2026");
    click(cx, "Opslaan");
    assert!(cx.debug_bounds("note").is_some());
    let sem = details(data.path(), "Sem Bakker");
    assert!(sem.coach.is_some());
    assert_eq!(sem.start, Some(jiff::civil::date(2026, 2, 2)));

    click(cx, "open Sem Bakker");
    click(cx, "Student verbergen");
    click(cx, "Verbergen");
    assert!(cx.debug_bounds("open Sem Bakker").is_none());
    click(cx, "Filters");
    click(cx, "wie");
    click(cx, "Studenten die ik heb verborgen");
    click(cx, "open Sem Bakker");
    click(cx, "Weer tonen");
    assert!(cx.debug_bounds("open Sem Bakker").is_none());
}

#[gpui::test]
fn folded_filters_leave_only_the_first_line(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), true, cx);
    widen(cx);
    click(cx, "Beheer");
    click(cx, "Studenten");
    let button = cx.debug_bounds("Filters").unwrap().origin;
    let folded = ["wie", "+ Student toevoegen", "beheer guild", "groeperen"];
    assert!(folded.iter().all(|name| !is_there(cx, name)));
    click(cx, "Filters");
    all_there(cx, &folded);
    assert_eq!(cx.debug_bounds("Filters").unwrap().origin, button);
    click(cx, "Overzicht");
    assert!(is_there(cx, "wie") && !is_there(cx, "+ Student toevoegen"));
}

#[gpui::test]
fn adds_a_student_from_the_overview(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), true, cx);
    let count = || {
        own_database(data.path())
            .student_choices()
            .unwrap()
            .students
            .len()
    };
    heighten(cx);
    click(cx, "Filters");
    click(cx, "+ Student toevoegen");
    click(cx, "Handmatig invoeren");
    click(cx, "Opslaan");
    assert!(cx.debug_bounds("problem").is_some(), "no name");
    click(cx, "voor- en achternaam");
    cx.simulate_input("sem  bakker");
    click(cx, "Opslaan");
    assert!(cx.debug_bounds("duplicate").is_some());
    assert_eq!(count(), 3);
    click(cx, "Toch toevoegen");
    click(cx, "Opslaan");
    assert_eq!(count(), 4);
    assert!(cx.debug_bounds("note").is_some());
}

#[gpui::test]
fn becomes_coach_from_the_overview(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), true, cx);
    click(cx, "Filters");
    click(cx, "kolommen kiezen");
    click(cx, "kolom Coach");
    click(cx, "Filters");
    click(cx, "Filters");
    click(cx, "mij coach Sem Bakker");
    let coach = details(data.path(), "Sem Bakker").coach;
    let staff = staff(data.path());
    let user = staff.members.iter().find(|member| member.is_user).unwrap();
    assert_eq!(coach, Some(user.id));
    assert!(cx.debug_bounds("mij coach Sem Bakker").is_none());
}

/// Makes the window wide enough for every column of the student list.
fn widen(cx: &mut VisualTestContext) {
    cx.simulate_resize(size(px(2400.), px(1200.)));
    cx.run_until_parked();
}

fn add_column(cx: &mut VisualTestContext, code: &str, name: &str, kind: &'static str) {
    click(cx, "+ Kolom toevoegen");
    click(cx, "bijvoorbeeld AW");
    cx.simulate_input(code);
    click(cx, "bijvoorbeeld Aanwezigheid");
    cx.simulate_input(name);
    click(cx, "type");
    click(cx, kind);
    click(cx, "Opslaan");
}

/// The codes in the last list of this kind.
fn codes(data: &Path, kind: fn(ChoiceListKind) -> bool) -> Vec<String> {
    let mut lists = own_database(data).choice_lists().unwrap().into_iter();
    let list = lists.rfind(|list| kind(list.kind)).unwrap();
    let choices = list.choices.into_iter();
    choices.map(|listed| listed.choice.code).collect()
}

#[gpui::test]
fn makes_a_choice_column_and_fills_it_in(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), true, cx);
    widen(cx);
    click(cx, "Beheer");
    click(cx, "Kolommen");
    assert!(cx.debug_bounds("nothing").is_some());
    add_column(cx, "OC", "Werkplek", "Keuzelijst");
    assert!(cx.debug_bounds("problem").is_some(), "OC is a skill");
    click(cx, "bijvoorbeeld AW");
    cx.simulate_keystrokes("secondary-a backspace");
    cx.simulate_input("WP");
    click(cx, "Opslaan");

    click(cx, "Studenten");
    click(cx, "Filters");
    click(cx, "beheer custom:1");
    click(cx, "code voor Werkplek");
    cx.simulate_input("Thuis");
    cx.simulate_keystrokes("enter");
    click(cx, "code voor Werkplek");
    cx.simulate_input("thuis");
    click(cx, "+ Toevoegen Werkplek");
    assert!(cx.debug_bounds("problem").is_some(), "it is there already");
    cx.simulate_keystrokes("secondary-a backspace");
    click(cx, "code voor Werkplek");
    cx.simulate_keystrokes("secondary-a backspace");
    cx.simulate_input("Kantoor");
    click(cx, "+ Toevoegen Werkplek");
    let of_column = |kind| matches!(kind, ChoiceListKind::Column(_));
    assert_eq!(codes(data.path(), of_column), ["Thuis", "Kantoor"]);
    click(cx, "omhoog Kantoor");
    assert_eq!(codes(data.path(), of_column), ["Kantoor", "Thuis"]);

    click(cx, "Studenten");
    click(cx, "vul WP Sem Bakker");
    click(cx, "Thuis");
    let filled = details(data.path(), "Sem Bakker").custom;
    assert_eq!(filled.len(), 1);
    click(cx, "filter Werkplek");
    click(cx, "Thuis");
    assert!(cx.debug_bounds("open Sem Bakker").is_some());
    assert!(cx.debug_bounds("open Noor Peters").is_none());
    click(cx, "Filters wissen");
    click(cx, "groeperen");
    click(cx, "Groeperen: Werkplek");
    assert!(cx.debug_bounds("groep Thuis").is_some());

    click(cx, "kolommen kiezen");
    click(cx, "kolom WP");
    assert!(cx.debug_bounds("vul WP Sem Bakker").is_none());
}

#[gpui::test]
fn types_a_percentage_in_the_overview(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), true, cx);
    widen(cx);
    click(cx, "Beheer");
    click(cx, "Kolommen");
    add_column(cx, "AW", "Aanwezigheid", "Percentage");
    click(cx, "Overzicht");
    let filled = |name: &str| -> Vec<String> {
        let custom = details(data.path(), name).custom.into_iter();
        custom.map(|(_, value)| value).collect()
    };
    click(cx, "vul AW Sem Bakker");
    cx.simulate_input("120");
    cx.simulate_keystrokes("enter");
    assert!(cx.debug_bounds("overview-problem").is_some());
    assert!(filled("Sem Bakker").is_empty());
    cx.simulate_keystrokes("secondary-a backspace");
    cx.simulate_input("80%");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(filled("Sem Bakker"), ["80"]);
    assert!(cx.debug_bounds("overview-problem").is_none());
    assert!(cx.debug_bounds("invullen").is_none());

    // Going to another cell saves too, and escape does not.
    click(cx, "vul AW Noor Peters");
    cx.simulate_input("55");
    click(cx, "vul AW Lars Koster");
    assert_eq!(filled("Noor Peters"), ["55"]);
    cx.simulate_input("10");
    cx.simulate_keystrokes("escape");
    assert!(filled("Lars Koster").is_empty());
    click(cx, "vul AW Sem Bakker");
    cx.simulate_keystrokes("backspace enter");
    cx.run_until_parked();
    assert!(filled("Sem Bakker").is_empty());
}

#[gpui::test]
fn fills_in_the_own_columns_in_the_form(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), true, cx);
    widen(cx);
    click(cx, "Beheer");
    click(cx, "Kolommen");
    add_column(cx, "AW", "Aanwezigheid", "Percentage");
    click(cx, "Studenten");
    click(cx, "open Sem Bakker");
    click(cx, "0 tot en met 100");
    cx.simulate_input("120");
    click(cx, "voor- en achternaam");
    cx.simulate_input("x");
    click(cx, "Opslaan");
    assert!(cx.debug_bounds("problem").is_some());
    assert!(details(data.path(), "Sem Bakker").custom.is_empty());
    click(cx, "0 tot en met 100");
    cx.simulate_keystrokes("secondary-a backspace");
    cx.simulate_input("75");
    click(cx, "Opslaan");
    let custom = details(data.path(), "Sem Bakkerx").custom;
    assert_eq!(custom[0].1, "75");

    click(cx, "Kolommen");
    click(cx, "Verwijderen AW");
    assert!(cx.debug_bounds("confirmation").is_some());
    click(cx, "Definitief verwijderen");
    assert!(cx.debug_bounds("nothing").is_some());
    assert!(details(data.path(), "Sem Bakkerx").custom.is_empty());
}

#[gpui::test]
fn changes_the_choices_of_the_standard_lists(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), true, cx);
    widen(cx);
    let roles = || codes(data.path(), |kind| kind == ChoiceListKind::SquadRole);
    click(cx, "Beheer");
    click(cx, "Studenten");
    click(cx, "squadrole Sem Bakker");
    click(cx, "SM");
    click(cx, "Filters");
    click(cx, "beheer squadrole");
    click(cx, "Bewerken PO");
    click(cx, "kort, staat in de tabel");
    cx.simulate_keystrokes("secondary-a backspace");
    cx.simulate_input("sm");
    click(cx, "Opslaan");
    assert!(cx.debug_bounds("problem").is_some());
    cx.simulate_keystrokes("secondary-a backspace");
    click(cx, "kort, staat in de tabel");
    cx.simulate_keystrokes("secondary-a backspace");
    cx.simulate_input("Owner");
    click(cx, "Opslaan");
    assert_eq!(roles(), ["Owner", "SM", "2ePO", "2eSM"]);

    click(cx, "Verwijderen SM");
    click(cx, "Definitief verwijderen");
    assert_eq!(details(data.path(), "Sem Bakker").squad_role, None);
    click(cx, "Open-ICT-standaard toevoegen Rol in de squad");
    assert!(cx.debug_bounds("note").is_some());
    assert_eq!(roles(), ["Owner", "2ePO", "2eSM", "PO", "SM"]);
}

fn link(data: &Path, name: &str) -> Option<i64> {
    let choices = own_database(data).student_choices().unwrap();
    let mut students = choices.students.into_iter();
    students
        .rfind(|student| student.name == name)
        .unwrap()
        .portflow_id
}

/// The whole form of a student has to be in sight.
fn heighten(cx: &mut VisualTestContext) {
    cx.simulate_resize(size(px(1300.), px(1500.)));
    cx.run_until_parked();
}

fn open_form(cx: &mut VisualTestContext, student: &'static str) {
    heighten(cx);
    if cx.debug_bounds(student).is_none() {
        click(cx, "Beheer");
        click(cx, "Studenten");
    }
    click(cx, student);
}

#[gpui::test]
fn writes_notes_of_more_lines(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), true, cx);
    open_form(cx, "open Sem Bakker");
    click(cx, "notities over deze student, alleen voor jou");
    cx.simulate_input("Wil naar het buitenland");
    cx.simulate_keystrokes("enter enter");
    cx.simulate_input("Vraag naar de stage ");
    click(cx, "Opslaan");
    let notes = "Wil naar het buitenland\n\nVraag naar de stage";
    assert_eq!(details(data.path(), "Sem Bakker").notes, notes);
    click(cx, "open Sem Bakker");
    click(cx, "Opslaan");
    assert_eq!(details(data.path(), "Sem Bakker").notes, notes);
}

#[gpui::test]
fn links_a_student_by_hand(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let portflow = Arc::new(FakePortflow::default());
    let (_, cx) = open_with(data.path(), true, portflow.clone(), cx);
    // Two with the same name are not linked by themselves.
    *portflow.others.lock().unwrap() = vec![(104, "Eva Kok"), (105, "Eva Kok")];
    open_form(cx, "open Sem Bakker");
    click(cx, "koppeling");
    assert!(cx.debug_bounds("Noor Peters").is_none(), "someone else's");
    click(cx, "Eva Kok · portfolio 105");
    click(cx, "Opslaan");
    assert_eq!(link(data.path(), "Sem Bakker"), Some(105));
    click(cx, "open Sem Bakker");
    click(cx, "koppeling");
    click(cx, "Niet gekoppeld");
    click(cx, "Opslaan");
    assert_eq!(link(data.path(), "Sem Bakker"), None);

    click(cx, "Portflow");
    click(cx, "Verbinding verbreken");
    click(cx, "Klik nog een keer om te verbreken");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    click(cx, "open Noor Peters");
    click(cx, "Opslaan");
    assert_eq!(link(data.path(), "Noor Peters"), Some(102), "it stays");
}

#[gpui::test]
fn chooses_students_from_portflow(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let portflow = Arc::new(FakePortflow::default());
    let (_, cx) = open_with(data.path(), true, portflow.clone(), cx);
    *portflow.others.lock().unwrap() = vec![(104, "Eva Kok"), (105, "Tim Vos"), (106, "Bo Vos")];
    click(cx, "Filters");
    click(cx, "+ Student toevoegen");
    click(cx, "Uit Portflow kiezen");
    assert!(cx.debug_bounds("Eva Kok").is_some());
    assert!(cx.debug_bounds("Sem Bakker").is_none(), "not a choice");
    click(cx, "Zoek op naam");
    cx.simulate_input("vos");
    click(cx, "Selecteer alles");
    click(cx, "Bo Vos");
    click(cx, "1 student toevoegen");
    assert!(cx.debug_bounds("note").is_some());
    assert_eq!(link(data.path(), "Tim Vos"), Some(105));
    assert!(details(data.path(), "Tim Vos").coach.is_some());
    let students = own_database(data.path())
        .student_choices()
        .unwrap()
        .students;
    assert_eq!(students.len(), 4);
}

#[gpui::test]
fn logs_in_before_choosing_from_portflow(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (browser, cx) = open(data.path(), false, cx);
    click(cx, "Studenten toevoegen");
    click(cx, "Uit Portflow kiezen");
    assert_eq!(
        browser.used.lock().unwrap().len(),
        2,
        "at the start and now"
    );
    assert!(cx.debug_bounds("Selecteer alles").is_none());
    browser.works.store(true, Ordering::Relaxed);
    click(cx, "Inloggen bij Portflow");
    assert!(cx.debug_bounds("Selecteer alles").is_some());
}

#[gpui::test]
fn a_new_student_is_linked_right_away(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let portflow = Arc::new(FakePortflow::default());
    let (_, cx) = open_with(data.path(), true, portflow.clone(), cx);
    *portflow.others.lock().unwrap() = vec![(104, "Eva Kok")];
    heighten(cx);
    click(cx, "Filters");
    for name in ["eva kok", "Tim Vos"] {
        click(cx, "Overzicht");
        click(cx, "+ Student toevoegen");
        click(cx, "Handmatig invoeren");
        click(cx, "voor- en achternaam");
        cx.simulate_input(name);
        click(cx, "Opslaan");
        assert!(cx.debug_bounds("note").is_some());
    }
    assert_eq!(link(data.path(), "eva kok"), Some(104));
    assert_eq!(link(data.path(), "Tim Vos"), None);
}

// Translated from tests/test_to_review.py, test_colleague_requests.py, test_student_page.py and
// test_self_assessment.py, as far as they are about the pages.

fn evaluation(
    skill: &'static str,
    date: &str,
    request: i64,
    title: &str,
    given: Option<(&str, &str)>,
) -> NewEvaluation {
    let (level, assessor) = given.unzip();
    NewEvaluation {
        skill,
        kind: if given.is_some() {
            Kind::Assessed
        } else {
            Kind::SelfEvaluation
        },
        level: Some(level.unwrap_or("2").into()),
        date: date.into(),
        assessor: assessor.map(Into::into),
        request_id: Some(request),
        request_title: Some(title.into()),
        request_status: Some(if request < 7 { "scored" } else { "not_started" }.into()),
        text: None,
        open_reviewers: Vec::new(),
    }
}

fn received(request: i64, title: &str, student: (i64, &str), date: &str) -> ReceivedRequest {
    ReceivedRequest {
        request_id: request,
        invitation_id: None,
        title: title.into(),
        student_name: student.1.into(),
        student_portflow_id: Some(student.0),
        portfolio_id: None,
        status: "not_started".into(),
        created_at: format!("{date}T10:00:00Z"),
        note: String::new(),
    }
}

/// A database from before the window opens: request 7 waits for the user, and request 8 for a
/// colleague. Gives the ids of Lotte Bakker and Sem de Wit.
fn with_requests(data: &Path) -> (Database, i64, i64) {
    let folder = data.join("rust");
    std::fs::create_dir_all(folder).unwrap();
    let database = own_database(data);
    let period = Period {
        start: jiff::civil::date(2026, 9, 1),
        end: jiff::civil::date(2027, 1, 31),
    };
    period.save(&database).unwrap();
    for (key, value) in [
        ("portflow_user_name", "Marieke Ploeg"),
        ("requests_last_fetched", "2026-11-18T10:00:00Z"),
    ] {
        database.set_setting(key, value).unwrap();
    }
    let shared = [(11, "Lotte Bakker"), (12, "Sem de Wit")].map(|(id, name)| SharedStudent {
        portflow_id: id,
        name: name.into(),
        portfolios: vec![id],
    });
    database.link_shared(&shared).unwrap();
    let students = database.tracked_students().unwrap();
    let id = |name| {
        let student = students.iter().find(|student| student.name == name);
        student.unwrap().id
    };
    let (lotte, sem) = (id("Lotte Bakker"), id("Sem de Wit"));
    let me = Some(("1", "Marieke Ploeg"));
    let evaluations = vec![
        evaluation("OC", "2026-09-22", 6, "OC eerste keer", None),
        evaluation("OC", "2026-10-01", 6, "OC eerste keer", me),
        evaluation("BD", "2026-10-07", 7, "BD voor mij", None),
        evaluation("PL", "2026-10-09", 8, "PL voor een ander", None),
    ];
    fetched(&database, lotte, evaluations);
    fetched(&database, sem, Vec::new());
    let requests = [
        received(7, "BD voor mij", (11, "Lotte Bakker"), "2026-10-07"),
        received(9, "Van buiten", (99, "Noor Smit"), "2026-10-08"),
    ];
    database.save_received_requests(&requests).unwrap();
    (database, lotte, sem)
}

fn fetched(database: &Database, student: i64, evaluations: Vec<NewEvaluation>) {
    let outcome = Outcome::Fetched {
        evaluations,
        signatures: HashMap::new(),
        unfinished: Vec::new(),
    };
    database
        .save_outcome(student, &outcome, Timestamp::now())
        .unwrap();
}

fn is_there(cx: &mut VisualTestContext, selector: &'static str) -> bool {
    cx.debug_bounds(selector).is_some()
}

#[gpui::test]
fn shows_what_there_is_to_review(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (database, ..) = with_requests(data.path());
    show_parts(&database, "evaluations_parts", &LISTS);
    let (_, cx) = open(data.path(), false, cx);
    heighten(cx);
    assert!(is_there(cx, "2 te beoordelen"), "the number in the menu");
    click(cx, "Evaluaties");
    assert!(is_there(cx, "Te beoordelen door mij"));
    assert!(is_there(cx, "Te beoordelen door collega · 1"));
    assert!(
        is_there(cx, "–"),
        "nothing is known about someone else's student"
    );
    let top = |cx: &mut VisualTestContext, line| cx.debug_bounds(line).unwrap().top();
    assert!(top(cx, "verzoek BD voor mij") < top(cx, "verzoek Van buiten"));

    click(cx, "verzoek PL voor een ander");
    assert!(is_there(cx, "naar student") && is_there(cx, "tab Uitleg"));
    click(cx, "terug");
    assert!(is_there(cx, "Te beoordelen door mij"));
}

/// Spec 091.
#[gpui::test]
fn hides_what_waits_for_the_self_evaluation(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (database, ..) = with_requests(data.path());
    show_parts(&database, "evaluations_parts", &LISTS);
    database.run(
        "INSERT INTO received_requests (review_request_id, title, student_portflow_id, status,
             created_at) VALUES (20, 'Te vroeg', 12, 'not_started', '2026-10-09T10:00:00Z');
         INSERT INTO unfinished_requests SELECT 20, id FROM students WHERE portflow_user_id = 12;
         INSERT INTO evaluations (student_id, skill, kind, date, review_request_id,
             review_request_title, review_request_status)
             SELECT id, 'KO', 'self', '2026-10-09', 20, 'Te vroeg', 'not_started'
             FROM students WHERE portflow_user_id = 12",
    );
    let (_, cx) = open(data.path(), false, cx);
    heighten(cx);
    assert!(is_there(cx, "2 te beoordelen"));
    click(cx, "Evaluaties");
    assert!(!is_there(cx, "verzoek Te vroeg"));
    let line = "1 verzoek wacht nog op de zelfevaluatie van de student.";
    assert!(is_there(cx, line));
    let link = cx.debug_bounds(line).unwrap();
    click(cx, "Tonen");
    assert!(is_there(cx, "verzoek Te vroeg") && is_there(cx, "2 te beoordelen"));
    assert_eq!(
        cx.debug_bounds(line).unwrap(),
        link,
        "the link stays in place"
    );
    assert!(cx.debug_bounds("verzoek Te vroeg").unwrap().top() >= link.bottom());
    click(cx, "Verbergen");
    assert!(!is_there(cx, "verzoek Te vroeg") && is_there(cx, line));
}

#[gpui::test]
fn who_decides_about_the_requests_to_a_colleague(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (database, lotte, _) = with_requests(data.path());
    database.set_hidden(lotte, true).unwrap();
    show_parts(&database, "evaluations_parts", &LISTS);
    let none = "Er liggen geen evaluatieverzoeken van deze studenten bij een collega.";
    {
        let (_, cx) = open(data.path(), false, cx);
        click(cx, "Evaluaties");
        assert!(is_there(cx, none) && is_there(cx, "Te beoordelen door mij"));
        click(cx, "wie");
        click(cx, "Alle studenten");
        assert!(is_there(cx, "Te beoordelen door collega · 1"));
    }
    // Remembered, and apart from the overview.
    assert_eq!(
        own_database(data.path())
            .setting("evaluations_who")
            .as_deref(),
        Some("iedereen")
    );
}

#[gpui::test]
fn without_a_fetch_the_lists_say_so(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), false, cx);
    assert!(!is_there(cx, "0 te beoordelen"));
    click(cx, "Evaluaties");
    assert!(is_there(
        cx,
        "De evaluatieverzoeken die op jouw beoordeling wachten, verschijnen hier na \"Verversen\"."
    ));
}

#[gpui::test]
fn the_page_of_a_student(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    with_requests(data.path());
    let (_, cx) = open(data.path(), false, cx);
    heighten(cx);
    click(cx, "naam Lotte Bakker");
    for shown in [
        "1 september 2026 – 31 januari 2027",
        "niveau OC",
        "Nog geen zelfassessment ingeleverd",
        "blok W4 OC 1",
        "blok W6 BD ?",
        "Openstaande evaluaties · 2",
        "aan jou",
        "beoordeeld OC eerste keer",
        "door jou",
    ] {
        assert!(is_there(cx, shown), "{shown}");
    }
    assert!(!is_there(cx, "telt niet mee"));
    let top = |cx: &mut VisualTestContext, shown| cx.debug_bounds(shown).unwrap().top();
    assert!(top(cx, "Openstaande evaluaties · 2") < top(cx, "niveau OC"));
    click(cx, "terug");
    assert!(is_there(cx, "naam Sem de Wit"));
    click(cx, "naam Sem de Wit");
    for empty in [
        "Nog geen evaluaties in deze semesterperiode.",
        "Er staan geen evaluaties open.",
        "Nog geen beoordeelde evaluaties in deze semesterperiode.",
    ] {
        assert!(is_there(cx, empty), "{empty}");
    }
}

#[gpui::test]
fn the_self_assessment_has_its_own_line(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (database, _, sem) = with_requests(data.path());
    let given = Some(("1", "Joost Visser"));
    let evaluations = LEF.iter().flat_map(|skill| {
        [
            evaluation(skill.code, "2026-12-01", 5, "", None),
            evaluation(skill.code, "2026-12-10", 5, "", given),
        ]
    });
    fetched(&database, sem, evaluations.collect());
    let choices = [("coach".to_string(), true)].into();
    database
        .save_column_choices(StudentTable::Overview, &choices)
        .unwrap();
    let (_, cx) = open(data.path(), false, cx);
    heighten(cx);
    click(cx, "naam Sem de Wit");
    assert!(is_there(cx, "assessment PL 2 → 1"));
    // Below its own skill, also with a column after the skills.
    assert!(is_there(cx, "kolomkop Coach"));
    for skill in &LEF {
        let level = format!("niveau {}", skill.code).leak();
        let given = format!("assessment {} 2 → 1", skill.code).leak();
        let [level, given] = [level, given].map(|shown| cx.debug_bounds(shown).unwrap().center().x);
        assert!((level - given).abs() < px(1.), "{}", skill.code);
    }
    assert!(is_there(cx, "Nog geen evaluaties in deze semesterperiode."));
}

#[gpui::test]
fn edits_the_student_and_comes_back(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    with_requests(data.path());
    let (_, cx) = open(data.path(), false, cx);
    heighten(cx);
    click(cx, "naam Lotte Bakker");
    click(cx, "Bewerken");
    assert!(!is_there(cx, "blok W4 OC 1"));
    click(cx, "Annuleren");
    assert!(is_there(cx, "blok W4 OC 1"));
}

#[gpui::test]
fn refreshes_only_the_shown_student(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let portflow: Arc<FakePortflow> = Arc::default();
    let (_, cx) = open_with(data.path(), true, portflow.clone(), cx);
    click(cx, "naam Noor Peters");
    portflow.fetched.lock().unwrap().clear();
    let refresh = cx.debug_bounds("Verversen").unwrap().center();
    cx.simulate_click(refresh, Modifiers::shift());
    cx.run_until_parked();
    assert_eq!(*portflow.fetched.lock().unwrap(), [102]);
}

// Translated from tests/test_evaluation_panel.py and test_general_texts.py.

#[gpui::test]
fn reads_the_evaluations_behind_a_cell(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (database, lotte, sem) = with_requests(data.path());
    let written = |text: &str, evaluation| NewEvaluation {
        text: Some(text.into()),
        ..evaluation
    };
    let given = Some(("1", "Joost Visser"));
    let title = "OC eerste keer";
    let evaluations = vec![
        written(
            "<p>Overzicht</p>",
            evaluation("OC", "2026-09-22", 6, title, None),
        ),
        written(
            "<p>Goed</p>",
            evaluation("OC", "2026-10-01", 6, title, given),
        ),
    ];
    fetched(&database, lotte, evaluations);
    let open_request = evaluation("OC", "2026-10-07", 7, "OC voor mij", None);
    fetched(&database, sem, vec![open_request]);
    let review = Review {
        id: 1,
        request_id: Some(6),
        role: "self".into(),
        date: "2026-09-22T10:00:00Z".into(),
        comment: "<p>Algemeen</p>".into(),
        ..Review::default()
    };
    database
        .save_general_texts(lotte, 11, None, Some(&[review]))
        .unwrap();

    let (_, cx) = open(data.path(), false, cx);
    // The cells must not be behind the panel.
    cx.simulate_resize(size(px(2000.), px(1000.)));
    cx.run_until_parked();
    assert!(!is_there(cx, "zijpaneel"));
    click(cx, "cel 0 KO");
    assert!(!is_there(cx, "zijpaneel"), "nothing to read");
    click(cx, "cel 0 OC");
    for shown in [
        "gesprek OC eerste keer",
        "Algemene toelichting",
        "Lotte Bakker · zelfevaluatie · 22-9-2026",
        "Lotte Bakker · zelfevaluatie · niveau 2 · 22-9-2026",
        "Joost Visser · overig · niveau 1 · 1-10-2026",
    ] {
        assert!(is_there(cx, shown), "{shown}");
    }
    // The page stays usable: another cell takes its place.
    click(cx, "cel 1 OC");
    assert!(is_there(cx, "gesprek OC voor mij") && is_there(cx, "Nog niet beoordeeld."));
    assert!(!is_there(cx, "gesprek OC eerste keer"));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!is_there(cx, "zijpaneel"));
}

#[gpui::test]
fn reads_the_evaluations_on_the_page_of_a_student(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    with_requests(data.path());
    let (_, cx) = open(data.path(), false, cx);
    heighten(cx);
    click(cx, "naam Lotte Bakker");
    for (place, title) in [
        ("blok W4 OC 1", "gesprek OC eerste keer"),
        ("niveau BD", "gesprek BD voor mij"),
    ] {
        let place = cx.debug_bounds(place).unwrap().origin + point(px(5.), px(5.));
        cx.simulate_click(place, Modifiers::none());
        cx.run_until_parked();
        assert!(is_there(cx, title), "{title}");
        click(cx, "paneel sluiten");
        assert!(!is_there(cx, "zijpaneel"));
    }
    click(cx, "blok W4 OC 1");
    click(cx, "terug");
    assert!(!is_there(cx, "zijpaneel"), "it belongs to the page");
}

// Translated from tests/test_evidence.py, test_feedback.py, test_evidence_detail.py and
// test_evidence_files.py, as far as they are about the pages.

#[gpui::test]
fn the_evidence_of_a_student_is_fetched_with_the_page(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    with_requests(data.path());
    let (_, cx) = open(data.path(), true, cx);
    heighten(cx);
    click(cx, "naam Lotte Bakker");
    for shown in [
        "1 feedbackvraag · 1 beantwoord · 1 reactie · van 1 persoon · eerste reactie gemiddeld na 1 dag",
        "teken PL 0",
        "teken PL 1",
        "teken Feedbackvraag 0",
    ] {
        assert!(is_there(cx, shown), "{shown}");
    }
    click(cx, "teken PL 0");
    for shown in [
        "zijpaneel",
        "bewijsstuk Retro",
        "Bewijsstuk (tekst)",
        "Lotte Bakker · de student zelf · 8-10-2026 · feedbackvraag",
        "Joost Visser · coach · 9-10-2026",
    ] {
        assert!(is_there(cx, shown), "{shown}");
    }
    click(cx, "paneel sluiten");
    click(cx, "teken Reactie 0");
    assert!(is_there(cx, "bewijsstuk Retro"));
}

#[gpui::test]
fn the_files_of_evidence(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    with_requests(data.path());
    let (_, cx) = open(data.path(), true, cx);
    heighten(cx);
    click(cx, "naam Lotte Bakker");
    click(cx, "teken PL 1");
    for shown in [
        "bestand bord.png",
        "bestand demo.mp4",
        "Afspelen",
        "Dit bestand kan niet in het dashboard worden getoond.",
        "Nog geen feedback bij dit bewijsstuk.",
    ] {
        assert!(is_there(cx, shown), "{shown}");
    }
    let kept = data.path().join("rust/bestanden");
    assert!(kept.join("11-21.png").exists());
    assert!(
        !kept.join("11-22.mp4").exists(),
        "only when the user plays it"
    );

    click(cx, "Groot bekijken");
    assert!(is_there(cx, "groot bestand"));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!is_there(cx, "groot bestand") && is_there(cx, "zijpaneel"));
}

/// The user does not want to click through a pdf (2027-01-02).
#[gpui::test]
fn scrolls_through_a_pdf(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    with_requests(data.path());
    let kept = data.path().join("rust/bestanden");
    std::fs::create_dir_all(&kept).unwrap();
    let page = "<</Type/Page/Parent 2 0 R/MediaBox[0 0 100 200]>>endobj";
    let pdf = format!(
        "%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n\
         2 0 obj<</Type/Pages/Kids[3 0 R 4 0 R 5 0 R]/Count 3>>endobj\n\
         3 0 obj{page}\n4 0 obj{page}\n5 0 obj{page}\ntrailer<</Root 1 0 R>>"
    );
    std::fs::write(kept.join("11-21.pdf"), pdf).unwrap();
    let description = r#"{"file": "11-21.pdf", "mime": "application/pdf"}"#;
    std::fs::write(kept.join("11-21.json"), description).unwrap();
    let (_, cx) = open(data.path(), true, cx);
    heighten(cx);
    click(cx, "naam Lotte Bakker");
    click(cx, "teken PL 1");
    assert!(is_there(cx, "Pagina 1 van 3"));
    let wheel = |cx: &mut VisualTestContext| {
        let position = cx.debug_bounds("pdf").unwrap().center();
        cx.simulate_event(gpui::ScrollEvent {
            position,
            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-9999.))),
            ..Default::default()
        });
        cx.run_until_parked();
    };
    wheel(cx);
    assert!(!is_there(cx, "Pagina 1 van 3"));

    click(cx, "Groot bekijken");
    let window = cx.update(|window, _| window.viewport_size());
    let pdf = cx.debug_bounds("pdf").unwrap();
    assert!(pdf.size.height > window.height * 0.7, "{pdf:?}");
    assert!(pdf.bottom() < window.height, "{pdf:?}");
}

#[gpui::test]
fn without_a_connection_the_page_says_so(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    with_requests(data.path());
    let (_, cx) = open(data.path(), false, cx);
    heighten(cx);
    click(cx, "naam Lotte Bakker");
    let problem = "Niet verbonden met Portflow: de bewijsstukken zijn niet opgehaald.";
    assert!(is_there(cx, problem));
    assert!(is_there(cx, "open BD voor mij"), "the rest is there");
}

// Translated from tests/test_evaluation_page.py.

fn mention(id: i64, name: &str) -> String {
    format!(
        "<p>Zie <span data-id=\"{id}\" data-label=\"{name}\" \
         data-mention-type=\"evidence\">@{name}</span></p>"
    )
}

fn mentioning_requests() -> Vec<ReceivedRequest> {
    let request = ReceivedRequest {
        note: mention(502, "Presentatie"),
        ..received(7, "BD voor mij", (11, "Lotte Bakker"), "2026-10-07")
    };
    let other = received(9, "Van buiten", (99, "Noor Smit"), "2026-10-08");
    vec![request, other]
}

/// The student names evidence 501 in the request to the user, and 502 in the note with it.
fn with_mentions(data: &Path) -> Database {
    let (database, lotte, _) = with_requests(data);
    let bd = NewEvaluation {
        text: Some(mention(501, "Retro")),
        ..evaluation("BD", "2026-10-07", 7, "BD voor mij", None)
    };
    let given = Some(("1", "Joost Visser"));
    let evaluations = vec![
        bd,
        evaluation("OC", "2026-09-22", 6, "OC eerste keer", None),
        evaluation("OC", "2026-10-01", 6, "OC eerste keer", given),
        evaluation("PL", "2026-10-09", 8, "PL voor een ander", None),
    ];
    fetched(&database, lotte, evaluations);
    let requests = mentioning_requests();
    database.save_received_requests(&requests).unwrap();
    database
}

fn all_there(cx: &mut VisualTestContext, selectors: &[&'static str]) {
    for selector in selectors {
        assert!(is_there(cx, selector), "{selector}");
    }
}

#[gpui::test]
fn the_page_of_a_request(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    with_mentions(data.path());
    let portflow = Arc::new(FakePortflow::default());
    *portflow.received.lock().unwrap() = mentioning_requests();
    let (_, cx) = open_with(data.path(), true, portflow, cx);
    // The first connection fetched, and this Portflow has no evaluations of Lotte.
    with_mentions(data.path());
    cx.simulate_resize(size(px(1600.), px(1500.)));
    click(cx, "Evaluaties");
    click(cx, "verzoek BD voor mij");
    all_there(
        cx,
        &[
            "links",
            "rechts",
            "tab Uitleg",
            "tab Presentatie",
            "tab Retro",
            "niveau BD 0",
        ],
    );
    let place = |cx: &mut VisualTestContext, tab| cx.debug_bounds(tab).unwrap().origin.x;
    assert!(
        place(cx, "tab Presentatie") < place(cx, "tab Retro"),
        "note first"
    );

    click(cx, "tab Retro");
    all_there(cx, &["bewijsstuk Retro", "Bewijsstuk (tekst)"]);
    click(cx, "tab Presentatie");
    all_there(cx, &["bestand bord.png"]);

    click(cx, "naar student");
    assert!(is_there(cx, "open BD voor mij"));
    click(cx, "terug");
    assert!(
        is_there(cx, "verzoek BD voor mij"),
        "back to the evaluations"
    );
}

#[gpui::test]
fn the_own_assessment_is_kept(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let database = with_mentions(data.path());
    let (_, cx) = open(data.path(), false, cx);
    cx.simulate_resize(size(px(1600.), px(3000.)));
    click(cx, "Evaluaties");
    click(cx, "verzoek BD voor mij");
    assert!(!is_there(cx, "LEF BD 2"));
    click(cx, "niveau BD 1");
    click(cx, "niveau BD 2");
    assert!(is_there(cx, "LEF BD 2") && !is_there(cx, "LEF BD 1"));
    write_in_field_below(cx, "Kopiëren BD", "Deelt goed");
    assert!(!is_there(cx, "Concept bewaard"));
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    assert!(is_there(cx, "Concept bewaard"));
    let draft = || database.stored_request(7).unwrap().unwrap().draft;
    assert_eq!(draft().skills["BD"].level, Some(2));
    assert_eq!(draft().skills["BD"].text, "Deelt goed");

    click(cx, "Kopiëren BD");
    assert!(is_there(cx, "Gekopieerd"));
    let copied = cx.read_from_clipboard().unwrap().text();
    assert_eq!(copied.as_deref(), Some("Deelt goed"));

    // A second click takes the level away, and the text stays.
    click(cx, "niveau BD 2");
    assert!(!is_there(cx, "LEF BD 2"));
    click(cx, "Overzicht");
    let kept = draft().skills["BD"].clone();
    assert_eq!((kept.level, &*kept.text), (None, "Deelt goed"));
    click(cx, "Evaluaties");
    click(cx, "verzoek BD voor mij");

    // Leaving right after a change also keeps it.
    click(cx, "niveau BD 3");
    click(cx, "Overzicht");
    assert_eq!(draft().skills["BD"].level, Some(3));
    click(cx, "Evaluaties");
    click(cx, "verzoek BD voor mij");
    assert!(is_there(cx, "LEF BD 3"));
}

#[gpui::test]
fn others_and_assessed_requests_are_read_only(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    with_mentions(data.path());
    let (_, cx) = open(data.path(), false, cx);
    cx.simulate_resize(size(px(1600.), px(1500.)));
    click(cx, "naam Lotte Bakker");
    click(cx, "beoordeeld OC eerste keer");
    all_there(
        cx,
        &[
            "Dit verzoek is al beoordeeld.",
            "Joost Visser · overig · niveau 1 · 1-10-2026",
        ],
    );
    assert!(!is_there(cx, "niveau OC 0"));
    click(cx, "naar student");
    click(cx, "open PL voor een ander");
    all_there(
        cx,
        &[
            "Dit verzoek staat bij een collega; je kunt het hier niet invullen.",
            "Nog niet beoordeeld.",
            "De toelichting is alleen zichtbaar voor de beoordelaar.",
        ],
    );
    click(cx, "terug");
    assert!(is_there(cx, "naam Lotte Bakker"), "back to the overview");
}

#[gpui::test]
fn a_request_of_an_unknown_student(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    with_mentions(data.path());
    let (_, cx) = open(data.path(), false, cx);
    cx.simulate_resize(size(px(1000.), px(1500.)));
    click(cx, "Evaluaties");
    click(cx, "verzoek Van buiten");
    all_there(cx, &["student onbekend", "Kopiëren algemeen"]);
    assert!(
        !is_there(cx, "scheiding"),
        "below each other in a small window"
    );
}

/// Translated from tests/test_evaluation_split.py.
#[gpui::test]
fn the_two_parts_can_be_divided(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let database = with_mentions(data.path());
    let (_, cx) = open(data.path(), false, cx);
    cx.simulate_resize(size(px(1600.), px(2000.)));
    click(cx, "Evaluaties");
    click(cx, "verzoek BD voor mij");
    let width = |cx: &mut VisualTestContext, part| cx.debug_bounds(part).unwrap().size.width;
    let drag = |cx: &mut VisualTestContext, by: f32| {
        let from = cx.debug_bounds("scheiding").unwrap().center();
        cx.simulate_mouse_down(from, gpui::MouseButton::Left, Modifiers::none());
        for share in [0.2, 1.] {
            let to = from + point(px(by * share), px(0.));
            cx.simulate_mouse_move(to, gpui::MouseButton::Left, Modifiers::none());
        }
        let to = from + point(px(by), px(0.));
        cx.simulate_mouse_up(to, gpui::MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
    };
    let before = width(cx, "links");
    drag(cx, -200.);
    let after = width(cx, "links");
    assert!(
        (before - after - px(200.)).abs() < px(3.),
        "{before} {after}"
    );
    drag(cx, 2000.);
    assert_eq!(width(cx, "rechts"), px(320.));
    drag(cx, -2000.);
    assert_eq!(width(cx, "links"), px(400.));
    let saved = database.setting("evaluation_split").unwrap();
    assert!(saved.parse::<f32>().unwrap() < 40., "{saved}");
}

// Translated from the classes SummaryTest in tests/test_naar_portflow.py and SendCase in
// tests/test_portflow_send.py, as far as they are about the page.

/// Connected, on the page of request 7, with something filled in for BD.
fn ready_to_send<'a>(
    data: &Path,
    cx: &'a mut TestAppContext,
) -> (
    Arc<FakePortflow>,
    Arc<FakeBrowser>,
    &'a mut VisualTestContext,
) {
    with_mentions(data);
    let portflow = Arc::new(FakePortflow::default());
    let request = ReceivedRequest {
        invitation_id: Some(555),
        portfolio_id: Some(11),
        ..received(7, "BD voor mij", (11, "Lotte Bakker"), "2026-10-07")
    };
    *portflow.received.lock().unwrap() = vec![request.clone()];
    let (browser, cx) = open_with(data, true, portflow.clone(), cx);
    // The first connection fetched, and this Portflow has no evaluations of Lotte.
    let database = with_mentions(data);
    database.save_received_requests(&[request]).unwrap();
    cx.simulate_resize(size(px(1600.), px(3000.)));
    click(cx, "Evaluaties");
    click(cx, "verzoek BD voor mij");
    (portflow, browser, cx)
}

const DRAFT: &str = "Als concept versturen…";
const SUBMIT: &str = "Indienen…";

fn sent(portflow: &FakePortflow) -> Vec<String> {
    std::mem::take(&mut portflow.sent.lock().unwrap())
}

#[gpui::test]
fn nothing_goes_to_portflow_without_a_yes(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (portflow, _, cx) = ready_to_send(data.path(), cx);
    click(cx, DRAFT);
    all_there(cx, &["samenvatting", "regel BD"]);
    click(cx, "Versturen als concept");
    assert!(is_there(cx, "samenvatting"), "there is nothing to send yet");
    click(cx, "Terug");
    assert!(!is_there(cx, "samenvatting"));
    click(cx, "niveau BD 2");
    for action in [DRAFT, SUBMIT] {
        click(cx, action);
        assert!(is_there(cx, "samenvatting"), "{action}");
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(!is_there(cx, "samenvatting"), "{action}");
    }
    assert_eq!(sent(&portflow), ["start"; 3]);
}

#[gpui::test]
fn a_draft_goes_to_portflow(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (portflow, browser, cx) = ready_to_send(data.path(), cx);
    click(cx, "niveau BD 2");
    click(cx, DRAFT);
    click(cx, "overschrijven BD");
    click(cx, "Versturen als concept");
    all_there(cx, &["Niets verstuurd: je koos niets om te overschrijven."]);
    assert_eq!(sent(&portflow), ["start", "start"]);
    click(cx, DRAFT);
    // The user wrote nothing here, and what is here counts.
    let lost = "Bij BD staat in Portflow een toelichting, en hier niet. Met Overschrijven \
                verdwijnt dat.";
    assert!(is_there(cx, lost));
    click(cx, "Versturen als concept");
    all_there(cx, &["Staat als concept in Portflow.", "verstuurd op"]);
    assert_eq!(sent(&portflow), ["start", "start", "save "]);
    assert!(browser.reviews.lock().unwrap().is_empty());
}

#[gpui::test]
fn goes_on_in_portflow_after_sending(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (portflow, browser, cx) = ready_to_send(data.path(), cx);
    click(cx, "Openen in Portflow");
    assert!(is_there(cx, "Portflow is geopend in het Chrome-venster."));
    assert!(sent(&portflow).is_empty(), "only opening sends nothing");
    click(cx, "niveau BD 2");
    click(cx, DRAFT);
    click(cx, "Versturen als concept");
    assert!(is_there(cx, "Staat als concept in Portflow."));
    click(cx, "Verder in Portflow");
    assert!(is_there(cx, "Portflow is geopend in het Chrome-venster."));
    assert_eq!(*browser.reviews.lock().unwrap(), [555, 555]);
}

#[gpui::test]
fn submits_only_once(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (portflow, _, cx) = ready_to_send(data.path(), cx);
    click(cx, "niveau BD 2");
    click(cx, SUBMIT);
    click(cx, "overschrijven BD");
    click(cx, "Definitief indienen");
    all_there(
        cx,
        &["Ingediend in Portflow, als beoordelaar.", "verstuurd op"],
    );
    // What was there already stays, because the user took the tick away.
    assert!(is_there(cx, "Niet overschreven: BD Boodschap delen."));
    assert_eq!(sent(&portflow), ["start", "start", "submit beoordelaar"]);
    click(cx, SUBMIT);
    assert!(!is_there(cx, "samenvatting") && sent(&portflow).is_empty());
}

fn feedback_request(id: i64, name: &str, is_completed: bool) -> FeedbackInvitation {
    FeedbackInvitation {
        id,
        request: 70 + id,
        comment: Some((70 + id) * 10),
        portfolio: 900,
        recipient: Some(500),
        student_portflow_id: Some(900),
        student_name: "Vera Elders".into(),
        resource_type: "EvidenceVersion".into(),
        resource_name: name.into(),
        is_completed,
        created_at: (Timestamp::now() - jiff::SignedDuration::from_hours(24 * id)).to_string(),
        ..FeedbackInvitation::default()
    }
}

/// Two open requests and a completed one, of a student who is not in the dashboard.
fn with_feedback() -> Arc<FakePortflow> {
    let portflow = FakePortflow::default();
    *portflow.feedback.lock().unwrap() = vec![
        feedback_request(1, "Pitch", false),
        feedback_request(2, "Retro", false),
        feedback_request(3, "Klaar", true),
    ];
    Arc::new(portflow)
}

#[gpui::test]
fn the_feedback_requests_are_in_the_menu_unless_turned_off(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open_with(data.path(), true, with_feedback(), cx);
    heighten(cx);
    all_there(cx, &["2 feedbackverzoeken"]);
    click(cx, "Feedback");
    all_there(
        cx,
        &[
            "Open · 2",
            "feedbackverzoek Pitch",
            "ook aan Joost Visser (beantwoord) · 1 reactie",
            "ook aan Joost Visser (open)",
            "gisteren",
            "2 dagen geleden",
        ],
    );
    assert!(!is_there(cx, "feedbackverzoek Klaar"), "folded at first");
    click(cx, "Afgerond");
    click(cx, "feedbackverzoek Klaar");
    let read_only = "Dit verzoek is afgerond. Er staat geen antwoord van jou bij.";
    all_there(cx, &[read_only]);
    assert!(!is_there(cx, "Versturen…"));

    click(cx, "Instellingen");
    click(cx, "sectie Feedbackverzoeken");
    click(cx, "Feedbackverzoeken gebruiken");
    assert!(!is_there(cx, "Feedback"));
    click(cx, "Feedbackverzoeken gebruiken");
    assert!(is_there(cx, "Feedback"));
}

#[gpui::test]
fn reads_a_feedback_request(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open_with(data.path(), true, with_feedback(), cx);
    heighten(cx);
    click(cx, "Feedback");
    click(cx, "feedbackverzoek Pitch");
    all_there(
        cx,
        &[
            "jij open",
            "Joost Visser beantwoord",
            "Joost Visser · coach · 9-10-2026",
            "Bewijsstuk (tekst)",
        ],
    );
    // The student is not in the dashboard, so it comes from the portfolio of the request.
    let named = cx.debug_bounds("feedbackvraag").unwrap().origin + point(px(30.), px(20.));
    cx.simulate_click(named, Modifiers::none());
    cx.run_until_parked();
    all_there(cx, &["zijpaneel", "bewijsstuk Oud verslag"]);
    click(cx, "paneel sluiten");

    assert!(!is_there(cx, "LEF BD 1"));
    click(cx, "LEF-niveaus BD");
    all_there(cx, &["LEF BD 1", "LEF BD 4"]);
    assert!(!is_there(cx, "‹ Vorige"));
    click(cx, "Volgende ›");
    all_there(cx, &["Nog niemand heeft geantwoord.", "‹ Vorige"]);
    click(cx, "terug");
    assert!(is_there(cx, "feedbackverzoek Pitch"));
}

#[gpui::test]
fn answers_a_feedback_request_after_a_question(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let portflow = with_feedback();
    let (_, cx) = open_with(data.path(), true, portflow.clone(), cx);
    heighten(cx);
    click(cx, "Feedback");
    click(cx, "feedbackverzoek Pitch");
    click(cx, "Versturen…");
    assert!(!is_there(cx, "feedback bevestigen"), "nothing is written");

    write_in_field_below(cx, "Kopiëren algemeen", "Goed verhaal");
    write_in_field_below(cx, "Kopiëren 5", "Helder");
    click(cx, "Volgende ›");
    let own = own_database(data.path());
    let draft = own.feedback_requests().unwrap().requests[0].draft.clone();
    assert_eq!(draft["algemeen"], "Goed verhaal", "also without waiting");
    click(cx, "‹ Vorige");

    click(cx, "Versturen…");
    all_there(cx, &["feedback bevestigen"]);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!is_there(cx, "feedback bevestigen"));
    assert!(portflow.sent.lock().unwrap().is_empty(), "it asks first");

    portflow.refuses.store(true, Ordering::Relaxed);
    click(cx, "Versturen…");
    click(cx, "Versturen");
    all_there(cx, &["niet gelukt", "Versturen…"]);
    let stored = own.feedback_requests().unwrap();
    assert_eq!(stored.requests[0].draft, draft);

    portflow.refuses.store(false, Ordering::Relaxed);
    click(cx, "Versturen…");
    click(cx, "Versturen");
    all_there(cx, &["Je antwoord staat in Portflow.", "1 feedbackverzoek"]);
    assert!(!is_there(cx, "Versturen…"));
    let sent = portflow.sent.lock().unwrap().clone();
    assert_eq!(
        sent,
        ["answer <p>Goed verhaal</p> <p>Helder</p> beoordelaar"]
    );
    let stored = own.feedback_requests().unwrap();
    assert!(stored.requests[0].draft.is_empty());
}

#[gpui::test]
fn completes_a_feedback_request_without_an_answer(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let portflow = with_feedback();
    let (_, cx) = open_with(data.path(), true, portflow.clone(), cx);
    heighten(cx);
    click(cx, "Feedback");
    click(cx, "feedbackverzoek Retro");
    click(cx, "Afronden zonder antwoord…");
    click(cx, "Terug");
    assert!(portflow.sent.lock().unwrap().is_empty());
    click(cx, "Afronden zonder antwoord…");
    click(cx, "Afronden");
    all_there(cx, &["Het verzoek is afgerond.", "1 feedbackverzoek"]);
    assert_eq!(*portflow.sent.lock().unwrap(), ["complete 2"]);
}

fn write_in_field_below(cx: &mut VisualTestContext, link: &'static str, text: &str) {
    let button = cx.debug_bounds(link).unwrap();
    let place = button.bottom_left() + point(px(0.), px(30.));
    cx.simulate_click(place, Modifiers::none());
    cx.simulate_input(text);
    cx.run_until_parked();
}

fn write_in_field_above(cx: &mut VisualTestContext, button: &'static str, text: &str) {
    let button = cx.debug_bounds(button).unwrap();
    let place = button.origin + point(px(20.), px(-30.));
    cx.simulate_click(place, Modifiers::none());
    cx.simulate_input(text);
    cx.run_until_parked();
}
