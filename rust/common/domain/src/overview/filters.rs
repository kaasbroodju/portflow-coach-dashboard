//! Which students the overview shows (spec 001, F13-F17; spec 019, F6; spec 023).

use std::collections::HashMap;

use super::{Grouping, Overview, StudentRow, StudentTable};
use crate::normalize_name;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Who {
    Everyone,
    /// Everyone the user did not hide.
    #[default]
    NotHidden,
    Coached,
    /// The user is their guild master, in any guild.
    GuildMastered,
    /// Everyone in this guild of the user, also those of another guild master.
    OwnGuild(i64),
    /// Everyone whose portfolio the user can see: like `Everyone`, but nobody is only listed here.
    Shared,
    /// Only offered above the student list.
    OnlyHidden,
}

impl Who {
    fn key(self) -> String {
        match self {
            Self::Everyone => "iedereen".into(),
            Self::NotHidden => "zichtbaar".into(),
            Self::Coached => "coach".into(),
            Self::GuildMastered => "gilde".into(),
            Self::OwnGuild(id) => format!("gilde-{id}"),
            Self::Shared => "alle".into(),
            Self::OnlyHidden => "verborgen".into(),
        }
    }
}

/// The choices above the table. None is "alle".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Filters {
    pub who: Who,
    pub semester: Option<u8>,
    pub track: Option<i64>,
    pub squad: Option<i64>,
    pub guild: Option<i64>,
    /// Only students with a signal: "Aan te sporen".
    pub with_signal: bool,
    /// None is the standard, which changes once students are assigned (spec 019, F8).
    pub grouping: Option<Grouping>,
}

impl Filters {
    /// Choices that do not exist (any more) become the standard (spec 023, F5).
    pub fn from_saved(saved: &HashMap<String, String>, overview: &Overview) -> Self {
        let number = |key: &str| saved.get(key)?.parse::<i64>().ok();
        let who = overview.who_choices(StudentTable::List).into_iter();
        let grouping = Grouping::ALL.into_iter();
        let filters = Self {
            who: who
                .map(|(who, _)| who)
                .find(|who| saved.get("wie") == Some(&who.key()))
                .unwrap_or_default(),
            semester: number("semester").and_then(|semester| semester.try_into().ok()),
            track: number("invulling"),
            squad: number("project"),
            guild: number("gilde"),
            with_signal: number("aansporen") == Some(1),
            grouping: grouping
                .map(|(grouping, _)| grouping)
                .find(|grouping| saved.get("groep").map(String::as_str) == Some(grouping.key())),
        };
        filters.valid(overview)
    }

    /// Without choices that do not exist any more, and without a grouping that is the standard.
    pub fn valid(self, overview: &Overview) -> Self {
        let mut who = overview.who_choices(StudentTable::List).into_iter();
        Self {
            who: who
                .find(|(who, _)| *who == self.who)
                .map_or_else(Who::default, |(who, _)| who),
            semester: self.semester.filter(|semester| (1..=8).contains(semester)),
            track: self
                .track
                .filter(|id| overview.tracks.iter().any(|track| track.id == *id)),
            squad: self
                .squad
                .filter(|id| overview.squads.iter().any(|squad| squad.id == *id)),
            guild: self
                .guild
                .filter(|id| overview.guilds.iter().any(|guild| guild.id == *id)),
            with_signal: self.with_signal,
            grouping: self
                .grouping
                .filter(|grouping| *grouping != overview.standard_grouping()),
        }
    }

    /// Only what differs from the standard: that is what is stored, and what the button
    /// "Filters" counts (spec 023, F6; spec 028, F4).
    pub fn changed(&self) -> HashMap<String, String> {
        let number = |number: Option<i64>| number.map(|number| number.to_string());
        let choices = [
            ("wie", (self.who != Who::default()).then(|| self.who.key())),
            ("semester", number(self.semester.map(Into::into))),
            ("invulling", number(self.track)),
            ("project", number(self.squad)),
            ("gilde", number(self.guild)),
            ("aansporen", self.with_signal.then(|| "1".into())),
            ("groep", self.grouping.map(|grouping| grouping.key().into())),
        ];
        let choices = choices.into_iter();
        choices
            .filter_map(|(key, value)| Some((key.into(), value?)))
            .collect()
    }

    fn show(&self, row: &StudentRow, user: Option<&str>) -> bool {
        let is_user = |name: &str| user == Some(&*normalize_name(name));
        let in_guild = |id| row.guilds.iter().any(|member| member.guild.id == id);
        let who = match self.who {
            Who::Everyone | Who::Shared => true,
            Who::NotHidden => !row.is_hidden,
            Who::OnlyHidden => row.is_hidden,
            Who::Coached => row.coach.as_ref().is_some_and(|coach| is_user(&coach.name)),
            Who::GuildMastered => {
                let mut masters = row
                    .guilds
                    .iter()
                    .filter_map(|member| member.master.as_ref());
                masters.any(|master| is_user(&master.name))
            }
            Who::OwnGuild(id) => in_guild(id),
        };
        who && self
            .semester
            .is_none_or(|semester| row.semester == Some(semester))
            && self
                .track
                .is_none_or(|id| row.track.as_ref().is_some_and(|track| track.id == id))
            && self
                .squad
                .is_none_or(|id| row.squad.as_ref().is_some_and(|squad| squad.id == id))
            && self.guild.is_none_or(in_guild)
            && (!self.with_signal || !row.progress.signals.is_empty())
    }
}

impl Overview {
    /// The choices of who, with a line per guild of the user (spec 019, F6).
    pub fn who_choices(&self, table: StudentTable) -> Vec<(Who, String)> {
        let mut choices = vec![
            (Who::Everyone, "Alle studenten".into()),
            (
                Who::NotHidden,
                "Alle studenten die ik niet heb verborgen".into(),
            ),
            (Who::Coached, "Mijn coachstudenten".into()),
            (
                Who::GuildMastered,
                "Studenten van wie ik gildemeester ben".into(),
            ),
        ];
        for guild in &self.own_guilds {
            let label = format!("Alle studenten in mijn {}", guild.name);
            choices.push((Who::OwnGuild(guild.id), label));
        }
        let shared = "Alle studenten van wie ik het portfolio kan zien";
        choices.push((Who::Shared, shared.into()));
        if table == StudentTable::List {
            choices.push((Who::OnlyHidden, "Studenten die ik heb verborgen".into()));
        }
        choices
    }

    /// The students that pass the filters and the search text, by name.
    pub fn shown(&self, filters: &Filters, search: &str) -> Vec<&StudentRow> {
        let user = self.user.as_deref().map(normalize_name);
        let user = user.as_deref().filter(|user| !user.is_empty());
        let search = search.trim().to_lowercase();
        let students = self.students.iter();
        students
            .filter(|row| filters.show(row, user) && row.matches(&search))
            .collect()
    }

    /// Every student is hidden, so the standard choice shows nobody.
    pub fn is_all_hidden(&self) -> bool {
        !self.students.is_empty() && self.students.iter().all(|row| row.is_hidden)
    }
}
