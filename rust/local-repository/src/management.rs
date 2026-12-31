//! The lists that the user manages (specs 009, 012 and 018).

use domain::{
    GuildDetails, ListItem, ListKind, ListedStudent, Lists, ManagementStore, Semester,
    SquadDetails, StoreError, Stored,
};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::Database;
use crate::database::all;

impl ManagementStore for Database {
    fn lists(&self) -> Result<Lists, StoreError> {
        let mut connection = self.shown_connection();
        // One transaction, so that a fetch round cannot change anything halfway.
        let db = connection.transaction()?;
        Ok(Lists {
            students: students(&db)?,
            semesters: semesters(&db)?,
            guilds: guilds(&db)?,
            squads: squads(&db)?,
            guild_masters: all(
                &db,
                "SELECT s.name, sg.guild_id FROM staff_guilds sg
                 JOIN staff s ON s.id = sg.staff_id ORDER BY s.name COLLATE NOCASE",
                |row| Ok((row.get(0)?, row.get(1)?)),
            )?,
            squad_notes: all(
                &db,
                "SELECT squad_id FROM notes WHERE squad_id IS NOT NULL",
                |row| row.get(0),
            )?,
        })
    }

    fn save_item(&self, id: Option<i64>, item: &ListItem) -> Result<(), StoreError> {
        let mut connection = self.connection();
        let db = connection.transaction()?;
        match id {
            Some(id) => change(&db, id, item)?,
            None => add(&db, item)?,
        }
        Ok(db.commit()?)
    }

    fn delete_item(&self, kind: ListKind, id: i64) -> Result<(), StoreError> {
        let mut connection = self.connection();
        let db = connection.transaction()?;
        // The rest follows from the foreign keys in the schema; a semester is only a number.
        let table = match kind {
            ListKind::Semesters => {
                db.execute(
                    "UPDATE students SET semester = NULL
                     WHERE semester = (SELECT number FROM semesters WHERE id = ?1)",
                    params![id],
                )?;
                "semesters"
            }
            ListKind::Guilds => "guilds",
            ListKind::Squads => "squads",
        };
        db.execute(&format!("DELETE FROM {table} WHERE id = ?1"), params![id])?;
        Ok(db.commit()?)
    }

    fn add_missing(&self, items: &[ListItem]) -> Result<usize, StoreError> {
        let mut connection = self.connection();
        let db = connection.transaction()?;
        let mut added = 0;
        for item in items {
            if !is_there(&db, item)? {
                add(&db, item)?;
                added += 1;
            }
        }
        db.commit()?;
        Ok(added)
    }
}

fn students(db: &Connection) -> rusqlite::Result<Vec<ListedStudent>> {
    let mut guilds = db.prepare(
        "SELECT sg.guild_id FROM student_guilds sg JOIN guilds g ON g.id = sg.guild_id
         WHERE sg.student_id = ?1 ORDER BY g.code",
    )?;
    let mut students = db.prepare(
        "SELECT id, name, semester, squad_id FROM students ORDER BY name COLLATE NOCASE, id",
    )?;
    let students = students.query_map([], |row| {
        let id: i64 = row.get(0)?;
        Ok(ListedStudent {
            name: row.get(1)?,
            semester: row.get(2)?,
            squad: row.get(3)?,
            guilds: guilds
                .query_map(params![id], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?,
        })
    })?;
    students.collect()
}

fn semesters(db: &Connection) -> rusqlite::Result<Vec<Stored<Semester>>> {
    all(
        db,
        "SELECT id, number, osiris_code, min_level, kpm_level, mastery
         FROM semesters ORDER BY number",
        |row| {
            let item = Semester {
                number: row.get(1)?,
                osiris_code: row.get(2)?,
                min_level: row.get(3)?,
                kpm_level: row.get(4)?,
                mastery: row.get(5)?,
            };
            Ok(Stored {
                id: row.get(0)?,
                item,
            })
        },
    )
}

fn guilds(db: &Connection) -> rusqlite::Result<Vec<Stored<GuildDetails>>> {
    all(
        db,
        "SELECT id, code, name, role_name, description, color FROM guilds ORDER BY code",
        |row| {
            let item = GuildDetails {
                code: row.get(1)?,
                name: row.get(2)?,
                role_name: row.get(3)?,
                description: row.get(4)?,
                colour: row.get(5)?,
            };
            Ok(Stored {
                id: row.get(0)?,
                item,
            })
        },
    )
}

fn squads(db: &Connection) -> rusqlite::Result<Vec<Stored<SquadDetails>>> {
    all(
        db,
        "SELECT id, number, name, client, display_name FROM squads
         ORDER BY number IS NULL, number, name COLLATE NOCASE",
        |row| {
            let item = SquadDetails {
                number: row.get(1)?,
                name: row.get(2)?,
                client: row.get(3)?,
                display_name: row.get(4)?,
            };
            Ok(Stored {
                id: row.get(0)?,
                item,
            })
        },
    )
}

pub(crate) fn is_there(db: &Transaction, item: &ListItem) -> rusqlite::Result<bool> {
    let (sql, key): (_, &dyn rusqlite::ToSql) = match item {
        ListItem::Semester(semester) => (
            "SELECT 1 FROM semesters WHERE number = ?1",
            &semester.number,
        ),
        ListItem::Guild(guild) => ("SELECT 1 FROM guilds WHERE code = ?1", &guild.code),
        ListItem::Squad(squad) => ("SELECT 1 FROM squads WHERE number = ?1", &squad.number),
    };
    db.prepare(sql)?.exists([key])
}

pub(crate) fn add(db: &Transaction, item: &ListItem) -> rusqlite::Result<()> {
    match item {
        ListItem::Semester(semester) => db.execute(
            "INSERT INTO semesters (number, osiris_code, min_level, kpm_level, mastery)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                semester.number,
                semester.osiris_code,
                semester.min_level,
                semester.kpm_level,
                semester.mastery
            ],
        ),
        ListItem::Guild(guild) => db.execute(
            "INSERT INTO guilds (code, name, role_name, description, color)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                guild.code,
                guild.name,
                guild.role_name,
                guild.description,
                guild.colour
            ],
        ),
        ListItem::Squad(squad) => db.execute(
            "INSERT INTO squads (number, name, client, full_name, display_name)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                squad.number,
                squad.name,
                squad.client,
                squad.full_name(),
                squad.display_name
            ],
        ),
    }?;
    Ok(())
}

fn change(db: &Transaction, id: i64, item: &ListItem) -> rusqlite::Result<()> {
    match item {
        ListItem::Semester(semester) => {
            let old: Option<i64> = db
                .query_row(
                    "SELECT number FROM semesters WHERE id = ?1",
                    params![id],
                    |row| row.get(0),
                )
                .optional()?;
            db.execute(
                "UPDATE semesters SET number = ?1, osiris_code = ?2, min_level = ?3,
                     kpm_level = ?4, mastery = ?5 WHERE id = ?6",
                params![
                    semester.number,
                    semester.osiris_code,
                    semester.min_level,
                    semester.kpm_level,
                    semester.mastery,
                    id
                ],
            )?;
            // Spec 009, F8.
            db.execute(
                "UPDATE students SET semester = ?1 WHERE semester = ?2",
                params![semester.number, old],
            )
        }
        ListItem::Guild(guild) => db.execute(
            "UPDATE guilds SET code = ?1, name = ?2, role_name = ?3, description = ?4,
                 color = ?5 WHERE id = ?6",
            params![
                guild.code,
                guild.name,
                guild.role_name,
                guild.description,
                guild.colour,
                id
            ],
        ),
        ListItem::Squad(squad) => db.execute(
            "UPDATE squads SET number = ?1, name = ?2, client = ?3, full_name = ?4,
                 display_name = ?5 WHERE id = ?6",
            params![
                squad.number,
                squad.name,
                squad.client,
                squad.full_name(),
                squad.display_name,
                id
            ],
        ),
    }?;
    Ok(())
}
