//! Skills: codes, order, names in Portflow and categories (docs/vaardigheden-openict.md).
//!
//! The rules get the list of skills passed in, because graduating students have other ones.

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// The LEF category, which decides who assesses the skill and the colour of its column.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Category {
    /// Assessed by the guild master.
    Product,
    Social,
    Personal,
}

impl Category {
    /// Who assesses the skill.
    pub fn assessor(self) -> &'static str {
        match self {
            Self::Product => "gildemeester",
            Self::Social | Self::Personal => "coach",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Skill {
    pub code: &'static str,
    pub name: &'static str,
    pub category: Category,
}

const fn skill(code: &'static str, name: &'static str, category: Category) -> Skill {
    Skill {
        code,
        name,
        category,
    }
}

/// The ten skills of LEF, in their fixed order.
pub const LEF: [Skill; 10] = [
    skill("OC", "Overzicht creëren", Category::Product),
    skill("KO", "Kritisch oordelen", Category::Product),
    skill("JKO", "Juiste kennis ontwikkelen", Category::Product),
    skill("KPM", "Kwalitatief product maken", Category::Product),
    skill("PL", "Plannen", Category::Social),
    skill("BD", "Boodschap delen", Category::Social),
    skill("SW", "Samenwerken", Category::Social),
    skill("FO", "Flexibel opstellen", Category::Personal),
    skill("PH", "Pro-actief handelen", Category::Personal),
    skill("RE", "Reflecteren", Category::Personal),
];

/// To compare names of goals. Portflow spells the skills in several ways ("Kritisch Oordelen",
/// "Overzicht Creëeren", "Proactief Handelen"), so this ignores capitals, accents, hyphens, spaces
/// and doubled letters (spec 005, F14).
fn goal_key(name: &str) -> String {
    let mut key: Vec<char> = name
        .to_lowercase()
        .nfd()
        .filter(|letter| letter.is_alphanumeric() && !is_combining_mark(*letter))
        .collect();
    key.dedup();
    key.into_iter().collect()
}

/// The skill of a Portflow goal, or None for any other goal. The start of the name is enough, as
/// whole words: "Boodschap delen (HCAI) - semester 1" is BD.
pub fn skill_of_goal<'a>(skills: &'a [Skill], goal: &str) -> Option<&'a Skill> {
    let goal: String = goal.nfc().collect();
    let is_word = |letter: char| letter.is_alphanumeric() || is_combining_mark(letter);
    let word_ends = goal
        .char_indices()
        .filter(|(_, letter)| !is_word(*letter))
        .map(|(end, _)| end)
        .chain([goal.len()]);
    word_ends
        .map(|end| goal_key(&goal[..end]))
        .find_map(|start| {
            let mut skills = skills.iter();
            skills.find(|skill| goal_key(skill.name) == start)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(goal: &str) -> Option<&'static str> {
        skill_of_goal(&LEF, goal).map(|skill| skill.code)
    }

    #[test]
    fn the_order_is_fixed() {
        let codes = LEF.map(|skill| skill.code);
        assert_eq!(
            codes,
            ["OC", "KO", "JKO", "KPM", "PL", "BD", "SW", "FO", "PH", "RE"]
        );
    }

    #[test]
    fn goals_in_the_spellings_of_portflow() {
        for (goal, expected) in [
            ("Overzicht creëren", "OC"),
            ("Overzicht Creëeren", "OC"),
            ("Overzicht Cre\u{65}\u{308}ren", "OC"),
            ("  overzicht   creëren ", "OC"),
            ("Pro-actief Handelen", "PH"),
            ("Proactief Handelen", "PH"),
            ("Kritisch Oordelen", "KO"),
            ("Juiste Kennis Ontwikkelen", "JKO"),
            ("Flexibel Opstellen", "FO"),
            ("Kwalitatief Product Maken", "KPM"),
        ] {
            assert_eq!(code(goal), Some(expected), "{goal:?}");
        }
    }

    #[test]
    fn every_skill_and_no_other_goals() {
        for skill in LEF {
            assert_eq!(code(skill.name), Some(skill.code));
        }
        for goal in [
            "Onderzoeken - Kritisch denken",
            "Beroepstaak - Software Realiseren",
            "Sprint Reflectie",
            "OC",
            "",
            "Boodschap delenX",
            "Plannenmaker",
            "Reflecterend schrijven",
        ] {
            assert_eq!(code(goal), None, "{goal}");
        }
    }

    #[test]
    fn the_start_of_the_name_is_enough() {
        for (goal, expected) in [
            ("Boodschap delen (HCAI) - semester 1", "BD"),
            ("Boodschap Delen(HCAI)", "BD"),
            ("Plannen - semester 2", "PL"),
            ("Overzicht Creëeren (HCAI) – semester 1", "OC"),
            ("Pro-actief handelen: HCAI", "PH"),
            ("Kwalitatief product maken HCAI s1", "KPM"),
            ("Samenwerken met andere functies en afdelingen", "SW"),
        ] {
            assert_eq!(code(goal), Some(expected), "{goal}");
        }
    }
}
