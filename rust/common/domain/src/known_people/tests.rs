//! Translated from tests/test_ai_advice.py: `test_names_are_replaced` and `TestRestoreNames`, and
//! from the rules of tests/test_hide_names.py. All names are invented.

use super::*;

fn person(name: &str, is_coach: bool, is_guild_master: bool) -> Roles {
    Roles {
        name: name.into(),
        is_coach,
        is_guild_master,
    }
}

fn people() -> KnownPeople {
    KnownPeople {
        user: Some("Kees de Wit".into()),
        students: vec!["Lotte Bakker".into(), "Daan Visser".into()],
        staff: vec![
            person("Noor Smit", true, false),
            person("Kees de Wit", true, true),
            person("Gerrit Gilde", false, true),
        ],
        others: vec![
            "Noor Smit".into(),
            "Bas".into(),
            "Kees  de wit".into(),
            String::new(),
            "Bas".into(),
        ],
    }
}

fn stands_for<'a>(names: &'a NameReplacements, name: &str) -> Option<&'a str> {
    let mut names = names.iter();
    let (_, stands_for) = names.find(|(known, _)| known == name)?;
    Some(stands_for)
}

#[test]
fn students_have_a_number_and_staff_do_not() {
    let expected = [
        ("Lotte Bakker", "Student 1"),
        ("Daan Visser", "Student 2"),
        ("Bas", "Student 3"),
    ];
    let expected = expected.map(|(name, number)| (name.to_string(), number.to_string()));
    assert_eq!(people().numbers(), expected);
    let mut people = people();
    people.students.push("Noor Smit".into());
    let numbers = people.numbers();
    assert_eq!(stands_for(&numbers, "Noor Smit"), Some("Student 3"));
}

#[test]
fn what_the_ai_reads_has_no_names() {
    let names = people().for_ai("Lotte Bakker");
    for (name, expected) in [
        ("Lotte Bakker", "Student"),
        ("Lotte", "Student"),
        ("Kees de Wit", "de beoordelaar"),
        ("Noor Smit", "Coach 1"),
        ("Gerrit Gilde", "Gildemeester 1"),
        ("Daan Visser", "Medestudent 1"),
        ("Bas", "Medestudent 2"),
    ] {
        assert_eq!(stands_for(&names, name), Some(expected), "{name}");
    }
    let text = "LOTTE bakker en Daan Visser: Noor Smit zag Lotte, Bas en de basis. Kees de Wit.";
    assert_eq!(
        replace_names(text, &names),
        "Student en Medestudent 1: Coach 1 zag Student, Medestudent 2 en de basis. de beoordelaar."
    );
}

#[test]
fn the_names_come_back() {
    let names = people().for_ai("Lotte Bakker");
    let text = "Student plant goed; coach 1 bevestigt dit. De student groeit. Studenten ook.";
    assert_eq!(
        restore_names(text, &names),
        "Lotte Bakker plant goed; Noor Smit bevestigt dit. De student groeit. Studenten ook."
    );
    assert_eq!(restore_names("Medestudent 1", &names), "Daan Visser");
    assert_eq!(restore_names("Coach 12", &names), "Coach 12");
}

#[test]
fn letters_that_are_longer_in_lower_case() {
    let names = vec![("İpek Çelik".to_string(), "Student".to_string())];
    assert_eq!(replace_names("(İPEK ÇELIK) é", &names), "(Student) é");
}
