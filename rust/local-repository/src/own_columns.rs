//! The user's own columns and the choice lists (specs 024, 026, 049 and 072).

use std::collections::HashMap;

use domain::{
    Choice, ChoiceList, ChoiceListKind, ColumnDetails, ColumnKind, ColumnStore, CustomColumn,
    Direction, ListedChoice, ListedColumn, StoreError,
};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::Database;
use crate::database::all;
use crate::overview::choice;

/// The lists that every dashboard has, as they are stored, with their names.
pub(crate) const LISTS: [(&str, ChoiceListKind, &str); 3] = [
    ("track", ChoiceListKind::Track, "Invulling"),
    ("squad_role", ChoiceListKind::SquadRole, "Rol in de squad"),
    ("tribe", ChoiceListKind::Tribe, "Tribe"),
];

impl ColumnStore for Database {
    fn own_columns(&self) -> Result<Vec<ListedColumn>, StoreError> {
        let mut connection = self.shown_connection();
        let db = connection.transaction()?;
        let students = "SELECT column_id, COUNT(*) FROM custom_values GROUP BY column_id";
        let students = all(&db, students, |row| {
            Ok((row.get(0)?, row.get::<_, u32>(1)? as usize))
        })?;
        let students: HashMap<i64, usize> = students.into_iter().collect();
        let columns = columns(&db)?.into_iter().map(|column| ListedColumn {
            students: students.get(&column.id).copied().unwrap_or_default(),
            column,
        });
        Ok(columns.collect())
    }

    fn save_column(&self, id: Option<i64>, details: &ColumnDetails) -> Result<(), StoreError> {
        let mut connection = self.connection();
        let db = connection.transaction()?;
        let ColumnDetails {
            code,
            name,
            description,
            kind,
        } = details;
        if let Some(id) = id {
            let changed = db.execute(
                "UPDATE custom_columns SET code = ?1, name = ?2, description = ?3 WHERE id = ?4",
                params![code, name, description, id],
            )?;
            if changed == 0 {
                return Err("this column is no longer there".into());
            }
        } else {
            db.execute(
                "INSERT INTO custom_columns (code, name, description, type, position)
                 VALUES (?1, ?2, ?3, ?4,
                     (SELECT COALESCE(MAX(position), -1) + 1 FROM custom_columns))",
                params![code, name, description, kind_key(*kind)],
            )?;
            if *kind == ColumnKind::Choice {
                let column = db.last_insert_rowid();
                db.execute(
                    "INSERT INTO choice_lists (kind, column_id) VALUES ('column', ?1)",
                    params![column],
                )?;
            }
        }
        Ok(db.commit()?)
    }

    fn move_column(&self, id: i64, direction: Direction) -> Result<(), StoreError> {
        let mut connection = self.connection();
        let db = connection.transaction()?;
        let order = "SELECT id FROM custom_columns ORDER BY position, id";
        let order = all(&db, order, |row| row.get(0))?;
        renumber(&db, "custom_columns", order, id, direction)?;
        Ok(db.commit()?)
    }

    fn delete_column(&self, id: i64) -> Result<(), StoreError> {
        // The values and the list follow from the foreign keys in the schema.
        let sql = "DELETE FROM custom_columns WHERE id = ?1";
        self.connection().execute(sql, params![id])?;
        Ok(())
    }

    fn choice_lists(&self) -> Result<Vec<ChoiceList>, StoreError> {
        let mut connection = self.shown_connection();
        let db = connection.transaction()?;
        let mut choices: HashMap<i64, Vec<ListedChoice>> = HashMap::new();
        let listed = all(
            &db,
            "SELECT i.id, i.code, i.description, i.position, i.list_id,
                    (SELECT COUNT(*) FROM students
                     WHERE i.id IN (track_id, squad_role_id, tribe_id))
                    + (SELECT COUNT(*) FROM custom_values v
                       WHERE v.column_id = l.column_id AND v.value = CAST(i.id AS TEXT))
             FROM choice_items i JOIN choice_lists l ON l.id = i.list_id
             ORDER BY i.position, i.id",
            |row| {
                let choice = choice(row, 0)?;
                let students = row.get::<_, u32>(5)? as usize;
                Ok((row.get(4)?, ListedChoice { choice, students }))
            },
        )?;
        for (list, choice) in listed {
            choices.entry(list).or_default().push(choice);
        }
        let mut lists = Vec::new();
        for (key, kind, name) in LISTS {
            let id = list_id(&db, key)?;
            lists.push((id, kind, name.to_string()));
        }
        lists.extend(all(
            &db,
            "SELECT l.id, c.id, c.name FROM choice_lists l
             JOIN custom_columns c ON c.id = l.column_id ORDER BY c.position, c.id",
            |row| {
                let kind = ChoiceListKind::Column(row.get(1)?);
                Ok((row.get(0)?, kind, row.get(2)?))
            },
        )?);
        let lists = lists.into_iter().map(|(id, kind, name)| ChoiceList {
            id,
            kind,
            name,
            choices: choices.remove(&id).unwrap_or_default(),
        });
        Ok(lists.collect())
    }

    fn add_choice(&self, list: i64, code: &str, description: &str) -> Result<(), StoreError> {
        add_item(&self.connection(), list, code, description)?;
        Ok(())
    }

    fn change_choice(&self, id: i64, code: &str, description: &str) -> Result<(), StoreError> {
        let sql = "UPDATE choice_items SET code = ?1, description = ?2 WHERE id = ?3";
        match self
            .connection()
            .execute(sql, params![code, description, id])?
        {
            0 => Err("this choice is no longer there".into()),
            _ => Ok(()),
        }
    }

    fn move_choice(&self, id: i64, direction: Direction) -> Result<(), StoreError> {
        let mut connection = self.connection();
        let db = connection.transaction()?;
        let order = db
            .prepare(
                "SELECT id FROM choice_items
                 WHERE list_id = (SELECT list_id FROM choice_items WHERE id = ?1)
                 ORDER BY position, id",
            )?
            .query_map(params![id], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        renumber(&db, "choice_items", order, id, direction)?;
        Ok(db.commit()?)
    }

    fn delete_choice(&self, id: i64) -> Result<(), StoreError> {
        let mut connection = self.connection();
        let db = connection.transaction()?;
        // A cell holds the id as text, so no foreign key empties it. For the lists that every
        // dashboard has, a foreign key does.
        db.execute(
            "DELETE FROM custom_values WHERE value = CAST(?1 AS TEXT) AND column_id =
                 (SELECT l.column_id FROM choice_lists l
                  JOIN choice_items i ON i.list_id = l.id WHERE i.id = ?1)",
            params![id],
        )?;
        db.execute("DELETE FROM choice_items WHERE id = ?1", params![id])?;
        Ok(db.commit()?)
    }
}

fn kind_key(kind: ColumnKind) -> &'static str {
    match kind {
        ColumnKind::Percentage => "percentage",
        ColumnKind::Text => "text",
        ColumnKind::Choice => "choice",
    }
}

pub(crate) fn list_id(db: &Connection, key: &str) -> rusqlite::Result<i64> {
    let sql = "SELECT id FROM choice_lists WHERE kind = ?1";
    db.query_row(sql, params![key], |row| row.get(0))
}

/// At the end of the list. Returns the id.
pub(crate) fn add_item(
    db: &Connection,
    list: i64,
    code: &str,
    description: &str,
) -> rusqlite::Result<i64> {
    db.execute(
        "INSERT INTO choice_items (list_id, code, description, position) VALUES (?1, ?2, ?3,
             (SELECT COALESCE(MAX(position), -1) + 1 FROM choice_items WHERE list_id = ?1))",
        params![list, code, description],
    )?;
    Ok(db.last_insert_rowid())
}

/// The user's own columns in their order, with their choices.
pub(crate) fn columns(db: &Connection) -> rusqlite::Result<Vec<CustomColumn>> {
    let mut choices: HashMap<i64, Vec<Choice>> = HashMap::new();
    let items = all(
        db,
        "SELECT i.id, i.code, i.description, i.position, l.column_id FROM choice_items i
         JOIN choice_lists l ON l.id = i.list_id AND l.column_id IS NOT NULL
         ORDER BY i.position, i.id",
        |row| Ok((row.get(4)?, choice(row, 0)?)),
    )?;
    for (column, item) in items {
        choices.entry(column).or_default().push(item);
    }
    all(
        db,
        "SELECT id, code, name, description, type FROM custom_columns ORDER BY position, id",
        |row| {
            let id = row.get(0)?;
            let kind: String = row.get(4)?;
            Ok(CustomColumn {
                id,
                details: ColumnDetails {
                    code: row.get(1)?,
                    name: row.get(2)?,
                    description: row.get(3)?,
                    kind: match kind.as_str() {
                        "percentage" => ColumnKind::Percentage,
                        "choice" => ColumnKind::Choice,
                        _ => ColumnKind::Text,
                    },
                },
                choices: choices.remove(&id).unwrap_or_default(),
            })
        },
    )
}

/// An empty value clears it.
pub(crate) fn set_value(
    db: &Transaction,
    student: i64,
    column: i64,
    value: &str,
) -> rusqlite::Result<()> {
    if value.is_empty() {
        let clear = "DELETE FROM custom_values WHERE student_id = ?1 AND column_id = ?2";
        db.execute(clear, params![student, column])?;
    } else {
        db.execute(
            "INSERT INTO custom_values (student_id, column_id, value) VALUES (?1, ?2, ?3)
             ON CONFLICT (student_id, column_id) DO UPDATE SET value = excluded.value",
            params![student, column, value],
        )?;
    }
    Ok(())
}

pub(crate) fn values_of(db: &Connection, student: i64) -> rusqlite::Result<Vec<(i64, String)>> {
    db.prepare("SELECT column_id, value FROM custom_values WHERE student_id = ?1 ORDER BY 1")?
        .query_map(params![student], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect()
}

/// Moves one row, and gives all of them a position from zero.
fn renumber(
    db: &Transaction,
    table: &str,
    mut order: Vec<i64>,
    id: i64,
    direction: Direction,
) -> rusqlite::Result<()> {
    let Some(place) = order.iter().position(|other| *other == id) else {
        return Ok(());
    };
    let other = match direction {
        Direction::Up => place.checked_sub(1),
        Direction::Down => Some(place + 1).filter(|place| *place < order.len()),
    };
    let Some(other) = other else {
        return Ok(());
    };
    order.swap(place, other);
    let mut update = db.prepare(&format!("UPDATE {table} SET position = ?1 WHERE id = ?2"))?;
    for (position, id) in (0_i64..).zip(order) {
        update.execute(params![position, id])?;
    }
    Ok(())
}

/// Spec 072, F5, F6: the choice column "Tribe" that the user made before the field existed. Its
/// items keep their ids, so remembered filters stay right.
pub(crate) fn adopt_tribe_column(db: &Transaction) -> rusqlite::Result<()> {
    let own = all(
        db,
        "SELECT c.id, c.name, l.id FROM custom_columns c
         LEFT JOIN choice_lists l ON l.column_id = c.id
         WHERE c.type = 'choice' AND c.is_demo = 0 ORDER BY c.position, c.id",
        |row| {
            let name: String = row.get(1)?;
            Ok((row.get::<_, i64>(0)?, name, row.get::<_, Option<i64>>(2)?))
        },
    )?;
    let mut own = own.into_iter();
    let Some((column, _, list)) = own.find(|(_, name, _)| name.trim().to_lowercase() == "tribe")
    else {
        return Ok(());
    };
    if let Some(list) = list {
        db.execute(
            "UPDATE choice_items SET list_id = ?1 WHERE list_id = ?2",
            params![list_id(db, "tribe")?, list],
        )?;
        db.execute(
            "UPDATE students SET tribe_id =
                 (SELECT i.id FROM custom_values v JOIN choice_items i
                      ON CAST(i.id AS TEXT) = v.value
                  WHERE v.student_id = students.id AND v.column_id = ?1)",
            params![column],
        )?;
    }
    move_settings(db, column)?;
    db.execute("DELETE FROM custom_columns WHERE id = ?1", params![column])?;
    Ok(())
}

const COLUMNS: &str = "overview_visible_columns";

/// What was remembered about the own column now is about the field.
fn move_settings(db: &Transaction, column: i64) -> rusqlite::Result<()> {
    use serde_json::{Map, Value};

    fn renamed(value: Value, old: &[String; 2]) -> Value {
        let name = |text: String| {
            if old.contains(&text) {
                "tribe".into()
            } else {
                text
            }
        };
        match value {
            Value::String(text) => Value::String(name(text)),
            Value::Array(items) => items.into_iter().map(|item| renamed(item, old)).collect(),
            Value::Object(items) => items
                .into_iter()
                .map(|(key, item)| (name(key), renamed(item, old)))
                .collect(),
            other => other,
        }
    }

    let old = [format!("kolom{column}"), format!("custom:{column}")];
    let read = |key: &str| -> rusqlite::Result<Option<Value>> {
        let sql = "SELECT value FROM settings WHERE key = ?1";
        let text: Option<String> = db
            .query_row(sql, params![key], |row| row.get(0))
            .optional()?;
        Ok(text.and_then(|text| serde_json::from_str(&text).ok()))
    };
    let write = |key: &str, value: Value| {
        db.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, value.to_string()],
        )
    };
    for key in [
        "filters_overview",
        "filters_students",
        "filters_evaluations",
        "list_hidden_columns",
        // Of the Python app, until its columns are translated (spec 082).
        "compact_table_columns",
        "detailed_table_order",
        COLUMNS,
    ] {
        if let Some(value) = read(key)? {
            write(key, renamed(value, &old))?;
        }
    }
    // An own column shows unless it was turned off; the field only shows when it was turned on.
    let mut visible = match read(COLUMNS)? {
        None => Map::new(),
        Some(Value::Object(visible)) => visible,
        Some(_) => return Ok(()),
    };
    if !visible.contains_key("tribe") {
        visible.insert("tribe".into(), true.into());
        write(COLUMNS, Value::Object(visible))?;
    }
    Ok(())
}
