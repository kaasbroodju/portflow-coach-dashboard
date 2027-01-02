//! The students and their evaluations, as a fetch round stores them (specs 005, 015, 019, 047).

use std::collections::{HashMap, HashSet};

use domain::{
    Category, Denial, Kind, NewEvaluation, Outcome, ReceivedRequest, Review, ReviewRequest,
    SharedStudent, Skill, StoreError, StudentStore, TrackedStudent, has_text, is_behind, name_key,
    normalize_name,
};
use jiff::Timestamp;
use rusqlite::{Connection, Transaction, params};

use crate::Database;
use crate::database::all;

impl StudentStore for Database {
    fn link_shared(&self, shared: &[SharedStudent]) -> Result<Vec<i64>, StoreError> {
        let mut connection = self.connection();
        let db = connection.transaction()?;
        let mut linked = linked_students(&db)?;
        for student in shared {
            if let Some(id) = linked.get(&student.portflow_id) {
                add_portfolios(&db, *id, student)?;
            }
        }
        let mut waiting = HashSet::new();
        for (id, name) in unlinked_students(&db)? {
            let key = name_key(&name);
            let is_free = |student: &&SharedStudent| !linked.contains_key(&student.portflow_id);
            let mut same = shared
                .iter()
                .filter(|student| name_key(&student.name) == key);
            let mut free = same.by_ref().filter(is_free);
            // More than one with this name: the user links it (spec 015, F4).
            let (Some(student), None) = (free.next(), free.next()) else {
                waiting.insert(key);
                continue;
            };
            link(&db, id, student)?;
            linked.insert(student.portflow_id, id);
        }
        let mut added = Vec::new();
        for student in shared {
            if linked.contains_key(&student.portflow_id)
                || waiting.contains(&name_key(&student.name))
            {
                continue;
            }
            let add = "INSERT INTO students (name, portflow_user_id) VALUES (?1, ?2)";
            db.execute(add, params![student.name, student.portflow_id])?;
            let id = db.last_insert_rowid();
            add_portfolios(&db, id, student)?;
            added.push(id);
        }
        db.commit()?;
        Ok(added)
    }

    fn tracked_students(&self) -> Result<Vec<TrackedStudent>, StoreError> {
        let connection = self.connection();
        let mut query = connection.prepare(
            "SELECT s.id, s.name, s.is_hidden, s.fetched_at, p.portfolio_id, p.signature
             FROM students s JOIN student_portfolios p ON p.student_id = s.id
             WHERE s.is_demo = 0 AND s.portflow_user_id IS NOT NULL
             ORDER BY s.name, s.id, p.portfolio_id",
        )?;
        let mut rows = query.query([])?;
        let mut students: Vec<TrackedStudent> = Vec::new();
        while let Some(row) = rows.next()? {
            let id = row.get(0)?;
            if students.last().is_none_or(|student| student.id != id) {
                let fetched_at: Option<String> = row.get(3)?;
                students.push(TrackedStudent {
                    id,
                    name: row.get(1)?,
                    is_hidden: row.get(2)?,
                    was_fetched: fetched_at.is_some_and(|moment| !moment.is_empty()),
                    portfolios: Vec::new(),
                });
            }
            if let Some(student) = students.last_mut() {
                student.portfolios.push((row.get(4)?, row.get(5)?));
            }
        }
        Ok(students)
    }

    fn save_received_requests(&self, requests: &[ReceivedRequest]) -> Result<(), StoreError> {
        let mut connection = self.connection();
        let db = connection.transaction()?;
        db.execute("DELETE FROM received_requests", [])?;
        for request in requests {
            db.execute(
                "INSERT OR REPLACE INTO received_requests (review_request_id, title, student_name,
                     student_portflow_id, portfolio_id, status, created_at, note, invitation_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    request.request_id,
                    request.title,
                    request.student_name,
                    request.student_portflow_id,
                    request.portfolio_id,
                    request.status,
                    request.created_at,
                    request.note,
                    request.invitation_id,
                ],
            )?;
        }
        Ok(db.commit()?)
    }

    fn students_behind(&self) -> Result<Vec<i64>, StoreError> {
        let connection = self.connection();
        let mut query = connection.prepare(
            "SELECT s.id, s.fetched_at, r.created_at FROM received_requests r
             JOIN students s ON s.portflow_user_id = r.student_portflow_id AND s.is_demo = 0
             WHERE r.status IN ('not_started', 'in_progress') ORDER BY r.created_at",
        )?;
        let mut rows = query.query([])?;
        let mut behind = Vec::new();
        while let Some(row) = rows.next()? {
            let (id, fetched_at) = (row.get(0)?, row.get::<_, Option<String>>(1)?);
            let created_at: String = row.get(2)?;
            if !behind.contains(&id) && is_behind(&created_at, fetched_at.as_deref()) {
                behind.push(id);
            }
        }
        // As long as the self-evaluation is not there, each round looks for it (spec 091, F4).
        let waiting: Vec<i64> = all(
            &connection,
            "SELECT DISTINCT u.student_id FROM unfinished_requests u
             JOIN received_requests r USING (review_request_id)
             WHERE r.status IN ('not_started', 'in_progress') ORDER BY 1",
            |row| row.get(0),
        )?;
        for student in waiting {
            if !behind.contains(&student) {
                behind.push(student);
            }
        }
        Ok(behind)
    }

    fn save_outcome(
        &self,
        student: i64,
        outcome: &Outcome,
        now: Timestamp,
    ) -> Result<(), StoreError> {
        let mut connection = self.connection();
        let db = connection.transaction()?;
        // Without a full fetch there is no fingerprint, so the next round tries again.
        let clear = "UPDATE student_portfolios SET signature = NULL WHERE student_id = ?1";
        db.execute(clear, params![student])?;
        match outcome {
            Outcome::Failed => {}
            Outcome::NoAccess => {
                let sql = "UPDATE students SET has_access = 0 WHERE id = ?1";
                db.execute(sql, params![student])?;
            }
            Outcome::Fetched {
                evaluations,
                signatures,
                unfinished,
            } => {
                let sql = "DELETE FROM unfinished_requests WHERE student_id = ?1";
                db.execute(sql, params![student])?;
                for request in unfinished {
                    db.execute(
                        "INSERT OR REPLACE INTO unfinished_requests VALUES (?1, ?2)",
                        params![request, student],
                    )?;
                }
                for (portfolio, signature) in signatures {
                    db.execute(
                        "UPDATE student_portfolios SET signature = ?1
                         WHERE student_id = ?2 AND portfolio_id = ?3",
                        params![signature, student, portfolio],
                    )?;
                }
                let sql = "DELETE FROM evaluations WHERE student_id = ?1 AND is_demo = 0";
                db.execute(sql, params![student])?;
                for evaluation in evaluations {
                    add_evaluation(&db, student, evaluation)?;
                }
                let sql = "UPDATE students SET has_access = 1, fetched_at = ?1 WHERE id = ?2";
                db.execute(sql, params![now.to_string(), student])?;
            }
        }
        Ok(db.commit()?)
    }

    fn save_general_texts(
        &self,
        student: i64,
        portfolio: i64,
        requests: Option<&[ReviewRequest]>,
        reviews: Option<&[Review]>,
    ) -> Result<(), StoreError> {
        let mut connection = self.connection();
        let db = connection.transaction()?;
        if let Some(requests) = requests {
            let sql = "DELETE FROM request_notes WHERE student_id = ?1 AND portfolio_id = ?2";
            db.execute(sql, params![student, portfolio])?;
            for request in requests.iter().filter(|request| has_text(&request.note)) {
                db.execute(
                    "INSERT OR REPLACE INTO request_notes
                         (review_request_id, student_id, portfolio_id, note)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![request.id, student, portfolio, request.note],
                )?;
            }
        }
        if let Some(reviews) = reviews {
            let sql = "DELETE FROM review_comments WHERE student_id = ?1 AND portfolio_id = ?2";
            db.execute(sql, params![student, portfolio])?;
            for review in reviews.iter().filter(|review| has_text(&review.comment)) {
                let Some(request) = review.request_id else {
                    continue;
                };
                db.execute(
                    "INSERT OR REPLACE INTO review_comments (review_id, student_id, portfolio_id,
                         review_request_id, role, author, date, text)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![
                        review.id,
                        student,
                        portfolio,
                        request,
                        review.role,
                        review.author,
                        review.date,
                        review.comment,
                    ],
                )?;
            }
        }
        Ok(db.commit()?)
    }

    fn known_denials(&self) -> Result<HashMap<i64, i64>, StoreError> {
        let sql = "SELECT review_request_id, denied_count FROM denied_requests";
        let known = all(&self.connection(), sql, |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?;
        Ok(known.into_iter().collect())
    }

    fn save_denial(
        &self,
        portfolio: i64,
        denial: &Denial,
        count: i64,
        by_user: bool,
    ) -> Result<(), StoreError> {
        self.connection().execute(
            "INSERT OR REPLACE INTO denied_requests (review_request_id, student_id, portfolio_id,
                    denied_count, mine, created_at, skills)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                denial.request,
                denial.student,
                portfolio,
                count,
                by_user,
                denial.created,
                serde_json::to_string(&denial.skills)?,
            ],
        )?;
        Ok(())
    }

    fn mark_checked(&self, student: i64, now: Timestamp) -> Result<(), StoreError> {
        let sql = "UPDATE students SET fetched_at = ?1 WHERE id = ?2";
        self.connection()
            .execute(sql, params![now.to_string(), student])?;
        Ok(())
    }

    fn add_found_assessors(&self, skills: &[Skill], user: Option<&str>) -> Result<(), StoreError> {
        let mut connection = self.connection();
        let db = connection.transaction()?;
        // Whoever is listed, excluded (F12, F13) or the user (spec 007, F2a) is not added.
        let listed = "SELECT name FROM staff UNION SELECT name_key FROM excluded_assessors";
        let mut known: HashSet<String> = names(&db, listed)?;
        known.extend(user.map(normalize_name));
        for (name, is_guild_master) in assessors(&db, skills)? {
            if known.insert(normalize_name(&name)) {
                let sql = "INSERT INTO staff (name, is_coach, is_guild_master) VALUES (?1, 1, ?2)";
                db.execute(sql, params![name, is_guild_master])?;
            }
        }
        Ok(db.commit()?)
    }
}

/// The students with a link to Portflow: their id by that of Portflow.
fn linked_students(db: &Connection) -> rusqlite::Result<HashMap<i64, i64>> {
    let sql = "SELECT portflow_user_id, id FROM students WHERE portflow_user_id IS NOT NULL";
    db.prepare(sql)?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect()
}

fn unlinked_students(db: &Connection) -> rusqlite::Result<Vec<(i64, String)>> {
    let sql = "SELECT id, name FROM students WHERE portflow_user_id IS NULL AND is_demo = 0
               ORDER BY name, id";
    db.prepare(sql)?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect()
}

pub(crate) fn link(db: &Connection, student: i64, shared: &SharedStudent) -> rusqlite::Result<()> {
    let sql = "UPDATE students SET portflow_user_id = ?1, has_access = 1 WHERE id = ?2";
    db.execute(sql, params![shared.portflow_id, student])?;
    add_portfolios(db, student, shared)
}

fn add_portfolios(db: &Connection, id: i64, student: &SharedStudent) -> rusqlite::Result<()> {
    let sql = "INSERT OR IGNORE INTO student_portfolios (student_id, portfolio_id) VALUES (?1, ?2)";
    for portfolio in &student.portfolios {
        db.execute(sql, params![id, portfolio])?;
    }
    Ok(())
}

fn add_evaluation(
    db: &Transaction,
    student: i64,
    evaluation: &NewEvaluation,
) -> Result<(), StoreError> {
    let reviewers = &evaluation.open_reviewers;
    let reviewers = (!reviewers.is_empty()).then(|| serde_json::to_string(reviewers));
    let kind = match evaluation.kind {
        Kind::SelfEvaluation => "self",
        Kind::Assessed => "assessed",
    };
    db.execute(
        "INSERT INTO evaluations (student_id, skill, kind, level, date, assessor,
             review_request_id, review_request_title, review_request_status, text, open_reviewers)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            student,
            evaluation.skill,
            kind,
            evaluation.level,
            evaluation.date,
            evaluation.assessor,
            evaluation.request_id,
            evaluation.request_title,
            evaluation.request_status,
            evaluation.text,
            reviewers.transpose()?,
        ],
    )?;
    Ok(())
}

/// As `normalize_name` gives them.
fn names(db: &Connection, sql: &str) -> rusqlite::Result<HashSet<String>> {
    db.prepare(sql)?
        .query_map([], |row| Ok(normalize_name(&row.get::<_, String>(0)?)))?
        .collect()
}

/// Everyone who assessed something, and whether that was ever a product skill: such a person is
/// a guild master too.
fn assessors(db: &Connection, skills: &[Skill]) -> rusqlite::Result<Vec<(String, bool)>> {
    let sql = "SELECT assessor, skill FROM evaluations
               WHERE kind = 'assessed' AND assessor IS NOT NULL AND is_demo = 0 ORDER BY id";
    let mut query = db.prepare(sql)?;
    let mut rows = query.query([])?;
    let mut found: Vec<(String, bool)> = Vec::new();
    while let Some(row) = rows.next()? {
        let (name, code): (String, String) = (row.get(0)?, row.get(1)?);
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if name.is_empty() {
            continue;
        }
        let is_product = |skill: &Skill| skill.code == code && skill.category == Category::Product;
        let is_product = skills.iter().any(is_product);
        let key = normalize_name(&name);
        match found
            .iter_mut()
            .find(|(name, _)| normalize_name(name) == key)
        {
            Some((_, guild_master)) => *guild_master |= is_product,
            None => found.push((name, is_product)),
        }
    }
    Ok(found)
}
