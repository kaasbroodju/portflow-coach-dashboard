//! One review request, and the user's own draft of it (specs 039, 055, 073, 074).

use domain::{
    AssessmentStore, Draft, DraftSkill, ReceivedDetails, Settings, ShownNames, StoreError,
    StoredRequest, StoredTexts, is_behind,
};
use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, params};

use crate::Database;
use crate::evidence::staff_roles;
use crate::overview::USER_NAME;
use crate::requests::{comments, written};

impl AssessmentStore for Database {
    fn stored_request(&self, request: i64) -> Result<Option<StoredRequest>, StoreError> {
        let user = self.setting(USER_NAME);
        let mut connection = self.shown_connection();
        let db = connection.transaction()?;
        let student: Option<(i64, String, Option<String>)> = db
            .query_row(
                "SELECT s.id, s.name, c.name FROM students s LEFT JOIN staff c ON c.id = s.coach_id
                 WHERE s.id = COALESCE(
                     (SELECT student_id FROM evaluations WHERE review_request_id = ?1 LIMIT 1),
                     (SELECT MIN(s.id) FROM students s JOIN received_requests r
                      ON r.student_portflow_id = s.portflow_user_id
                      WHERE r.review_request_id = ?1))",
                [request],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        let id = student.as_ref().map(|(id, ..)| *id);
        let received = received(&db, request, id)?;
        if student.is_none() && received.is_none() {
            return Ok(None);
        }
        let (received, note) = match received {
            Some((received, note)) => (Some(received), note),
            None => (None, note_to_someone_else(&db, request)?),
        };
        let mut stored = StoredRequest {
            id: request,
            received,
            student: id,
            note,
            user,
            draft: draft(&db, request)?,
            ..StoredRequest::default()
        };
        if let Some((student, name, coach)) = student {
            stored.coach = coach;
            stored.texts = StoredTexts {
                student_name: name,
                staff: staff_roles(&db)?,
                evaluations: written(&db, student, "review_request_id", request)?,
                comments: comments(&db, student, request)?,
                ..StoredTexts::default()
            };
        }
        let sent = db
            .query_row(
                "SELECT general, sent_at, submitted_at FROM review_draft_extras
                 WHERE review_request_id = ?1",
                [request],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        if let Some(sent) = sent {
            (stored.draft.general, stored.sent_at, stored.submitted_at) = sent;
        }
        Ok(Some(stored))
    }

    fn save_draft(&self, request: i64, draft: &Draft) -> Result<(), StoreError> {
        let draft = self.real_draft(draft).trimmed();
        let now = Timestamp::now().to_string();
        let mut connection = self.connection();
        let db = connection.transaction()?;
        let old = "DELETE FROM review_drafts WHERE review_request_id = ?1";
        db.execute(old, [request])?;
        for (skill, part) in &draft.skills {
            db.execute(
                "INSERT INTO review_drafts (review_request_id, skill, level, text, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![request, skill, part.level, part.text, now],
            )?;
        }
        db.execute(
            "INSERT INTO review_draft_extras (review_request_id, general) VALUES (?1, ?2)
             ON CONFLICT (review_request_id) DO UPDATE SET general = excluded.general",
            params![request, draft.general],
        )?;
        db.commit()?;
        Ok(())
    }

    fn mark_sent(&self, request: i64, at: &str) -> Result<(), StoreError> {
        self.connection().execute(
            "INSERT INTO review_draft_extras (review_request_id, sent_at) VALUES (?1, ?2)
             ON CONFLICT (review_request_id) DO UPDATE SET sent_at = excluded.sent_at",
            params![request, at],
        )?;
        Ok(())
    }

    fn mark_submitted(&self, request: i64, at: &str) -> Result<(), StoreError> {
        self.connection().execute(
            "INSERT INTO review_draft_extras (review_request_id, submitted_at) VALUES (?1, ?2)
             ON CONFLICT (review_request_id) DO UPDATE SET submitted_at = excluded.submitted_at",
            params![request, at],
        )?;
        Ok(())
    }
}

type Received = (ReceivedDetails, Option<String>);

/// With the note.
fn received(
    db: &Connection,
    request: i64,
    student: Option<i64>,
) -> rusqlite::Result<Option<Received>> {
    let query = "SELECT title, student_name, status, invitation_id, portfolio_id, created_at, note,
                        (SELECT fetched_at FROM students WHERE id = ?2)
                 FROM received_requests WHERE review_request_id = ?1";
    db.query_row(query, params![request, student], |row| {
        let (created_at, fetched_at): (String, Option<String>) = (row.get(5)?, row.get(7)?);
        let details = ReceivedDetails {
            title: row.get(0)?,
            student_name: row.get(1)?,
            status: row.get(2)?,
            invitation_id: row.get(3)?,
            portfolio_id: row.get(4)?,
            is_behind: is_behind(&created_at, fetched_at.as_deref()),
        };
        Ok((details, row.get(6)?))
    })
    .optional()
}

fn note_to_someone_else(db: &Connection, request: i64) -> rusqlite::Result<Option<String>> {
    let query = "SELECT note FROM request_notes WHERE review_request_id = ?1";
    let note = db.query_row(query, [request], |row| row.get(0));
    note.optional().map(Option::flatten)
}

/// Without the general comment.
fn draft(db: &Connection, request: i64) -> rusqlite::Result<Draft> {
    let query = "SELECT skill, level, text FROM review_drafts WHERE review_request_id = ?1";
    let mut query = db.prepare(query)?;
    let skills = query.query_map([request], |row| {
        let part = DraftSkill {
            level: row.get(1)?,
            text: row.get(2)?,
        };
        Ok((row.get(0)?, part))
    })?;
    Ok(Draft {
        general: String::new(),
        skills: skills.collect::<rusqlite::Result<_>>()?,
    })
}
