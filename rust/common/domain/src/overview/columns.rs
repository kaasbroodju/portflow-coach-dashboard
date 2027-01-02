//! The columns beside the skills (spec 001, F3; spec 006, F21; spec 019, F9; spec 082, F11).

use std::collections::HashMap;

use super::{Grouping, Overview, Person, StudentRow};
use crate::layout::move_one;
use crate::{CustomColumn, Direction};

/// The tables with students. Each remembers its own filters; those with progress have the same
/// columns (spec 082, F8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StudentTable {
    /// With their progress.
    Overview,
    /// The same on the page with evaluations (spec 068, F6).
    Evaluations,
    /// With their basic data, to change (specs 010 and 022).
    List,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Column {
    /// The skills: always there, but the user decides where (spec 068, F9).
    Levels,
    Guild,
    Squad,
    /// With the number in front.
    SquadFull,
    Tribe,
    Semester,
    Role,
    Coach,
    CoachFull,
    GuildMaster,
    GuildMasterFull,
    Track,
    /// Whether the student is linked.
    Portflow,
    /// One of the user's own columns.
    Custom(i64),
}

impl Column {
    const EXTRA: [Self; 10] = [
        Self::Guild,
        Self::Squad,
        Self::Semester,
        Self::Role,
        Self::Coach,
        Self::CoachFull,
        Self::GuildMaster,
        Self::GuildMasterFull,
        Self::Track,
        Self::Tribe,
    ];

    const LIST: [Self; 11] = [
        Self::Semester,
        Self::SquadFull,
        Self::Tribe,
        Self::Track,
        Self::Role,
        Self::Guild,
        Self::Coach,
        Self::CoachFull,
        Self::GuildMaster,
        Self::GuildMasterFull,
        Self::Portflow,
    ];

    /// As the choice of the user is stored.
    pub fn key(self, table: StudentTable) -> String {
        match self {
            Self::Levels => "levels".into(),
            Self::SquadFull => "project".into(),
            Self::Tribe => "tribe".into(),
            Self::Portflow => "portflow".into(),
            Self::Role if table == StudentTable::List => "squadrole".into(),
            Self::CoachFull if table == StudentTable::List => "coachfull".into(),
            Self::GuildMaster if table == StudentTable::List => "guildmaster".into(),
            Self::GuildMasterFull if table == StudentTable::List => "guildmasterfull".into(),
            Self::Guild => "guild".into(),
            Self::Squad => "squad".into(),
            Self::Semester => "semester".into(),
            Self::Role => "role".into(),
            Self::Coach => "coach".into(),
            Self::CoachFull => "coach_full".into(),
            Self::GuildMaster => "guild_master".into(),
            Self::GuildMasterFull => "guild_master_full".into(),
            Self::Track => "track".into(),
            Self::Custom(id) => format!("custom:{id}"),
        }
    }

    /// Whether it shows as long as the user did not choose, if it is filled for someone.
    /// Semester and Role are beside the name already (spec 087).
    fn is_standard(self) -> bool {
        matches!(self, Self::Guild | Self::Squad | Self::GuildMaster)
    }
}

/// The state of the link to Portflow (spec 010, F1).
pub fn link_text(is_linked: bool, has_access: bool) -> &'static str {
    match (is_linked, has_access) {
        (false, _) => "Niet gekoppeld",
        (true, false) => "Portfolio niet gedeeld",
        (true, true) => "Gekoppeld",
    }
}

impl StudentRow {
    /// What the column shows. None when there is nothing to show.
    pub fn text(&self, column: Column) -> Option<String> {
        let masters = |name: fn(&Person) -> &str| {
            let mut names: Vec<&str> = Vec::new();
            for master in self
                .guilds
                .iter()
                .filter_map(|member| member.master.as_ref())
            {
                if !names.contains(&name(master)) {
                    names.push(name(master));
                }
            }
            names.join(", ")
        };
        let text = match column {
            Column::Levels => return None,
            Column::Guild => {
                let codes = self.guilds.iter().map(|member| &*member.guild.code);
                codes.collect::<Vec<_>>().join(", ")
            }
            Column::Squad if self.is_internship_without_project() => "(Stage)".into(),
            Column::Squad => self.squad.as_ref()?.short_name().into(),
            Column::SquadFull if self.is_internship_without_project() => "(Stage)".into(),
            Column::SquadFull => self.squad.as_ref()?.long_name().into(),
            Column::Tribe => self.tribe.as_ref()?.code.clone(),
            Column::Portflow => link_text(self.is_linked, self.has_access).into(),
            Column::Semester => self.semester?.to_string(),
            Column::Role => self.squad_role.as_ref()?.code.clone(),
            Column::Coach => self.coach.as_ref()?.first_name.clone(),
            Column::CoachFull => self.coach.as_ref()?.name.clone(),
            Column::GuildMaster => masters(|master| &master.first_name),
            Column::GuildMasterFull => masters(|master| &master.name),
            Column::Track => self.track.as_ref()?.code.clone(),
            Column::Custom(id) => self.custom.get(&id)?.text().into(),
        };
        (!text.is_empty()).then_some(text)
    }
}

impl Overview {
    /// In the order of the table. In the overview the user's own columns come first (spec 082, F13).
    pub fn all_columns(&self, table: StudentTable) -> Vec<Column> {
        let custom = self.custom_columns.iter();
        let custom = custom.map(|column| Column::Custom(column.id));
        match table {
            StudentTable::Overview | StudentTable::Evaluations => [Column::Levels]
                .into_iter()
                .chain(custom)
                .chain(Column::EXTRA)
                .collect(),
            StudentTable::List => Column::LIST.into_iter().chain(custom).collect(),
        }
    }

    /// Every column in the order of the user. One without a place comes last (spec 082, F15).
    pub fn ordered_columns(&self, table: StudentTable, order: &[String]) -> Vec<Column> {
        let mut columns = self.all_columns(table);
        if table != StudentTable::List {
            let place = |column: &Column| order.iter().position(|key| *key == column.key(table));
            columns.sort_by_key(|column| place(column).unwrap_or(usize::MAX));
        }
        columns
    }

    /// The order with one column moved one place, as it is stored (spec 068, F8).
    pub fn moved_column(
        &self,
        column: Column,
        direction: Direction,
        order: &[String],
    ) -> Vec<String> {
        let table = StudentTable::Overview;
        let mut columns = self.ordered_columns(table, order);
        let place = columns.iter().position(|known| *known == column);
        move_one(&mut columns, place, direction);
        columns
            .into_iter()
            .map(|column| column.key(table))
            .collect()
    }

    /// The columns that show. The choice of the user counts, also for an empty column.
    pub fn columns(
        &self,
        table: StudentTable,
        choices: &HashMap<String, bool>,
        order: &[String],
    ) -> Vec<Column> {
        let is_filled = |column| self.students.iter().any(|row| row.text(column).is_some());
        let mut columns = self.ordered_columns(table, order);
        columns.retain(|column| {
            let standard = || match column {
                _ if table == StudentTable::List => true,
                Column::Custom(_) => true,
                // "(Stage)" does not make the column worth showing.
                Column::Squad => self.students.iter().any(|row| row.squad.is_some()),
                _ => column.is_standard() && is_filled(*column),
            };
            *column == Column::Levels
                || choices
                    .get(&column.key(table))
                    .copied()
                    .unwrap_or_else(standard)
        });
        columns
    }

    /// The same for a table in groups: the project is in the header of its group, so it has no
    /// column unless the user chose one (spec 087).
    pub fn columns_in_groups(
        &self,
        table: StudentTable,
        choices: &HashMap<String, bool>,
        order: &[String],
        grouping: Grouping,
    ) -> Vec<Column> {
        let mut columns = self.columns(table, choices, order);
        if grouping == Grouping::Squad && table != StudentTable::List {
            let is_chosen = choices.contains_key(&Column::Squad.key(table));
            columns.retain(|column| *column != Column::Squad || is_chosen);
        }
        columns
    }

    pub fn custom_column(&self, id: i64) -> Option<&CustomColumn> {
        self.custom_columns.iter().find(|column| column.id == id)
    }

    pub fn column_title(&self, column: Column) -> String {
        let title = match column {
            Column::Levels => "Behaalde niveaus (OC … RE)",
            Column::Guild => "Gilde",
            Column::Squad | Column::SquadFull => "Project",
            Column::Tribe => "Tribe",
            Column::Portflow => "Portflow",
            Column::Semester => "Semester",
            Column::Role => "Rol",
            Column::Coach => "Coach",
            Column::CoachFull => "Coach (volledig)",
            Column::GuildMaster => "Gildemeester",
            Column::GuildMasterFull => "Gildemeester (volledig)",
            Column::Track => "Invulling",
            Column::Custom(id) => {
                let column = self.custom_column(id);
                column.map_or("", |column| &column.details.code)
            }
        };
        title.into()
    }
}
