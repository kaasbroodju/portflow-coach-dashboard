//! Changing one student (specs 011, 016, 017, 021, 022 and 025).

use domain::{
    Added, Choice, Followed, KnownStudent, Role, Settings, SharedStudent, ShownNames, StoreError,
    StudentChoices, StudentDetails, StudentDetailsStore, StudentExtras, StudentField, followed,
    link_text, same_name, track_of_semester,
};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::Database;
use crate::database::all;
use crate::overview::{USER_NAME, choice, guild, person, squad};
use crate::own_columns::{add_item, columns, list_id, set_value, values_of};
use crate::staff::give_role;
use crate::students::link;

impl StudentDetailsStore for Database {
    fn student_choices(&self) -> Result<StudentChoices, StoreError> {
        let mut connection = self.shown_connection();
        let db = connection.transaction()?;
        // Whoever lost the role stays a choice as long as a student has them.
        let people = |role: &str, used: &str| {
            let sql = format!(
                "SELECT id, name, first_name FROM staff WHERE {role} = 1 OR id IN ({used})
                 ORDER BY name COLLATE NOCASE"
            );
            all(&db, &sql, |row| person(row, 0))
        };
        Ok(StudentChoices {
            semesters: all(
                &db,
                "SELECT number, osiris_code FROM semesters ORDER BY number",
                |row| Ok((row.get(0)?, row.get(1)?)),
            )?,
            squads: all(
                &db,
                "SELECT id, name, full_name, display_name FROM squads ORDER BY full_name",
                |row| squad(row, 0),
            )?,
            tracks: items(&db, "track")?,
            squad_roles: items(&db, "squad_role")?,
            tribes: items(&db, "tribe")?,
            guilds: all(
                &db,
                "SELECT id, code, name, color FROM guilds ORDER BY code",
                |row| guild(row, 0),
            )?,
            coaches: people("is_coach", "SELECT coach_id FROM students")?,
            guild_masters: people(
                "is_guild_master",
                "SELECT guild_master_id FROM student_guilds",
            )?,
            students: known_students(&db)?,
            columns: columns(&db)?,
        })
    }

    fn student_details(
        &self,
        id: i64,
    ) -> Result<Option<(StudentDetails, StudentExtras)>, StoreError> {
        let mut connection = self.shown_connection();
        let db = connection.transaction()?;
        let day = |text: Option<String>| text?.get(..10)?.parse().ok();
        let found = db
            .query_row(
                "SELECT name, student_number, semester, start_date, end_date, squad_id, track_id,
                        squad_role_id, tribe_id, coach_id, notes,
                        is_hidden, portflow_user_id, has_access
                 FROM students WHERE id = ?1",
                params![id],
                |row| {
                    let notes: Option<String> = row.get(10)?;
                    let details = StudentDetails {
                        name: row.get(0)?,
                        number: row.get(1)?,
                        semester: row.get(2)?,
                        start: day(row.get(3)?),
                        end: day(row.get(4)?),
                        squad: row.get(5)?,
                        track: row.get(6)?,
                        squad_role: row.get(7)?,
                        tribe: row.get(8)?,
                        coach: row.get(9)?,
                        guilds: vec![],
                        custom: vec![],
                        notes: notes.unwrap_or_default(),
                    };
                    let portflow_id: Option<i64> = row.get(12)?;
                    let extras = StudentExtras {
                        is_hidden: row.get(11)?,
                        portflow_id,
                        link: link_text(portflow_id.is_some(), row.get(13)?).into(),
                        portfolios: vec![],
                    };
                    Ok((details, extras))
                },
            )
            .optional()?;
        let Some((mut details, mut extras)) = found else {
            return Ok(None);
        };
        details.guilds = guilds_of(&db, id)?;
        details.custom = values_of(&db, id)?;
        let portfolios =
            "SELECT portfolio_id FROM student_portfolios WHERE student_id = ?1 ORDER BY 1";
        extras.portfolios = db
            .prepare(portfolios)?
            .query_map(params![id], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Some((details, extras)))
    }

    fn save_student(&self, id: Option<i64>, details: &StudentDetails) -> Result<i64, StoreError> {
        let (name, notes) = (self.real(&details.name), self.real(&details.notes));
        let custom = details.custom.iter();
        let custom: Vec<_> = custom.map(|(id, text)| (*id, self.real(text))).collect();
        let mut connection = self.connection();
        let db = connection.transaction()?;
        let id = match id {
            Some(id) => id,
            None => {
                db.execute("INSERT INTO students (name) VALUES ('')", [])?;
                db.last_insert_rowid()
            }
        };
        // The link to Portflow stays as it is.
        let changed = db.execute(
            "UPDATE students SET name = ?1, student_number = ?2, semester = ?3, start_date = ?4,
                    end_date = ?5, squad_id = ?6, track_id = ?7, squad_role_id = ?8,
                    tribe_id = ?9, coach_id = ?10, notes = NULLIF(?11, '')
             WHERE id = ?12",
            params![
                name,
                details.number,
                details.semester,
                details.start.map(|day| day.to_string()),
                details.end.map(|day| day.to_string()),
                details.squad,
                details.track,
                details.squad_role,
                details.tribe,
                details.coach,
                notes,
                id,
            ],
        )?;
        if changed == 0 {
            return Err("this student is no longer there".into());
        }
        replace_guilds(&db, id, &details.guilds)?;
        for (column, value) in &custom {
            set_value(&db, id, *column, value)?;
        }
        fill_track(&db, id)?;
        db.commit()?;
        Ok(id)
    }

    fn set_field(&self, student: i64, field: StudentField) -> Result<(), StoreError> {
        let field = match field {
            StudentField::Custom { column, value } => StudentField::Custom {
                column,
                value: self.real(&value),
            },
            field => field,
        };
        let mut connection = self.connection();
        let db = connection.transaction()?;
        let set = |column: &str, value: Option<i64>| {
            let sql = format!("UPDATE students SET {column} = ?1 WHERE id = ?2");
            db.execute(&sql, params![value, student])
        };
        match field {
            StudentField::Semester(semester) => {
                set("semester", semester.map(Into::into))?;
                fill_track(&db, student)?;
            }
            StudentField::Squad(squad) => {
                set("squad_id", squad)?;
            }
            StudentField::Track(track) => {
                set("track_id", track)?;
            }
            StudentField::SquadRole(role) => {
                set("squad_role_id", role)?;
            }
            StudentField::Tribe(tribe) => {
                set("tribe_id", tribe)?;
            }
            StudentField::Coach(coach) => {
                set("coach_id", coach)?;
            }
            StudentField::Guild(guild) => {
                let current = guilds_of(&db, student)?;
                if current.len() > 1 {
                    return Err("this student has more than one guild".into());
                }
                // The same guild keeps its guild master.
                if current.first().map(|(guild, _)| *guild) != guild {
                    let guilds = guild.map(|guild| (guild, None));
                    replace_guilds(&db, student, guilds.as_slice())?;
                }
            }
            StudentField::Custom { column, value } => set_value(&db, student, column, &value)?,
            StudentField::GuildMaster { guild, master } => {
                db.execute(
                    "UPDATE student_guilds SET guild_master_id = ?1
                     WHERE student_id = ?2 AND guild_id = ?3",
                    params![master, student, guild],
                )?;
            }
        }
        Ok(db.commit()?)
    }

    fn set_link(&self, student: i64, shared: Option<&SharedStudent>) -> Result<(), StoreError> {
        let mut connection = self.connection();
        let db = connection.transaction()?;
        for sql in [
            "DELETE FROM evaluations WHERE student_id = ?1 AND is_demo = 0",
            "DELETE FROM student_portfolios WHERE student_id = ?1",
            "UPDATE students SET portflow_user_id = NULL, fetched_at = NULL WHERE id = ?1",
        ] {
            db.execute(sql, params![student])?;
        }
        if let Some(shared) = shared {
            link(&db, student, shared)?;
        }
        Ok(db.commit()?)
    }

    fn add_shared(
        &self,
        shared: &[SharedStudent],
        with_user_as_coach: bool,
    ) -> Result<Added, StoreError> {
        let user = self.known_user().ok().filter(|_| with_user_as_coach);
        let shared = shared.iter().map(|shared| SharedStudent {
            name: self.real(&shared.name),
            ..shared.clone()
        });
        let shared: Vec<_> = shared.collect();
        let mut connection = self.connection();
        let db = connection.transaction()?;
        let mut result = Added::default();
        for shared in &shared {
            let students = known_students(&db)?;
            if followed(shared, &students) == Followed::Yes {
                continue;
            }
            if let Some(student) = same_name(shared, &students) {
                link(&db, student.id, shared)?;
                result.linked += 1;
                continue;
            }
            let coach = user.as_deref();
            let coach = coach.map(|user| give_role(&db, user, None, Role::Coach));
            let coach = coach.transpose()?.map(|(id, _)| id);
            let add = "INSERT INTO students (name, coach_id) VALUES (?1, ?2)";
            db.execute(add, params![shared.name, coach])?;
            link(&db, db.last_insert_rowid(), shared)?;
            result.added += 1;
        }
        db.commit()?;
        Ok(result)
    }

    fn make_user_coach(&self, student: i64) -> Result<(), StoreError> {
        let user = self.known_user()?;
        let mut connection = self.connection();
        let db = connection.transaction()?;
        let (coach, _) = give_role(&db, &user, None, Role::Coach)?;
        db.execute(
            "UPDATE students SET coach_id = ?1 WHERE id = ?2 AND coach_id IS NULL",
            params![coach, student],
        )?;
        Ok(db.commit()?)
    }

    fn make_user_guild_master(&self, student: i64, guilds: &[i64]) -> Result<(), StoreError> {
        let user = self.known_user()?;
        let mut connection = self.connection();
        let db = connection.transaction()?;
        let (master, _) = give_role(&db, &user, None, Role::GuildMaster)?;
        for guild in guilds {
            db.execute(
                "INSERT INTO student_guilds (student_id, guild_id, guild_master_id)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT (student_id, guild_id) DO UPDATE
                 SET guild_master_id = excluded.guild_master_id WHERE guild_master_id IS NULL",
                params![student, guild, master],
            )?;
        }
        Ok(db.commit()?)
    }
}

impl Database {
    fn known_user(&self) -> Result<String, StoreError> {
        let user = self.setting(USER_NAME);
        let user = user.filter(|name| !name.trim().is_empty());
        user.ok_or_else(|| "the name of the user is not known yet".into())
    }
}

fn known_students(db: &Connection) -> rusqlite::Result<Vec<KnownStudent>> {
    let sql =
        "SELECT id, name, student_number, portflow_user_id, is_demo FROM students ORDER BY id";
    all(db, sql, |row| {
        Ok(KnownStudent {
            id: row.get(0)?,
            name: row.get(1)?,
            number: row.get(2)?,
            portflow_id: row.get(3)?,
            is_demo: row.get(4)?,
        })
    })
}

pub(crate) fn items(db: &Connection, kind: &str) -> rusqlite::Result<Vec<Choice>> {
    db.prepare(
        "SELECT i.id, i.code, i.description, i.position FROM choice_items i
         JOIN choice_lists l ON l.id = i.list_id WHERE l.kind = ?1 ORDER BY i.position, i.id",
    )?
    .query_map(params![kind], |row| choice(row, 0))?
    .collect()
}

fn guilds_of(db: &Connection, student: i64) -> rusqlite::Result<Vec<(i64, Option<i64>)>> {
    db.prepare(
        "SELECT sg.guild_id, sg.guild_master_id FROM student_guilds sg
         JOIN guilds g ON g.id = sg.guild_id WHERE sg.student_id = ?1 ORDER BY g.code",
    )?
    .query_map(params![student], |row| Ok((row.get(0)?, row.get(1)?)))?
    .collect()
}

fn replace_guilds(
    db: &Transaction,
    student: i64,
    guilds: &[(i64, Option<i64>)],
) -> rusqlite::Result<()> {
    let clear = "DELETE FROM student_guilds WHERE student_id = ?1";
    db.execute(clear, params![student])?;
    for (guild, master) in guilds {
        db.execute(
            "INSERT INTO student_guilds (student_id, guild_id, guild_master_id)
             VALUES (?1, ?2, ?3)",
            params![student, guild, master],
        )?;
    }
    Ok(())
}

/// An empty track follows from the semester (spec 025, F1). When it is not in the list of tracks
/// any more, it is added again (F3).
fn fill_track(db: &Transaction, student: i64) -> rusqlite::Result<()> {
    let sql = "SELECT semester FROM students WHERE id = ?1 AND track_id IS NULL";
    let semester: Option<Option<u8>> = db
        .query_row(sql, params![student], |row| row.get(0))
        .optional()?;
    let Some(code) = semester.flatten().and_then(track_of_semester) else {
        return Ok(());
    };
    let known = items(db, "track")?;
    let same = |track: &&Choice| track.code.to_lowercase() == code.to_lowercase();
    let track = match known.iter().find(same) {
        Some(track) => track.id,
        None => add_item(db, list_id(db, "track")?, code, "")?,
    };
    let sql = "UPDATE students SET track_id = ?1 WHERE id = ?2";
    db.execute(sql, params![track, student])?;
    Ok(())
}
