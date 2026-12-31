//! Translated from tests/test_ai_advice.py: `TestWaitAndProgress` and `TestDurationAndQuestions`.

use std::time::Duration;

use super::*;

/// 1000 seconds after the start.
fn progress(skills: usize, phase: impl Fn(Instant) -> AiPhase) -> AiProgress {
    let started = Instant::now();
    let now = started + Duration::from_secs(1000);
    let work = AiWork {
        started,
        skills,
        wait_minutes: 15,
        note: None,
        phase: phase(now),
        names: vec![("Lotte Bakker".into(), "Student".into())],
    };
    work.progress(now)
}

fn reading(seconds: u64) -> AiProgress {
    progress(2, |now| AiPhase::Reading {
        since: now - Duration::from_secs(seconds),
    })
}

fn writing(skills: usize, text: &str, silent: u64) -> AiProgress {
    progress(skills, |now| AiPhase::Writing {
        text: text.into(),
        last_word: now - Duration::from_secs(silent),
    })
}

#[test]
fn every_phase_is_further_than_the_one_before() {
    let collecting = progress(2, |_| AiPhase::Collecting {
        step: "Bewijsstukken lezen (3 van 19)".into(),
        done: 3,
        total: 19,
    });
    assert_eq!(collecting.label, "Materiaal verzamelen");
    assert_eq!(collecting.detail, "Bewijsstukken lezen (3 van 19)");
    assert_eq!(collecting.total, "16 min 40 s");
    let (early, late) = (reading(10), reading(190));
    assert_eq!(
        early.detail,
        "bezig sinds 10 s; het dashboard wacht hoogstens 15 min op een teken van leven"
    );
    let writing = writing(2, "x", 0);
    let percents = [&collecting, &early, &late, &writing].map(|progress| progress.percent);
    assert!(percents.is_sorted_by(|a, b| a < b), "{percents:?}");
    assert!(late.percent <= 40);
}

#[test]
fn shows_what_the_model_writes() {
    let json = r###"{"vaardigheden":[{"code":"PL","tekst":"## Gedaan\nStudent \"plant\" voor"###;
    let shown = writing(2, json, 5);
    assert_eq!(shown.label, "Overzicht schrijven");
    assert!(
        shown
            .detail
            .ends_with("tekens geschreven, laatste woord 5 s geleden")
    );
    assert_eq!(shown.preview, "PL: ## Gedaan\nLotte Bakker \"plant\" voor");
    let json = r#"{"vaardigheden":[{"code":"PL","tekst":"Een"},{"code":"BD","tekst":"Tw\u00e9\"#;
    assert_eq!(writing(2, json, 0).preview, "PL: Een\nBD: Twé");
}

#[test]
fn a_long_answer_shows_its_end() {
    let answer = "woord ".repeat(2000);
    let shown = writing(0, &answer, 0);
    assert_eq!((shown.label, shown.percent), ("Antwoord schrijven", 98));
    assert_eq!(
        shown.detail,
        "ongeveer 12.000 tekens geschreven, schrijft nu"
    );
    assert!(shown.preview.starts_with("…woord woord"));
    assert!(shown.preview.chars().count() <= PREVIEW_LETTERS + 1);
    let lines = (1..=9)
        .map(|number| format!("regel {number}\n"))
        .collect::<String>();
    assert!(writing(0, &lines, 0).preview.starts_with("regel 4"));
}

#[test]
fn durations() {
    assert_eq!(
        [45, 72, 60].map(duration),
        ["45 s", "1 min 12 s", "1 min 0 s"]
    );
}
