//! Brings a database of any released version (0.9.0 and later) up to date, on every start.
//!
//! There are no numbered migrations: it looks at what is missing. `schema.sql` is the one of
//! `dashboard/db.py`, as long as both apps exist.

use domain::{
    DEFAULT_GUILD_COLOUR, ListItem, ListKind, PREVIOUS_INSTRUCTION, StoreError, asks_for_a_level,
    extended_instruction, open_ict,
};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::overview::merge_compact_columns;
use crate::own_columns::{LISTS, add_item, adopt_tribe_column};

const SCHEMA: &str = include_str!("schema.sql");
/// Only for this app.
const OWN: [&str; 4] = [
    include_str!("asking.sql"),
    include_str!("search_index.sql"),
    include_str!("themes.sql"),
    include_str!("unfinished.sql"),
];

/// Columns that came after their table was first released.
const ADDED_COLUMNS: &[(&str, &str, &str)] = &[
    ("students", "end_date", "TEXT"),
    (
        "students",
        "tribe_id",
        "INTEGER REFERENCES choice_items(id) ON DELETE SET NULL",
    ),
    ("student_portfolios", "signature", "TEXT"),
    ("evaluations", "text", "TEXT"),
    ("evaluations", "open_reviewers", "TEXT"),
    ("evidence_comments", "version", "INTEGER"),
    ("received_requests", "note", "TEXT"),
    ("received_requests", "invitation_id", "INTEGER"),
    ("review_draft_extras", "submitted_at", "TEXT"),
    ("ai_advice", "service", "TEXT NOT NULL DEFAULT 'lokaal'"),
    ("ai_advice", "seconds", "INTEGER"),
    ("ai_advice", "prompt", "TEXT"),
    ("ai_advice", "conversation", "TEXT NOT NULL DEFAULT '[]'"),
    ("ai_advice", "names", "TEXT NOT NULL DEFAULT '{}'"),
    ("ai_advice", "judgment", "TEXT NOT NULL DEFAULT '{}'"),
];

/// A name that comes in whole is split at the first space (spec 006, F20).
const AFTER_COLUMNS: &str = "
CREATE UNIQUE INDEX IF NOT EXISTS idx_students_portflow_user
    ON students(portflow_user_id) WHERE portflow_user_id IS NOT NULL;
CREATE TRIGGER IF NOT EXISTS staff_split_name AFTER INSERT ON staff WHEN NEW.first_name = '' BEGIN
    UPDATE staff SET
        first_name = CASE WHEN instr(name, ' ') > 0
            THEN substr(name, 1, instr(name, ' ') - 1) ELSE name END,
        last_name = CASE WHEN instr(name, ' ') > 0
            THEN substr(name, instr(name, ' ') + 1) ELSE '' END
    WHERE id = NEW.id;
END;";

pub fn run(connection: &mut Connection) -> Result<(), StoreError> {
    let db = connection.transaction()?;
    if exists(
        &db,
        "SELECT 1 FROM sqlite_master WHERE name = ?1",
        "professional_roles",
    )? {
        return Err("this database is older than version 0.9.0, the first release".into());
    }
    db.execute_batch(SCHEMA)?;
    for own in OWN {
        db.execute_batch(own)?;
    }
    for (table, column, definition) in ADDED_COLUMNS {
        let sql = format!("SELECT 1 FROM pragma_table_info('{table}') WHERE name = ?1");
        if !exists(&db, &sql, column)? {
            db.execute_batch(&format!(
                "ALTER TABLE {table} ADD COLUMN {column} {definition}"
            ))?;
        }
    }
    db.execute_batch(AFTER_COLUMNS)?;
    add_lists(&db)?;
    once(&db, "track_duaal_added", add_duaal)?;
    once(&db, "guild_colors_lef", colour_guilds)?;
    once(&db, "tribe_column_adopted", adopt_tribe_column)?;
    // The order matters: the first can take away what the second looks for.
    once(&db, "ai_prompt_replaced", replace_instruction)?;
    once(&db, "ai_prompt_extended_075", extend_instruction)?;
    once(&db, "unfinished_requests_known", fetch_everyone)?;
    once(&db, "agent_switch_added", keep_agent)?;
    merge_compact_columns(&db)?;
    Ok(db.commit()?)
}

fn exists(db: &Connection, sql: &str, value: &str) -> rusqlite::Result<bool> {
    db.prepare(sql)?.exists(params![value])
}

/// Does something one time in the life of a database; a setting remembers it.
fn once(
    db: &Transaction,
    setting: &str,
    work: impl FnOnce(&Transaction) -> rusqlite::Result<()>,
) -> rusqlite::Result<()> {
    if exists(db, "SELECT 1 FROM settings WHERE key = ?1", setting)? {
        return Ok(());
    }
    work(db)?;
    db.execute(
        "INSERT INTO settings (key, value) VALUES (?1, '1')",
        params![setting],
    )?;
    Ok(())
}

/// Spec 088, F1: whoever asked something before keeps the page in the menu.
fn keep_agent(db: &Transaction) -> rusqlite::Result<()> {
    db.execute(
        "INSERT OR IGNORE INTO settings (key, value)
         SELECT 'uses_agent', '1' WHERE EXISTS (SELECT 1 FROM ask_talks)",
        [],
    )?;
    Ok(())
}

/// Spec 091: without a fingerprint, the next round fetches a student fully.
fn fetch_everyone(db: &Transaction) -> rusqlite::Result<()> {
    db.execute("UPDATE student_portfolios SET signature = NULL", [])?;
    Ok(())
}

/// The choice lists every dashboard has (spec 024, L5, L6).
fn add_lists(db: &Transaction) -> rusqlite::Result<()> {
    for (key, kind, _) in LISTS {
        if exists(db, "SELECT 1 FROM choice_lists WHERE kind = ?1", key)? {
            continue;
        }
        db.execute("INSERT INTO choice_lists (kind) VALUES (?1)", params![key])?;
        let list = db.last_insert_rowid();
        for (code, description) in kind.standard() {
            add_item(db, list, code, description)?;
        }
    }
    Ok(())
}

/// Spec 049, F2: an older list "Invulling" gets Duaal at the end.
fn add_duaal(db: &Transaction) -> rusqlite::Result<()> {
    db.execute(
        "INSERT INTO choice_items (list_id, code, description, position)
         SELECT id, 'Duaal', 'Duaal',
             (SELECT COALESCE(MAX(position), -1) + 1 FROM choice_items WHERE list_id = l.id)
         FROM choice_lists l
         WHERE kind = 'track' AND NOT EXISTS
             (SELECT 1 FROM choice_items WHERE list_id = l.id AND lower(code) = 'duaal')",
        [],
    )?;
    Ok(())
}

/// Spec 067, F13: an instruction that asks the AI for a level makes way for the standard one.
fn replace_instruction(db: &Transaction) -> rusqlite::Result<()> {
    change_instruction(db, |own| asks_for_a_level(own).then(String::new))
}

/// Spec 075, F7.
fn extend_instruction(db: &Transaction) -> rusqlite::Result<()> {
    change_instruction(db, extended_instruction)
}

/// The old one is kept to copy from.
fn change_instruction(
    db: &Transaction,
    change: impl FnOnce(&str) -> Option<String>,
) -> rusqlite::Result<()> {
    let sql = "SELECT value FROM settings WHERE key = 'ai_prompt'";
    let own: Option<Option<String>> = db.query_row(sql, [], |row| row.get(0)).optional()?;
    let own = own.flatten().unwrap_or_default().replace("\r\n", "\n");
    let own = own.trim();
    if own.is_empty() {
        return Ok(());
    }
    if let Some(new) = change(own) {
        let sql = "INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)";
        db.execute(sql, params![PREVIOUS_INSTRUCTION, own])?;
        db.execute(sql, params!["ai_prompt", new])?;
    }
    Ok(())
}

/// Spec 048, F2: guilds that still have the standard colour get the one of LEF.
fn colour_guilds(db: &Transaction) -> rusqlite::Result<()> {
    for item in open_ict(ListKind::Guilds) {
        let ListItem::Guild(guild) = item else {
            continue;
        };
        db.execute(
            "UPDATE guilds SET color = ?1 WHERE upper(code) = ?2 AND upper(color) = ?3",
            params![guild.colour, guild.code, DEFAULT_GUILD_COLOUR],
        )?;
    }
    Ok(())
}
