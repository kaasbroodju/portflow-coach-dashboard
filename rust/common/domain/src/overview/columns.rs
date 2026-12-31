//! The columns beside the skills (spec 001, F3; spec 006, F21; spec 019, F9; spec 082, F11).

use std::collections::HashMap;

use super::{Overview, Person, StudentRow};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Column {
    Guild,
    Squad,
    Semester,
    Role,
    Coach,
    CoachFull,
    GuildMaster,
    GuildMasterFull,
    Track,
    /// One of the user's own columns.
    Custom(i64),
}

impl Column {
    const EXTRA: [Self; 9] = [
        Self::Guild,
        Self::Squad,
        Self::Semester,
        Self::Role,
        Self::Coach,
        Self::CoachFull,
        Self::GuildMaster,
        Self::GuildMasterFull,
        Self::Track,
    ];

    /// As the choice of the user is stored.
    pub fn key(self) -> String {
        match self {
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
    fn is_standard(self) -> bool {
        matches!(
            self,
            Self::Guild | Self::Squad | Self::Semester | Self::Role | Self::GuildMaster
        )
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
            Column::Guild => {
                let codes = self.guilds.iter().map(|member| &*member.guild.code);
                codes.collect::<Vec<_>>().join(", ")
            }
            Column::Squad if self.is_internship_without_project() => "(Stage)".into(),
            Column::Squad => self.squad.as_ref()?.short_name().into(),
            Column::Semester => self.semester?.to_string(),
            Column::Role => self.squad_role.as_ref()?.code.clone(),
            Column::Coach => self.coach.as_ref()?.first_name.clone(),
            Column::CoachFull => self.coach.as_ref()?.name.clone(),
            Column::GuildMaster => masters(|master| &master.first_name),
            Column::GuildMasterFull => masters(|master| &master.name),
            Column::Track => self.track.as_ref()?.code.clone(),
            Column::Custom(id) => self.custom.get(&id)?.clone(),
        };
        (!text.is_empty()).then_some(text)
    }
}

impl Overview {
    /// In the order of the table (spec 082, F13): the user's own columns come first.
    pub fn all_columns(&self) -> Vec<Column> {
        let custom = self.custom_columns.iter();
        let custom = custom.map(|column| Column::Custom(column.id));
        custom.chain(Column::EXTRA).collect()
    }

    /// The columns that show. The choice of the user counts, also for an empty column.
    pub fn columns(&self, choices: &HashMap<String, bool>) -> Vec<Column> {
        let is_filled = |column| self.students.iter().any(|row| row.text(column).is_some());
        let mut columns = self.all_columns();
        columns.retain(|column| {
            let standard = || match column {
                Column::Custom(_) => true,
                // "(Stage)" does not make the column worth showing.
                Column::Squad => self.students.iter().any(|row| row.squad.is_some()),
                _ => column.is_standard() && is_filled(*column),
            };
            choices.get(&column.key()).copied().unwrap_or_else(standard)
        });
        columns
    }

    pub fn column_title(&self, column: Column) -> String {
        let title = match column {
            Column::Guild => "Gilde",
            Column::Squad => "Project",
            Column::Semester => "Semester",
            Column::Role => "Rol",
            Column::Coach => "Coach",
            Column::CoachFull => "Coach (volledig)",
            Column::GuildMaster => "Gildemeester",
            Column::GuildMasterFull => "Gildemeester (volledig)",
            Column::Track => "Invulling",
            Column::Custom(id) => {
                let mut custom = self.custom_columns.iter();
                custom
                    .find(|column| column.id == id)
                    .map_or("", |column| &column.code)
            }
        };
        title.into()
    }
}
