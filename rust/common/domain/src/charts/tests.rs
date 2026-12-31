//! Translated from tests/test_timeline.py, test_beeswarm.py and test_week_kinds.py, as far as they
//! are about the numbers. All names are invented.

use std::collections::HashMap;

use jiff::civil::date;

use super::*;
use crate::{Evaluation, Kind, LEF, Rules, Student};

/// Week 1 starts on Monday 31 August.
const PERIOD: Period = Period {
    start: date(2026, 9, 1),
    end: date(2027, 1, 31),
};

fn assessed(skill: &str, date: &str, request: Option<i64>) -> Evaluation {
    Evaluation {
        id: 0,
        skill: skill.into(),
        kind: Kind::Assessed,
        level: Some("1".into()),
        date: date.into(),
        assessor: Some("Joost Visser".into()),
        request_id: request,
        request_title: None,
        request_status: Some("scored".into()),
        open_reviewers: Vec::new(),
    }
}

fn handed_in(skill: &str, date: &str, request: i64) -> Evaluation {
    Evaluation {
        kind: Kind::SelfEvaluation,
        assessor: None,
        request_status: Some("submitted".into()),
        ..assessed(skill, date, Some(request))
    }
}

fn student(id: i64, name: &str, evaluations: &[Evaluation]) -> StudentRow {
    // Request 5 went to the user, the others to a colleague.
    let to_me = [5].into();
    let rules = Rules::new(&LEF, PERIOD, ["Kevin Brandsma"], Some(&to_me), None);
    let student = Student {
        semester: Some(3),
        start_date: None,
        end_date: None,
        has_access: true,
    };
    StudentRow {
        id,
        name: name.into(),
        semester: Some(3),
        squad: None,
        squad_role: None,
        track: None,
        tribe: None,
        guilds: Vec::new(),
        coach: None,
        is_linked: true,
        has_access: true,
        is_hidden: false,
        progress: rules.progress(student, evaluations),
        custom: HashMap::new(),
    }
}

fn counts(week: &WeekCount) -> [usize; 3] {
    BlockKind::ALL.map(|kind| week.count(kind))
}

#[test]
fn the_weeks_cover_the_period_from_monday() {
    let weeks = week_counts([], PERIOD);
    assert_eq!(weeks.len(), 22);
    assert_eq!(weeks[0].monday, date(2026, 8, 31));
    assert_eq!(weeks[21].monday, date(2027, 1, 25));
}

#[test]
fn counts_the_evaluations_of_every_student() {
    let anna = student(
        1,
        "Anna",
        &[
            assessed("OC", "2026-09-22", None),
            assessed("KO", "2026-09-22", None),
            handed_in("SW", "2026-09-23", 5),
            handed_in("PL", "2026-09-24", 6),
        ],
    );
    let bram = student(2, "Bram", &[assessed("OC", "2026-09-27", None)]);
    let weeks = week_counts([&anna, &bram], PERIOD);
    let week = &weeks[3];
    assert_eq!(counts(week), [3, 1, 1]);
    assert_eq!(week.total(&[]), 5);
    assert_eq!(week.total(&[BlockKind::Achieved]), 2);
    assert_eq!(
        week.text(&[]),
        "W4, 21/9 – 27/9: 3 behaald, 1 ingediend bij collega, 1 ingediend bij mij"
    );
    assert_eq!(
        week.text(&[BlockKind::WithColleague]),
        "W4, 21/9 – 27/9: 3 behaald, 1 ingediend bij mij"
    );
    assert_eq!(weeks.iter().map(|week| week.total(&[])).sum::<usize>(), 5);
}

#[test]
fn counts_in_the_week_of_handing_in() {
    let late = student(
        1,
        "Anna",
        &[
            handed_in("OC", "2026-09-16", 7),
            assessed("OC", "2026-10-01", Some(7)),
            assessed("KO", "2026-10-01", Some(8)),
        ],
    );
    let weeks = week_counts([&late], PERIOD);
    assert_eq!(counts(&weeks[2]), [1, 0, 0], "the week of 14 September");
    assert_eq!(counts(&weeks[4]), [1, 0, 0], "without a self-evaluation");
}

#[test]
fn what_does_not_count_is_not_there() {
    let excluded = Evaluation {
        assessor: Some("Kevin Brandsma".into()),
        ..assessed("KO", "2026-09-10", None)
    };
    let mut evaluations = vec![
        assessed("OC", "2026-08-20", None),
        excluded,
        assessed("PL", "", None),
    ];
    evaluations.extend(LEF.map(|skill| handed_in(skill.code, "2026-12-01", 11)));
    let row = student(1, "Anna", &evaluations);
    let weeks = week_counts([&row], PERIOD);
    assert!(weeks.iter().all(|week| week.total(&[]) == 0));
    assert_eq!(swarm([&row], PERIOD, &[]).all, 0);
}

#[test]
fn the_steps_of_the_axis_are_round() {
    assert_eq!(
        [0, 3, 5, 6, 26, 51].map(|top| round_step(top, 5)),
        [1, 1, 1, 2, 10, 20]
    );
    assert_eq!([4, 5, 31].map(|top| round_step(top, 4)), [1, 2, 10]);
}

#[test]
fn dots_of_one_day_do_not_touch() {
    let evaluations = [
        assessed("RE", "2026-09-22", None),
        assessed("OC", "2026-09-22", Some(9)),
        assessed("SW", "2026-09-22", None),
        assessed("KO", "2026-09-23", None),
        handed_in("PL", "2026-09-22", 5),
    ];
    let row = student(4, "Anna", &evaluations);
    let found = swarm([&row], PERIOD, &[]);
    assert_eq!(found.dots.len(), 5);
    let day = found.dots[0].x;
    let same_day: Vec<&Dot> = found.dots.iter().filter(|dot| dot.x == day).collect();
    assert_eq!(same_day.len(), 4);
    assert!(found.dots[4].x > day, "a day later is more to the right");
    let mut categories: Vec<Category> = same_day.iter().map(|dot| dot.category).collect();
    assert!(categories.is_sorted());
    categories.dedup();
    assert_eq!(categories.len(), 3);
    for (place, a) in found.dots.iter().enumerate() {
        assert!(a.y >= SWARM_RADIUS && a.y <= found.height - SWARM_RADIUS);
        for b in &found.dots[place + 1..] {
            let distance = (a.x - b.x).hypot(a.y - b.y);
            assert!(distance >= 2. * SWARM_RADIUS, "{distance}");
        }
    }
    let of_request = found
        .dots
        .iter()
        .find(|dot| dot.request == Some(9))
        .unwrap();
    assert_eq!((of_request.student, of_request.day), (4, date(2026, 9, 22)));
    assert_eq!(
        of_request.details,
        "Anna · OC Overzicht creëren: niveau 1, ingediend 22-9-2026 door Joost Visser"
    );
}

#[test]
fn a_kind_that_is_off_has_no_dots() {
    let evaluations = [
        assessed("OC", "2026-09-22", None),
        handed_in("PL", "2026-09-22", 5),
    ];
    let row = student(1, "Anna", &evaluations);
    let found = swarm([&row], PERIOD, &[BlockKind::Achieved]);
    assert_eq!((found.dots.len(), found.all), (1, 2));
}
