//! The open review requests, and the page of one student (specs 030, 032, 041 F10, 059).

use std::collections::{BTreeSet, HashMap};

use domain::{
    EvaluationStore, OpenRequest, Period, Requester, RequestsToMe, Settings, Skill, StoreError,
    Student, StudentPage, is_behind,
};

use crate::Database;
use crate::database::all;
use crate::overview::{RulesInput, USER_NAME, evaluation, students};

impl EvaluationStore for Database {
    fn requests_to_me(&self) -> Result<RequestsToMe, StoreError> {
        let were_fetched = self.setting("requests_last_fetched").is_some();
        let mut connection = self.connection();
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
        let requests = all(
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
        Ok(RequestsToMe {
            were_fetched,
            requests,
        })
    }

    fn student_page(
        &self,
        skills: &[Skill],
        period: Period,
        student: i64,
    ) -> Result<Option<StudentPage>, StoreError> {
        let user = self.setting(USER_NAME);
        let mut connection = self.connection();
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
}
