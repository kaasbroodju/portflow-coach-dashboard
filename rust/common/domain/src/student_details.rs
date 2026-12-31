//! Changing one student: in the form and in the student list (specs 011, 016, 017, 021, 022, 025).

use jiff::civil::Date;

use crate::period::typed_day;
use crate::{Choice, Guild, OverviewStore, Person, Squad, StoreError, name_key};

/// What the user fills in about a student.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StudentDetails {
    pub name: String,
    pub number: Option<String>,
    pub semester: Option<u8>,
    /// Their own start and end of the semester period (spec 083).
    pub start: Option<Date>,
    pub end: Option<Date>,
    pub squad: Option<i64>,
    pub track: Option<i64>,
    pub squad_role: Option<i64>,
    pub tribe: Option<i64>,
    pub coach: Option<i64>,
    /// Each guild with its guild master.
    pub guilds: Vec<(i64, Option<i64>)>,
}

/// What is shown about a student, but not changed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StudentExtras {
    pub notes: String,
    pub is_hidden: bool,
    /// Such as "Gekoppeld".
    pub link: String,
    pub portfolios: Vec<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KnownStudent {
    pub id: i64,
    pub name: String,
    pub number: Option<String>,
}

/// What there is to choose from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StudentChoices {
    /// The number and the Osiris code.
    pub semesters: Vec<(u8, String)>,
    pub squads: Vec<Squad>,
    pub tracks: Vec<Choice>,
    pub squad_roles: Vec<Choice>,
    pub tribes: Vec<Choice>,
    pub guilds: Vec<Guild>,
    /// Also whoever is no longer a coach, but still is one of a student.
    pub coaches: Vec<Person>,
    pub guild_masters: Vec<Person>,
    pub students: Vec<KnownStudent>,
}

/// One change in the student list. None empties the field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StudentField {
    Semester(Option<u8>),
    Squad(Option<i64>),
    Track(Option<i64>),
    SquadRole(Option<i64>),
    Tribe(Option<i64>),
    Coach(Option<i64>),
    /// Takes the place of the guild that the student had. Only with one guild or none.
    Guild(Option<i64>),
    GuildMaster {
        guild: i64,
        master: Option<i64>,
    },
}

/// The track that follows from the semester when none was chosen: its code (spec 025, F1).
pub fn track_of_semester(semester: u8) -> Option<&'static str> {
    match semester {
        3 | 4 => Some("Open projecten"),
        8 => Some("Afstuderen"),
        _ => None,
    }
}

impl StudentChoices {
    /// The dates are as the user typed them. The error is for them to read (spec 011, F5).
    pub fn check(
        &self,
        id: Option<i64>,
        details: &StudentDetails,
        start: &str,
        end: &str,
    ) -> Result<StudentDetails, String> {
        let one_line = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
        let name = one_line(&details.name);
        if name.is_empty() {
            return Err("Vul een naam in.".into());
        }
        let day = |text: &str, which: &str| match text.trim() {
            "" => Ok(None),
            text => typed_day(text).map(Some).ok_or_else(|| {
                format!(
                    "Vul een geldige {which} in, bijvoorbeeld 01-09-2026, of laat het veld leeg."
                )
            }),
        };
        let (start, end) = (day(start, "startdatum")?, day(end, "einddatum")?);
        if start.zip(end).is_some_and(|(start, end)| end < start) {
            return Err("De einddatum ligt voor de startdatum. Pas een van de twee aan.".into());
        }
        for (place, (guild, _)) in details.guilds.iter().enumerate() {
            if details.guilds[..place]
                .iter()
                .any(|(other, _)| other == guild)
            {
                let mut guilds = self.guilds.iter();
                let code = guilds
                    .find(|known| known.id == *guild)
                    .map_or("Een gilde", |known| &known.code);
                return Err(format!("{code} staat er twee keer in."));
            }
        }
        let number = details.number.as_deref().map(one_line);
        let number = number.filter(|number| !number.is_empty());
        // Only for a new student: spec 017, F3.
        if id.is_none() && number.is_some() {
            let mut students = self.students.iter();
            if let Some(owner) = students.find(|student| student.number == number) {
                return Err(format!("Dit studentnummer hoort al bij {}.", owner.name));
            }
        }
        Ok(StudentDetails {
            name,
            number,
            start,
            end,
            ..details.clone()
        })
    }

    /// Spec 017, F3.
    pub fn same_name(&self, name: &str) -> Option<&KnownStudent> {
        let key = name_key(name);
        let mut students = self.students.iter();
        students.find(|student| name_key(&student.name) == key)
    }
}

pub trait StudentDetailsStore: OverviewStore {
    fn student_choices(&self) -> Result<StudentChoices, StoreError>;
    /// None when there is no such student (any more).
    fn student_details(
        &self,
        id: i64,
    ) -> Result<Option<(StudentDetails, StudentExtras)>, StoreError>;
    /// Adds a student when there is no id. Returns the id.
    fn save_student(&self, id: Option<i64>, details: &StudentDetails) -> Result<i64, StoreError>;
    fn set_field(&self, student: i64, field: StudentField) -> Result<(), StoreError>;
    /// The user becomes the coach of a student without one (spec 021, F1).
    fn make_user_coach(&self, student: i64) -> Result<(), StoreError>;
    /// The user becomes guild master in these guilds, where the student has none. A guild that
    /// the student is not in yet is added (spec 021, F2).
    fn make_user_guild_master(&self, student: i64, guilds: &[i64]) -> Result<(), StoreError>;
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn choices() -> StudentChoices {
        StudentChoices {
            guilds: vec![Guild {
                id: 1,
                code: "FE".into(),
                name: "Front-end gilde".into(),
                colour: String::new(),
            }],
            students: vec![KnownStudent {
                id: 7,
                name: "Eva Kok".into(),
                number: Some("123".into()),
            }],
            ..StudentChoices::default()
        }
    }

    fn named(name: &str) -> StudentDetails {
        StudentDetails {
            name: name.into(),
            ..StudentDetails::default()
        }
    }

    #[test]
    fn cleans_the_texts_and_reads_the_dates() {
        let details = StudentDetails {
            number: Some("  ".into()),
            semester: Some(3),
            ..named(" Sem   Bakker ")
        };
        let checked = choices().check(None, &details, "02-02-2026", "2027-01-31");
        let checked = checked.unwrap();
        assert_eq!((&*checked.name, &checked.number), ("Sem Bakker", &None));
        assert_eq!(checked.semester, Some(3));
        assert_eq!(checked.start, Some(date(2026, 2, 2)));
        assert_eq!(checked.end, Some(date(2027, 1, 31)));
    }

    #[test]
    fn explains_what_is_wrong() {
        let error = |details: &StudentDetails, start, end| {
            choices().check(None, details, start, end).unwrap_err()
        };
        assert_eq!(error(&named(" "), "", ""), "Vul een naam in.");
        assert!(error(&named("A"), "31-02-2026", "").contains("startdatum"));
        assert!(error(&named("A"), "", "morgen").contains("geldige einddatum"));
        assert_eq!(
            error(&named("A"), "01-02-2027", "31-01-2027"),
            "De einddatum ligt voor de startdatum. Pas een van de twee aan."
        );
        let twice = StudentDetails {
            guilds: vec![(1, None), (1, Some(4))],
            ..named("A")
        };
        assert_eq!(error(&twice, "", ""), "FE staat er twee keer in.");
        let numbered = StudentDetails {
            number: Some("123".into()),
            ..named("A")
        };
        assert_eq!(
            error(&numbered, "", ""),
            "Dit studentnummer hoort al bij Eva Kok."
        );
        assert!(choices().check(Some(7), &numbered, "", "").is_ok());
    }

    #[test]
    fn finds_the_same_name() {
        assert_eq!(choices().same_name("éva  KOK").unwrap().id, 7);
        assert!(choices().same_name("Eva Kokk").is_none());
    }
}
