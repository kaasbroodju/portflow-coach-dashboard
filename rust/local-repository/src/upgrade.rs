//! Brings a database of any released version (0.9.0 and later) up to date, on every start.
//!
//! There are no numbered migrations: it looks at what is missing. `schema.sql` is the one of
//! `dashboard/db.py`, as long as both apps exist.

use domain::StoreError;
use rusqlite::{Connection, Transaction, params};

const SCHEMA: &str = include_str!("schema.sql");
const GUILDS: &str = include_str!("../../../docs/gildes-openict.md");
const DEFAULT_GUILD_COLOUR: &str = "#909DB9";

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

/// The choice lists every dashboard has, with the standard items of Open-ICT (spec 024, L5, L6).
const LISTS: &[(&str, &[(&str, &str)])] = &[
    (
        "track",
        &[
            ("Open projecten", "Open Projecten (jaar 2)"),
            (
                "Open innovatieproject",
                "Open Innovatieproject (semester 5, 6 of 7)",
            ),
            ("Stage", "Stage (semester 5, 6 of 7)"),
            ("Minor", "Minor (semester 6)"),
            ("Afstuderen", "Afstuderen (semester 8)"),
            ("Duaal", "Duaal"),
        ],
    ),
    (
        "squad_role",
        &[
            ("PO", "product owner"),
            ("SM", "scrum master"),
            ("2ePO", "tweede product owner"),
            ("2eSM", "tweede scrum master"),
        ],
    ),
    ("tribe", &[]),
];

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

fn add_lists(db: &Transaction) -> rusqlite::Result<()> {
    for (kind, items) in LISTS {
        if exists(db, "SELECT 1 FROM choice_lists WHERE kind = ?1", kind)? {
            continue;
        }
        db.execute("INSERT INTO choice_lists (kind) VALUES (?1)", params![kind])?;
        let list = db.last_insert_rowid();
        for (position, (code, description)) in (0_i64..).zip(items.iter()) {
            db.execute(
                "INSERT INTO choice_items (list_id, code, description, position)
                 VALUES (?1, ?2, ?3, ?4)",
                params![list, code, description, position],
            )?;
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

/// Spec 048, F2: guilds that still have the standard colour get the one of LEF.
fn colour_guilds(db: &Transaction) -> rusqlite::Result<()> {
    for (code, colour) in guild_colours() {
        db.execute(
            "UPDATE guilds SET color = ?1 WHERE upper(code) = ?2 AND upper(color) = ?3",
            params![colour, code, DEFAULT_GUILD_COLOUR],
        )?;
    }
    Ok(())
}

/// Code and colour from the table in docs/gildes-openict.md, the one source.
fn guild_colours() -> impl Iterator<Item = (&'static str, &'static str)> {
    GUILDS.lines().filter_map(|line| {
        let mut cells = line.strip_prefix('|')?.split('|').map(str::trim);
        let code = cells.next()?.strip_prefix("**")?.strip_suffix("**")?;
        let colour = cells.nth(2)?.trim_matches('`');
        colour.starts_with('#').then_some((code, colour))
    })
}
