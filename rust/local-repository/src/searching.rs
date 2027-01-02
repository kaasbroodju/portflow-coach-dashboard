//! Reading for the questions of the user (spec 088, F9). SQLite itself refuses to write here, and
//! the settings (with the token) and the attendance cannot be read.

#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use domain::{
    GeneralComment, Overview, OverviewStore, Period, SearchStore, SearchedComment, SearchedDraft,
    SearchedEvaluation, SearchedEvidence, SearchedNote, Settings, Skill, Source, StoreError, Theme,
    WrittenEvaluation,
};
use jiff::civil::Date;
use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
use rusqlite::{Connection, OpenFlags, OptionalExtension, Row};

use crate::Database;
use crate::database::all;
use crate::overview::evaluation;
use crate::search_index::{has_vectors, ranked};
use crate::themes::themes;

const BLOCKED: [&str; 3] = ["settings", "meetings", "attendance"];

pub const NOTES: &str = "
    SELECT n.id, COALESCE(s.name, NULLIF(q.display_name, ''), q.full_name, ''),
           COALESCE(s.name, '') || ' ' || COALESCE(q.full_name, '') || ' ' ||
               COALESCE(q.display_name, ''),
           n.created_at, n.text
    FROM notes n LEFT JOIN students s ON s.id = n.student_id
    LEFT JOIN squads q ON q.id = n.squad_id";

pub fn note(row: &Row) -> rusqlite::Result<SearchedNote> {
    Ok(SearchedNote {
        id: row.get(0)?,
        about: row.get(1)?,
        names: row.get(2)?,
        date: row.get(3)?,
        text: row.get(4)?,
    })
}

/// What the AI can search. It always has the real names: they stay on this computer.
pub struct SearchDatabase {
    guarded: Mutex<Connection>,
    /// Also cannot write. For what the dashboard itself has to know: who the user is, and the
    /// progress rules.
    own: Database,
}

impl Database {
    pub fn for_search(&self) -> Result<SearchDatabase, StoreError> {
        let path = self.path()?;
        let mut guarded = read_only(&path)?;
        guarded.authorizer(Some(guard))?;
        Ok(SearchDatabase {
            guarded: Mutex::new(guarded),
            own: Self {
                connection: Arc::new(Mutex::new(read_only(&path)?)),
                hiding: None,
            },
        })
    }
}

fn read_only(path: &Path) -> rusqlite::Result<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    Connection::open_with_flags(path, flags)
}

fn guard(asked: AuthContext) -> Authorization {
    let may = match asked.action {
        AuthAction::Select | AuthAction::Function { .. } | AuthAction::Recursive => true,
        AuthAction::Read { table_name, .. } => !BLOCKED.contains(&table_name),
        // The word index looks at this itself, to see whether the file changed.
        AuthAction::Pragma {
            pragma_name,
            pragma_value,
        } => pragma_name == "data_version" && pragma_value.is_none(),
        _ => false,
    };
    if may {
        Authorization::Allow
    } else {
        Authorization::Deny
    }
}

impl SearchDatabase {
    fn guarded(&self) -> MutexGuard<'_, Connection> {
        self.guarded.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl SearchStore for SearchDatabase {
    fn period(&self, today: Date) -> Period {
        Period::saved(&self.own).unwrap_or_else(|| Period::running_semester(today))
    }

    fn uses_notes(&self) -> bool {
        self.own.setting("notes_enabled").as_deref() != Some("0")
    }

    fn overview(&self, skills: &[Skill], period: Period) -> Result<Overview, StoreError> {
        self.own.overview(skills, period)
    }

    fn evaluations(&self) -> Result<Vec<SearchedEvaluation>, StoreError> {
        let found = all(
            &self.guarded(),
            "SELECT e.student_id, e.id, e.skill, e.kind, e.level, e.date, e.assessor,
                    e.review_request_id, e.review_request_title, e.review_request_status,
                    e.open_reviewers, COALESCE(e.text, ''), s.name
             FROM evaluations e JOIN students s ON s.id = e.student_id ORDER BY e.date, e.id",
            |row| {
                Ok(SearchedEvaluation {
                    student: row.get(0)?,
                    student_name: row.get(12)?,
                    written: WrittenEvaluation {
                        evaluation: evaluation(row)?,
                        text: row.get(11)?,
                    },
                })
            },
        )?;
        Ok(found)
    }

    fn waiting(&self) -> Result<HashSet<i64>, StoreError> {
        let sql = "SELECT review_request_id FROM received_requests
                   WHERE status IN ('not_started', 'in_progress')";
        let found = all(&self.guarded(), sql, |row| row.get(0))?;
        Ok(found.into_iter().collect())
    }

    fn request_note(&self, request: i64) -> Result<Option<String>, StoreError> {
        let db = self.guarded();
        let sql = "SELECT note FROM request_notes WHERE review_request_id = ?1";
        Ok(db.query_row(sql, [request], |row| row.get(0)).optional()?)
    }

    fn general_comments(&self, request: i64) -> Result<Vec<GeneralComment>, StoreError> {
        let db = self.guarded();
        let mut comments = db.prepare(
            "SELECT role = 'self', author, date, text FROM review_comments
             WHERE review_request_id = ?1 ORDER BY date, review_id",
        )?;
        let comments = comments.query_map([request], |row| {
            Ok(GeneralComment {
                request_id: request,
                is_student: row.get(0)?,
                author: row.get(1)?,
                date: row.get(2)?,
                text: row.get(3)?,
            })
        })?;
        Ok(comments.collect::<rusqlite::Result<_>>()?)
    }

    fn comments(&self) -> Result<Vec<SearchedComment>, StoreError> {
        let found = all(
            &self.guarded(),
            "SELECT c.comment_id, c.student_id, s.name, COALESCE(i.name, ''), c.created_at,
                    c.author_name, c.text, p.text
             FROM evidence_comments c JOIN students s ON s.id = c.student_id
             LEFT JOIN evidence_items i
                 ON i.student_id = c.student_id AND i.evidence_id = c.evidence_id
             LEFT JOIN evidence_comments p ON p.comment_id = c.parent_id
             ORDER BY c.created_at DESC",
            |row| {
                Ok(SearchedComment {
                    id: row.get(0)?,
                    student: row.get(1)?,
                    student_name: row.get(2)?,
                    evidence: row.get(3)?,
                    date: row.get(4)?,
                    author: row.get(5)?,
                    text: row.get(6)?,
                    question: row.get(7)?,
                })
            },
        )?;
        Ok(found)
    }

    fn notes(&self) -> Result<Vec<SearchedNote>, StoreError> {
        let sql = format!("{NOTES} ORDER BY n.created_at DESC");
        Ok(all(&self.guarded(), &sql, note)?)
    }

    fn evidence(&self) -> Result<Vec<SearchedEvidence>, StoreError> {
        let found = all(
            &self.guarded(),
            "SELECT i.evidence_id, i.student_id, s.name, i.name, i.kind, i.collections, i.skills,
                    i.created_at
             FROM evidence_items i JOIN students s ON s.id = i.student_id
             ORDER BY i.created_at DESC",
            |row| {
                Ok(SearchedEvidence {
                    id: row.get(0)?,
                    student: row.get(1)?,
                    student_name: row.get(2)?,
                    name: row.get(3)?,
                    kind: row.get(4)?,
                    collections: row.get(5)?,
                    skills: row.get(6)?,
                    date: row.get(7)?,
                })
            },
        )?;
        Ok(found)
    }

    fn with_evidence(&self) -> Result<HashSet<i64>, StoreError> {
        let sql = "SELECT student_id FROM evidence_fetches";
        let found = all(&self.guarded(), sql, |row| row.get(0))?;
        Ok(found.into_iter().collect())
    }

    fn drafts(&self) -> Result<Vec<SearchedDraft>, StoreError> {
        let found = all(
            &self.guarded(),
            "SELECT d.review_request_id, d.skill, d.level, d.text, s.id, s.name
             FROM review_drafts d
             LEFT JOIN students s ON s.id = (SELECT e.student_id FROM evaluations e
                 WHERE e.review_request_id = d.review_request_id LIMIT 1)
             LEFT JOIN review_draft_extras x ON x.review_request_id = d.review_request_id
             WHERE x.submitted_at IS NULL ORDER BY d.updated_at DESC",
            |row| {
                let student: Option<i64> = row.get(4)?;
                let name: Option<String> = row.get(5)?;
                Ok(SearchedDraft {
                    request: row.get(0)?,
                    skill: row.get(1)?,
                    level: row.get(2)?,
                    text: row.get(3)?,
                    student: student.zip(name),
                })
            },
        )?;
        Ok(found)
    }

    fn themes(&self) -> Result<Vec<Theme>, StoreError> {
        Ok(themes(&self.guarded())?)
    }

    fn has_vectors(&self, model: &str) -> Result<bool, StoreError> {
        Ok(has_vectors(&self.guarded(), model)?)
    }

    fn ranked(
        &self,
        query: &str,
        vector: Option<(&str, &[f32])>,
        sources: &[Source],
    ) -> Result<Vec<String>, StoreError> {
        Ok(ranked(&self.guarded(), query, vector, sources)?)
    }
}
