//! Groups with a header, and the order in them (spec 001, F16, F18).

use std::cmp::Ordering;
use std::collections::BTreeMap;

use super::{Choice, Column, Overview, StudentRow};
use crate::{ColumnKind, CustomValue, name_key};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grouping {
    None,
    Squad,
    Tribe,
    Track,
    Semester,
    Guild,
    /// By the choice column of the user with this id (spec 024, G3).
    Custom(i64),
}

/// As the filter and the grouping of a choice column are stored.
pub(super) fn column_key(id: i64) -> String {
    format!("kolom{id}")
}

impl Grouping {
    const STANDARD: [(Self, &str); 6] = [
        (Self::None, "Niet groeperen"),
        (Self::Squad, "Project"),
        (Self::Tribe, "Tribe"),
        (Self::Track, "Invulling"),
        (Self::Semester, "Semester"),
        (Self::Guild, "Gilde"),
    ];

    pub(super) fn key(self) -> String {
        let key = match self {
            Self::None => "none",
            Self::Squad => "squad",
            Self::Tribe => "tribe",
            Self::Track => "track",
            Self::Semester => "semester",
            Self::Guild => "guild",
            Self::Custom(id) => return column_key(id),
        };
        key.into()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortKey {
    Name,
    /// The place of the skill in the progress of the student.
    Skill(usize),
    Column(Column),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sort {
    pub key: SortKey,
    pub is_descending: bool,
}

impl Default for Sort {
    fn default() -> Self {
        Self {
            key: SortKey::Name,
            is_descending: false,
        }
    }
}

impl Sort {
    /// After a click on the header of a column: a second click turns the order around.
    pub fn clicked(self, key: SortKey) -> Self {
        Self {
            key,
            is_descending: self.key == key && !self.is_descending,
        }
    }

    fn compare(self, a: &StudentRow, b: &StudentRow) -> Ordering {
        let by_name = || name_key(&a.name).cmp(&name_key(&b.name));
        let order = match self.key {
            SortKey::Name => by_name(),
            SortKey::Skill(place) => {
                let key = |row: &StudentRow| Some(row.progress.cells.get(place)?.sort_key());
                key(a).cmp(&key(b))
            }
            SortKey::Column(column) => {
                let (a, b) = (a.text(column), b.text(column));
                compare_texts(a.as_deref(), b.as_deref())
            }
        };
        let order = if self.is_descending {
            order.reverse()
        } else {
            order
        };
        order.then_with(by_name)
    }
}

/// Numbers by size. Nothing comes last.
fn compare_texts(a: Option<&str>, b: Option<&str>) -> Ordering {
    let (Some(first), Some(second)) = (a, b) else {
        return a.is_none().cmp(&b.is_none());
    };
    let number = |text: &str| text.parse::<f64>().ok();
    match (number(first), number(second)) {
        (Some(first), Some(second)) => first.total_cmp(&second),
        _ => name_key(first).cmp(&name_key(second)),
    }
}

/// Students that belong together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group<'a> {
    /// None without grouping: then there is no header.
    pub title: Option<String>,
    pub subtitle: String,
    /// Such as "#909DB9". None for students without a value.
    pub colour: Option<String>,
    pub students: Vec<&'a StudentRow>,
}

/// Groups come in the order of these.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    Ordinary,
    /// A project such as "(Gestopt)".
    Bracketed,
    /// On internship without a project (spec 025, F5).
    Internship,
    Without,
    Unassigned,
}

type Place = (Rank, i64, String, i64);

const PLAIN: &str = "#909DB9";
const SEMESTER: &str = "#5E8C74";

fn without(row: &StudentRow, title: &str) -> (Place, String, String, Option<String>) {
    let (rank, title, subtitle) = if row.is_unassigned() {
        let subtitle = "Semester of gilde nog invullen";
        (Rank::Unassigned, "Nog in te delen", subtitle)
    } else {
        (Rank::Without, title, "")
    };
    let place = (rank, 0, String::new(), 0);
    (place, title.into(), subtitle.into(), None)
}

impl Overview {
    /// Everything there is to group by.
    pub fn groupings(&self) -> Vec<(Grouping, String)> {
        let standard = Grouping::STANDARD.map(|(grouping, label)| (grouping, label.into()));
        let columns = self.custom_columns.iter();
        let columns = columns.filter(|column| column.details.kind == ColumnKind::Choice);
        let columns =
            columns.map(|column| (Grouping::Custom(column.id), column.details.name.clone()));
        standard.into_iter().chain(columns).collect()
    }

    /// By project, once anyone has a project, semester or guild (spec 019, F8).
    pub fn standard_grouping(&self) -> Grouping {
        let is_assigned = |row: &StudentRow| {
            row.squad.is_some() || row.semester.is_some() || !row.guilds.is_empty()
        };
        if self.students.iter().any(is_assigned) {
            Grouping::Squad
        } else {
            Grouping::None
        }
    }

    /// A student with more than one guild is in the group of each of them (spec 016, F6).
    pub fn groups<'a>(
        &self,
        mut students: Vec<&'a StudentRow>,
        grouping: Grouping,
        sort: Sort,
    ) -> Vec<Group<'a>> {
        students.sort_by(|a, b| sort.compare(a, b));
        let mut groups: BTreeMap<Place, Group> = BTreeMap::new();
        for row in students {
            for (place, title, subtitle, colour) in places(row, grouping) {
                let group = groups.entry(place).or_insert_with(|| Group {
                    title: (grouping != Grouping::None).then_some(title),
                    subtitle,
                    colour,
                    students: Vec::new(),
                });
                group.students.push(row);
            }
        }
        groups.into_values().collect()
    }
}

/// Per group of the student: the place, the title, the subtitle and the colour.
fn places(row: &StudentRow, grouping: Grouping) -> Vec<(Place, String, String, Option<String>)> {
    let ordinary = |position: i64, id: i64| (Rank::Ordinary, position, String::new(), id);
    let plain = || Some(PLAIN.to_string());
    let of_choice = |choice: &Choice| {
        let place = ordinary(choice.position, choice.id);
        let (title, subtitle) = (choice.code.clone(), choice.description.clone());
        (place, title, subtitle, plain())
    };
    let place = match grouping {
        Grouping::None => (ordinary(0, 0), String::new(), String::new(), None),
        Grouping::Squad => match &row.squad {
            Some(squad) => {
                let rank = if squad.is_bracketed() {
                    Rank::Bracketed
                } else {
                    Rank::Ordinary
                };
                let place = (rank, 0, squad.full_name.to_lowercase(), squad.id);
                (place, squad.short_name().into(), String::new(), plain())
            }
            None if row.is_internship_without_project() => {
                let place = (Rank::Internship, 0, String::new(), 0);
                (place, "(Stage)".into(), String::new(), None)
            }
            None => without(row, "Zonder project"),
        },
        Grouping::Tribe => match &row.tribe {
            Some(tribe) => of_choice(tribe),
            None => without(row, "Zonder tribe"),
        },
        Grouping::Track => match &row.track {
            Some(track) => {
                let (place, title, _, colour) = of_choice(track);
                (place, title, String::new(), colour)
            }
            None => without(row, "Zonder invulling"),
        },
        Grouping::Custom(id) => match row.custom.get(&id).and_then(CustomValue::choice) {
            Some(choice) => of_choice(choice),
            None => without(row, "Niet ingevuld"),
        },
        Grouping::Semester => match row.semester {
            Some(semester) => {
                let title = format!("Semester {semester}");
                let place = ordinary(semester.into(), 0);
                (place, title, String::new(), Some(SEMESTER.into()))
            }
            None => without(row, "Zonder semester"),
        },
        Grouping::Guild if row.guilds.is_empty() => without(row, "Zonder gilde"),
        Grouping::Guild => {
            let guilds = row.guilds.iter().map(|member| {
                let guild = &member.guild;
                let place = (Rank::Ordinary, 0, guild.code.clone(), guild.id);
                let colour = Some(guild.colour.clone());
                (place, guild.code.clone(), guild.name.clone(), colour)
            });
            return guilds.collect();
        }
    };
    vec![place]
}
