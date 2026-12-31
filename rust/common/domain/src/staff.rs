//! Coaches and guild masters: one person with one or both roles (specs 006, 007 and 019).

use std::collections::HashSet;

use crate::management::Count;
use crate::{Guild, OverviewStore, Period, Skill, StoreError, normalize_name};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Coach,
    GuildMaster,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StaffMember {
    pub id: i64,
    pub first_name: String,
    /// With "van der".
    pub last_name: String,
    /// As in Portflow.
    pub name: String,
    pub is_coach: bool,
    pub is_guild_master: bool,
    pub is_user: bool,
    /// Their evaluations do not count (spec 019, F12).
    pub is_excluded: bool,
    /// By code.
    pub guilds: Vec<Guild>,
    /// The names of the students they coach.
    pub coached: Vec<String>,
    /// The names of the students they are guild master of.
    pub mastered: Vec<String>,
    /// How many of their evaluations count.
    pub evaluations: usize,
}

impl StaffMember {
    pub fn has(&self, role: Role) -> bool {
        match role {
            Role::Coach => self.is_coach,
            Role::GuildMaster => self.is_guild_master,
        }
    }

    pub fn students(&self, role: Role) -> &[String] {
        match role {
            Role::Coach => &self.coached,
            Role::GuildMaster => &self.mastered,
        }
    }
}

/// Someone who assessed a student, from the fetched evaluations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assessor {
    pub name: String,
    pub total: usize,
    pub product: usize,
    /// Of the social and personal skills.
    pub coach: usize,
    /// The date of the last evaluation, as stored.
    pub last: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Staff {
    /// By name.
    pub members: Vec<StaffMember>,
    pub assessors: Vec<Assessor>,
    /// By code.
    pub guilds: Vec<Guild>,
    pub without_coach: usize,
}

/// What the user fills in about a person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemberDetails {
    pub first_name: String,
    pub last_name: String,
    /// None leaves them as they are.
    pub guilds: Option<Vec<i64>>,
    pub is_excluded: bool,
}

impl MemberDetails {
    pub fn name(&self) -> String {
        one_line(&format!("{} {}", self.first_name, self.last_name))
    }
}

impl Staff {
    pub fn with(&self, role: Role) -> impl Iterator<Item = &StaffMember> {
        self.members.iter().filter(move |member| member.has(role))
    }

    fn by_name(&self, name: &str) -> Option<&StaffMember> {
        let name = normalize_name(name);
        let mut members = self.members.iter();
        members.find(|member| normalize_name(&member.name) == name)
    }

    /// Spec 006, F5: whoever assessed the skills of this role most comes first. With whether they
    /// have the role.
    pub fn candidates(&self, role: Role) -> Vec<(&Assessor, bool)> {
        let mut assessors: Vec<&Assessor> = self.assessors.iter().collect();
        assessors.sort_by_cached_key(|assessor| {
            let of_role = match role {
                Role::Coach => assessor.coach,
                Role::GuildMaster => assessor.product,
            };
            let most_first = (usize::MAX - of_role, usize::MAX - assessor.total);
            (most_first, assessor.name.to_lowercase())
        });
        let has_role = |assessor: &Assessor| {
            self.by_name(&assessor.name)
                .is_some_and(|member| member.has(role))
        };
        assessors
            .into_iter()
            .map(|assessor| (assessor, has_role(assessor)))
            .collect()
    }

    /// Spec 006, F6: no evaluation was found with this name.
    pub fn is_unknown(&self, name: &str) -> bool {
        let name = normalize_name(name);
        let mut assessors = self.assessors.iter();
        !assessors.any(|assessor| normalize_name(&assessor.name) == name)
    }

    /// Spec 006, F7 and F20. The error is for the user.
    pub fn check(&self, id: i64, filled_in: &MemberDetails) -> Result<MemberDetails, String> {
        let details = MemberDetails {
            first_name: one_line(&filled_in.first_name),
            last_name: one_line(&filled_in.last_name),
            ..filled_in.clone()
        };
        if details.first_name.is_empty() {
            return Err("Vul een voornaam in.".into());
        }
        match self.by_name(&details.name()) {
            Some(other) if other.id != id => Err(format!(
                "Er staat al iemand met de naam {} in de lijst.",
                other.name
            )),
            _ => Ok(details),
        }
    }

    /// Spec 027, F3.
    pub fn counts(&self, role: Role) -> [Count; 3] {
        let people = self.with(role).count();
        let evaluations = self.with(role).map(|member| member.evaluations).sum();
        let evaluations = Count::new(evaluations, "evaluatie telt mee", "evaluaties tellen mee");
        match role {
            Role::Coach => [
                Count::new(people, "coach", "coaches"),
                evaluations,
                Count::attention(
                    self.without_coach,
                    "student zonder coach",
                    "studenten zonder coach",
                ),
            ],
            Role::GuildMaster => {
                let masters = self.with(role).flat_map(|member| &member.guilds);
                let used: HashSet<i64> = masters.map(|guild| guild.id).collect();
                let free = self.guilds.iter().filter(|guild| !used.contains(&guild.id));
                [
                    Count::new(people, "gildemeester", "gildemeesters"),
                    evaluations,
                    Count::attention(
                        free.count(),
                        "gilde zonder gildemeester",
                        "gildes zonder gildemeester",
                    ),
                ]
            }
        }
    }
}

/// Spec 006, F6: one name per line, each name once.
pub fn names_from_lines(text: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let names = text.lines().map(one_line);
    names
        .filter(|name| !name.is_empty() && seen.insert(normalize_name(name)))
        .collect()
}

fn one_line(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ")
}

pub trait StaffStore: OverviewStore {
    fn staff(&self, skills: &[Skill], period: Period) -> Result<Staff, StoreError>;
    /// Gives these people the role; whoever is not there yet is added. Their evaluations count
    /// (again). How many got the role.
    fn add_staff(&self, names: &[String], role: Role) -> Result<usize, StoreError>;
    /// The guild masters of Open-ICT with their guild, and the guilds that are missing (spec 006,
    /// F11). How many got the role.
    fn add_open_ict_guild_masters(&self) -> Result<usize, StoreError>;
    fn save_member(&self, id: i64, details: &MemberDetails) -> Result<(), StoreError>;
    /// Students lose this person in this role. Someone without a role goes, and their evaluations
    /// no longer count, unless it is the user (spec 006, F8; spec 019, F13).
    fn remove_role(&self, id: i64, role: Role) -> Result<(), StoreError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assessor(name: &str, product: usize, coach: usize) -> Assessor {
        Assessor {
            name: name.into(),
            total: product + coach,
            product,
            coach,
            last: "2026-10-01".into(),
        }
    }

    fn staff() -> Staff {
        let guild = |id, code: &str| Guild {
            id,
            code: code.into(),
            name: String::new(),
            colour: String::new(),
        };
        let gilde = StaffMember {
            id: 1,
            name: "A. Gilde".into(),
            is_guild_master: true,
            guilds: vec![guild(1, "FE")],
            evaluations: 5,
            ..StaffMember::default()
        };
        let coach = StaffMember {
            id: 2,
            name: "B. Coach".into(),
            is_coach: true,
            evaluations: 1,
            ..StaffMember::default()
        };
        Staff {
            members: vec![gilde, coach],
            assessors: vec![assessor("B. Coach", 0, 7), assessor("A.  gilde", 5, 0)],
            guilds: vec![guild(1, "FE"), guild(2, "UX")],
            without_coach: 1,
        }
    }

    #[test]
    fn candidates_are_sorted_per_role() {
        let staff = staff();
        let names = |role| {
            let candidates = staff.candidates(role).into_iter();
            let candidates = candidates.map(|(assessor, has)| (assessor.name.as_str(), has));
            candidates.collect::<Vec<_>>()
        };
        assert_eq!(
            names(Role::GuildMaster),
            [("A.  gilde", true), ("B. Coach", false)]
        );
        assert_eq!(
            names(Role::Coach),
            [("B. Coach", true), ("A.  gilde", false)]
        );
        assert!(!staff.is_unknown("a. gilde"));
        assert!(staff.is_unknown("A Gilde"));
    }

    #[test]
    fn counts_per_page() {
        let shown = |role| {
            staff()
                .counts(role)
                .map(|count| (count.value, count.label, count.needs_attention))
        };
        assert_eq!(
            shown(Role::Coach),
            [
                (1, "coach", false),
                (1, "evaluatie telt mee", false),
                (1, "student zonder coach", true)
            ]
        );
        assert_eq!(
            shown(Role::GuildMaster),
            [
                (1, "gildemeester", false),
                (5, "evaluaties tellen mee", false),
                (1, "gilde zonder gildemeester", true)
            ]
        );
    }

    #[test]
    fn checks_a_name() {
        let details = |first: &str, last: &str| MemberDetails {
            first_name: first.into(),
            last_name: last.into(),
            guilds: None,
            is_excluded: false,
        };
        let check = |first, last| staff().check(1, &details(first, last));
        assert_eq!(check(" ", "X").unwrap_err(), "Vul een voornaam in.");
        assert_eq!(
            check("b.", "coach").unwrap_err(),
            "Er staat al iemand met de naam B. Coach in de lijst."
        );
        assert_eq!(check("A.", " Gilde ").unwrap().name(), "A. Gilde");
        assert_eq!(check("Balsam", "").unwrap().name(), "Balsam");
    }

    #[test]
    fn a_name_per_line_and_each_name_once() {
        let names = names_from_lines("A. Gilde\r\na. gilde \n\n  Rosa  van Ree");
        assert_eq!(names, ["A. Gilde", "Rosa van Ree"]);
    }
}
