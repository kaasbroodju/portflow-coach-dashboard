//! The feedback requests to the user, and the answers that are not sent yet (spec 080).

use std::collections::{BTreeMap, HashMap, HashSet};

use domain::{
    AskedGoal, EvidenceComment, FeedbackComment, FeedbackDetails, FeedbackInvitation,
    FeedbackRequest, FeedbackRequests, FeedbackStore, Invitee, LEF, Settings, ShownNames,
    StoreError, skill_of_goal,
};
use jiff::Timestamp;
use rusqlite::{Connection, params};
use serde_json::{Value, json};

use crate::Database;
use crate::database::all;
use crate::evidence::staff_roles;
use crate::overview::USER_NAME;

/// Written by the fetch round.
const LAST_FETCH: &str = "fetch_last_finished";

impl FeedbackStore for Database {
    fn save_feedback_invitations(
        &self,
        invitations: &[FeedbackInvitation],
        keeps_completed: bool,
    ) -> Result<(), StoreError> {
        let mut connection = self.connection();
        let db = connection.transaction()?;
        let stored: Vec<(i64, bool)> = all(
            &db,
            "SELECT invitation_id, completed FROM feedback_invitations",
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let known: HashSet<i64> = invitations.iter().map(|invitation| invitation.id).collect();
        for (id, is_completed) in stored {
            if known.contains(&id) || (keeps_completed && is_completed) {
                continue;
            }
            for table in [
                "feedback_invitations",
                "feedback_messages",
                "feedback_drafts",
            ] {
                let delete = format!("DELETE FROM {table} WHERE invitation_id = ?1");
                db.execute(&delete, [id])?;
            }
        }
        for invitation in invitations {
            db.execute(
                "INSERT INTO feedback_invitations (invitation_id, request_id, comment_id,
                     portfolio_id, recipient_id, student_portflow_id, student_name, resource_type,
                     resource_id, resource_name, completed, created_at, due_date)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                 ON CONFLICT (invitation_id) DO UPDATE SET
                     request_id = excluded.request_id, comment_id = excluded.comment_id,
                     portfolio_id = excluded.portfolio_id, recipient_id = excluded.recipient_id,
                     student_portflow_id = excluded.student_portflow_id,
                     student_name = excluded.student_name, resource_type = excluded.resource_type,
                     resource_id = excluded.resource_id, resource_name = excluded.resource_name,
                     completed = excluded.completed, created_at = excluded.created_at,
                     due_date = excluded.due_date",
                params![
                    invitation.id,
                    invitation.request,
                    invitation.comment,
                    invitation.portfolio,
                    invitation.recipient,
                    invitation.student_portflow_id,
                    invitation.student_name,
                    invitation.resource_type,
                    invitation.resource,
                    invitation.resource_name,
                    invitation.is_completed,
                    invitation.created_at,
                    invitation.due_date,
                ],
            )?;
        }
        Ok(db.commit()?)
    }

    fn save_feedback_details(
        &self,
        invitation: i64,
        details: &Result<FeedbackDetails, String>,
    ) -> Result<(), StoreError> {
        let now = Timestamp::now().to_string();
        let mut connection = self.connection();
        let db = connection.transaction()?;
        let details = match details {
            Ok(details) => details,
            Err(problem) => {
                db.execute(
                    "UPDATE feedback_invitations SET details_at = ?2, details_error = ?3
                     WHERE invitation_id = ?1",
                    params![invitation, now, problem],
                )?;
                return Ok(db.commit()?);
            }
        };
        db.execute(
            "UPDATE feedback_invitations SET details_at = ?2, details_error = '', text = ?3,
                 evidence_id = ?4, version = ?5, goals = ?6, invitees = ?7
             WHERE invitation_id = ?1",
            params![
                invitation,
                now,
                details.question,
                details.evidence,
                details.version,
                goals_json(&details.goals).to_string(),
                invitees_json(&details.invitees).to_string(),
            ],
        )?;
        db.execute(
            "DELETE FROM feedback_messages WHERE invitation_id = ?1",
            [invitation],
        )?;
        for FeedbackComment { is_reply, comment } in &details.comments {
            db.execute(
                "INSERT OR REPLACE INTO feedback_messages (invitation_id, comment_id, parent_id,
                     kind, text, created_at, author_id, author_name, author_role)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    invitation,
                    comment.id,
                    comment.parent_id,
                    if *is_reply { "reply" } else { "remark" },
                    comment.text,
                    comment.created_at,
                    comment.author_id,
                    comment.author_name,
                    comment.author_role,
                ],
            )?;
        }
        Ok(db.commit()?)
    }

    fn feedback_requests(&self) -> Result<FeedbackRequests, StoreError> {
        let user = self.setting(USER_NAME);
        let has_fetched = self.setting(LAST_FETCH).is_some();
        let mut connection = self.shown_connection();
        let db = connection.transaction()?;
        let mut comments = comments(&db)?;
        let mut drafts: HashMap<i64, BTreeMap<String, String>> = HashMap::new();
        let stored: Vec<(i64, String, String)> = all(
            &db,
            "SELECT invitation_id, part, text FROM feedback_drafts",
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        for (invitation, part, text) in stored {
            drafts.entry(invitation).or_default().insert(part, text);
        }
        let requests: Vec<FeedbackRequest> = all(
            &db,
            "SELECT f.*, s.id AS student, c.name AS coach FROM feedback_invitations f
             LEFT JOIN students s ON s.id = (SELECT MIN(id) FROM students
                                             WHERE portflow_user_id = f.student_portflow_id)
             LEFT JOIN staff c ON c.id = s.coach_id
             ORDER BY f.created_at DESC, f.invitation_id DESC",
            |row| {
                let invitation = FeedbackInvitation {
                    id: row.get("invitation_id")?,
                    request: row.get("request_id")?,
                    comment: row.get("comment_id")?,
                    portfolio: row.get("portfolio_id")?,
                    recipient: row.get("recipient_id")?,
                    student_portflow_id: row.get("student_portflow_id")?,
                    student_name: row.get("student_name")?,
                    resource_type: row.get("resource_type")?,
                    resource: row.get("resource_id")?,
                    resource_name: row.get("resource_name")?,
                    is_completed: row.get("completed")?,
                    created_at: row.get("created_at")?,
                    due_date: row.get("due_date")?,
                };
                let fetched_at: Option<String> = row.get("details_at")?;
                let problem: String = row.get("details_error")?;
                let question: Option<String> = row.get("text")?;
                let (goals, invitees): (String, String) = (row.get("goals")?, row.get("invitees")?);
                let details = FeedbackDetails {
                    question: question.unwrap_or_default(),
                    evidence: row.get("evidence_id")?,
                    version: row.get("version")?,
                    goals: goals_of(&goals),
                    invitees: invitees_of(&invitees),
                    comments: comments.remove(&invitation.id).unwrap_or_default(),
                };
                Ok(FeedbackRequest {
                    draft: drafts.remove(&invitation.id).unwrap_or_default(),
                    fetched: fetched_at.map(|_| match &*problem {
                        "" => Ok(()),
                        problem => Err(problem.into()),
                    }),
                    details,
                    student: row.get("student")?,
                    coach: row.get("coach")?,
                    invitation,
                })
            },
        )?;
        Ok(FeedbackRequests {
            were_fetched: has_fetched || !requests.is_empty(),
            requests,
            staff: staff_roles(&db)?,
            user,
        })
    }

    fn save_feedback_draft(
        &self,
        invitation: i64,
        draft: &BTreeMap<String, String>,
    ) -> Result<(), StoreError> {
        let now = Timestamp::now().to_string();
        let draft = draft.iter().map(|(part, text)| (part, self.real(text)));
        let draft: Vec<_> = draft.collect();
        let mut connection = self.connection();
        let db = connection.transaction()?;
        let delete = "DELETE FROM feedback_drafts WHERE invitation_id = ?1";
        db.execute(delete, [invitation])?;
        for (part, text) in draft {
            let text = text.trim();
            if text.is_empty() {
                continue;
            }
            db.execute(
                "INSERT INTO feedback_drafts (invitation_id, part, text, updated_at)
                 VALUES (?1, ?2, ?3, ?4)",
                params![invitation, part, text, now],
            )?;
        }
        Ok(db.commit()?)
    }

    fn mark_feedback_completed(&self, invitation: i64) -> Result<(), StoreError> {
        let update = "UPDATE feedback_invitations SET completed = 1 WHERE invitation_id = ?1";
        self.connection().execute(update, [invitation])?;
        Ok(())
    }
}

fn comments(db: &Connection) -> rusqlite::Result<HashMap<i64, Vec<FeedbackComment>>> {
    let sql = "SELECT * FROM feedback_messages ORDER BY created_at, comment_id";
    let stored: Vec<(i64, FeedbackComment)> = all(db, sql, |row| {
        let kind: String = row.get("kind")?;
        let comment = EvidenceComment {
            id: row.get("comment_id")?,
            parent_id: row.get("parent_id")?,
            text: row.get("text")?,
            created_at: row.get("created_at")?,
            author_id: row.get("author_id")?,
            author_name: row.get("author_name")?,
            author_role: row.get("author_role")?,
            ..EvidenceComment::default()
        };
        let is_reply = kind == "reply";
        Ok((
            row.get("invitation_id")?,
            FeedbackComment { is_reply, comment },
        ))
    })?;
    let mut comments: HashMap<i64, Vec<FeedbackComment>> = HashMap::new();
    for (invitation, comment) in stored {
        comments.entry(invitation).or_default().push(comment);
    }
    Ok(comments)
}

/// The JSON is that of the Python app, whose database the user may have copied.
fn goals_json(goals: &[AskedGoal]) -> Value {
    let goals = goals.iter().map(|goal| {
        json!({
            "requested_goal_id": goal.id,
            "name": goal.name,
            "code": skill_of_goal(&LEF, &goal.name).map(|skill| skill.code),
            "sub_goals": goal.sub_goals,
        })
    });
    goals.collect()
}

fn list(json: &str) -> Vec<Value> {
    serde_json::from_str(json).unwrap_or_default()
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().into()
}

fn goals_of(json: &str) -> Vec<AskedGoal> {
    let goals = list(json).into_iter().filter_map(|goal| {
        let sub_goals = goal["sub_goals"].as_array();
        let sub_goals = sub_goals.into_iter().flatten().filter_map(Value::as_i64);
        Some(AskedGoal {
            id: goal["requested_goal_id"].as_i64()?,
            name: text(&goal["name"]),
            sub_goals: sub_goals.collect(),
        })
    });
    goals.collect()
}

fn invitees_json(invitees: &[Invitee]) -> Value {
    let invitees = invitees.iter().map(|person| {
        json!({
            "id": person.id,
            "name": person.name,
            "role": person.role,
            "completed": person.is_completed,
        })
    });
    invitees.collect()
}

fn invitees_of(json: &str) -> Vec<Invitee> {
    let invitees = list(json).into_iter().filter_map(|person| {
        Some(Invitee {
            id: person["id"].as_i64()?,
            name: text(&person["name"]),
            role: text(&person["role"]),
            is_completed: person["completed"] == true,
        })
    });
    invitees.collect()
}
