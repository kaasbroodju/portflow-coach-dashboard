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

// Translated from tests/test_student_page.py and test_self_assessment.py.

const USER: &str = "Marieke Ploeg";

fn rules<'a>() -> Rules<'a> {
    Rules::new(&LEF, PERIOD, ["Oud Student"], None, Some(USER))
}

/// An assessment of a skill in a request.
fn answer(skill: &str, level: &str, date: &str, request: i64, title: &str) -> Evaluation {
    Evaluation {
        request_id: Some(request),
        request_title: Some(title.into()),
        ..assessed(skill, level, date)
    }
}

fn blocks(weeks: &[Week], number: usize) -> Vec<&str> {
    let blocks = weeks[number - 1].blocks.iter();
    blocks.map(|block| &*block.label).collect()
}

#[test]
fn a_block_per_evaluation_in_the_week_of_handing_in() {
    let progress = progress_of(
        STUDENT,
        &[
            handed_in("OC", "2026-09-22", 7, "Verzoek"),
            answer("OC", "1", "2026-10-01", 7, "Verzoek"),
            handed_in("BD", "2026-10-07", 8, "BD eerste keer"),
        ],
    );
    let weeks = weeks(&progress, PERIOD);
    assert_eq!((weeks.len(), weeks[0].monday), (22, date(2026, 8, 31)));
    assert_eq!(blocks(&weeks, 4), ["OC 1"], "the week of 21 September");
    assert_eq!(blocks(&weeks, 6), ["BD ?"], "the week of 5 October");
    assert_eq!(
        weeks[3].blocks[0].details,
        "Overzicht creëren: niveau 1, ingediend 22-9-2026, beoordeeld 1-10-2026 door Joost Hendriks"
    );
    assert_eq!(
        weeks[5].blocks[0].details,
        "Boodschap delen: ingediend bij jou 7-10-2026, nog niet beoordeeld (BD eerste keer)"
    );
}

#[test]
fn what_is_achieved_lies_below_what_is_open() {
    let to_me = HashSet::from([4]);
    let rules = Rules::new(&LEF, PERIOD, [], Some(&to_me), None);
    let progress = rules.progress(
        STUDENT,
        &[
            handed_in("OC", "2026-10-02", 4, ""),
            handed_in("KO", "2026-10-02", 3, ""),
            assessed("RE", "2", "2026-10-01"),
            assessed("PL", "2", "2026-10-01"),
        ],
    );
    let weeks = weeks(&progress, PERIOD);
    assert_eq!(blocks(&weeks, 5), ["PL 2", "RE 2", "KO ?", "OC ?"]);
}

#[test]
fn no_weeks_when_the_period_ends_before_it_starts() {
    let period = Period {
        start: PERIOD.end,
        end: PERIOD.start,
    };
    assert!(weeks(&progress_of(STUDENT, &[]), period).is_empty());
}

#[test]
fn assessed_requests_with_levels_who_and_dates() {
    let requests = rules().assessed_requests(
        STUDENT,
        &[
            handed_in("PL", "2026-11-12", 70, "Plannen 2"),
            by(USER, answer("PL", "2", "2026-11-20", 70, "Plannen 2")),
            handed_in("OC", "2026-11-03", 60, "OC en KO"),
            answer("OC", "1", "2026-11-10", 60, "OC en KO"),
            answer("KO", "1", "2026-11-10", 60, "OC en KO"),
        ],
    );
    let ids: Vec<i64> = requests.iter().map(|request| request.request_id).collect();
    assert_eq!(ids, [70, 60], "the newest first");
    assert_eq!(
        (requests[0].is_by_me(), requests[1].is_by_me()),
        (true, false)
    );
    let older = &requests[1];
    let skills = older.skills.iter();
    let levels = skills.map(|skill| (skill.skill.code, skill.level.as_deref()));
    let levels: Vec<_> = levels.collect();
    assert_eq!(levels, [("OC", Some("1")), ("KO", Some("1"))]);
    assert_eq!(older.assessed, date(2026, 11, 10));
    assert_eq!(older.submitted, Some(date(2026, 11, 3)));
    assert_eq!(older.assessors(), ["Joost Hendriks"]);
}

#[test]
fn an_assessment_that_does_not_count_says_so() {
    let without_level = Evaluation {
        level: None,
        ..answer("FO", "", "2026-11-12", 52, "Zonder niveau")
    };
    let requests = rules().assessed_requests(
        STUDENT,
        &[
            answer("PL", "1", "2026-06-10", 50, "Oud"),
            by("Oud Student", answer("SW", "2", "2026-11-11", 51, "")),
            without_level,
            with_status("not_scored", answer("BD", "2", "2026-11-13", 53, "")),
        ],
    );
    let shown = requests
        .iter()
        .map(|request| (request.request_id, &request.skills[0]));
    let shown: Vec<_> = shown
        .map(|(id, skill)| (id, skill.level.as_deref(), skill.counts))
        .collect();
    assert_eq!(shown, [(53, Some("2"), false), (52, None, false)]);
    assert_eq!(requests[0].title, "Evaluatieverzoek");
}

const CHOSEN: [&str; 10] = ["2", "2", "2", "1", "2", "1", "1", "1", "1", "1"];

/// A self-assessment of all ten skills.
fn self_assessment(request: i64, date: &str) -> Vec<Evaluation> {
    let skills = LEF.iter().zip(CHOSEN);
    skills
        .map(|(skill, level)| Evaluation {
            level: Some(level.into()),
            ..handed_in(skill.code, date, request, "Zelfassessment semester 3")
        })
        .collect()
}

#[test]
fn the_self_assessment_with_both_levels() {
    let mut evaluations = self_assessment(90, "2026-12-01");
    let rules = rules();
    let open = rules.self_assessment(STUDENT, &evaluations).unwrap();
    assert!(open.skills.iter().all(|skill| skill.given.is_none()));
    let chosen: Vec<String> = open.skills.iter().map(SelfAssessed::text).collect();
    assert_eq!(chosen, CHOSEN);

    let assess =
        |level: &'static str| move |skill: &Skill| answer(skill.code, level, "2026-12-10", 90, "");
    evaluations.extend(LEF.iter().map(assess("1")));
    let assessed = rules.self_assessment(STUDENT, &evaluations).unwrap();
    assert_eq!(assessed.submitted_text(), "ingediend 1-12-2026");
    let (plan, share) = (&assessed.skills[4], &assessed.skills[5]);
    assert_eq!((&*plan.text(), plan.differs()), ("2 → 1", true));
    assert_eq!((&*share.text(), share.differs()), ("1 → 1", false));
    assert_eq!(
        plan.details(),
        "Plannen: student koos niveau 2, Joost Hendriks gaf niveau 1"
    );
    // In the list it is one line, without "telt niet mee" (spec 059, F2).
    let [request] = &rules.assessed_requests(STUDENT, &evaluations)[..] else {
        panic!("one request");
    };
    assert!(request.is_full_assessment && request.skills.iter().all(|skill| skill.counts));
}

#[test]
fn only_the_newest_self_assessment_of_the_period() {
    let rules = rules();
    let mut evaluations = self_assessment(80, "2026-06-20");
    assert_eq!(rules.self_assessment(STUDENT, &evaluations), None);
    evaluations.extend(self_assessment(92, "2027-01-10"));
    evaluations.extend(self_assessment(91, "2026-12-01"));
    // Not from an excluded assessor.
    evaluations.push(by("Oud Student", answer("PL", "1", "2027-01-11", 92, "")));
    let newest = rules.self_assessment(STUDENT, &evaluations).unwrap();
    assert_eq!(newest.request_id, 92);
    assert_eq!(newest.skills[4].given, None);
}

#[test]
fn a_cell_opens_all_its_evaluations() {
    let progress = progress_of(
        STUDENT,
        &[
            handed_in("OC", "2026-09-22", 7, ""),
            answer("OC", "1", "2026-10-01", 7, ""),
            answer("OC", "2", "2026-10-20", 7, ""),
            Evaluation {
                id: 5,
                ..assessed("OC", "2", "2026-10-21")
            },
            handed_in("OC", "2026-11-22", 11, ""),
        ],
    );
    let selection = progress.cell("OC").unwrap().selection();
    assert_eq!(
        (selection.requests, selection.loose),
        (vec![7, 11], vec![5])
    );
    assert!(progress.cell("KO").unwrap().selection().is_empty());
}

/// "3", "–", "?" or "" per place.
fn places(cell: &Cell) -> Vec<&str> {
    let slots = cell.slots().into_iter();
    let texts = slots.map(|slot| match slot {
        Slot::Moment(moment) if moment.level.is_empty() => "–",
        Slot::Moment(_) => "met niveau",
        Slot::Pending(_) => "?",
        Slot::Empty => "",
    });
    texts.collect()
}

fn without_level(evaluation: Evaluation) -> Evaluation {
    Evaluation {
        level: None,
        ..evaluation
    }
}

/// Translated from tests/test_colour_scheme.py.
#[test]
fn a_place_per_moment_of_assessment() {
    let first = without_level(assessed("PL", "", "2026-10-01"));
    let moments = cell("PL", &[first, assessed("PL", "3", "2026-11-20")]);
    assert_eq!(places(&moments), ["–", "met niveau", ""]);
    // Only the one with a level counts.
    assert_eq!((moments.evaluations.len(), &*moments.text()), (1, "3"));

    let three = ["2026-10-01", "2026-10-02", "2026-10-03"];
    let mut evaluations = three.map(|date| assessed("PL", "3", date)).to_vec();
    evaluations.push(handed_in("PL", "2026-11-01", 9, "Peilmoment"));
    let expected = ["met niveau", "met niveau", "met niveau", "?"];
    assert_eq!(places(&cell("PL", &evaluations)), expected);
}

#[test]
fn an_assessment_that_cannot_count_is_no_moment() {
    let outside = without_level(assessed("PL", "", "2026-06-01"));
    let excluded = without_level(by("Kevin Brandsma", assessed("PL", "", "2026-10-01")));
    assert_eq!(places(&cell("PL", &[outside, excluded])), ["", "", ""]);
}
