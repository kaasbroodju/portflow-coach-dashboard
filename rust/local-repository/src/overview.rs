//! What the overview shows, and the choices the user made there (specs 001, 019, 023).

use std::collections::{HashMap, HashSet};

use domain::{
    Choice, CustomValue, Evaluation, Guild, Kind, Overview, OverviewStore, Period, Person, Rules,
    Settings, Skill, Squad, StoreError, Student, StudentGuild, StudentRow, StudentTable,
    normalize_name,
};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde_json::Value;

use crate::Database;
use crate::database::all;
use crate::own_columns::columns;
use crate::student_details::items;

/// The columns of the student list that the user turned off, as `{"hidden": [...]}`.
const LIST_HIDDEN: &str = "list_hidden_columns";
/// Off until the user turns them on (spec 006, F21).
const LIST_STANDARD_HIDDEN: [&str; 2] = ["coachfull", "guildmasterfull"];
const COLUMNS: &str = "overview_visible_columns";
const COLUMN_ORDER: &str = "detailed_table_order";
const COMPACT_COLUMNS: &str = "compact_table_columns";
const FROM_COMPACT: [&str; 3] = ["squad", "semester", "role"];
const COLOURS_OFF: &str = "overview_colours_off";
pub(crate) const USER_NAME: &str = "portflow_user_name";

/// These were not in the list of columns yet when the whole list was stored at once.
const NOT_IN_OLD_LISTS: [&str; 4] = ["guild", "squad", "semester", "role"];

/// Per student, for `evaluation`.
pub(crate) const EVALUATIONS: &str =
    "SELECT student_id, id, skill, kind, level, date, assessor, review_request_id,
            review_request_title, review_request_status, open_reviewers
     FROM evaluations WHERE kind != 'self' OR review_request_id IS NULL
         OR review_request_id NOT IN (SELECT r.review_request_id
             FROM received_requests r JOIN unfinished_requests USING (review_request_id)
             WHERE r.status IN ('not_started', 'in_progress') AND NOT EXISTS (
                 SELECT 1 FROM settings WHERE key = 'hide_without_self_evaluation' AND value = '0'))
     ORDER BY id";

/// The open requests to the user of which the student did not submit the self-evaluation, unless
/// the user wants to see them (spec 091). The same as in `EVALUATIONS`.
pub(crate) const UNREADY: &str = "SELECT r.review_request_id
     FROM received_requests r JOIN unfinished_requests USING (review_request_id)
     WHERE r.status IN ('not_started', 'in_progress') AND NOT EXISTS (
         SELECT 1 FROM settings WHERE key = 'hide_without_self_evaluation' AND value = '0')";

impl OverviewStore for Database {
    fn overview(&self, skills: &[Skill], period: Period) -> Result<Overview, StoreError> {
        let user = self.setting(USER_NAME);
        let mut connection = self.shown_connection();
        // One transaction, so that a fetch round cannot change anything halfway.
        let db = connection.transaction()?;
        let input = RulesInput::read(&db, user.clone())?;
        let rules = input.rules(skills, period);
        Ok(Overview {
            students: students(&db, &rules)?,
            own_guilds: own_guilds(&db, user.as_deref())?,
            user,
            guilds: all(
                &db,
                "SELECT id, code, name, color FROM guilds ORDER BY code",
                |row| guild(row, 0),
            )?,
            squads: all(
                &db,
                "SELECT id, name, full_name, display_name FROM squads ORDER BY full_name",
                |row| squad(row, 0),
            )?,
            tracks: items(&db, "track")?,
            tribes: items(&db, "tribe")?,
            custom_columns: columns(&db)?,
        })
    }

    fn set_hidden(&self, student: i64, is_hidden: bool) -> Result<(), StoreError> {
        let sql = "UPDATE students SET is_hidden = ?1 WHERE id = ?2";
        self.connection()
            .execute(sql, params![is_hidden, student])?;
        Ok(())
    }

    fn saved_filters(&self, table: StudentTable) -> HashMap<String, String> {
        self.saved_map(filters_key(table))
    }

    fn save_filters(
        &self,
        table: StudentTable,
        filters: &HashMap<String, String>,
    ) -> Result<(), StoreError> {
        self.save_map(filters_key(table), filters)
    }

    fn column_choices(&self, table: StudentTable) -> HashMap<String, bool> {
        if table == StudentTable::List {
            return self.hidden_in_list();
        }
        let stored = self.json(COLUMNS);
        stored.map(column_choices).unwrap_or_default()
    }

    fn save_column_choices(
        &self,
        table: StudentTable,
        choices: &HashMap<String, bool>,
    ) -> Result<(), StoreError> {
        if table == StudentTable::List {
            let hidden = choices.iter().filter(|(_, is_on)| !**is_on);
            let mut hidden: Vec<&String> = hidden.map(|(key, _)| key).collect();
            hidden.sort();
            let hidden = serde_json::json!({ "hidden": hidden });
            return self.set_setting(LIST_HIDDEN, &hidden.to_string());
        }
        self.set_setting(COLUMNS, &serde_json::to_string(choices)?)
    }

    fn column_order(&self) -> Vec<String> {
        self.saved_list(COLUMN_ORDER).unwrap_or_default()
    }

    fn save_column_order(&self, order: &[String]) -> Result<(), StoreError> {
        self.set_setting(COLUMN_ORDER, &serde_json::to_string(order)?)
    }

    fn colours_off(&self) -> Vec<String> {
        self.saved_list(COLOURS_OFF).unwrap_or_default()
    }

    fn save_colours_off(&self, kinds: &[String]) -> Result<(), StoreError> {
        self.set_setting(COLOURS_OFF, &serde_json::to_string(kinds)?)
    }

    fn saved_list(&self, key: &str) -> Option<Vec<String>> {
        words(&self.json(key)?)
    }

    fn saved_map(&self, key: &str) -> HashMap<String, String> {
        let Some(Value::Object(words)) = self.json(key) else {
            return HashMap::new();
        };
        let words = words.into_iter();
        words
            .filter_map(|(key, value)| Some((key, value.as_str()?.to_string())))
            .collect()
    }

    fn save_map(&self, key: &str, words: &HashMap<String, String>) -> Result<(), StoreError> {
        self.set_setting(key, &serde_json::to_string(words)?)
    }

    fn save_list(&self, key: &str, words: &[&str]) -> Result<(), StoreError> {
        self.set_setting(key, &serde_json::to_string(words)?)
    }
}

/// The columns that the user turned on or off.
fn column_choices(stored: Value) -> HashMap<String, bool> {
    match stored {
        Value::Object(choices) => {
            let choices = choices.into_iter();
            choices
                .filter_map(|(key, is_on)| Some((key, is_on.as_bool()?)))
                .collect()
        }
        // Before spec 019: the columns that were on. The others were turned off then.
        Value::Array(on) => {
            let extra = [
                "coach",
                "coach_full",
                "guild_master",
                "guild_master_full",
                "track",
            ];
            let mut choices: HashMap<_, _> = extra.map(|key| (key.to_string(), false)).into();
            let on = on.iter().filter_map(Value::as_str);
            let on = on.filter(|key| !NOT_IN_OLD_LISTS.contains(key));
            choices.extend(on.map(|key| (key.to_string(), true)));
            choices
        }
        _ => HashMap::new(),
    }
}

/// None when it is something else than a list.
fn words(stored: &Value) -> Option<Vec<String>> {
    let words = stored.as_array()?.iter().filter_map(Value::as_str);
    Some(words.map(Into::into).collect())
}

/// Once, there was a setting for the compact table alone (spec 082, F12). Project, Semester and
/// Rol take their choice from it, and come after Gilde in an order that was saved without them.
pub(crate) fn merge_compact_columns(db: &Connection) -> rusqlite::Result<()> {
    let stored = |key: &str| -> rusqlite::Result<Option<Value>> {
        let sql = "SELECT value FROM settings WHERE key = ?1";
        let text: Option<Option<String>> = db.query_row(sql, [key], |row| row.get(0)).optional()?;
        // Something that cannot be read still has to go.
        let text = text.map(Option::unwrap_or_default);
        Ok(text.map(|text| serde_json::from_str(&text).unwrap_or_default()))
    };
    let save = |key: &str, value: Value| {
        let sql = "INSERT INTO settings (key, value) VALUES (?1, ?2)
                   ON CONFLICT(key) DO UPDATE SET value = excluded.value";
        db.execute(sql, params![key, value.to_string()])
    };
    if let Some(compact) = stored(COMPACT_COLUMNS)? {
        if let Some(on) = words(&compact["on"]) {
            let choices = stored(COLUMNS)?.map(column_choices);
            let mut choices = choices.unwrap_or_default();
            for key in FROM_COMPACT {
                let is_on = on.iter().any(|on| on == key);
                choices.entry(key.into()).or_insert(is_on);
            }
            save(COLUMNS, choices.into_iter().collect())?;
        }
        let sql = "DELETE FROM settings WHERE key = ?1";
        db.execute(sql, [COMPACT_COLUMNS])?;
    }
    let order = stored(COLUMN_ORDER)?.and_then(|order| words(&order));
    let mut order = order.unwrap_or_default();
    if order.is_empty() || order.iter().any(|key| FROM_COMPACT.contains(&&**key)) {
        return Ok(());
    }
    let guild = order.iter().position(|key| key == "guild");
    let place = guild.map_or(order.len(), |guild| guild + 1);
    order.splice(place..place, FROM_COMPACT.map(String::from));
    save(COLUMN_ORDER, order.into())?;
    Ok(())
}

/// What the rules need from the database.
pub(crate) struct RulesInput {
    user: Option<String>,
    to_me: Option<HashSet<i64>>,
    excluded: Vec<String>,
}

impl RulesInput {
    pub(crate) fn read(db: &Connection, user: Option<String>) -> rusqlite::Result<Self> {
        Ok(Self {
            user,
            to_me: requests_to_me(db)?,
            excluded: all(db, "SELECT name_key FROM excluded_assessors", |row| {
                row.get(0)
            })?,
        })
    }

    pub(crate) fn rules<'a>(&'a self, skills: &'a [Skill], period: Period) -> Rules<'a> {
        let excluded = self.excluded.iter().map(String::as_str);
        let user = self.user.as_deref();
        Rules::new(skills, period, excluded, self.to_me.as_ref(), user)
    }
}

fn filters_key(table: StudentTable) -> &'static str {
    match table {
        StudentTable::Overview => "filters_overview",
        StudentTable::Evaluations => "filters_evaluations",
        StudentTable::List => "filters_students",
    }
}

impl Database {
    fn hidden_in_list(&self) -> HashMap<String, bool> {
        let keys = |keys: &[Value]| -> Vec<String> {
            let keys = keys.iter().filter_map(Value::as_str);
            keys.map(Into::into).collect()
        };
        let standard = LIST_STANDARD_HIDDEN.map(String::from);
        let hidden = match self.json(LIST_HIDDEN) {
            Some(Value::Object(stored)) => {
                let stored = stored.get("hidden").and_then(Value::as_array);
                stored.map(|hidden| keys(hidden)).unwrap_or_default()
            }
            // From before the columns with full names.
            Some(Value::Array(hidden)) => [keys(&hidden), standard.into()].concat(),
            _ => standard.into(),
        };
        hidden.into_iter().map(|key| (key, false)).collect()
    }

    fn json(&self, key: &str) -> Option<Value> {
        serde_json::from_str(&self.setting(key)?).ok()
    }
}

/// The rows of a query, by the student in their first column.
pub(crate) fn per_student<T>(
    db: &Connection,
    sql: &str,
    mut read: impl FnMut(&Row) -> rusqlite::Result<T>,
) -> rusqlite::Result<HashMap<i64, Vec<T>>> {
    let mut found: HashMap<i64, Vec<T>> = HashMap::new();
    for (student, value) in all(db, sql, |row| Ok((row.get(0)?, read(row)?)))? {
        found.entry(student).or_default().push(value);
    }
    Ok(found)
}

/// The requests in which the part of the user is still to do. None when they were never fetched
/// (spec 046, F1).
fn requests_to_me(db: &Connection) -> rusqlite::Result<Option<HashSet<i64>>> {
    let were_fetched: bool = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM settings WHERE key = 'requests_last_fetched'
                        AND value IS NOT NULL)",
        [],
        |row| row.get(0),
    )?;
    let requests: Vec<(i64, String)> = all(
        db,
        "SELECT review_request_id, status FROM received_requests",
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    if !were_fetched && requests.is_empty() {
        return Ok(None);
    }
    let open = requests
        .into_iter()
        .filter(|(_, status)| matches!(status.as_str(), "not_started" | "in_progress"));
    Ok(Some(open.map(|(id, _)| id).collect()))
}

/// The guilds at the name of the user in the list of guild masters (spec 019, F6).
fn own_guilds(db: &Connection, user: Option<&str>) -> rusqlite::Result<Vec<Guild>> {
    let user = user.map(normalize_name).filter(|user| !user.is_empty());
    let guilds: Vec<(String, Guild)> = all(
        db,
        "SELECT s.name, g.id, g.code, g.name, g.color FROM staff_guilds sg
         JOIN staff s ON s.id = sg.staff_id AND s.is_guild_master = 1
         JOIN guilds g ON g.id = sg.guild_id ORDER BY g.code",
        |row| Ok((row.get(0)?, guild(row, 1)?)),
    )?;
    let mut own: Vec<Guild> = Vec::new();
    for (master, guild) in guilds {
        if user == Some(normalize_name(&master)) && !own.contains(&guild) {
            own.push(guild);
        }
    }
    Ok(own)
}

pub(crate) fn students(db: &Connection, rules: &Rules) -> rusqlite::Result<Vec<StudentRow>> {
    let mut evaluations = per_student(db, EVALUATIONS, evaluation)?;
    let mut guilds = per_student(
        db,
        "SELECT sg.student_id, g.id, g.code, g.name, g.color, s.id, s.name, s.first_name
         FROM student_guilds sg JOIN guilds g ON g.id = sg.guild_id
         LEFT JOIN staff s ON s.id = sg.guild_master_id ORDER BY g.code",
        |row| {
            Ok(StudentGuild {
                guild: guild(row, 1)?,
                master: optional(row, 5, person)?,
            })
        },
    )?;
    // The value of a choice column is the id of an item (spec 024).
    let mut custom = per_student(
        db,
        "SELECT v.student_id, v.column_id, v.value, c.type = 'choice',
                i.id, i.code, i.description, i.position
         FROM custom_values v JOIN custom_columns c ON c.id = v.column_id
         LEFT JOIN choice_lists l ON l.column_id = c.id
         LEFT JOIN choice_items i ON i.list_id = l.id AND CAST(i.id AS TEXT) = v.value",
        |row| {
            let value = if row.get(3)? {
                optional(row, 4, choice)?.map(CustomValue::Choice)
            } else {
                Some(CustomValue::Text(row.get(2)?))
            };
            Ok((row.get(1)?, value))
        },
    )?;
    all(
        db,
        "SELECT s.id, s.name, s.semester, s.start_date, s.end_date, s.has_access, s.is_hidden,
                sq.id, sq.name, sq.full_name, sq.display_name, c.id, c.name, c.first_name,
                t.id, t.code, t.description, t.position, r.id, r.code, r.description, r.position,
                tr.id, tr.code, tr.description, tr.position, s.portflow_user_id IS NOT NULL
         FROM students s
         LEFT JOIN squads sq ON sq.id = s.squad_id
         LEFT JOIN staff c ON c.id = s.coach_id
         LEFT JOIN choice_items t ON t.id = s.track_id
         LEFT JOIN choice_items r ON r.id = s.squad_role_id
         LEFT JOIN choice_items tr ON tr.id = s.tribe_id
         ORDER BY s.name COLLATE NOCASE, s.id",
        |row| {
            let id = row.get(0)?;
            let (semester, has_access) = (row.get(2)?, row.get(5)?);
            let (start, end): (Option<String>, Option<String>) = (row.get(3)?, row.get(4)?);
            let student = Student {
                semester,
                start_date: start.as_deref(),
                end_date: end.as_deref(),
                has_access,
            };
            let evaluations = evaluations.remove(&id).unwrap_or_default();
            Ok(StudentRow {
                id,
                name: row.get(1)?,
                semester,
                squad: optional(row, 7, squad)?,
                squad_role: optional(row, 18, choice)?,
                track: optional(row, 14, choice)?,
                tribe: optional(row, 22, choice)?,
                guilds: guilds.remove(&id).unwrap_or_default(),
                coach: optional(row, 11, person)?,
                is_linked: row.get(26)?,
                has_access,
                is_hidden: row.get(6)?,
                progress: rules.progress(student, &evaluations),
                custom: {
                    let values = custom.remove(&id).unwrap_or_default().into_iter();
                    let filled = values.filter_map(|(column, value)| Some((column, value?)));
                    filled.collect()
                },
            })
        },
    )
}

/// From a LEFT JOIN: None when the first of its columns is empty.
fn optional<T>(
    row: &Row,
    from: usize,
    read: fn(&Row, usize) -> rusqlite::Result<T>,
) -> rusqlite::Result<Option<T>> {
    let id: Option<i64> = row.get(from)?;
    id.map(|_| read(row, from)).transpose()
}

pub(crate) fn evaluation(row: &Row) -> rusqlite::Result<Evaluation> {
    let kind: String = row.get(3)?;
    let reviewers: Option<String> = row.get(10)?;
    let reviewers = reviewers.and_then(|names| serde_json::from_str(&names).ok());
    Ok(Evaluation {
        id: row.get(1)?,
        skill: row.get(2)?,
        kind: if kind == "self" {
            Kind::SelfEvaluation
        } else {
            Kind::Assessed
        },
        level: row.get(4)?,
        date: row.get(5)?,
        assessor: row.get(6)?,
        request_id: row.get(7)?,
        request_title: row.get(8)?,
        request_status: row.get(9)?,
        open_reviewers: reviewers.unwrap_or_default(),
    })
}

pub(crate) fn guild(row: &Row, from: usize) -> rusqlite::Result<Guild> {
    Ok(Guild {
        id: row.get(from)?,
        code: row.get(from + 1)?,
        name: row.get(from + 2)?,
        colour: row.get(from + 3)?,
    })
}

pub(crate) fn squad(row: &Row, from: usize) -> rusqlite::Result<Squad> {
    Ok(Squad {
        id: row.get(from)?,
        name: row.get(from + 1)?,
        full_name: row.get(from + 2)?,
        display_name: row.get(from + 3)?,
    })
}

pub(crate) fn choice(row: &Row, from: usize) -> rusqlite::Result<Choice> {
    Ok(Choice {
        id: row.get(from)?,
        code: row.get(from + 1)?,
        description: row.get(from + 2)?,
        position: row.get(from + 3)?,
    })
}

pub(crate) fn person(row: &Row, from: usize) -> rusqlite::Result<Person> {
    Ok(Person {
        id: row.get(from)?,
        name: row.get(from + 1)?,
        first_name: row.get(from + 2)?,
    })
}
