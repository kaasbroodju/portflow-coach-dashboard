//! The overview: which students it shows, in which groups, order and columns (specs 001, 019, 023).

mod columns;
mod filters;
mod groups;
#[cfg(test)]
mod tests;

use std::collections::HashMap;

pub use columns::{Column, StudentTable, link_text};
pub use filters::{Filters, Who};
pub use groups::{Group, Grouping, Sort, SortKey};

use crate::{Count, CustomColumn, CustomValue, Period, Progress, Settings, Skill, StoreError};

/// The code of the track that needs no project (spec 025, F4).
const INTERNSHIP: &str = "stage";

/// A coach or guild master.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    pub id: i64,
    pub name: String,
    pub first_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Guild {
    pub id: i64,
    pub code: String,
    pub name: String,
    /// Such as "#909DB9".
    pub colour: String,
}

/// A guild of a student, with the guild master who assesses the student there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StudentGuild {
    pub guild: Guild,
    pub master: Option<Person>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Squad {
    pub id: i64,
    pub name: String,
    /// With the number in front.
    pub full_name: String,
    /// Chosen by the user; may be empty (spec 012, F10-F12).
    pub display_name: String,
}

impl Squad {
    pub fn short_name(&self) -> &str {
        self.shown_or(&self.name)
    }

    pub fn long_name(&self) -> &str {
        self.shown_or(&self.full_name)
    }

    fn shown_or<'a>(&'a self, name: &'a str) -> &'a str {
        if self.display_name.is_empty() {
            name
        } else {
            &self.display_name
        }
    }

    /// Such as "(Gestopt)": not an ordinary project (spec 001, F16).
    fn is_bracketed(&self) -> bool {
        let name = self.name.trim();
        name.len() > 1 && name.starts_with('(') && name.ends_with(')')
    }
}

/// An item of a choice list, such as a track or a role in the squad (spec 024).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub id: i64,
    pub code: String,
    pub description: String,
    pub position: i64,
}

impl Choice {
    /// The description, or the code when there is none.
    pub fn label(&self) -> &str {
        if self.description.is_empty() {
            &self.code
        } else {
            &self.description
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StudentRow {
    pub id: i64,
    pub name: String,
    pub semester: Option<u8>,
    pub squad: Option<Squad>,
    pub squad_role: Option<Choice>,
    pub track: Option<Choice>,
    pub tribe: Option<Choice>,
    /// By code.
    pub guilds: Vec<StudentGuild>,
    pub coach: Option<Person>,
    /// Whether it is known who this is in Portflow.
    pub is_linked: bool,
    /// Whether the portfolio is shared with the user.
    pub has_access: bool,
    pub is_hidden: bool,
    pub progress: Progress,
    /// What is filled in in the user's own columns, by the id of the column.
    pub custom: HashMap<i64, CustomValue>,
}

impl StudentRow {
    /// Shown as "Nog in te delen" (spec 016, F2).
    fn is_unassigned(&self) -> bool {
        self.semester.is_none() || self.guilds.is_empty()
    }

    fn is_internship_without_project(&self) -> bool {
        let is_internship = |track: &Choice| track.code.to_lowercase() == INTERNSHIP;
        self.squad.is_none() && self.track.as_ref().is_some_and(is_internship)
    }

    /// On name, project and guild (spec 001, F17).
    fn matches(&self, search: &str) -> bool {
        let squad = self.squad.iter();
        let squad = squad.flat_map(|squad| [squad.short_name(), squad.long_name()]);
        let guilds = self.guilds.iter();
        let guilds = guilds.flat_map(|member| [&*member.guild.code, &*member.guild.name]);
        let words: Vec<&str> = [&*self.name]
            .into_iter()
            .chain(squad)
            .chain(guilds)
            .collect();
        words.join(" ").to_lowercase().contains(search)
    }
}

/// Everything the overview needs, as it is stored.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Overview {
    /// By name.
    pub students: Vec<StudentRow>,
    /// The name of the user, once Portflow told it.
    pub user: Option<String>,
    /// The guilds in which the user is guild master, by code.
    pub own_guilds: Vec<Guild>,
    pub guilds: Vec<Guild>,
    /// By project number.
    pub squads: Vec<Squad>,
    pub tracks: Vec<Choice>,
    pub tribes: Vec<Choice>,
    pub custom_columns: Vec<CustomColumn>,
}

/// In which guilds the user can become the guild master of a student, with one click.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuildMasterOffer {
    pub guilds: Vec<Guild>,
    /// The student is not in the guild yet.
    pub adds_guild: bool,
}

impl GuildMasterOffer {
    /// What a click does.
    pub fn text(&self) -> String {
        let codes: Vec<&str> = self.guilds.iter().map(|guild| &*guild.code).collect();
        let codes = codes.join(", ");
        if self.adds_guild {
            format!("Koppel aan {codes}, met mij als gildemeester")
        } else {
            format!("Maak mij gildemeester van {codes}")
        }
    }
}

impl Overview {
    /// Nobody is ever replaced, and guild masters of other guilds do not matter (spec 021, F2).
    pub fn guild_master_offer(&self, row: &StudentRow) -> Option<GuildMasterOffer> {
        self.user.as_ref()?;
        let is_own = |member: &&StudentGuild| self.own_guilds.contains(&member.guild);
        let own: Vec<&StudentGuild> = row.guilds.iter().filter(is_own).collect();
        let free = own.iter().filter(|member| member.master.is_none());
        let free: Vec<Guild> = free.map(|member| member.guild.clone()).collect();
        match (&*self.own_guilds, own.is_empty(), free.is_empty()) {
            (_, false, false) => Some(GuildMasterOffer {
                guilds: free,
                adds_guild: false,
            }),
            ([guild], true, _) => Some(GuildMasterOffer {
                guilds: vec![guild.clone()],
                adds_guild: true,
            }),
            _ => None,
        }
    }

    /// Above the student list (spec 027).
    pub fn counts(&self) -> [Count; 3] {
        let count = |test: fn(&&StudentRow) -> bool| self.students.iter().filter(test).count();
        [
            Count::new(self.students.len(), "student", "studenten"),
            Count::new(count(|row| row.is_hidden), "verborgen", "verborgen"),
            Count::attention(
                count(|row| row.squad.is_none()),
                "zonder project",
                "zonder project",
            ),
        ]
    }
}

/// What the storage has to offer for the overview.
pub trait OverviewStore: Settings {
    fn overview(&self, skills: &[Skill], period: Period) -> Result<Overview, StoreError>;
    /// Hides a student in the overview, or shows them again. Nothing is removed (spec 019, F4, F5).
    fn set_hidden(&self, student: i64, is_hidden: bool) -> Result<(), StoreError>;
    /// The choices that differ from the standard (spec 023). Empty when they cannot be read.
    fn saved_filters(&self, table: StudentTable) -> HashMap<String, String>;
    fn save_filters(
        &self,
        table: StudentTable,
        filters: &HashMap<String, String>,
    ) -> Result<(), StoreError>;
    /// The columns that the user turned on or off, by the key of the column.
    fn column_choices(&self, table: StudentTable) -> HashMap<String, bool>;
    fn save_column_choices(
        &self,
        table: StudentTable,
        choices: &HashMap<String, bool>,
    ) -> Result<(), StoreError>;
    /// The keys of the columns of the tables with progress, in the order of the user (spec 082).
    fn column_order(&self) -> Vec<String>;
    fn save_column_order(&self, order: &[String]) -> Result<(), StoreError>;
    /// The kinds of cells without a colour (spec 001, F23).
    fn colours_off(&self) -> Vec<String>;
    fn save_colours_off(&self, kinds: &[String]) -> Result<(), StoreError>;
    /// A setting that is a list of words. None when it was never saved or cannot be read.
    fn saved_list(&self, key: &str) -> Option<Vec<String>>;
    fn save_list(&self, key: &str, words: &[&str]) -> Result<(), StoreError>;
    /// A setting with a word per name. Empty when it was never saved or cannot be read.
    fn saved_map(&self, key: &str) -> HashMap<String, String>;
    fn save_map(&self, key: &str, words: &HashMap<String, String>) -> Result<(), StoreError>;
}
