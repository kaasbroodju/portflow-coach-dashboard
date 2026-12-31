//! Translated from tests/test_progress.py, and from the parts about these rules in
//! tests/test_own_period.py, test_submitted_to.py and test_self_assessment.py. All names are
//! invented.

use jiff::civil::date;

use super::*;
use crate::skills::LEF;

const PERIOD: Period = Period {
    start: date(2026, 9, 1),
    end: date(2027, 1, 31),
};
const STUDENT: Student = Student {
    semester: Some(3),
    start_date: None,
    end_date: None,
    has_access: true,
};

fn assessed(skill: &str, level: &str, date: &str) -> Evaluation {
    Evaluation {
        id: 0,
        skill: skill.into(),
        kind: Kind::Assessed,
        level: Some(level.into()),
        date: date.into(),
        assessor: Some("Joost Hendriks".into()),
        request_id: None,
        request_title: None,
        request_status: Some("scored".into()),
        open_reviewers: Vec::new(),
    }
}

fn by(assessor: &str, evaluation: Evaluation) -> Evaluation {
    Evaluation {
        assessor: Some(assessor.into()),
        ..evaluation
    }
}

fn with_status(status: &str, evaluation: Evaluation) -> Evaluation {
    Evaluation {
        request_status: Some(status.into()),
        ..evaluation
    }
}

fn handed_in(skill: &str, date: &str, request: i64, title: &str) -> Evaluation {
    Evaluation {
        kind: Kind::SelfEvaluation,
        assessor: None,
        request_id: Some(request),
        request_title: Some(title.into()),
        request_status: Some("submitted".into()),
        ..assessed(skill, "1", date)
    }
}

fn progress_of(student: Student, evaluations: &[Evaluation]) -> Progress {
    let rules = Rules::new(&LEF, PERIOD, ["Kevin Brandsma"], None, None);
    rules.progress(student, evaluations)
}

fn in_semester(semester: u8, evaluations: &[Evaluation]) -> Progress {
    progress_of(
        Student {
            semester: Some(semester),
            ..STUDENT
        },
        evaluations,
    )
}

fn cell(code: &str, evaluations: &[Evaluation]) -> Cell {
    progress_of(STUDENT, evaluations)
        .cell(code)
        .unwrap()
        .clone()
}

fn text(code: &str, evaluations: &[Evaluation]) -> String {
    cell(code, evaluations).text()
}

// Cells (spec 001, F6, F7) ---------------------------------------------------

#[test]
fn evaluations_are_in_order_of_date() {
    let cell = cell(
        "OC",
        &[
            assessed("OC", "2", "2026-10-20"),
            assessed("OC", "1", "2026-09-20"),
        ],
    );
    assert_eq!(
        (cell.text().as_str(), cell.colour()),
        ("1/2", CellColour::TwoOrMore)
    );
}

#[test]
fn the_start_level_is_zero() {
    let cell = cell(
        "OC",
        &[
            assessed("OC", "0", "2026-09-20"),
            assessed("OC", "2", "2026-10-20"),
        ],
    );
    assert_eq!((cell.text().as_str(), cell.highest()), ("0/2", Some(2)));
}

#[test]
fn an_open_request_adds_a_question_mark() {
    let rows = [
        assessed("SW", "1", "2026-09-20"),
        handed_in("SW", "2026-10-25", 1, "Verzoek"),
    ];
    let cell = cell("SW", &rows);
    assert_eq!(
        (cell.text().as_str(), cell.colour()),
        ("1/?", CellColour::One)
    );
    assert!(cell.pending.is_some());
}

#[test]
fn three_evaluations_have_the_colour_of_two() {
    let rows = ["2026-09-10", "2026-10-01", "2026-10-29"].map(|day| assessed("SW", "1", day));
    let cell = cell("SW", &rows);
    assert_eq!(
        (cell.text().as_str(), cell.colour()),
        ("1/1/1", CellColour::TwoOrMore)
    );
}

#[test]
fn a_denied_or_answered_request_is_not_open() {
    let request = handed_in("PL", "2026-10-01", 1, "Verzoek");
    assert_eq!(text("PL", &[with_status("denied", request.clone())]), "-/-");
    assert_eq!(text("PL", &[with_status("scored", request.clone())]), "-/-");
    assert_eq!(
        text("PL", &[request, assessed("PL", "1", "2026-10-03")]),
        "1"
    );
}

#[test]
fn an_assessment_without_a_level_does_not_answer_a_newer_request() {
    let rows = [
        handed_in("FO", "2026-11-04", 1, "Oud"),
        Evaluation {
            request_id: Some(1),
            ..with_status("submitted", assessed("FO", "", "2026-11-23"))
        },
        with_status("not_started", handed_in("FO", "2026-11-23", 2, "Nieuw")),
    ];
    assert_eq!(
        cell("FO", &rows).pending.unwrap().title.as_deref(),
        Some("Nieuw")
    );
}

#[test]
fn only_the_newest_open_request_counts() {
    let rows = [
        handed_in("PL", "2026-10-20", 2, "Nieuw"),
        handed_in("PL", "2026-10-01", 1, "Oud"),
    ];
    let cell = cell("PL", &rows);
    assert_eq!(cell.text(), "?");
    assert_eq!(cell.pending.unwrap().title.as_deref(), Some("Nieuw"));
}

#[test]
fn an_empty_cell_depends_on_the_semester() {
    let empty = |semester| {
        let progress = progress_of(
            Student {
                semester,
                ..STUDENT
            },
            &[],
        );
        let cell = progress.cell("OC").unwrap();
        (cell.text(), cell.colour())
    };
    assert_eq!(empty(Some(3)), ("-/-".into(), CellColour::None));
    assert_eq!(empty(Some(2)), (String::new(), CellColour::Grey));
    assert_eq!(empty(None), (String::new(), CellColour::Grey));
}

#[test]
fn every_assessor_counts_except_an_excluded_one() {
    let evaluation = assessed("BD", "3", "2026-10-21");
    assert_eq!(
        text("BD", &[by("Kevin Brandsma", evaluation.clone())]),
        "-/-"
    );
    assert_eq!(
        text("BD", &[by(" kevin  brandsma", evaluation.clone())]),
        "-/-"
    );
    assert_eq!(text("BD", &[by("Iemand Onbekend", evaluation)]), "3");
}

#[test]
fn only_evaluations_in_the_period_count() {
    let rows = [
        assessed("OC", "1", "2026-05-12"),
        assessed("OC", "2", "2026-09-24"),
    ];
    assert_eq!(text("OC", &rows), "2");
    assert_eq!(
        text("OC", &[assessed("OC", "1", "")]),
        "1",
        "without a date it counts"
    );
}

#[test]
fn the_period_of_the_student_comes_first() {
    let text = |start_date, end_date, days: [&str; 2]| {
        let rows = [assessed("OC", "1", days[0]), assessed("OC", "2", days[1])];
        let student = Student {
            start_date,
            end_date,
            ..STUDENT
        };
        progress_of(student, &rows).cell("OC").unwrap().text()
    };
    let days = ["2026-03-10", "2026-12-10"];
    assert_eq!(text(Some("2026-02-02"), None, days), "1/2");
    assert_eq!(text(Some("2026-02-02"), Some("2026-11-30"), days), "1");
    assert_eq!(text(Some("2026-12-11"), None, days), "-/-");
    assert_eq!(
        text(None, Some("2026-08-31"), ["2026-08-20", "2026-10-01"]),
        "-/-"
    );
}

#[test]
fn without_a_level_or_a_scored_request_it_does_not_count() {
    let without_level = Evaluation {
        level: None,
        ..assessed("OC", "", "2026-10-01")
    };
    assert_eq!(text("OC", &[without_level]), "-/-");
    assert_eq!(
        text(
            "KO",
            &[with_status("not_scored", assessed("KO", "1", "2026-10-01"))]
        ),
        "-/-"
    );
}

#[test]
fn a_portfolio_that_is_not_shared() {
    let student = Student {
        has_access: false,
        ..STUDENT
    };
    let progress = progress_of(student, &[assessed("OC", "1", "2026-10-01")]);
    assert!(progress.cells.iter().all(|cell| cell.text() == "n/b"));
    assert_eq!(progress.cells.len(), 10);
    assert_eq!(progress.signals, []);
}

#[test]
fn sorts_by_number_and_then_by_level() {
    let one = |level| assessed("OC", level, "2026-10-01");
    let mut cells = [
        cell("OC", &[one("1"), assessed("OC", "2", "2026-10-20")]),
        cell("OC", &[one("2")]),
        cell("OC", &[]),
        cell("OC", &[one("1")]),
    ];
    cells.sort_by_key(Cell::sort_key);
    assert_eq!(cells.map(|cell| cell.text()), ["-/-", "1", "2", "1/2"]);
}

#[test]
fn remembers_when_the_student_handed_it_in() {
    let answer = Evaluation {
        request_id: Some(4),
        ..assessed("OC", "1", "2026-10-09")
    };
    let cell = cell("OC", &[handed_in("OC", "2026-10-01", 4, "Verzoek"), answer]);
    assert_eq!(cell.evaluations[0].submitted, "2026-10-01");
}

#[test]
fn works_with_another_list_of_skills() {
    let skills = [Skill {
        code: "LU1",
        name: "Leeruitkomst",
        category: Category::Product,
    }];
    let rules = Rules::new(&skills, PERIOD, [], None, None);
    let rows = [
        assessed("LU1", "2", "2026-10-01"),
        assessed("OC", "1", "2026-10-01"),
    ];
    let progress = rules.progress(STUDENT, &rows);
    assert_eq!(progress.cells.len(), 1);
    assert_eq!(progress.cells[0].text(), "2");
}

// Full assessments (spec 001, F10; spec 059) ---------------------------------

#[test]
fn all_skills_in_one_request_give_no_question_marks() {
    let rows = LEF.map(|skill| handed_in(skill.code, "2026-11-06", 9, "Zelfassessment"));
    let progress = progress_of(STUDENT, &rows);
    assert_eq!(progress.full_assessments.len(), 1);
    assert!(progress.cells.iter().all(|cell| cell.pending.is_none()));

    let progress = progress_of(STUDENT, &rows[..4]);
    assert!(progress.full_assessments.is_empty());
    assert_eq!(
        progress
            .cells
            .iter()
            .filter(|cell| cell.pending.is_some())
            .count(),
        4
    );
}

#[test]
fn the_final_level_does_not_count_as_an_evaluation() {
    let mut rows = vec![
        assessed("OC", "2", "2026-10-01"),
        assessed("OC", "2", "2026-11-01"),
    ];
    for skill in LEF {
        rows.push(handed_in(skill.code, "2026-12-01", 90, "Zelfassessment"));
        rows.push(Evaluation {
            request_id: Some(90),
            ..assessed(skill.code, "3", "2026-12-10")
        });
    }
    assert_eq!(text("OC", &rows), "2/2");
    assert_eq!(text("PL", &rows), "-/-");
}

#[test]
fn a_professional_task_does_not_complete_it() {
    let rows = LEF.map(|skill| handed_in(skill.code, "2026-12-01", 5, ""));
    let task = handed_in("SW-RE", "2026-12-01", 5, "");
    let requests = |rows: &[&Evaluation]| full_assessment_requests(&LEF, rows.iter().copied());
    let mut nine: Vec<&Evaluation> = rows[..9].iter().collect();
    nine.push(&task);
    assert!(requests(&nine).is_empty());
    nine.push(&rows[9]);
    assert_eq!(requests(&nine), HashSet::from([5]));
}

#[test]
fn tells_why_it_does_not_count() {
    let rules = Rules::new(&LEF, PERIOD, [], None, None);
    let full = HashSet::from([90]);
    let row = Evaluation {
        request_id: Some(90),
        ..assessed("OC", "2", "2026-12-10")
    };
    let reason = |row: &Evaluation, full| rules.not_counted(row, PERIOD, full);
    let without_level = Evaluation {
        level: None,
        ..row.clone()
    };
    assert_eq!(
        reason(&without_level, &full),
        Some(NotCounted::WithoutLevel),
        "this comes first"
    );
    assert_eq!(reason(&row, &full).unwrap().text(), "zelfassessment");
    assert_eq!(reason(&row, &HashSet::new()), None);
}

// Signals (spec 001, F12) ----------------------------------------------------

fn one_each(codes: &[&str]) -> Vec<Evaluation> {
    codes
        .iter()
        .map(|code| assessed(code, "1", "2026-10-01"))
        .collect()
}

const PRODUCT: [&str; 4] = ["OC", "KO", "JKO", "KPM"];
const COACH: [&str; 6] = ["PL", "BD", "SW", "FO", "PH", "RE"];

#[test]
fn signals_for_empty_skills() {
    assert_eq!(
        in_semester(4, &one_each(&COACH)).signals,
        [Signal::ProductEmpty]
    );
    assert_eq!(
        in_semester(4, &one_each(&PRODUCT)).signals,
        [Signal::CoachEmpty]
    );
    let with = |number: usize| {
        let codes = [&PRODUCT[..], &COACH[..number]].concat();
        in_semester(4, &one_each(&codes)).signals
    };
    assert_eq!(with(1), [Signal::CoachAlmostEmpty]);
    assert_eq!(with(2), [Signal::CoachAlmostEmpty]);
    assert_eq!(with(3), []);
}

#[test]
fn an_open_request_is_still_empty() {
    let mut rows = one_each(&COACH);
    rows.push(handed_in("OC", "2026-10-20", 1, "Verzoek"));
    assert_eq!(in_semester(3, &rows).signals, [Signal::ProductEmpty]);
}

#[test]
fn no_signals_in_an_early_or_unknown_semester() {
    assert_eq!(in_semester(2, &[]).signals, []);
    assert_eq!(
        progress_of(
            Student {
                semester: None,
                ..STUDENT
            },
            &[]
        )
        .signals,
        []
    );
}

// Sent to the user or to a colleague (spec 046) ------------------------------

fn pending(
    to_me: Option<&HashSet<i64>>,
    user: Option<&str>,
    reviewers: &[&str],
) -> PendingEvaluation {
    let rules = Rules::new(&LEF, PERIOD, [], to_me, user);
    let row = Evaluation {
        open_reviewers: reviewers.iter().map(|name| name.to_string()).collect(),
        ..handed_in("PL", "2026-10-02", 2, "Verzoek")
    };
    let progress = rules.progress(STUDENT, &[row]);
    let cell = progress.cell("PL").unwrap();
    assert_eq!((cell.text().as_str(), cell.evaluations.len()), ("?", 0));
    cell.pending.clone().unwrap()
}

#[test]
fn an_open_request_is_with_the_user_or_a_colleague() {
    assert!(pending(Some(&HashSet::from([2])), None, &[]).to_me);
    assert!(!pending(Some(&HashSet::from([1])), None, &[]).to_me);
    assert!(!pending(Some(&HashSet::new()), None, &[]).to_me);
    assert!(pending(None, None, &[]).to_me, "never fetched");
}

#[test]
fn tells_who_it_waits_for() {
    let (mine, other) = (HashSet::from([2]), HashSet::new());
    let text =
        |to_me, user, reviewers: &[&str]| pending(Some(to_me), user, reviewers).submitted_to();
    assert_eq!(
        text(&other, None, &["Ruben de Haan"]),
        "ingediend bij Ruben de Haan"
    );
    assert_eq!(
        text(
            &mine,
            Some("Marieke  Ploeg"),
            &["Ruben de Haan", "Marieke Ploeg"]
        ),
        "ingediend bij jou en Ruben de Haan"
    );
    assert_eq!(
        text(&other, None, &["A B", "C D", "E F"]),
        "ingediend bij A B, C D en E F"
    );
    assert_eq!(text(&other, None, &[]), "ingediend bij een collega");
    assert_eq!(text(&mine, None, &[" "]), "ingediend bij jou");
}
