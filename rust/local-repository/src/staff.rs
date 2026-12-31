//! Coaches and guild masters (specs 006, 007 and 019).

use std::collections::{HashMap, HashSet};

use domain::{
    Assessor, Category, ListItem, ListKind, MemberDetails, OverviewStore, Period, Role, Settings,
    ShownNames, Skill, Staff, StaffMember, StaffStore, StoreError, normalize_name, open_ict,
    open_ict_guild_masters,
};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::Database;
use crate::database::all;
use crate::management::{add, is_there};
use crate::overview::{USER_NAME, guild};

impl StaffStore for Database {
    fn staff(&self, skills: &[Skill], period: Period) -> Result<Staff, StoreError> {
        let counted = counted(&self.overview(skills, period)?);
        let user = self.user();
        let mut connection = self.shown_connection();
        let db = connection.transaction()?;
        let mut members = members(&db)?;
        let excluded: HashSet<String> =
            all(&db, "SELECT name_key FROM excluded_assessors", |row| {
                row.get(0)
            })?
            .into_iter()
            .collect();
        for member in &mut members {
            let name = normalize_name(&member.name);
            member.is_user = user.as_ref() == Some(&name);
            member.is_excluded = excluded.contains(&name);
            member.evaluations = counted.get(&name).copied().unwrap_or_default();
        }
        let sql = "SELECT COUNT(*) FROM students WHERE coach_id IS NULL";
        let without_coach: u32 = db.query_row(sql, [], |row| row.get(0))?;
        Ok(Staff {
            members,
            assessors: assessors(&db, skills)?,
            guilds: all(
                &db,
                "SELECT id, code, name, color FROM guilds ORDER BY code",
                |row| guild(row, 0),
            )?,
            without_coach: without_coach as usize,
        })
    }

    fn add_staff(&self, names: &[String], role: Role) -> Result<usize, StoreError> {
        let mut connection = self.connection();
        let db = connection.transaction()?;
        let mut added = 0;
        for name in names {
            let (_, is_new) = give_role(&db, name, None, role)?;
            added += usize::from(is_new);
        }
        db.commit()?;
        Ok(added)
    }

    fn add_open_ict_guild_masters(&self) -> Result<usize, StoreError> {
        let mut connection = self.connection();
        let db = connection.transaction()?;
        let masters = open_ict_guild_masters();
        for item in open_ict(ListKind::Guilds) {
            let is_needed = matches!(&item, ListItem::Guild(guild)
                if masters.iter().any(|master| master.guild == guild.code));
            if is_needed && !is_there(&db, &item)? {
                add(&db, &item)?;
            }
        }
        let mut added = 0;
        for master in masters {
            let split = (master.first_name, master.last_name);
            let name = format!("{} {}", split.0, split.1);
            let (id, is_new) = give_role(&db, &name, Some(split), Role::GuildMaster)?;
            added += usize::from(is_new);
            db.execute(
                "INSERT OR IGNORE INTO staff_guilds (staff_id, guild_id)
                 SELECT ?1, id FROM guilds WHERE code = ?2",
                params![id, master.guild],
            )?;
        }
        db.commit()?;
        Ok(added)
    }

    fn save_member(&self, id: i64, details: &MemberDetails) -> Result<(), StoreError> {
        let name = self.real(&details.name());
        let mut parts = (details.first_name.as_str(), details.last_name.as_str());
        if name != details.name() {
            // Of a student who is in this list too, while the names are hidden.
            parts = name.split_once(' ').unwrap_or((&name, ""));
        }
        let mut connection = self.connection();
        let db = connection.transaction()?;
        let Some(old) = name_of(&db, id)? else {
            return Err("this person is no longer in the list".into());
        };
        db.execute(
            "UPDATE staff SET name = ?1, first_name = ?2, last_name = ?3 WHERE id = ?4",
            params![name, parts.0, parts.1, id],
        )?;
        count_again(&db, &old)?;
        count_again(&db, &name)?;
        if details.is_excluded {
            exclude(&db, &name)?;
        }
        if let Some(guilds) = &details.guilds {
            db.execute("DELETE FROM staff_guilds WHERE staff_id = ?1", params![id])?;
            for guild in guilds {
                db.execute(
                    "INSERT OR IGNORE INTO staff_guilds (staff_id, guild_id)
                     SELECT ?1, id FROM guilds WHERE id = ?2",
                    params![id, guild],
                )?;
            }
        }
        Ok(db.commit()?)
    }

    fn remove_role(&self, id: i64, role: Role) -> Result<(), StoreError> {
        let user = self.user();
        let mut connection = self.connection();
        let db = connection.transaction()?;
        let sql = match role {
            Role::Coach => {
                "UPDATE students SET coach_id = NULL WHERE coach_id = ?1;
                 UPDATE staff SET is_coach = 0 WHERE id = ?1"
            }
            Role::GuildMaster => {
                "UPDATE student_guilds SET guild_master_id = NULL WHERE guild_master_id = ?1;
                 DELETE FROM staff_guilds WHERE staff_id = ?1;
                 UPDATE staff SET is_guild_master = 0 WHERE id = ?1"
            }
        };
        for sql in sql.split(';') {
            db.execute(sql, params![id])?;
        }
        let gone: Option<(String, bool)> = db
            .query_row(
                "DELETE FROM staff WHERE id = ?1 AND is_coach = 0 AND is_guild_master = 0
                 RETURNING name, is_demo",
                params![id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        // Or the next fetch round would add them again.
        if let Some((name, false)) = gone
            && user != Some(normalize_name(&name))
        {
            exclude(&db, &name)?;
        }
        Ok(db.commit()?)
    }
}

impl Database {
    fn user(&self) -> Option<String> {
        let user = self.setting(USER_NAME).map(|name| normalize_name(&name));
        user.filter(|name| !name.is_empty())
    }
}

/// How many evaluations in the overview are by whom.
fn counted(overview: &domain::Overview) -> HashMap<String, usize> {
    let cells = overview.students.iter().flat_map(|row| &row.progress.cells);
    let mut counted = HashMap::new();
    for assessment in cells.flat_map(|cell| &cell.evaluations) {
        let name = assessment.assessor.as_deref().unwrap_or_default();
        *counted.entry(normalize_name(name)).or_default() += 1;
    }
    counted
}

fn members(db: &Connection) -> rusqlite::Result<Vec<StaffMember>> {
    let mut guilds = db.prepare(
        "SELECT g.id, g.code, g.name, g.color FROM staff_guilds sg
         JOIN guilds g ON g.id = sg.guild_id WHERE sg.staff_id = ?1 ORDER BY g.code",
    )?;
    let mut coached = db.prepare(
        "SELECT name FROM students WHERE coach_id = ?1 ORDER BY name COLLATE NOCASE, id",
    )?;
    let mut mastered = db.prepare(
        "SELECT name FROM students WHERE id IN
             (SELECT student_id FROM student_guilds WHERE guild_master_id = ?1)
         ORDER BY name COLLATE NOCASE, id",
    )?;
    all(
        db,
        "SELECT id, first_name, last_name, name, is_coach, is_guild_master
         FROM staff ORDER BY name COLLATE NOCASE",
        |row| {
            let id = row.get(0)?;
            Ok(StaffMember {
                id,
                first_name: row.get(1)?,
                last_name: row.get(2)?,
                name: row.get(3)?,
                is_coach: row.get(4)?,
                is_guild_master: row.get(5)?,
                guilds: guilds
                    .query_map(params![id], |row| guild(row, 0))?
                    .collect::<rusqlite::Result<_>>()?,
                coached: coached
                    .query_map(params![id], |row| row.get(0))?
                    .collect::<rusqlite::Result<_>>()?,
                mastered: mastered
                    .query_map(params![id], |row| row.get(0))?
                    .collect::<rusqlite::Result<_>>()?,
                ..StaffMember::default()
            })
        },
    )
}

/// Everyone in the fetched evaluations, also outside the semester period.
fn assessors(db: &Connection, skills: &[Skill]) -> rusqlite::Result<Vec<Assessor>> {
    let rows: Vec<(String, String, Option<String>)> = all(
        db,
        "SELECT assessor, skill, date FROM evaluations
         WHERE kind = 'assessed' AND assessor IS NOT NULL AND level IS NOT NULL ORDER BY id",
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    let mut places = HashMap::new();
    let mut found: Vec<Assessor> = Vec::new();
    for (name, skill, date) in rows {
        let key = normalize_name(&name);
        if key.is_empty() {
            continue;
        }
        let place = *places.entry(key).or_insert_with(|| {
            let words: Vec<&str> = name.split_whitespace().collect();
            found.push(Assessor {
                name: words.join(" "),
                total: 0,
                product: 0,
                coach: 0,
                last: String::new(),
            });
            found.len() - 1
        });
        let assessor = &mut found[place];
        assessor.total += 1;
        match skills.iter().find(|known| known.code == skill) {
            Some(skill) if skill.category == Category::Product => assessor.product += 1,
            Some(_) => assessor.coach += 1,
            None => {}
        }
        assessor.last = date.unwrap_or_default().max(assessor.last.clone());
    }
    Ok(found)
}

/// The person with this name, who is added if needed, and whether the role is new.
pub(crate) fn give_role(
    db: &Transaction,
    name: &str,
    split: Option<(&str, &str)>,
    role: Role,
) -> rusqlite::Result<(i64, bool)> {
    count_again(db, name)?;
    let column = match role {
        Role::Coach => "is_coach",
        Role::GuildMaster => "is_guild_master",
    };
    let people: Vec<(i64, String)> = all(db, "SELECT id, name FROM staff", |row| {
        Ok((row.get(0)?, row.get(1)?))
    })?;
    let key = normalize_name(name);
    if let Some((id, _)) = people.iter().find(|(_, name)| normalize_name(name) == key) {
        let sql = format!("UPDATE staff SET {column} = 1 WHERE id = ?1 AND {column} = 0");
        return Ok((*id, db.execute(&sql, params![id])? > 0));
    }
    // Without a first name the database splits the name at the first space (spec 006, F20).
    let (first, last) = split.unwrap_or_default();
    let sql =
        format!("INSERT INTO staff (name, first_name, last_name, {column}) VALUES (?1, ?2, ?3, 1)");
    db.execute(&sql, params![name, first, last])?;
    // The trigger that splits the name does not add a row, so this is still the new person.
    Ok((db.last_insert_rowid(), true))
}

fn name_of(db: &Transaction, id: i64) -> rusqlite::Result<Option<String>> {
    let sql = "SELECT name FROM staff WHERE id = ?1";
    db.query_row(sql, params![id], |row| row.get(0)).optional()
}

fn exclude(db: &Transaction, name: &str) -> rusqlite::Result<()> {
    let sql = "INSERT OR REPLACE INTO excluded_assessors (name_key, name) VALUES (?1, ?2)";
    db.execute(sql, params![normalize_name(name), name])?;
    Ok(())
}

fn count_again(db: &Transaction, name: &str) -> rusqlite::Result<()> {
    let sql = "DELETE FROM excluded_assessors WHERE name_key = ?1";
    db.execute(sql, params![normalize_name(name)])?;
    Ok(())
}
