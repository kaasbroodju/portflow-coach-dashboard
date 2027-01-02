//! The open review requests, and the page of one student (specs 030, 032, 041 F10, 059).

use std::collections::{BTreeSet, HashMap, HashSet};

use domain::{
    AssessedStudent, AssessmentHistory, Conversation, Denial, EvaluationStore, GeneralComment,
    OpenRequest, Period, RequestHistory, Requester, RequestsToMe, Selection, SentRequest, Settings,
    Skill, StoreError, StoredTexts, Student, StudentPage, WrittenEvaluation,
    hides_unready_requests, is_behind,
};
use rusqlite::{Connection, OptionalExtension, Params, params};

use crate::Database;
use crate::database::all;
use crate::evidence::staff_roles;
use crate::overview::{EVALUATIONS, RulesInput, USER_NAME, evaluation, per_student, students};

/// The open requests to the user of which the student did not hand in the self-evaluation (spec
/// 091, F2). Not those of which that is not known: the student is not in the dashboard, or was
/// not fetched since.
pub(crate) fn without_self_evaluation(db: &Connection) -> rusqlite::Result<Vec<(i64, i64)>> {
    let found: Vec<(i64, i64, String, Option<String>)> = all(
        db,
        "SELECT r.review_request_id, s.id, r.created_at, s.fetched_at
         FROM received_requests r JOIN students s
         ON s.id = (SELECT MIN(id) FROM students WHERE portflow_user_id = r.student_portflow_id)
         WHERE r.status IN ('not_started', 'in_progress')
             AND NOT EXISTS (SELECT 1 FROM evaluations e
                 WHERE e.review_request_id = r.review_request_id AND e.kind = 'self')
             AND NOT EXISTS (SELECT 1 FROM review_comments c
                 WHERE c.review_request_id = r.review_request_id AND c.role = 'self')
         ORDER BY r.created_at, r.review_request_id",
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
    )?;
    let known = found
        .into_iter()
        .filter(|(_, _, created_at, fetched_at)| !is_behind(created_at, fetched_at.as_deref()));
    Ok(known
        .map(|(request, student, ..)| (request, student))
        .collect())
}

/// The requests that stay out of sight; none when the user wants to see everything.
pub(crate) fn unready(db: &Connection, hides: bool) -> rusqlite::Result<HashSet<i64>> {
    if !hides {
        return Ok(HashSet::new());
    }
    let requests = without_self_evaluation(db)?.into_iter();
    Ok(requests.map(|(request, _)| request).collect())
}

impl EvaluationStore for Database {
    fn requests_to_me(&self) -> Result<RequestsToMe, StoreError> {
        let hides = hides_unready_requests(self);
        let were_fetched = self.setting("requests_last_fetched").is_some();
        let mut connection = self.shown_connection();
        let db = connection.transaction()?;
        let mut skills: HashMap<i64, BTreeSet<String>> = HashMap::new();
        let handed_in: Vec<(i64, String)> = all(
            &db,
            "SELECT DISTINCT e.review_request_id, e.skill FROM evaluations e
             JOIN received_requests r ON r.review_request_id = e.review_request_id
             WHERE e.kind = 'self'",
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        for (request, skill) in handed_in {
            skills.entry(request).or_default().insert(skill);
        }
        let unready = unready(&db, hides)?;
        let mut requests = all(
            &db,
            "SELECT r.review_request_id, r.title, r.student_name, r.created_at,
                    s.id, s.name, s.fetched_at
             FROM received_requests r LEFT JOIN students s
             ON s.id = (SELECT MIN(id) FROM students WHERE portflow_user_id = r.student_portflow_id)
             WHERE r.status IN ('not_started', 'in_progress')",
            |row| {
                let request_id = row.get(0)?;
                let created_at: String = row.get(3)?;
                let fetched_at: Option<String> = row.get(6)?;
                let student: Option<i64> = row.get(4)?;
                let student = student.map(|id| {
                    Ok::<_, rusqlite::Error>(Requester {
                        id,
                        name: row.get(5)?,
                        is_behind: is_behind(&created_at, fetched_at.as_deref()),
                    })
                });
                Ok(OpenRequest {
                    request_id,
                    title: row.get(1)?,
                    student_name: row.get(2)?,
                    student: student.transpose()?,
                    created_at,
                    skills: skills.remove(&request_id).unwrap_or_default(),
                })
            },
        )?;
        requests.retain(|request: &OpenRequest| !unready.contains(&request.request_id));
        Ok(RequestsToMe {
            were_fetched,
            unready: unready.len(),
            requests,
        })
    }

    fn request_histories(&self) -> Result<Vec<RequestHistory>, StoreError> {
        let hides = hides_unready_requests(self);
        let mut connection = self.shown_connection();
        let db = connection.transaction()?;
        let texts = |sql: &str| -> rusqlite::Result<HashMap<i64, Vec<(String, String)>>> {
            let mut found: HashMap<i64, Vec<(String, String)>> = HashMap::new();
            let rows = all(&db, sql, |row| {
                let author: Option<String> = row.get(2)?;
                Ok((row.get(0)?, (row.get(1)?, author.unwrap_or_default())))
            })?;
            for (request, text) in rows {
                found.entry(request).or_default().push(text);
            }
            Ok(found)
        };
        let mut assessments = texts(
            "SELECT review_request_id, date, assessor FROM evaluations
             WHERE kind = 'assessed' AND date != '' AND review_request_id IS NOT NULL",
        )?;
        let mut comments = texts(
            "SELECT review_request_id, date, author FROM review_comments WHERE role != 'self'",
        )?;
        let unready = unready(&db, hides)?;
        let mut handed_in: HashMap<i64, String> = HashMap::new();
        if hides {
            let days = "SELECT review_request_id, MIN(date) FROM evaluations
                        WHERE kind = 'self' AND date != '' AND review_request_id IS NOT NULL
                        GROUP BY review_request_id";
            let days: Vec<_> = all(&db, days, |row| Ok((row.get(0)?, row.get(1)?)))?;
            handed_in.extend(days);
        }
        let requests: Vec<(i64, RequestHistory)> = all(
            &db,
            "SELECT review_request_id, status, created_at FROM received_requests",
            |row| {
                let request = row.get(0)?;
                let history = RequestHistory {
                    status: row.get(1)?,
                    created_at: row.get(2)?,
                    handed_in: handed_in.remove(&request),
                    assessments: assessments.remove(&request).unwrap_or_default(),
                    comments: comments.remove(&request).unwrap_or_default(),
                };
                Ok((request, history))
            },
        )?;
        let ready = requests
            .into_iter()
            .filter(|(request, _)| !unready.contains(request));
        Ok(ready.map(|(_, history)| history).collect())
    }

    fn assessment_history(&self) -> Result<AssessmentHistory, StoreError> {
        let mut connection = self.shown_connection();
        let db = connection.transaction()?;
        let mut evaluations = per_student(&db, EVALUATIONS, evaluation)?;
        let students = all(
            &db,
            "SELECT id, portflow_user_id, start_date FROM students ORDER BY id",
            |row| {
                let id = row.get(0)?;
                Ok(AssessedStudent {
                    id,
                    portflow_id: row.get(1)?,
                    start_date: row.get(2)?,
                    evaluations: evaluations.remove(&id).unwrap_or_default(),
                })
            },
        )?;
        let received = all(
            &db,
            "SELECT review_request_id, student_portflow_id, status, created_at
             FROM received_requests",
            |row| {
                let created_at: Option<String> = row.get(3)?;
                Ok(SentRequest {
                    request: row.get(0)?,
                    student_portflow_id: row.get(1)?,
                    status: row.get(2)?,
                    created_at: created_at.unwrap_or_default(),
                })
            },
        )?;
        let denials = all(
            &db,
            "SELECT review_request_id, student_id, created_at, skills
             FROM denied_requests WHERE mine = 1",
            |row| {
                let (created, skills): (String, String) = (row.get(2)?, row.get(3)?);
                Ok(Denial {
                    request: row.get(0)?,
                    student: row.get(1)?,
                    // The Python app stored the whole moment.
                    created: created.get(..10).unwrap_or(&created).into(),
                    skills: serde_json::from_str(&skills).unwrap_or_default(),
                })
            },
        )?;
        Ok(AssessmentHistory {
            students,
            received,
            denials,
        })
    }

    fn student_page(
        &self,
        skills: &[Skill],
        period: Period,
        student: i64,
    ) -> Result<Option<StudentPage>, StoreError> {
        let user = self.setting(USER_NAME);
        let mut connection = self.shown_connection();
        let db = connection.transaction()?;
        let input = RulesInput::read(&db, user)?;
        let rules = input.rules(skills, period);
        let row = students(&db, &rules)?
            .into_iter()
            .find(|row| row.id == student);
        let Some(row) = row else {
            return Ok(None);
        };
        let (start, end): (Option<String>, Option<String>) = db.query_row(
            "SELECT start_date, end_date FROM students WHERE id = ?1",
            [student],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let details = Student {
            semester: row.semester,
            start_date: start.as_deref(),
            end_date: end.as_deref(),
            has_access: row.has_access,
        };
        let mut query = db.prepare(
            "SELECT student_id, id, skill, kind, level, date, assessor, review_request_id,
                    review_request_title, review_request_status, open_reviewers
             FROM evaluations WHERE student_id = ?1",
        )?;
        let evaluations = query.query_map([student], evaluation)?;
        let evaluations = evaluations.collect::<rusqlite::Result<Vec<_>>>()?;
        let own = period.of_student(details.start_date, details.end_date);
        Ok(Some(StudentPage {
            period: own,
            has_own_period: own != period,
            assessed: rules.assessed_requests(details, &evaluations),
            self_assessment: rules.self_assessment(details, &evaluations),
            row,
        }))
    }

    fn conversations(
        &self,
        skills: &[Skill],
        student: i64,
        selection: &Selection,
    ) -> Result<Vec<Conversation>, StoreError> {
        let mut connection = self.shown_connection();
        let db = connection.transaction()?;
        let sql = "SELECT name FROM students WHERE id = ?1";
        let name = db.query_row(sql, [student], |row| row.get(0)).optional()?;
        let Some(student_name) = name else {
            return Ok(Vec::new());
        };
        let mut texts = StoredTexts {
            student_name,
            staff: staff_roles(&db)?,
            ..StoredTexts::default()
        };
        for request in &selection.requests {
            let of_request = written(&db, student, "review_request_id", *request)?;
            texts.evaluations.extend(of_request);
            if let Some(note) = note(&db, student, *request)? {
                texts.notes.insert(*request, note);
            }
            texts.comments.extend(comments(&db, student, *request)?);
        }
        for id in &selection.loose {
            texts.evaluations.extend(written(&db, student, "id", *id)?);
        }
        Ok(texts.conversations(skills))
    }
}

pub fn written(
    db: &Connection,
    student: i64,
    column: &str,
    id: i64,
) -> rusqlite::Result<Vec<WrittenEvaluation>> {
    written_where(
        db,
        &format!("student_id = ?1 AND {column} = ?2"),
        params![student, id],
    )
}

pub fn written_where(
    db: &Connection,
    condition: &str,
    values: impl Params,
) -> rusqlite::Result<Vec<WrittenEvaluation>> {
    let sql = format!(
        "SELECT student_id, id, skill, kind, level, date, assessor, review_request_id,
                review_request_title, review_request_status, open_reviewers, text
         FROM evaluations WHERE {condition}"
    );
    let mut query = db.prepare(&sql)?;
    let rows = query.query_map(values, |row| {
        let text: Option<String> = row.get(11)?;
        Ok(WrittenEvaluation {
            evaluation: evaluation(row)?,
            text: text.unwrap_or_default(),
        })
    })?;
    rows.collect()
}

/// A request to the user has its note already before the student is fetched again.
pub fn note(db: &Connection, student: i64, request: i64) -> rusqlite::Result<Option<String>> {
    let stored: Option<Option<String>> = db
        .query_row(
            "SELECT note FROM (
                 SELECT 1 AS place, note FROM request_notes
                 WHERE review_request_id = ?1 AND student_id = ?2
                 UNION ALL
                 SELECT 2, note FROM received_requests WHERE review_request_id = ?1
             ) ORDER BY place LIMIT 1",
            params![request, student],
            |row| row.get(0),
        )
        .optional()?;
    Ok(stored.flatten())
}

/// The student first, and then the assessors.
pub fn comments(
    db: &Connection,
    student: i64,
    request: i64,
) -> rusqlite::Result<Vec<GeneralComment>> {
    let mut query = db.prepare(
        "SELECT role = 'self', author, date, text FROM review_comments
         WHERE review_request_id = ?1 AND student_id = ?2 ORDER BY role != 'self', date, review_id",
    )?;
    let rows = query.query_map(params![request, student], |row| {
        Ok(GeneralComment {
            request_id: request,
            is_student: row.get(0)?,
            author: row.get(1)?,
            date: row.get(2)?,
            text: row.get(3)?,
        })
    })?;
    rows.collect()
}
