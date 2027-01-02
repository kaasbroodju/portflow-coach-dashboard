//! Translated from tests/test_to_review.py, test_colleague_requests.py and test_student_page.py.
//! All names are invented.

use std::collections::{HashMap, HashSet};

use jiff::civil::date;

use super::*;
use crate::{Evaluation, Kind, LEF, Rules, Student};

const TODAY: Date = date(2026, 10, 11);

fn request(id: i64, created_at: &str, skills: &[&str]) -> OpenRequest {
    OpenRequest {
        request_id: id,
        title: "OC & KO 1ste evaluatie".into(),
        student_name: "Noor Smit".into(),
        student: Some(Requester {
            id: 1,
            name: "Lotte Bakker".into(),
            is_behind: false,
        }),
        created_at: created_at.into(),
        skills: skills.iter().map(|code| (*code).into()).collect(),
    }
}

fn lines(requests: Vec<OpenRequest>) -> Vec<RequestLine> {
    let requests = RequestsToMe {
        were_fetched: true,
        unready: Vec::new(),
        requests,
    };
    requests.lines(&LEF, &TimeZone::UTC)
}

fn codes(line: &RequestLine) -> Vec<&str> {
    line.skills.iter().map(|skill| skill.code).collect()
}

#[test]
fn a_request_to_the_user() {
    let line = &lines(vec![request(1, "2026-10-06T09:14:38.478Z", &["KO", "OC"])])[0];
    assert_eq!(line.student_name, "Lotte Bakker");
    assert_eq!(line.title, "OC & KO 1ste evaluatie");
    assert_eq!(codes(line), ["OC", "KO"]);
    assert_eq!(line.waiting(TODAY), "5 dagen geleden");
    let submitted = line.submitted_text();
    assert_eq!(submitted.as_deref(), Some("Ingediend op 6-10-2026"));
    assert_eq!(line.no_skills, None);
}

#[test]
fn the_day_is_that_of_the_user() {
    let requests = RequestsToMe {
        were_fetched: true,
        unready: Vec::new(),
        requests: vec![request(1, "2026-10-06T23:30:00Z", &[])],
    };
    let zone = TimeZone::fixed(jiff::tz::offset(2));
    assert_eq!(
        requests.lines(&LEF, &zone)[0].submitted,
        Some(date(2026, 10, 7))
    );
}

#[test]
fn the_one_that_waits_longest_comes_first() {
    let lines = lines(vec![
        request(1, "2026-10-09T10:00:00Z", &[]),
        request(3, "", &[]),
        request(2, "2026-10-02T10:00:00Z", &[]),
    ]);
    let ids: Vec<_> = lines.iter().filter_map(|line| line.request_id).collect();
    assert_eq!(ids, [2, 1, 3]);
    assert_eq!(
        (lines[2].waiting(TODAY), lines[2].submitted_text()),
        Default::default()
    );
}

#[test]
fn how_long_it_waits() {
    let waiting = |day| {
        let line = &lines(vec![request(1, &format!("2026-10-{day}T10:00:00Z"), &[])])[0];
        line.waiting(TODAY)
    };
    assert_eq!(waiting("11"), "vandaag");
    assert_eq!(waiting("10"), "gisteren");
}

#[test]
fn a_student_who_is_not_in_the_dashboard() {
    let unknown = OpenRequest {
        student: None,
        title: String::new(),
        ..request(1, "", &[])
    };
    let line = &lines(vec![unknown])[0];
    assert_eq!((line.student, &*line.student_name), (None, "Noor Smit"));
    assert_eq!(line.title, "Evaluatieverzoek");
    assert_eq!(line.no_skills, Some(NoSkills::NotInDashboard));
}

#[test]
fn why_there_are_no_skills() {
    let mut behind = request(1, "", &[]);
    behind.student.as_mut().unwrap().is_behind = true;
    let lines = lines(vec![behind, request(2, "", &[])]);
    let reasons: Vec<_> = lines.iter().map(|line| line.no_skills).collect();
    assert_eq!(
        reasons,
        [Some(NoSkills::NotFetched), Some(NoSkills::NoSelfEvaluation)]
    );
}

#[test]
fn a_full_assessment_has_no_separate_skills() {
    let line = &lines(vec![request(1, "", &LEF.map(|skill| skill.code))])[0];
    assert!(line.is_full_assessment && line.skills.is_empty() && line.no_skills.is_none());
}

/// Request 7 is for the user; the others are for a colleague.
fn row(evaluations: &[(&str, &str, i64, &str)]) -> StudentRow {
    let student = Student {
        semester: Some(3),
        start_date: None,
        end_date: None,
        has_access: true,
    };
    let evaluations: Vec<Evaluation> = evaluations
        .iter()
        .map(|(skill, date, request, title)| Evaluation {
            id: 0,
            skill: (*skill).into(),
            kind: Kind::SelfEvaluation,
            level: Some("1".into()),
            date: (*date).into(),
            assessor: None,
            request_id: Some(*request),
            request_title: Some((*title).into()),
            request_status: Some("submitted".into()),
            open_reviewers: if *request == 8 {
                vec!["Ruben de Haan".into()]
            } else {
                Vec::new()
            },
        })
        .collect();
    let to_me = HashSet::from([7]);
    let period = Period {
        start: date(2026, 9, 1),
        end: date(2027, 1, 31),
    };
    let rules = Rules::new(&LEF, period, [], Some(&to_me), None);
    StudentRow {
        id: 1,
        name: "Lotte Bakker".into(),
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
        progress: rules.progress(student, &evaluations),
        custom: HashMap::new(),
    }
}

#[test]
fn what_waits_for_a_colleague() {
    let row = row(&[
        ("OC", "2026-10-01", 7, "Voor mij"),
        ("KO", "2026-10-06", 8, ""),
        ("PL", "2026-10-06", 8, ""),
        ("BD", "2026-09-28", 9, "BD eerste keer"),
    ]);
    let lines = colleague_requests([&row]);
    let shown: Vec<_> = lines
        .iter()
        .map(|line| (line.request_id.unwrap(), codes(line), &*line.with))
        .collect();
    assert_eq!(
        shown,
        [
            (9, vec!["BD"], "bij een collega"),
            (8, vec!["KO", "PL"], "bij Ruben de Haan")
        ]
    );
    assert_eq!(lines[1].waiting(TODAY), "5 dagen geleden");
    assert_eq!(lines[1].title, "Evaluatieverzoek");
}

#[test]
fn what_is_open_for_one_student() {
    let row = row(&[
        ("SW", "2026-10-07", 7, "BD voor mij"),
        ("BD", "2026-10-07", 7, "BD voor mij"),
        ("PL", "2026-10-09", 9, "PL voor een ander"),
    ]);
    let lines = open_requests(&row);
    let shown = lines.iter().map(|line| (codes(line), line.to_me));
    let shown: Vec<_> = shown.collect();
    assert_eq!(shown, [(vec!["BD", "SW"], true), (vec!["PL"], false)]);
}

#[test]
fn a_full_assessment_is_one_line() {
    let evaluations = LEF.map(|skill| (skill.code, "2026-10-01", 11, "Eindassessment"));
    let row = row(&evaluations);
    for lines in [open_requests(&row), colleague_requests([&row])] {
        assert_eq!(lines.len(), 1);
        assert!(lines[0].is_full_assessment && lines[0].skills.is_empty());
        assert_eq!(lines[0].title, "Eindassessment");
    }
}
