//! Translated from tests/test_workload.py. All names are invented.

use jiff::civil::date;

use super::*;

const USER: &str = "Marieke Ploeg";
/// Week 1 starts on Monday 31 August.
const PERIOD: Period = Period {
    start: date(2026, 9, 1),
    end: date(2027, 1, 31),
};
/// Wednesday of week 6.
const TODAY: Date = date(2026, 10, 7);

fn request(created: &str, status: &str) -> RequestHistory {
    RequestHistory {
        created_at: format!("{created}T10:00:00Z"),
        status: status.into(),
        ..RequestHistory::default()
    }
}

fn assessed(created: &str, assessments: &[(&str, &str)]) -> RequestHistory {
    let assessments = assessments.iter();
    let assessments = assessments.map(|(date, name)| (date.to_string(), name.to_string()));
    RequestHistory {
        assessments: assessments.collect(),
        ..request(created, "scored")
    }
}

fn workload(requests: &[RequestHistory]) -> Workload {
    let items = requests.iter();
    let items = items.filter_map(|request| request.work(Some(USER), &TimeZone::UTC));
    Workload::new(&items.collect::<Vec<_>>(), PERIOD, TODAY)
}

#[test]
fn what_came_in_was_assessed_and_is_open() {
    let work = workload(&[
        assessed("2026-09-22", &[("2026-09-29", USER)]),
        request("2026-09-23", "not_started"),
        request("2026-09-24", "in_progress"),
    ]);
    let week = |number: usize| {
        let week = &work.weeks[number - 1];
        (week.came_in, week.assessed, week.open)
    };
    assert_eq!(week(4), (3, 0, Some(3)));
    assert_eq!(week(5), (0, 1, Some(2)));
    assert_eq!(week(6), (0, 0, Some(2)));
    assert_eq!(week(7), (0, 0, None), "it is not known yet");
    let text = "W4, 21/9 – 27/9: 3 binnen, 0 nagekeken, 3 open";
    assert_eq!(work.weeks[3].text(), text);
    let open = |day: i8| {
        let day = date(2026, 9, day);
        let found = work.open.iter().find(|(known, _)| *known == day);
        found.unwrap().1
    };
    assert_eq!([21, 22, 23, 24, 28, 29].map(open), [0, 1, 2, 3, 3, 2]);
    let days = usize::try_from((TODAY - PERIOD.start).get_days() + 1).unwrap();
    assert_eq!(
        (work.open.last(), work.open.len()),
        (Some(&(TODAY, 2)), days)
    );
    assert_eq!(work.highest(), (3, 1));
}

#[test]
fn without_a_known_day_it_was_never_open() {
    let work = workload(&[
        request("2026-09-15", "denied"),
        request("2026-09-15", "scored"),
        assessed("", &[("2026-09-29", USER)]),
    ]);
    assert!(work.is_empty());
}

#[test]
fn the_assessment_of_the_user_comes_first() {
    let mixed = [("2026-09-30", "Joost Visser"), ("2026-09-16", USER)];
    let work = workload(&[assessed("2026-09-08", &mixed)]);
    assert_eq!(work.weeks[2].assessed, 1, "the week of 14 September");
    assert_eq!((work.weeks[1].open, work.weeks[2].open), (Some(1), Some(0)));
}

#[test]
fn a_general_comment_tells_when_there_is_no_assessment() {
    let commented = RequestHistory {
        comments: vec![("2026-09-17T12:00:00Z".into(), "Joost Visser".into())],
        ..request("2026-09-08", "scored")
    };
    assert_eq!(workload(&[commented]).weeks[2].assessed, 1);
}

/// Spec 091, F5.
#[test]
fn a_request_counts_from_the_day_of_the_self_evaluation() {
    let submitted = |handed_in: &str, request: RequestHistory| {
        let request = RequestHistory {
            handed_in: Some(handed_in.into()),
            ..request
        };
        request.work(None, &TimeZone::UTC).unwrap().submitted
    };
    let open = || request("2026-09-22", "not_started");
    assert_eq!(submitted("2026-09-30", open()), date(2026, 9, 30));
    assert_eq!(submitted("2026-09-01", open()), date(2026, 9, 22));
    let assessed = assessed("2026-09-22", &[("2026-09-29", "Joost Visser")]);
    assert_eq!(submitted("2026-10-05", assessed), date(2026, 9, 29));
}
