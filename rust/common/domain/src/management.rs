//! The lists that the user manages: semesters, guilds and squads (specs 009, 012, 018 and 027).

mod presets;
#[cfg(test)]
mod tests;

use std::collections::HashSet;

use crate::StoreError;
use crate::names::initials;

pub use presets::{GuildMasterPreset, open_ict, open_ict_guild_masters};

pub const DEFAULT_GUILD_COLOUR: &str = "#909DB9";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ListKind {
    Semesters,
    Guilds,
    Squads,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Semester {
    /// 1 to 8.
    pub number: i64,
    pub osiris_code: String,
    /// "4 op 2, 6 op 1"
    pub min_level: String,
    pub kpm_level: String,
    /// "Probleemgericht"
    pub mastery: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Propaedeutic,
    Main,
    Graduation,
}

impl Phase {
    pub fn name(self) -> &'static str {
        match self {
            Self::Propaedeutic => "Propedeuse",
            Self::Main => "Hoofdfase",
            Self::Graduation => "Afstudeerfase",
        }
    }
}

impl Semester {
    /// Spec 009, F9.
    pub fn phase(&self) -> Phase {
        match self.number {
            ..=2 => Phase::Propaedeutic,
            3..=7 => Phase::Main,
            _ => Phase::Graduation,
        }
    }
}

/// A guild with everything the user fills in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuildDetails {
    /// Two or three capitals.
    pub code: String,
    pub name: String,
    /// "Front-end developer"
    pub role_name: String,
    /// Of the role.
    pub description: String,
    /// "#909DB9"
    pub colour: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SquadDetails {
    /// Two digits.
    pub number: Option<String>,
    pub name: String,
    pub client: String,
    /// What the overviews show: "Condor - Gamified learning (02)".
    pub display_name: String,
}

impl SquadDetails {
    /// "02 Gamified Learning"
    pub fn full_name(&self) -> String {
        match &self.number {
            Some(number) => format!("{number} {}", self.name),
            None => self.name.clone(),
        }
    }

    /// Two letters: "Gamified Learning" is GL, and one word gives its first two.
    pub fn initials(&self) -> String {
        let letters = initials(&self.name);
        if letters.chars().count() >= 2 {
            return letters;
        }
        let letters = self.name.chars().filter(|letter| letter.is_alphanumeric());
        letters.take(2).flat_map(char::to_uppercase).collect()
    }
}

/// "Opdrachtgever - Projectnaam (NN)" (spec 012, F11).
pub fn default_display_name(number: &str, name: &str, client: &str) -> String {
    let (number, name, client) = (number.trim(), one_line(name), one_line(client));
    let text = if client.is_empty() {
        name
    } else {
        format!("{client} - {name}")
    };
    with_number(text, &two_digits(number))
}

fn with_number(text: String, number: &str) -> String {
    if number.is_empty() {
        text
    } else {
        format!("{text} ({number})")
    }
}

/// "2" is "02"; nothing stays nothing.
fn two_digits(number: &str) -> String {
    if number.is_empty() {
        String::new()
    } else {
        format!("{number:0>2}")
    }
}

/// One item of a list, as the user fills it in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ListItem {
    Semester(Semester),
    Guild(GuildDetails),
    Squad(SquadDetails),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stored<T> {
    pub id: i64,
    pub item: T,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedStudent {
    pub name: String,
    pub semester: Option<i64>,
    pub squad: Option<i64>,
    pub guilds: Vec<i64>,
}

/// A number at the top of a page (spec 027).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Count {
    pub value: usize,
    pub label: &'static str,
    /// The user may want to do something about it.
    pub needs_attention: bool,
    /// "waarvan 3 actief"
    pub active: Option<usize>,
}

impl Count {
    pub(crate) fn new(value: usize, one: &'static str, many: &'static str) -> Self {
        Self {
            value,
            label: if value == 1 { one } else { many },
            needs_attention: false,
            active: None,
        }
    }

    fn missing(value: usize, label: &'static str) -> Self {
        Self::attention(value, label, label)
    }

    pub(crate) fn attention(value: usize, one: &'static str, many: &'static str) -> Self {
        Self {
            needs_attention: value > 0,
            ..Self::new(value, one, many)
        }
    }
}

/// The lists and who is in them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lists {
    /// By name, also the hidden ones.
    pub students: Vec<ListedStudent>,
    /// By number.
    pub semesters: Vec<Stored<Semester>>,
    /// By code.
    pub guilds: Vec<Stored<GuildDetails>>,
    /// By number, and after them by name the ones without a number.
    pub squads: Vec<Stored<SquadDetails>>,
    /// The guild masters by name, each with a guild.
    pub guild_masters: Vec<(String, i64)>,
    /// The squad of every note about a squad.
    pub squad_notes: Vec<i64>,
}

impl Lists {
    pub fn in_semester(&self, number: i64) -> Vec<&ListedStudent> {
        self.students_who(|student| student.semester == Some(number))
    }

    pub fn in_guild(&self, guild: i64) -> Vec<&ListedStudent> {
        self.students_who(|student| student.guilds.contains(&guild))
    }

    /// Without a squad when it is None.
    pub fn in_squad(&self, squad: Option<i64>) -> Vec<&ListedStudent> {
        self.students_who(|student| student.squad == squad)
    }

    fn students_who(&self, is_in: impl Fn(&ListedStudent) -> bool) -> Vec<&ListedStudent> {
        self.students
            .iter()
            .filter(|student| is_in(student))
            .collect()
    }

    pub fn masters_of(&self, guild: i64) -> Vec<&str> {
        let masters = self.guild_masters.iter();
        masters
            .filter(|(_, of)| *of == guild)
            .map(|(name, _)| name.as_str())
            .collect()
    }

    pub fn is_empty(&self, kind: ListKind) -> bool {
        match kind {
            ListKind::Semesters => self.semesters.is_empty(),
            ListKind::Guilds => self.guilds.is_empty(),
            ListKind::Squads => self.squads.is_empty(),
        }
    }

    pub fn find(&self, kind: ListKind, id: i64) -> Option<ListItem> {
        fn item<T: Clone>(list: &[Stored<T>], id: i64) -> Option<T> {
            let found = list.iter().find(|stored| stored.id == id)?;
            Some(found.item.clone())
        }
        match kind {
            ListKind::Semesters => item(&self.semesters, id).map(ListItem::Semester),
            ListKind::Guilds => item(&self.guilds, id).map(ListItem::Guild),
            ListKind::Squads => item(&self.squads, id).map(ListItem::Squad),
        }
    }

    /// Spec 027, F3: always the items, the students in them, and what needs attention.
    pub fn counts(&self, kind: ListKind) -> [Count; 3] {
        let all = self.students.len();
        let students = |with: usize| Count::new(with, "student", "studenten");
        match kind {
            ListKind::Semesters => {
                let used: Vec<i64> = self.students.iter().filter_map(|s| s.semester).collect();
                let active = used.iter().collect::<HashSet<_>>().len();
                [
                    Count {
                        active: Some(active),
                        ..Count::new(self.semesters.len(), "semester", "semesters")
                    },
                    students(used.len()),
                    Count::missing(all - used.len(), "zonder semester"),
                ]
            }
            ListKind::Guilds => {
                let with = self.students_who(|student| !student.guilds.is_empty());
                [
                    Count::new(self.guilds.len(), "gilde", "gildes"),
                    students(with.len()),
                    Count::missing(all - with.len(), "zonder gilde"),
                ]
            }
            ListKind::Squads => {
                let used: Vec<i64> = self.students.iter().filter_map(|s| s.squad).collect();
                let active = used.iter().collect::<HashSet<_>>().len();
                [
                    Count::new(active, "actief project", "actieve projecten"),
                    students(used.len()),
                    Count::missing(all - used.len(), "zonder project"),
                ]
            }
        }
    }

    /// Spec 009, F7. `id` is the one that changes, None for a new one. The error is for the user.
    pub fn check_semester(
        &self,
        id: Option<i64>,
        number: &str,
        [osiris_code, min_level, kpm_level, mastery]: [&str; 4],
    ) -> Result<Semester, String> {
        let number = whole_number(number)
            .filter(|number| (1..=8).contains(number))
            .ok_or("Het semesternummer is een heel getal van 1 tot en met 8.")?;
        if others(&self.semesters, id).any(|other| other.number == number) {
            return Err(format!("Semester {number} bestaat al."));
        }
        Ok(Semester {
            number,
            osiris_code: one_line(osiris_code),
            min_level: one_line(min_level),
            kpm_level: one_line(kpm_level),
            mastery: one_line(mastery),
        })
    }

    /// Spec 006, F15, and spec 018, F2.
    pub fn check_guild(
        &self,
        id: Option<i64>,
        filled_in: &GuildDetails,
    ) -> Result<GuildDetails, String> {
        let guild = GuildDetails {
            code: filled_in.code.trim().to_uppercase(),
            name: one_line(&filled_in.name),
            role_name: one_line(&filled_in.role_name),
            description: one_line(&filled_in.description),
            colour: filled_in.colour.trim().to_uppercase(),
        };
        let is_code = guild.code.chars().all(|c| c.is_ascii_uppercase());
        if !is_code || !(2..=3).contains(&guild.code.len()) {
            return Err("De code bestaat uit 2 of 3 letters, bijvoorbeeld FE of BIT.".into());
        }
        if guild.name.is_empty() {
            return Err("Vul een naam in.".into());
        }
        if guild.role_name.is_empty() {
            return Err("Vul een beroepsrol in.".into());
        }
        if !is_colour(&guild.colour) {
            return Err("Een kleur bestaat uit # en 6 tekens, bijvoorbeeld #909DB9.".into());
        }
        if others(&self.guilds, id).any(|other| other.code == guild.code) {
            return Err(format!("Er is al een gilde met de code {}.", guild.code));
        }
        Ok(guild)
    }

    /// Spec 012, F7 and F10. Without a display name it gets the standard one.
    pub fn check_squad(
        &self,
        id: Option<i64>,
        number: &str,
        name: &str,
        client: &str,
        display_name: &str,
    ) -> Result<SquadDetails, String> {
        let (number, name, client) = (number.trim(), one_line(name), one_line(client));
        if name.is_empty() {
            return Err("Vul een naam in.".into());
        }
        let is_number = number.chars().all(|c| c.is_ascii_digit()) && number.len() <= 2;
        if !is_number {
            return Err("Een nummer bestaat uit 1 of 2 cijfers, bijvoorbeeld 02.".into());
        }
        let number = Some(two_digits(number)).filter(|number| !number.is_empty());
        if let Some(number) = &number
            && others(&self.squads, id).any(|other| other.number.as_ref() == Some(number))
        {
            return Err(format!("Er is al een project met nummer {number}."));
        }
        let mut display_name = one_line(display_name);
        if display_name.is_empty() {
            let number = number.as_deref().unwrap_or_default();
            display_name = default_display_name(number, &name, &client);
        }
        Ok(SquadDetails {
            number,
            name,
            client,
            display_name,
        })
    }
}

fn others<T>(list: &[Stored<T>], id: Option<i64>) -> impl Iterator<Item = &T> {
    let others = list.iter().filter(move |stored| Some(stored.id) != id);
    others.map(|stored| &stored.item)
}

fn whole_number(text: &str) -> Option<i64> {
    let text = text.trim();
    let is_number = text.chars().all(|c| c.is_ascii_digit());
    is_number.then(|| text.parse().ok())?
}

fn is_colour(text: &str) -> bool {
    text.strip_prefix('#').is_some_and(|digits| {
        digits.len() == 6 && digits.chars().all(|digit| digit.is_ascii_hexdigit())
    })
}

/// Without line breaks and extra spaces.
pub(crate) fn one_line(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ")
}

pub trait ManagementStore: Send + Sync {
    fn lists(&self) -> Result<Lists, StoreError>;
    /// Adds the item, or changes the one with this id. The students of a semester move along when
    /// its number changes.
    fn save_item(&self, id: Option<i64>, item: &ListItem) -> Result<(), StoreError>;
    /// The students in it stay, without a semester, guild or squad.
    fn delete_item(&self, kind: ListKind, id: i64) -> Result<(), StoreError>;
    /// Skips a semester or squad of which the number is there, and a guild of which the code is
    /// there. How many were added.
    fn add_missing(&self, items: &[ListItem]) -> Result<usize, StoreError>;
}
