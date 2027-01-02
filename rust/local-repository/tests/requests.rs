//! Translated from tests/test_to_review.py, test_student_page.py and test_self_assessment.py, as
//! far as they are about what is stored. All names are invented.

use domain::{
    EvaluationStore, LEF, NoSkills, Period, RequestLine, Review, ReviewRequest, Selection,
    StudentPage, StudentStore, TextBlock, hide_unready_requests,
};
use jiff::civil::date;
use jiff::tz::TimeZone;
use local_repository::Database;
use rusqlite::Connection;

const PERIOD: Period = Period {
    start: date(2026, 9, 1),
    end: date(2027, 1, 31),
};

const STUDENTS: &str = "
    INSERT INTO settings (key, value) VALUES ('portflow_user_name', 'Marieke Ploeg');
    INSERT INTO students (id, name, semester, portflow_user_id, start_date, fetched_at) VALUES
        (1, 'Lotte Bakker', 3, 11, NULL, '2026-11-18T10:00:00+00:00'),
        (2, 'Sem de Wit', 3, 12, '2026-02-02', '2026-11-01T10:00:00+00:00');
    INSERT INTO excluded_assessors (name_key, name) VALUES ('oud student', 'Oud Student');
    INSERT INTO evaluations (student_id, skill, kind, level, date, assessor, review_request_id,
                             review_request_title, review_request_status) VALUES
        (1, 'KO', 'self', '1', '2026-11-12', NULL, 7, 'OC en KO', 'not_started'),
        (1, 'OC', 'self', '1', '2026-11-12', NULL, 7, 'OC en KO', 'not_started'),
        (1, 'PL', 'self', '1', '2026-10-12', NULL, 6, 'Plannen', 'scored'),
        (1, 'PL', 'assessed', '2', '2026-10-20', 'Marieke Ploeg', 6, 'Plannen', 'scored'),
        (1, 'SW', 'assessed', '2', '2026-10-20', 'Oud Student', 5, '', 'scored'),
        (2, 'PL', 'assessed', '2', '2026-03-20', 'Joost Visser', 4, '', 'scored');
";

struct Case {
    database: Database,
    sql: Connection,
    _folder: tempfile::TempDir,
}

impl Case {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("test.sqlite3");
        let database = Database::open(&path).unwrap();
        let sql = Connection::open(&path).unwrap();
        sql.execute_batch(STUDENTS).unwrap();
        Self {
            database,
            sql,
            _folder: folder,
        }
    }

    fn request(&self, id: i64, student: i64, status: &str) {
        self.sql
            .execute(
                "INSERT INTO received_requests (review_request_id, title, student_name,
                     student_portflow_id, status, created_at)
                 VALUES (?1, 'Verzoek', 'Noor Smit', ?2, ?3, '2026-11-12T09:14:38.478Z')",
                (id, student, status),
            )
            .unwrap();
    }

    fn lines(&self) -> Vec<RequestLine> {
        let requests = self.database.requests_to_me().unwrap();
        requests.lines(&LEF, &TimeZone::UTC)
    }

    fn page(&self, student: i64) -> Option<StudentPage> {
        self.database.student_page(&LEF, PERIOD, student).unwrap()
    }
}

#[test]
fn only_open_requests() {
    let case = Case::new();
    let statuses = [
        "not_started",
        "in_progress",
        "submitted",
        "scored",
        "denied",
    ];
    for (id, status) in statuses.into_iter().enumerate() {
        case.request(id as i64 + 1, 99, status);
    }
    let ids: Vec<_> = case.lines().iter().map(|line| line.request_id).collect();
    assert_eq!(ids, [Some(1), Some(2)]);
}

#[test]
fn who_sent_it_and_about_what() {
    let case = Case::new();
    assert!(!case.database.requests_to_me().unwrap().were_fetched);
    hide_unready_requests(&case.database, false).unwrap();
    case.request(7, 11, "not_started");
    case.request(8, 11, "not_started");
    case.request(9, 12, "not_started");
    case.request(10, 99, "not_started");
    let lines = case.lines();
    let shown: Vec<_> = lines
        .iter()
        .map(|line| (line.student, &*line.student_name, line.no_skills))
        .collect();
    assert_eq!(
        shown,
        [
            (Some(1), "Lotte Bakker", None),
            (Some(1), "Lotte Bakker", Some(NoSkills::NoSelfEvaluation)),
            (Some(2), "Sem de Wit", Some(NoSkills::NotFetched)),
            (None, "Noor Smit", Some(NoSkills::NotInDashboard)),
        ]
    );
    let codes: Vec<_> = lines[0].skills.iter().map(|skill| skill.code).collect();
    assert_eq!(codes, ["OC", "KO"]);
}

/// Spec 091. Request 8 waits for the student; of 9 and 10 that is not known.
#[test]
fn a_request_without_self_evaluation_waits_for_the_student() {
    let case = Case::new();
    case.request(7, 11, "not_started");
    case.request(8, 11, "not_started");
    case.request(9, 12, "not_started");
    case.request(10, 99, "not_started");
    let ids = || -> Vec<_> {
        let lines = case.lines().into_iter();
        lines.filter_map(|line| line.request_id).collect()
    };
    let histories = || case.database.request_histories().unwrap();
    assert_eq!(ids(), [7, 9, 10]);
    assert_eq!(case.database.requests_to_me().unwrap().unready, 1);
    assert_eq!(histories().len(), 3);
    assert_eq!(histories()[0].handed_in.as_deref(), Some("2026-11-12"));
    let round = case.database.students_behind().unwrap();
    assert_eq!(round, [2, 1], "each round looks for it");

    hide_unready_requests(&case.database, false).unwrap();
    assert_eq!((ids().len(), histories().len()), (4, 4));
    assert_eq!(case.database.requests_to_me().unwrap().unready, 0);

    hide_unready_requests(&case.database, true).unwrap();
    case.sql
        .execute_batch(
            "INSERT INTO review_comments (review_id, student_id, portfolio_id, review_request_id,
                 role, text) VALUES (1, 1, 1, 8, 'self', '<p>Mijn toelichting</p>')",
        )
        .unwrap();
    assert_eq!(ids(), [7, 8, 9, 10], "only a general explanation");
}

#[test]
fn the_page_of_a_student() {
    let case = Case::new();
    let page = case.page(1).unwrap();
    assert_eq!((page.period, page.has_own_period), (PERIOD, false));
    assert_eq!(page.row.progress.cell("PL").unwrap().text(), "2");
    let assessed = page.assessed.iter();
    let assessed: Vec<_> = assessed
        .map(|request| (request.request_id, request.is_by_me()))
        .collect();
    assert_eq!(assessed, [(6, true)], "nothing of an excluded assessor");
    assert_eq!(page.self_assessment, None);
    assert_eq!(case.page(99), None);
}

#[test]
fn the_page_follows_the_own_period() {
    let page = Case::new().page(2).unwrap();
    assert_eq!(page.period.start, date(2026, 2, 2));
    assert!(page.has_own_period);
    assert_eq!(page.assessed.len(), 1);
    assert_eq!(page.assessed[0].assessors(), ["Joost Visser"]);
}

// Translated from tests/test_evaluation_panel.py and test_general_texts.py.

fn review(id: i64, role: &str, author: &str, comment: &str) -> Review {
    Review {
        id,
        request_id: Some(6),
        role: role.into(),
        author: author.into(),
        date: format!("2026-10-2{id}T10:00:00Z"),
        comment: comment.into(),
        ..Review::default()
    }
}

/// The general texts of request 6, with their authors.
fn general(case: &Case) -> Vec<(String, String)> {
    let selection = Selection::request(6);
    let conversations = case.database.conversations(&LEF, 1, &selection).unwrap();
    let messages = conversations[0].general.iter();
    messages
        .map(|message| {
            let text: Vec<String> = message.text.iter().map(TextBlock::text).collect();
            (message.author.clone(), text.join("/"))
        })
        .collect()
}

#[test]
fn the_texts_of_a_request() {
    let case = Case::new();
    case.sql
        .execute_batch(
            "UPDATE evaluations SET text = '<p>Plan</p>' WHERE kind = 'self';
             UPDATE evaluations SET review_request_id = NULL WHERE skill = 'SW'",
        )
        .unwrap();
    let read = |selection: &Selection| case.database.conversations(&LEF, 1, selection).unwrap();
    let conversations = read(&Selection::request(6));
    assert_eq!(conversations.len(), 1);
    let plan = &conversations[0].skills[0];
    assert_eq!(plan.by_student[0].text[0].text(), "Plan");
    assert_eq!(plan.by_assessors[0].author, "Marieke Ploeg");
    assert!(
        read(&Selection::request(4)).is_empty(),
        "of another student"
    );

    let sql = "SELECT id FROM evaluations WHERE skill = 'SW'";
    let loose = Selection {
        requests: Vec::new(),
        loose: vec![case.sql.query_row(sql, [], |row| row.get(0)).unwrap()],
    };
    assert_eq!(read(&loose)[0].skills[0].skill.code, "SW");
}

#[test]
fn general_texts_are_replaced_per_portfolio() {
    let case = Case::new();
    let request = |note: &str| ReviewRequest {
        id: 6,
        note: note.into(),
        ..ReviewRequest::default()
    };
    let save = |requests: Option<&[ReviewRequest]>, reviews: Option<&[Review]>| {
        case.database
            .save_general_texts(1, 101, requests, reviews)
            .unwrap();
    };
    let own = review(2, "self", "Lotte B.", "<p>Mijn reflectie</p>");
    let coach = review(1, "coach", "Joost Visser", "<p>Goed</p>");
    let empty = review(3, "coach", "Joost Visser", "<p></p>");
    save(
        Some(&[request("<p>Lees dit</p>")]),
        Some(&[coach, own, empty]),
    );
    let texts = |expected: &[(&str, &str)]| {
        let general = general(&case);
        let shown: Vec<_> = general.iter().map(|(a, b)| (&**a, &**b)).collect();
        assert_eq!(shown, expected);
    };
    let (note, own) = (
        ("Lotte Bakker", "Lees dit"),
        ("Lotte Bakker", "Mijn reflectie"),
    );
    texts(&[note, own, ("Joost Visser", "Goed")]);
    save(None, None);
    texts(&[note, own, ("Joost Visser", "Goed")]);
    save(Some(&[request("")]), Some(&[]));
    texts(&[]);
}

#[test]
fn the_note_of_a_request_to_the_user() {
    let case = Case::new();
    case.request(6, 11, "not_started");
    case.sql
        .execute_batch("UPDATE received_requests SET note = '<p>Mijn planning</p>'")
        .unwrap();
    assert_eq!(
        general(&case),
        [("Lotte Bakker".into(), "Mijn planning".into())]
    );
}
