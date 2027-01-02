//! Translated from tests/test_ai_advice.py: `TestMaterial`. All names are invented.

use super::*;
use crate::testing::{FakeContents, reading};

fn material(reads_images: bool) -> Material {
    let collecting = Collecting {
        contents: &FakeContents::new(),
        student: 1,
        reads_images,
    };
    let step = |_, _| Ok::<(), ()>(());
    collecting.material(reading(), Vec::new(), step).unwrap()
}

fn texts(material: &Material, place: usize) -> Vec<&str> {
    let parts = material.contents[place].parts.iter();
    let texts = parts.map(|part| match part {
        ContentPart::Text(text) => &**text,
        ContentPart::Image(name) => name,
    });
    texts.collect()
}

#[test]
fn the_text_and_every_file_of_the_evidence() {
    let material = material(true);
    let names: Vec<&str> = material.contents.iter().map(|one| &*one.name).collect();
    assert_eq!(
        names,
        ["Sprintplanning", "Retro"],
        "once, also for two skills"
    );
    let expected = [
        "Dit bewijsstuk heeft 3 bestanden: plan.docx, bord.png, demo.mp4.",
        "[tekst van het bewijsstuk]\nMijn uitleg",
        "[bestand plan.docx]\nPlanning sprint 3",
        "bord.png",
        "[bestand demo.mp4: inhoud niet gelezen]",
        "[link naar https://voorbeeld.nl]",
    ];
    assert_eq!(texts(&material, 0), expected);
    assert_eq!(material.images[0].name, "Sprintplanning – bord.png");
    assert_eq!(material.images[0].data, b"beeld");
    // The last one cannot be opened.
    let expected = ["Sprintplanning – demo.mp4", "Oud verslag"];
    assert_eq!(material.names_only, expected);
}

#[test]
fn no_images_for_a_model_that_cannot_read_them() {
    let material = material(false);
    assert!(material.images.is_empty());
    assert!(
        material
            .names_only
            .contains(&"Sprintplanning – bord.png".into())
    );
}

#[test]
fn can_stop_in_between() {
    let collecting = Collecting {
        contents: &FakeContents::new(),
        student: 1,
        reads_images: true,
    };
    let mut steps = Vec::new();
    let stopped = collecting.material(reading(), Vec::new(), |place, total| {
        steps.push((place, total));
        if place == 2 { Err("gestopt") } else { Ok(()) }
    });
    assert_eq!(stopped, Err("gestopt"));
    assert_eq!(steps, [(1, 3), (2, 3)]);
}

#[test]
fn evidence_for_a_question() {
    let contents = FakeContents::new();
    let text = evidence_text(&contents, 1, 501);
    assert_eq!(
        text.as_deref(),
        Some("Mijn uitleg\n\n[bestand plan.docx]\nPlanning sprint 3")
    );
    assert_eq!(evidence_text(&contents, 1, 502), None, "nothing in it");
    assert_eq!(evidence_text(&contents, 1, 503), None, "not to be opened");
}
