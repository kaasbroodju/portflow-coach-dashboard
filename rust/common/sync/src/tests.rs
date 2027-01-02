//! Translated from tests/test_fetch.py, test_faster_refresh.py, test_submitted_to.py,
//! test_waiting_skills.py, test_simple_start.py and test_events.py. A fake Portflow and a
//! fake database; all names are invented.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use domain::{
    Denial, FeedbackItem, FetchError, Fetched, Goal, InvitationCounts, Kind, LEF, NewEvaluation,
    Outcome, PortflowStudents, ReceivedRequest, RequestResults, Review, ReviewRequest, Session,
    Settings, SharedStudent, Skill, StoreError, StudentStore, Token, TrackedStudent,
};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};

use crate::fetcher::setting;
use crate::progress::{Progress, Step};
use crate::signature::signature;
use crate::{AutoRefresh, Fetcher, Parts, Scope, Work, text};

fn start() -> Timestamp {
    "2026-11-09T13:32:00Z".parse().unwrap()
}

fn minutes(minutes: i64) -> SignedDuration {
    SignedDuration::from_mins(minutes)
}

// The fakes ------------------------------------------------------------------

/// What a fake Portflow answers; empty when nothing was set.
type Answers<K, T> = Mutex<HashMap<K, Fetched<T>>>;

fn answer<K: std::hash::Hash + Eq, T: Clone + Default>(
    answers: &Answers<K, T>,
    key: K,
) -> Fetched<T> {
    answers
        .lock()
        .unwrap()
        .get(&key)
        .cloned()
        .unwrap_or_else(|| Ok(T::default()))
}

#[derive(Default)]
struct FakePortflow {
    calls: Mutex<Vec<(&'static str, i64)>>,
    shared: Answers<(), Vec<SharedStudent>>,
    goals: Answers<i64, Vec<Goal>>,
    items: Answers<(i64, i64), Vec<FeedbackItem>>,
    reviews: Answers<i64, Vec<Review>>,
    requests: Answers<i64, Vec<ReviewRequest>>,
    results: Answers<i64, RequestResults>,
    received: Answers<(), Vec<ReceivedRequest>>,
}

impl FakePortflow {
    fn called(&self, what: &'static str, id: i64) {
        self.calls.lock().unwrap().push((what, id));
    }
}

impl PortflowStudents for FakePortflow {
    fn shared_students(&self, _: &Token) -> Fetched<Vec<SharedStudent>> {
        answer(&self.shared, ())
    }
    fn goals(&self, _: &Token, portfolio: i64) -> Fetched<Vec<Goal>> {
        self.called("goals", portfolio);
        answer(&self.goals, portfolio)
    }
    fn feedback_items(&self, _: &Token, portfolio: i64, goal: i64) -> Fetched<Vec<FeedbackItem>> {
        self.called("items", goal);
        answer(&self.items, (portfolio, goal))
    }
    fn reviews(&self, _: &Token, portfolio: i64) -> Fetched<Vec<Review>> {
        self.called("reviews", portfolio);
        answer(&self.reviews, portfolio)
    }
    fn review_requests(&self, _: &Token, portfolio: i64) -> Fetched<Vec<ReviewRequest>> {
        self.called("requests", portfolio);
        answer(&self.requests, portfolio)
    }
    fn request_results(&self, _: &Token, _: i64, request: i64) -> Fetched<RequestResults> {
        self.called("results", request);
        answer(&self.results, request)
    }
    fn received_requests(&self, _: &Token, _: &str) -> Fetched<Vec<ReceivedRequest>> {
        answer(&self.received, ())
    }
}

#[derive(Default)]
struct FakeStore {
    settings: Mutex<HashMap<String, String>>,
    students: Mutex<Vec<TrackedStudent>>,
    evaluations: Mutex<HashMap<i64, Vec<NewEvaluation>>>,
    unfinished: Mutex<Vec<i64>>,
    no_access: Mutex<Vec<i64>>,
    checked: Mutex<Vec<i64>>,
    behind: Mutex<Vec<i64>>,
    /// The portfolio, and whether there were requests and reviews.
    texts: Mutex<Vec<(i64, bool, bool)>>,
    /// The denied request, how often, whether by the user, and the skills.
    denials: Mutex<Vec<(i64, i64, bool, String)>>,
    broken: Mutex<bool>,
}

impl Settings for FakeStore {
    fn setting(&self, key: &str) -> Option<String> {
        self.settings.lock().unwrap().get(key).cloned()
    }
    fn set_setting(&self, key: &str, value: &str) -> Result<(), StoreError> {
        self.settings
            .lock()
            .unwrap()
            .insert(key.into(), value.into());
        Ok(())
    }
}

impl StudentStore for FakeStore {
    /// The real one is tested in `local-repository`. Here the id is that of Portflow.
    fn link_shared(&self, shared: &[SharedStudent]) -> Result<Vec<i64>, StoreError> {
        let mut students = self.students.lock().unwrap();
        let mut added = Vec::new();
        for student in shared {
            if !students.iter().any(|known| known.id == student.portflow_id) {
                students.push(tracked(
                    student.portflow_id,
                    &student.name,
                    student.portfolios[0],
                ));
                added.push(student.portflow_id);
            }
        }
        Ok(added)
    }
    fn tracked_students(&self) -> Result<Vec<TrackedStudent>, StoreError> {
        Ok(self.students.lock().unwrap().clone())
    }
    fn save_received_requests(&self, _: &[ReceivedRequest]) -> Result<(), StoreError> {
        Ok(())
    }
    fn students_behind(&self) -> Result<Vec<i64>, StoreError> {
        Ok(self.behind.lock().unwrap().clone())
    }
    fn save_outcome(&self, id: i64, outcome: &Outcome, _: Timestamp) -> Result<(), StoreError> {
        if *self.broken.lock().unwrap() {
            return Err("disk full".into());
        }
        let mut students = self.students.lock().unwrap();
        let student = students
            .iter_mut()
            .find(|student| student.id == id)
            .unwrap();
        student
            .portfolios
            .iter_mut()
            .for_each(|(_, signature)| *signature = None);
        match outcome {
            Outcome::Failed => {}
            Outcome::NoAccess => self.no_access.lock().unwrap().push(id),
            Outcome::Fetched {
                evaluations,
                signatures,
                unfinished,
            } => {
                self.unfinished.lock().unwrap().extend(unfinished);
                student.was_fetched = true;
                for (portfolio, signature) in &mut student.portfolios {
                    *signature = signatures[portfolio].clone();
                }
                self.evaluations
                    .lock()
                    .unwrap()
                    .insert(id, evaluations.clone());
            }
        }
        Ok(())
    }
    fn save_general_texts(
        &self,
        _: i64,
        portfolio: i64,
        requests: Option<&[ReviewRequest]>,
        reviews: Option<&[Review]>,
    ) -> Result<(), StoreError> {
        let saved = (portfolio, requests.is_some(), reviews.is_some());
        self.texts.lock().unwrap().push(saved);
        Ok(())
    }
    fn known_denials(&self) -> Result<HashMap<i64, i64>, StoreError> {
        let denials = self.denials.lock().unwrap();
        Ok(denials.iter().map(|denial| (denial.0, denial.1)).collect())
    }
    fn save_denial(
        &self,
        _: i64,
        denial: &Denial,
        count: i64,
        by_user: bool,
    ) -> Result<(), StoreError> {
        let saved = (denial.request, count, by_user, denial.skills.join(" "));
        self.denials.lock().unwrap().push(saved);
        Ok(())
    }
    fn mark_checked(&self, student: i64, _: Timestamp) -> Result<(), StoreError> {
        self.checked.lock().unwrap().push(student);
        Ok(())
    }
    fn add_found_assessors(&self, _: &[Skill], _: Option<&str>) -> Result<(), StoreError> {
        Ok(())
    }
}

struct FakeSession {
    token: Mutex<Option<Token>>,
    busy: Mutex<bool>,
    expires: Mutex<Option<Timestamp>>,
}

impl Session for FakeSession {
    fn token(&self) -> Option<Token> {
        self.token.lock().unwrap().clone()
    }
    fn expires(&self) -> Option<Timestamp> {
        *self.expires.lock().unwrap()
    }
    fn is_busy(&self) -> bool {
        *self.busy.lock().unwrap()
    }
    fn user_name(&self) -> Option<String> {
        Some("Marieke Ploeg".into())
    }
    fn mark_unauthorized(&self) {
        *self.token.lock().unwrap() = None;
    }
}

struct Case {
    portflow: Arc<FakePortflow>,
    store: Arc<FakeStore>,
    session: Arc<FakeSession>,
    now: Arc<Mutex<Timestamp>>,
    changes: Arc<AtomicUsize>,
    /// Work that waits, when it does not run at once.
    held: Arc<Mutex<Option<Vec<Work>>>>,
    fetcher: Fetcher,
}

impl Case {
    fn new() -> Self {
        let portflow = Arc::new(FakePortflow::default());
        let store = Arc::new(FakeStore::default());
        let session = Arc::new(FakeSession {
            token: Mutex::new(Some(Token::new("nep"))),
            busy: Mutex::new(false),
            expires: Mutex::new(None),
        });
        let now = Arc::new(Mutex::new(start()));
        let changes = Arc::new(AtomicUsize::new(0));
        let held: Arc<Mutex<Option<Vec<Work>>>> = Arc::default();
        store.set_setting(setting::PORTFOLIO_ID, "500").unwrap();
        let (clock, count, hold) = (now.clone(), changes.clone(), held.clone());
        let fetcher = Fetcher::new(Parts {
            store: store.clone(),
            portflow: portflow.clone(),
            session: session.clone(),
            feedback: Box::new(|_, _| Ok(())),
            skills: &LEF,
            now: Box::new(move || *clock.lock().unwrap()),
            spawn: Box::new(move |work| {
                if let Some(held) = &mut *hold.lock().unwrap() {
                    return held.push(work);
                }
                work();
            }),
            on_change: Box::new(move || {
                count.fetch_add(1, Ordering::SeqCst);
            }),
            on_progress: Box::new(|| {}),
        });
        Self {
            portflow,
            store,
            session,
            now,
            changes,
            held,
            fetcher,
        }
    }

    /// Three students who were fetched before.
    fn three() -> Self {
        let case = Self::new();
        for (id, name) in [(1, "Anna de Boer"), (2, "Bram Visser"), (3, "Cas Jansen")] {
            let portfolio = 100 + id;
            case.add(tracked(id, name, portfolio));
            case.set_items(portfolio, vec![own("1", "2026-11-20", portfolio)]);
            set(
                &case.portflow.reviews,
                portfolio,
                Ok(vec![review(portfolio, "a")]),
            );
            set(
                &case.portflow.requests,
                portfolio,
                Ok(vec![request(portfolio, 0, 0, 0)]),
            );
        }
        assert!(case.refresh(false));
        case.portflow.calls.lock().unwrap().clear();
        case
    }

    fn add(&self, student: TrackedStudent) {
        for (portfolio, _) in &student.portfolios {
            let goals = [
                (1, "Overzicht creëren"),
                (2, "Kwalitatief Product Maken"),
                (3, "Roadmap"),
            ];
            let goals = goals.map(|(id, name)| Goal {
                id,
                name: name.into(),
            });
            set(&self.portflow.goals, *portfolio, Ok(goals.into()));
        }
        self.store.students.lock().unwrap().push(student);
    }

    /// On Overzicht creëren.
    fn set_items(&self, portfolio: i64, items: Vec<FeedbackItem>) {
        set(&self.portflow.items, (portfolio, 1), Ok(items));
    }

    fn refresh(&self, full: bool) -> bool {
        self.fetcher.start(Scope::Everyone, full)
    }

    /// The portfolios (or requests) of these calls since the last time, in order of number.
    fn calls(&self, what: &str) -> Vec<i64> {
        let calls = self.portflow.calls.lock().unwrap();
        let mut ids: Vec<i64> = calls
            .iter()
            .filter(|call| call.0 == what)
            .map(|call| call.1)
            .collect();
        ids.sort();
        ids
    }

    /// The students that were fetched fully, in order.
    fn fetched(&self) -> Vec<i64> {
        let calls = std::mem::take(&mut *self.portflow.calls.lock().unwrap());
        calls
            .iter()
            .filter(|call| call.0 == "goals")
            .map(|call| call.1)
            .collect()
    }

    fn stored(&self, student: i64) -> Vec<NewEvaluation> {
        let evaluations = self.store.evaluations.lock().unwrap();
        evaluations.get(&student).cloned().unwrap_or_default()
    }

    fn text(&self) -> String {
        self.fetcher.status().text
    }

    fn at(&self, moment: SignedDuration) {
        *self.now.lock().unwrap() = start() + moment;
    }

    fn last_round(&self, minutes_ago: i64) {
        let moment = (start() - minutes(minutes_ago)).to_string();
        self.store
            .set_setting(setting::LAST_FETCH, &moment)
            .unwrap();
    }

    fn is_due(&self) -> bool {
        self.fetcher.tick(|| Scope::Screen(vec![]))
    }

    fn hold(&self) {
        *self.held.lock().unwrap() = Some(Vec::new());
    }

    fn release(&self) {
        let held = self.held.lock().unwrap().take().unwrap();
        for work in held {
            work();
        }
    }
}

fn set<K: std::hash::Hash + Eq, T>(answers: &Answers<K, T>, key: K, value: Fetched<T>) {
    answers.lock().unwrap().insert(key, value);
}

fn tracked(id: i64, name: &str, portfolio: i64) -> TrackedStudent {
    TrackedStudent {
        id,
        name: name.into(),
        is_hidden: false,
        was_fetched: false,
        portfolios: vec![(portfolio, None)],
    }
}

fn assessed(level: &str, date: &str, request: i64) -> FeedbackItem {
    FeedbackItem {
        kind: Kind::Assessed,
        level: Some(level.into()),
        date: date.into(),
        assessor: Some("Onbekende Beoordelaar".into()),
        request_id: Some(request),
        request_title: Some("Evaluatie".into()),
        request_scored: true,
        text: Some("<p>Goed gepland</p>".into()),
    }
}

fn own(level: &str, date: &str, request: i64) -> FeedbackItem {
    FeedbackItem {
        kind: Kind::SelfEvaluation,
        assessor: None,
        ..assessed(level, date, request)
    }
}

fn review(id: i64, updated_at: &str) -> Review {
    Review {
        id,
        updated_at: updated_at.into(),
        ..Review::default()
    }
}

fn request(id: i64, not_started: i64, in_progress: i64, denied: i64) -> ReviewRequest {
    let counts = InvitationCounts {
        not_started,
        in_progress,
        submitted: 1,
        denied,
    };
    ReviewRequest {
        id,
        updated_at: String::new(),
        invitations: Some(counts),
        ..ReviewRequest::default()
    }
}

fn received(request_id: i64, status: &str) -> ReceivedRequest {
    ReceivedRequest {
        request_id,
        invitation_id: None,
        title: String::new(),
        student_name: String::new(),
        student_portflow_id: None,
        portfolio_id: None,
        status: status.into(),
        created_at: String::new(),
        note: String::new(),
    }
}

fn results(goals: &[&str], open_reviewers: &[&str]) -> RequestResults {
    RequestResults {
        title: Some("SW en OC evaluatie".into()),
        created: "2026-11-20".into(),
        goals: goals.iter().map(|goal| goal.to_string()).collect(),
        open_reviewers: open_reviewers.iter().map(|name| name.to_string()).collect(),
        denied_by: Vec::new(),
        is_unfinished: false,
    }
}

// A round (spec 005) ---------------------------------------------------------

#[test]
fn only_the_goals_that_are_a_skill() {
    let case = Case::new();
    case.add(tracked(1, "Sem Bakker", 101));
    assert!(case.refresh(false));
    assert_eq!(case.calls("items"), [1, 2]);
}

#[test]
fn old_and_new_goals_of_one_skill_both_count() {
    let case = Case::new();
    case.add(tracked(1, "Sem Bakker", 101));
    let goals = [
        (1, "Kritisch oordelen"),
        (2, "Kritisch Oordelen"),
        (3, "Proactief Handelen"),
    ];
    let goals = goals.map(|(id, name)| Goal {
        id,
        name: name.into(),
    });
    set(&case.portflow.goals, 101, Ok(goals.into()));
    for goal in 1..=3 {
        let items = vec![assessed(&goal.to_string(), "2026-10-01", goal)];
        set(&case.portflow.items, (101, goal), Ok(items));
    }
    case.refresh(false);
    let stored = case.stored(1);
    let stored: Vec<_> = stored
        .iter()
        .map(|e| (e.skill, e.level.as_deref().unwrap()))
        .collect();
    assert_eq!(stored, [("KO", "1"), ("KO", "2"), ("PH", "3")]);
}

#[test]
fn stores_every_assessor_and_the_text() {
    let case = Case::new();
    case.add(tracked(1, "Sem Bakker", 101));
    case.set_items(101, vec![assessed("1", "2026-10-01", 1)]);
    case.refresh(false);
    let stored = &case.stored(1)[0];
    assert_eq!(stored.assessor.as_deref(), Some("Onbekende Beoordelaar"));
    assert_eq!(stored.text.as_deref(), Some("<p>Goed gepland</p>"));
}

#[test]
fn a_portfolio_that_is_not_shared() {
    let case = Case::new();
    case.add(tracked(1, "Sem Bakker", 101));
    set(&case.portflow.goals, 101, Err(FetchError::NotFound));
    case.refresh(false);
    assert_eq!(*case.store.no_access.lock().unwrap(), [1]);
    assert_eq!(case.fetcher.status().failed, [""; 0]);
}

#[test]
fn an_expired_token_stops_the_round_and_keeps_everything() {
    for in_the_check in [true, false] {
        let case = Case::three();
        let last = case.store.setting(setting::LAST_FETCH);
        case.at(minutes(5));
        if in_the_check {
            set(&case.portflow.reviews, 101, Err(FetchError::Unauthorized));
        } else {
            set(&case.portflow.goals, 101, Err(FetchError::Unauthorized));
        }
        case.refresh(true);
        assert!(case.session.token().is_none());
        assert_eq!(case.stored(1).len(), 1);
        assert_eq!(case.store.setting(setting::LAST_FETCH), last);
        let status = case.fetcher.status();
        assert!(!status.running && !status.can_start && status.failed.is_empty());
    }
}

#[test]
fn another_error_keeps_the_old_data_and_is_reported() {
    let case = Case::three();
    set(&case.portflow.goals, 102, Err(FetchError::Failed));
    case.refresh(true);
    assert_eq!(case.fetcher.status().failed, ["Bram Visser"]);
    assert_eq!(case.stored(2).len(), 1);
    assert!(case.text().starts_with("Bijgewerkt om"));
}

#[test]
fn a_database_that_fails_does_not_keep_the_round_running() {
    let case = Case::three();
    *case.store.broken.lock().unwrap() = true;
    case.refresh(true);
    let status = case.fetcher.status();
    assert!(!status.running && status.can_start);
    assert_eq!(status.failed, ["(onverwachte fout)"]);
    *case.store.broken.lock().unwrap() = false;
    case.refresh(true);
    assert_eq!(case.fetcher.status().failed, [""; 0]);
}

#[test]
fn does_not_start_without_a_connection() {
    let case = Case::new();
    case.session.mark_unauthorized();
    assert!(!case.refresh(false));
    assert!(!case.fetcher.status().can_start);
}

#[test]
fn one_round_at_a_time() {
    let case = Case::new();
    case.hold();
    assert!(case.refresh(false));
    assert!(!case.refresh(false));
    let status = case.fetcher.status();
    assert!(status.running && !status.can_start);
    assert_eq!((status.text.as_str(), status.percent), ("Ophalen…", 0));
    // The window asks after each step, while the round is writing.
    let writing = case.store.settings.lock().unwrap();
    let (fetcher, (tell, told)) = (case.fetcher.clone(), std::sync::mpsc::channel());
    std::thread::spawn(move || tell.send(fetcher.status().running));
    let answer = told.recv_timeout(std::time::Duration::from_secs(5));
    drop(writing);
    assert_eq!(answer, Ok(true), "without waiting for the database");
    let changes = case.changes.load(Ordering::SeqCst);
    case.release();
    assert!(!case.fetcher.status().running);
    assert!(
        case.changes.load(Ordering::SeqCst) > changes,
        "the window is told"
    );
}

// Which students (specs 019 and 041) -----------------------------------------

#[test]
fn the_first_round_starts_once_and_takes_everyone() {
    let case = Case::new();
    let share = |id: i64| SharedStudent {
        portflow_id: id,
        name: format!("Student {id}"),
        portfolios: vec![100 + id],
    };
    set(&case.portflow.shared, (), Ok(vec![share(1), share(2)]));
    assert!(case.fetcher.start_first());
    assert_eq!(case.fetched(), [101, 102]);
    assert!(!case.fetcher.start_first());
}

#[test]
fn the_first_round_takes_everyone_even_from_a_screen() {
    let case = Case::new();
    case.add(tracked(1, "Anna de Boer", 101));
    case.add(tracked(2, "Bram Visser", 102));
    case.fetcher.start(Scope::Screen(vec![2]), false);
    assert_eq!(case.fetched(), [101, 102]);
}

#[test]
fn only_the_students_on_the_screen() {
    let case = Case::three();
    let screen = |students: &[i64]| {
        case.fetcher.start(Scope::Screen(students.into()), true);
        case.fetched()
    };
    assert_eq!(screen(&[2]), [102]);
    let new = SharedStudent {
        portflow_id: 4,
        name: "Daan Smit".into(),
        portfolios: vec![105],
    };
    set(&case.portflow.shared, (), Ok(vec![new]));
    assert_eq!(screen(&[2]), [102, 105], "a new student comes along");
    case.store.students.lock().unwrap()[2].is_hidden = true;
    assert_eq!(screen(&[3, 1, 3]), [103, 101], "hidden, but on the screen");
    assert_eq!(screen(&[]), [0; 0]);
    *case.store.behind.lock().unwrap() = vec![2, 1];
    assert_eq!(screen(&[1]), [101, 102], "with a new request to the user");
}

#[test]
fn everyone_is_who_is_not_hidden() {
    let case = Case::three();
    case.store.students.lock().unwrap()[1].is_hidden = true;
    case.refresh(true);
    assert_eq!(case.fetched(), [101, 103]);
}

#[test]
fn without_the_shared_portfolios_the_round_goes_on() {
    let case = Case::three();
    set(&case.portflow.shared, (), Err(FetchError::Failed));
    case.refresh(true);
    assert_eq!(case.fetched(), [101, 102, 103]);
}

// Skipping who did not change (spec 047) -------------------------------------

#[test]
fn every_change_gives_another_fingerprint() {
    let base = signature(&[review(1, "a")], &[request(7, 1, 0, 0)]);
    let same = [review(2, "a"), review(1, "a")];
    let reversed = [review(1, "a"), review(2, "a")];
    assert_eq!(signature(&same, &[]), signature(&reversed, &[]));
    for (reviews, requests) in [
        (vec![review(1, "b")], vec![request(7, 1, 0, 0)]),
        (vec![], vec![request(7, 1, 0, 0)]),
        (
            vec![review(1, "a"), review(2, "a")],
            vec![request(7, 1, 0, 0)],
        ),
        (vec![review(1, "a")], vec![request(7, 0, 0, 1)]),
        (vec![review(1, "a")], vec![request(7, 0, 1, 0)]),
        (
            vec![review(1, "a")],
            vec![request(7, 1, 0, 0), request(8, 0, 0, 0)],
        ),
    ] {
        assert_ne!(
            signature(&reviews, &requests),
            base,
            "{reviews:?} {requests:?}"
        );
    }
}

#[test]
fn only_the_student_who_changed() {
    let case = Case::three();
    set(&case.portflow.reviews, 102, Ok(vec![review(102, "b")]));
    case.refresh(false);
    assert_eq!(case.calls("reviews"), [101, 102, 103]);
    assert_eq!(
        case.calls("requests"),
        [101, 102, 103],
        "also once for who changed"
    );
    assert_eq!(case.calls("goals"), [102]);
    assert_eq!(
        *case.store.checked.lock().unwrap(),
        [1, 3],
        "and these are up to date"
    );
}

#[test]
fn nothing_changed_costs_two_calls_per_portfolio() {
    let case = Case::three();
    case.refresh(false);
    assert_eq!(case.portflow.calls.lock().unwrap().len(), 6);
    assert_eq!(case.stored(1).len(), 1);
}

#[test]
fn a_new_portfolio_or_a_student_who_was_never_fetched() {
    let case = Case::three();
    case.store.students.lock().unwrap()[0]
        .portfolios
        .push((201, None));
    case.store.students.lock().unwrap()[2].was_fetched = false;
    case.refresh(false);
    assert_eq!(case.calls("goals"), [101, 103, 201]);
}

#[test]
fn an_error_in_the_check_fetches_fully() {
    let case = Case::three();
    set(&case.portflow.reviews, 101, Err(FetchError::Failed));
    set(&case.portflow.requests, 102, Err(FetchError::Failed));
    case.refresh(false);
    assert_eq!(case.calls("goals"), [101, 102]);
    assert_eq!(
        case.calls("requests"),
        [101, 102, 102, 103],
        "102 is asked again"
    );
}

#[test]
fn after_a_failure_the_student_is_fetched_again() {
    let case = Case::three();
    set(&case.portflow.reviews, 101, Ok(vec![review(101, "b")]));
    let goals = answer(&case.portflow.goals, 101);
    set(&case.portflow.goals, 101, Err(FetchError::Failed));
    case.refresh(false);
    set(&case.portflow.goals, 101, goals);
    case.fetched();
    case.refresh(false);
    assert_eq!(case.fetched(), [101]);
}

// Translated from tests/test_general_texts.py.
#[test]
fn the_general_texts_of_everyone_are_stored() {
    let case = Case::three();
    case.store.texts.lock().unwrap().clear();
    set(&case.portflow.reviews, 102, Err(FetchError::Failed));
    case.refresh(false);
    assert_eq!(case.fetched(), [102], "the others did not change");
    let texts = case.store.texts.lock().unwrap();
    assert_eq!(
        *texts,
        [(101, true, true), (102, true, false), (103, true, true)]
    );
}

// Requests (spec 046) --------------------------------------------------------

/// The one stored evaluation, of the request 7.
fn evaluation_of_request(case: &Case) -> NewEvaluation {
    case.add(tracked(1, "Sem Bakker", 101));
    case.set_items(101, vec![own("1", "2026-11-20", 7)]);
    case.refresh(false);
    let mut stored = case.stored(1);
    assert_eq!(stored.len(), 1);
    stored.remove(0)
}

#[test]
fn the_status_of_the_whole_request_wins() {
    for (of_request, status) in [
        (request(7, 1, 0, 0), "not_started"),
        (request(7, 0, 1, 0), "in_progress"),
        (request(7, 0, 0, 1), "denied"),
        (request(7, 0, 0, 0), "scored"),
    ] {
        let case = Case::new();
        set(
            &case.portflow.received,
            (),
            Ok(vec![received(7, "submitted")]),
        );
        set(&case.portflow.requests, 101, Ok(vec![of_request]));
        assert_eq!(
            evaluation_of_request(&case).request_status.as_deref(),
            Some(status)
        );
    }
}

#[test]
fn without_it_the_status_of_the_part_of_the_user() {
    let case = Case::new();
    set(&case.portflow.requests, 101, Err(FetchError::Failed));
    set(
        &case.portflow.received,
        (),
        Ok(vec![received(7, "in_progress")]),
    );
    assert_eq!(
        evaluation_of_request(&case).request_status.as_deref(),
        Some("in_progress")
    );
    let case = Case::new();
    assert_eq!(
        evaluation_of_request(&case).request_status.as_deref(),
        Some("scored")
    );
}

#[test]
fn a_status_that_changes_without_a_new_review() {
    let case = Case::three();
    set(
        &case.portflow.requests,
        101,
        Ok(vec![request(101, 1, 0, 0)]),
    );
    case.refresh(false);
    assert_eq!(
        case.stored(1)[0].request_status.as_deref(),
        Some("not_started")
    );
    set(
        &case.portflow.requests,
        101,
        Ok(vec![request(101, 0, 0, 1)]),
    );
    case.refresh(false);
    assert_eq!(case.stored(1)[0].request_status.as_deref(), Some("denied"));
}

#[test]
fn stores_who_an_open_request_waits_for() {
    let case = Case::new();
    let requests = vec![request(7, 1, 0, 0), request(6, 0, 0, 0)];
    set(&case.portflow.requests, 101, Ok(requests));
    set(
        &case.portflow.results,
        7,
        Ok(results(&[], &["Ruben de Haan"])),
    );
    assert_eq!(
        evaluation_of_request(&case).open_reviewers,
        ["Ruben de Haan"]
    );
    assert_eq!(case.calls("results"), [7], "only for open requests");

    let case = Case::new();
    set(&case.portflow.requests, 101, Ok(vec![request(7, 1, 0, 0)]));
    set(&case.portflow.results, 7, Err(FetchError::Failed));
    let evaluation = evaluation_of_request(&case);
    assert_eq!(evaluation.open_reviewers, [""; 0]);
    assert_eq!(evaluation.request_status.as_deref(), Some("not_started"));
}

#[test]
fn a_skill_without_a_self_evaluation_waits_too() {
    let case = Case::new();
    set(&case.portflow.requests, 101, Ok(vec![request(7, 1, 1, 0)]));
    let goals = ["Overzicht creëren", "Samenwerken", "Semester roadmap"];
    set(
        &case.portflow.results,
        7,
        Ok(results(&goals, &["Ruben de Haan"])),
    );
    case.add(tracked(1, "Sem Bakker", 101));
    case.set_items(101, vec![own("1", "2026-11-21", 7)]);
    case.refresh(false);
    let stored = case.stored(1);
    assert_eq!(
        stored.iter().map(|e| e.skill).collect::<Vec<_>>(),
        ["OC", "SW"]
    );
    let missing = &stored[1];
    assert_eq!(
        (missing.kind, missing.level.as_deref()),
        (Kind::SelfEvaluation, None)
    );
    assert_eq!(
        (missing.date.as_str(), missing.request_id),
        ("2026-11-20", Some(7))
    );
    assert_eq!(missing.request_status.as_deref(), Some("in_progress"));
    assert_eq!(missing.request_title.as_deref(), Some("SW en OC evaluatie"));
    assert_eq!(missing.open_reviewers, ["Ruben de Haan"]);
}

/// Spec 091: the rows with the skills are there, so this tells it.
#[test]
fn tells_which_self_evaluations_are_not_submitted() {
    let case = Case::new();
    let requests = vec![request(7, 1, 1, 0), request(8, 1, 0, 0)];
    set(&case.portflow.requests, 101, Ok(requests));
    let unfinished = RequestResults {
        is_unfinished: true,
        ..results(&["Samenwerken"], &["Ruben de Haan"])
    };
    set(&case.portflow.results, 7, Ok(unfinished));
    let submitted = results(&["Samenwerken"], &["Ruben de Haan"]);
    set(&case.portflow.results, 8, Ok(submitted));
    case.add(tracked(1, "Sem Bakker", 101));
    case.refresh(false);
    assert_eq!(case.stored(1).len(), 2);
    assert_eq!(*case.store.unfinished.lock().unwrap(), [7]);
}

#[test]
fn a_closed_request_adds_nothing() {
    let case = Case::new();
    set(&case.portflow.requests, 101, Ok(vec![request(7, 0, 0, 0)]));
    set(
        &case.portflow.results,
        7,
        Ok(results(&["Overzicht creëren"], &[])),
    );
    case.add(tracked(1, "Sem Bakker", 101));
    case.refresh(false);
    assert_eq!(case.stored(1), []);
}

// The text next to the button (specs 005, 041 and 047) -----------------------

#[test]
fn when_it_was_updated() {
    let text = |finished| text::updated(finished, start(), &TimeZone::UTC);
    assert_eq!(text(None), "Nog niet opgehaald");
    assert_eq!(text(Some(start())), "Bijgewerkt om 13:32");
    let earlier = "2026-11-07T09:05:00Z".parse().unwrap();
    assert_eq!(text(Some(earlier)), "Bijgewerkt op 7 november, 09:05");

    let moment = |finished| text::moment(finished, start(), &TimeZone::UTC);
    assert_eq!(moment(None), "");
    assert_eq!(moment(Some(start())), "13:32");
    let yesterday = start() - jiff::SignedDuration::from_hours(20);
    assert_eq!(moment(Some(yesterday)), "gisteren");
    assert_eq!(moment(Some(earlier)), "7-11");
}

/// The bar only grows: what does not have to be fetched is done.
#[test]
fn how_far_a_round_is() {
    let mut progress = Progress::default();
    assert_eq!(
        (progress.text().as_str(), progress.percent()),
        ("Ophalen…", 0)
    );
    progress.take(Step::Start(32));
    for student in 0..32 {
        let is_unchanged = student % 2 == 0;
        let before = progress.percent();
        progress.take(Step::Checked { is_unchanged });
        assert!(progress.percent() >= before);
        if student == 7 {
            assert_eq!(progress.text(), "Controleren… 8 van 32");
        }
    }
    // 32 checked and 16 without anything new, of 64.
    assert_eq!(progress.percent(), 75);
    assert_eq!(progress.text(), "Ophalen… 0 van 16");
    for _ in 0..16 {
        progress.take(Step::Fetched);
    }
    assert_eq!(progress.percent(), 100);
    assert_eq!(progress.text(), "Ophalen… 16 van 16");

    progress.take(Step::Start(1));
    assert_eq!(progress.percent(), 0, "a new round");
    progress.take(Step::Checked { is_unchanged: true });
    assert_eq!(progress.percent(), 100);
    assert_eq!(progress.text(), "Controleren… 1 van 1");
}

#[test]
fn how_much_is_new() {
    let case = Case::three();
    case.refresh(false);
    assert!(case.text().ends_with(" · niets nieuw"));
    set(&case.portflow.reviews, 101, Ok(vec![]));
    case.refresh(false);
    assert!(case.text().ends_with(" · 1 nieuw"));
    case.refresh(true);
    assert!(!case.text().contains('·'));
    set(&case.portflow.reviews, 101, Ok(vec![review(1, "c")]));
    set(&case.portflow.goals, 101, Err(FetchError::Failed));
    case.refresh(false);
    assert!(
        case.text().ends_with(" · niets nieuw"),
        "a failure is not new"
    );
}

// By itself (spec 063) -------------------------------------------------------

/// Started long ago.
fn running_since_yesterday() -> Case {
    let case = Case::new();
    case.at(SignedDuration::from_hours(24));
    case
}

impl Case {
    /// From here on, `at` counts from a day after the start of the app.
    fn next_day(&self, moment: SignedDuration) {
        self.at(SignedDuration::from_hours(24) + moment);
    }

    fn last_round_next_day(&self, minutes_ago: i64) {
        self.last_round(minutes_ago - 24 * 60);
    }
}

#[test]
fn an_hour_after_the_last_round() {
    let case = running_since_yesterday();
    assert!(!case.is_due(), "never before the first round");
    case.last_round_next_day(59);
    assert!(!case.is_due());
    case.last_round_next_day(60);
    assert!(case.is_due());
    assert!(case.text().ends_with(" · automatisch"));
    case.refresh(false);
    assert!(!case.text().contains("automatisch"));
}

#[test]
fn only_with_a_valid_token_and_nothing_running() {
    let case = running_since_yesterday();
    case.last_round_next_day(90);
    *case.session.busy.lock().unwrap() = true;
    assert!(!case.is_due());
    *case.session.busy.lock().unwrap() = false;
    *case.session.expires.lock().unwrap() = Some(start());
    assert!(!case.is_due());
    *case.session.expires.lock().unwrap() = None;
    let token = case.session.token.lock().unwrap().take();
    assert!(!case.is_due());
    *case.session.token.lock().unwrap() = token;
    case.hold();
    assert!(case.is_due());
    case.next_day(minutes(90));
    assert!(!case.is_due(), "one is running");
}

#[test]
fn the_interval_also_counts_from_a_round_that_failed() {
    let case = running_since_yesterday();
    case.last_round_next_day(90);
    *case.store.broken.lock().unwrap() = true;
    case.add(tracked(1, "Sem Bakker", 101));
    case.next_day(minutes(-10));
    case.refresh(false);
    let tick = |moment| {
        case.next_day(moment);
        case.is_due()
    };
    assert!(!tick(minutes(0)));
    assert!((1..50).all(|minute| !tick(minutes(minute))));
    assert!(tick(minutes(50)));
}

#[test]
fn not_right_after_starting_up_or_waking() {
    let case = Case::new();
    case.last_round(180);
    let tick = |moment| {
        case.at(moment);
        case.is_due()
    };
    assert!((0..60).all(|minute| !tick(minutes(minute))));
    let night = SignedDuration::from_hours(8);
    assert!(!tick(night), "just awake");
    assert!((1..60).all(|minute| !tick(night + minutes(minute))));
    assert!(tick(night + minutes(60)));
}

#[test]
fn the_choice_of_the_user() {
    let case = running_since_yesterday();
    let store = &*case.store;
    assert_eq!(
        AutoRefresh::load(store),
        AutoRefresh {
            on: true,
            minutes: 60
        }
    );
    case.last_round_next_day(90);
    AutoRefresh {
        on: false,
        minutes: 60,
    }
    .save(store)
    .unwrap();
    assert!(!case.is_due());
    AutoRefresh {
        on: true,
        minutes: 120,
    }
    .save(store)
    .unwrap();
    assert!(!case.is_due());
    AutoRefresh {
        on: true,
        minutes: 7,
    }
    .save(store)
    .unwrap();
    assert_eq!(
        AutoRefresh::load(store).minutes,
        120,
        "7 is not one of the choices"
    );
    case.last_round_next_day(120);
    assert!(case.is_due());
}

/// Spec 084: only who denied decides, and it is looked up once.
#[test]
fn looks_up_who_denied_a_request() {
    let case = Case::new();
    case.add(tracked(1, "Lotte Bakker", 101));
    let denied = RequestResults {
        denied_by: vec!["Ander Persoon".into(), "marieke  ploeg".into()],
        ..results(&["Plannen", "Iets anders"], &[])
    };
    set(&case.portflow.results, 7, Ok(denied));
    let by_colleague = RequestResults {
        denied_by: vec!["Ander Persoon".into()],
        ..results(&["Reflecteren"], &[])
    };
    set(&case.portflow.results, 8, Ok(by_colleague));
    set(&case.portflow.results, 9, Err(FetchError::Failed));
    let requests = [(7, 2), (8, 1), (9, 1), (10, 0)].map(|(id, count)| request(id, 0, 0, count));
    set(&case.portflow.requests, 101, Ok(requests.to_vec()));
    case.refresh(false);
    let expected = [
        (7, 2, true, "PL".to_string()),
        (8, 1, false, "RE".to_string()),
    ];
    assert_eq!(*case.store.denials.lock().unwrap(), expected);

    case.portflow.calls.lock().unwrap().clear();
    case.refresh(false);
    assert_eq!(case.calls("results"), [9], "only the one that failed");
}
