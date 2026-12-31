//! Which students the overview shows (spec 001, F13-F17; spec 019, F6; spec 023).

use std::collections::{BTreeMap, HashMap};

use super::{Choice, Grouping, Overview, StudentRow, StudentTable, groups};
use crate::{CustomValue, normalize_name};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Who {
    Everyone,
    /// Everyone the user did not hide.
    #[default]
    NotHidden,
    Coached,
    /// Everyone in this tribe, also those of another coach (spec 072, F3).
    OwnTribe(i64),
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
    /// As it is stored.
    pub fn key(self) -> String {
        match self {
            Self::Everyone => "iedereen".into(),
            Self::NotHidden => "zichtbaar".into(),
            Self::Coached => "coach".into(),
            Self::OwnTribe(id) => format!("tribe-{id}"),
            Self::GuildMastered => "gilde".into(),
            Self::OwnGuild(id) => format!("gilde-{id}"),
            Self::Shared => "alle".into(),
            Self::OnlyHidden => "verborgen".into(),
        }
    }
}

/// The choices above the table. None is "alle".
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filters {
    pub who: Who,
    pub semester: Option<u8>,
    pub tribe: Option<i64>,
    pub track: Option<i64>,
    pub squad: Option<i64>,
    pub guild: Option<i64>,
    /// The chosen item per choice column of the user, by the id of the column (spec 024, G2).
    pub custom: BTreeMap<i64, i64>,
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
        let grouping = overview.groupings().into_iter();
        let columns = overview.custom_columns.iter();
        let filters = Self {
            who: who
                .map(|(who, _)| who)
                .find(|who| saved.get("wie") == Some(&who.key()))
                .unwrap_or_default(),
            semester: number("semester").and_then(|semester| semester.try_into().ok()),
            tribe: number("tribe"),
            track: number("invulling"),
            squad: number("project"),
            guild: number("gilde"),
            custom: columns
                .filter_map(|column| Some((column.id, number(&groups::column_key(column.id))?)))
                .collect(),
            with_signal: number("aansporen") == Some(1),
            grouping: grouping
                .map(|(grouping, _)| grouping)
                .find(|grouping| saved.get("groep") == Some(&grouping.key())),
        };
        filters.valid(overview)
    }

    /// Without choices that do not exist any more, and without a grouping that is the standard.
    pub fn valid(self, overview: &Overview) -> Self {
        let is_in = |choices: &[Choice], id: i64| choices.iter().any(|choice| choice.id == id);
        let mut custom = self.custom;
        custom.retain(|column, item| {
            let column = overview.custom_column(*column);
            column.is_some_and(|column| is_in(&column.choices, *item))
        });
        let mut groupings = overview
            .groupings()
            .into_iter()
            .map(|(grouping, _)| grouping);
        let mut who = overview.who_choices(StudentTable::List).into_iter();
        Self {
            who: who
                .find(|(who, _)| *who == self.who)
                .map_or_else(Who::default, |(who, _)| who),
            semester: self.semester.filter(|semester| (1..=8).contains(semester)),
            tribe: self.tribe.filter(|id| is_in(&overview.tribes, *id)),
            track: self.track.filter(|id| is_in(&overview.tracks, *id)),
            squad: self
                .squad
                .filter(|id| overview.squads.iter().any(|squad| squad.id == *id)),
            guild: self
                .guild
                .filter(|id| overview.guilds.iter().any(|guild| guild.id == *id)),
            custom,
            with_signal: self.with_signal,
            grouping: self
                .grouping
                .filter(|grouping| *grouping != overview.standard_grouping())
                .filter(|grouping| groupings.any(|known| known == *grouping)),
        }
    }

    /// Only what differs from the standard: that is what is stored, and what the button
    /// "Filters" counts (spec 023, F6; spec 028, F4).
    pub fn changed(&self) -> HashMap<String, String> {
        let number = |number: Option<i64>| number.map(|number| number.to_string());
        let choices = [
            ("wie", (self.who != Who::default()).then(|| self.who.key())),
            ("semester", number(self.semester.map(Into::into))),
            ("tribe", number(self.tribe)),
            ("invulling", number(self.track)),
            ("project", number(self.squad)),
            ("gilde", number(self.guild)),
            ("aansporen", self.with_signal.then(|| "1".into())),
            ("groep", self.grouping.map(Grouping::key)),
        ];
        let choices = choices.into_iter();
        let custom = self.custom.iter();
        choices
            .filter_map(|(key, value)| Some((key.into(), value?)))
            .chain(custom.map(|(column, item)| (groups::column_key(*column), item.to_string())))
            .collect()
    }

    fn show(&self, row: &StudentRow, user: Option<&str>) -> bool {
        let is_user = |name: &str| user == Some(&*normalize_name(name));
        let has = |choice: &Option<Choice>, id| choice.as_ref().is_some_and(|own| own.id == id);
        let in_guild = |id| row.guilds.iter().any(|member| member.guild.id == id);
        let who = match self.who {
            Who::Everyone | Who::Shared => true,
            Who::NotHidden => !row.is_hidden,
            Who::OnlyHidden => row.is_hidden,
            Who::Coached => row.coach.as_ref().is_some_and(|coach| is_user(&coach.name)),
            Who::OwnTribe(id) => has(&row.tribe, id),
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
            && self.tribe.is_none_or(|id| has(&row.tribe, id))
            && self.track.is_none_or(|id| has(&row.track, id))
            && self
                .squad
                .is_none_or(|id| row.squad.as_ref().is_some_and(|squad| squad.id == id))
            && self.guild.is_none_or(in_guild)
            && self.custom.iter().all(|(column, item)| {
                let own = row.custom.get(column).and_then(CustomValue::choice);
                own.is_some_and(|own| own.id == *item)
            })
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
        ];
        let tribes = self.own_tribes();
        for tribe in &tribes {
            let mut label = "Alle studenten in mijn tribe".to_string();
            if tribes.len() > 1 {
                label += &format!(" {}", tribe.code);
            }
            choices.push((Who::OwnTribe(tribe.id), label));
        }
        let mastered = "Studenten van wie ik gildemeester ben";
        choices.push((Who::GuildMastered, mastered.into()));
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

    /// The tribes of the students whom the user coaches, in the order of the list (spec 072, F4).
    fn own_tribes(&self) -> Vec<&Choice> {
        let user = self.normalized_user();
        let is_coached = |row: &&StudentRow| {
            let coach = row.coach.as_ref().map(|coach| normalize_name(&coach.name));
            coach.is_some() && coach == user
        };
        let students = self.students.iter().filter(is_coached);
        let mut tribes: Vec<_> = students.filter_map(|row| row.tribe.as_ref()).collect();
        tribes.sort_by_key(|tribe| (tribe.position, tribe.id));
        tribes.dedup_by_key(|tribe| tribe.id);
        tribes
    }

    fn normalized_user(&self) -> Option<String> {
        let user = self.user.as_deref().map(normalize_name);
        user.filter(|user| !user.is_empty())
    }

    /// The students that pass the filters and the search text, by name.
    pub fn shown(&self, filters: &Filters, search: &str) -> Vec<&StudentRow> {
        let user = self.normalized_user();
        let user = user.as_deref();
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
