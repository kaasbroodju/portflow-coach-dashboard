//! The evidence of the students, with the feedback on it (specs 034, 035, 043).

use domain::{Evidence, EvidenceComment, EvidenceStore, Roles, StoreError, StudentEvidence};
use rusqlite::{Connection, OptionalExtension, params};

use crate::Database;
use crate::database::all;

impl EvidenceStore for Database {
    fn portfolios(&self, student: i64) -> Result<Vec<i64>, StoreError> {
        let db = self.connection();
        let sql = "SELECT portfolio_id FROM student_portfolios WHERE student_id = ?1";
        let mut query = db.prepare(sql)?;
        let portfolios = query.query_map([student], |row| row.get(0))?;
        Ok(portfolios.collect::<rusqlite::Result<_>>()?)
    }

    fn evidence(&self, student: i64) -> Result<StudentEvidence, StoreError> {
        let mut connection = self.shown_connection();
        let db = connection.transaction()?;
        Ok(evidence(&db, student)?)
    }

    fn save_evidence(
        &self,
        student: i64,
        fetched_at: &str,
        collections: i64,
        items: &[Evidence],
        comments: &[EvidenceComment],
    ) -> Result<(), StoreError> {
        let mut connection = self.connection();
        let db = connection.transaction()?;
        db.execute(
            "DELETE FROM evidence_items WHERE student_id = ?1",
            [student],
        )?;
        db.execute(
            "DELETE FROM evidence_comments WHERE student_id = ?1",
            [student],
        )?;
        for item in items {
            db.execute(
                "INSERT INTO evidence_items (student_id, evidence_id, name, kind, created_at,
                     updated_at, collections, skills) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    student,
                    item.id,
                    item.name,
                    item.kind,
                    item.created_at,
                    item.updated_at,
                    item.collections,
                    item.skills.join(","),
                ],
            )?;
        }
        for comment in comments {
            db.execute(
                "INSERT OR REPLACE INTO evidence_comments (comment_id, student_id, evidence_id,
                     parent_id, kind, text, created_at, author_id, author_name, author_role, version)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    comment.id,
                    student,
                    comment.evidence_id,
                    comment.parent_id,
                    comment.kind,
                    comment.text,
                    comment.created_at,
                    comment.author_id,
                    comment.author_name,
                    comment.author_role,
                    comment.version,
                ],
            )?;
        }
        db.execute(
            "INSERT INTO evidence_fetches (student_id, fetched_at, collections, error)
             VALUES (?1, ?2, ?3, '') ON CONFLICT (student_id) DO UPDATE SET
             fetched_at = excluded.fetched_at, collections = excluded.collections, error = ''",
            params![student, fetched_at, collections],
        )?;
        Ok(db.commit()?)
    }
}

pub(crate) fn staff_roles(db: &Connection) -> rusqlite::Result<Vec<Roles>> {
    let sql = "SELECT name, is_coach, is_guild_master FROM staff";
    all(db, sql, |row| {
        Ok(Roles {
            name: row.get(0)?,
            is_coach: row.get(1)?,
            is_guild_master: row.get(2)?,
        })
    })
}

pub(crate) fn evidence(db: &Connection, student: i64) -> rusqlite::Result<StudentEvidence> {
    let sql = "SELECT fetched_at, collections FROM evidence_fetches WHERE student_id = ?1";
    let fetched = db.query_row(sql, [student], |row| Ok((row.get(0)?, row.get(1)?)));
    let sql = "SELECT portflow_user_id FROM students WHERE id = ?1";
    let own_id: Option<Option<i64>> = db.query_row(sql, [student], |row| row.get(0)).optional()?;
    let mut items = db.prepare(
        "SELECT evidence_id, name, kind, created_at, updated_at, collections, skills
         FROM evidence_items WHERE student_id = ?1 ORDER BY created_at, evidence_id",
    )?;
    let items = items.query_map([student], |row| {
        let skills: String = row.get(6)?;
        let skills = skills.split(',').filter(|code| !code.is_empty());
        Ok(Evidence {
            id: row.get(0)?,
            name: row.get(1)?,
            kind: row.get(2)?,
            created_at: row.get(3)?,
            updated_at: row.get(4)?,
            collections: row.get(5)?,
            skills: skills.map(Into::into).collect(),
        })
    })?;
    let mut comments = db.prepare(
        "SELECT comment_id, evidence_id, parent_id, kind, text, created_at, author_id,
                author_name, author_role, version
         FROM evidence_comments WHERE student_id = ?1 ORDER BY created_at, comment_id",
    )?;
    let comments = comments.query_map([student], |row| {
        Ok(EvidenceComment {
            id: row.get(0)?,
            evidence_id: row.get(1)?,
            parent_id: row.get(2)?,
            kind: row.get(3)?,
            text: row.get(4)?,
            created_at: row.get(5)?,
            author_id: row.get(6)?,
            author_name: row.get(7)?,
            author_role: row.get(8)?,
            version: row.get(9)?,
        })
    })?;
    Ok(StudentEvidence {
        fetched: fetched.optional()?,
        own_id: own_id.flatten(),
        staff: staff_roles(db)?,
        items: items.collect::<rusqlite::Result<_>>()?,
        comments: comments.collect::<rusqlite::Result<_>>()?,
    })
}
