//! Translated from tests/test_ai_advice.py: `TestOverview` and `TestChoiceAndPrompts`, and
//! tests/test_earlier_evaluations.py: `TestInstruction` and `TestExtendOwnInstruction`, as far as
//! they are about the instruction.

use super::*;
use crate::LEF;
use crate::ai::testing::Kept;

#[test]
fn the_standard_one_has_five_chapters_and_no_level() {
    let places = (1..=5).map(|number| STANDARD.find(&format!("{number}. ")).unwrap());
    assert!(places.is_sorted());
    for part in [
        "Geef geen niveau-indicatie",
        "Noem geen LEF-niveaus",
        "wat de student heeft gedaan",
        "argumentatielijn",
        "op de bewijsstukken die de student noemt",
        "4. Samenhang:",
        "Waar ontbreekt die steun",
        "5. Eerder gebruikt bewijs:",
        "mogelijk dezelfde situatie",
        "Hergebruik is op zich geen probleem",
        "Geen eerder gebruikt bewijs gevonden.",
        "verzin niets",
    ] {
        assert!(STANDARD.contains(part), "{part}");
    }
    assert!(!STANDARD.contains("hij of zij"));
}

#[test]
fn an_own_instruction_stays_until_it_is_reset() {
    let settings = Kept::default();
    assert_eq!(instruction(&settings), STANDARD);
    save_instruction(&settings, " Mijn eigen opdracht. ").unwrap();
    assert_eq!(instruction(&settings), "Mijn eigen opdracht.");
    reset_instruction(&settings).unwrap();
    assert_eq!(instruction(&settings), STANDARD);
}

#[test]
fn saving_the_standard_one_does_not_make_it_an_own_one() {
    let settings = Kept::default();
    save_instruction(&settings, &STANDARD.replace('\n', "\r\n")).unwrap();
    assert_eq!(settings.setting(OWN).as_deref(), Some(""));
}

#[test]
fn an_addition_belongs_to_a_skill() {
    let settings = Kept::default();
    save_addition(&settings, &LEF[4], " Let op afstemming. ").unwrap();
    save_addition(&settings, &LEF[5], "  ").unwrap();
    let expected = [("PL", "Let op afstemming.".to_string())];
    assert_eq!(additions(&settings, &LEF), expected);
}

#[test]
fn recognizes_the_one_that_asked_for_a_level() {
    let own = format!(
        "{}\r\n\r\nStijlregels:\r\n- kort",
        STANDARD_040.replace(' ', "  ")
    );
    assert!(asks_for_a_level(&own));
    assert!(!asks_for_a_level("Mijn eigen opdracht."));
    assert!(!asks_for_a_level(STANDARD));
}

#[test]
fn the_one_of_spec_067_gets_the_fifth_chapter() {
    let own = format!("{STANDARD_067}\n\nStijlregels:\n- Schrijf kort.");
    let expected = format!("{STANDARD}\n\nStijlregels:\n- Schrijf kort.");
    assert_eq!(extended_instruction(&own), Some(expected));
    assert_eq!(extended_instruction(STANDARD_067), Some(String::new()));
    assert_eq!(extended_instruction("Mijn eigen opdracht."), None);
    assert_eq!(extended_instruction(STANDARD), None);
}
