//! The feedback requests to the user, and answering them
//! (docs/portflow-API-reverse-engineer.md, §4.17).

#[cfg(test)]
mod tests;

use std::collections::HashMap;

use domain::{
    AskedComment, AskedGoal, FeedbackAnswer, FeedbackInvitation, FetchError, Fetched, FoundComment,
    Invitee, PortflowFeedback, ReviewError, SubmitRole, Token,
};
use reqwest::Method;
use serde_json::{Value, json};

use crate::Portflow;
use crate::evidence::comment;
use crate::reviews::accepted;
use crate::students::{list, text};

const ALL_GOOD: [u16; 3] = [200, 201, 204];

impl PortflowFeedback for Portflow {
    fn feedback_invitations(
        &self,
        token: &Token,
        completed: bool,
    ) -> Fetched<Vec<FeedbackInvitation>> {
        let path = format!(
            "/feedback-request/invitations?completed={completed}&order_by=created_at\
             &order_direction=desc"
        );
        let found = if completed {
            match self.fetch(&format!("{path}&page=1&per_page=50"), token)? {
                Value::Array(found) => found,
                _ => return Err(FetchError::Failed),
            }
        } else {
            self.fetch_pages(&path, token)?
        };
        Ok(found.iter().filter_map(invitation).collect())
    }

    fn evidence_of_comment(
        &self,
        token: &Token,
        portfolio: i64,
        comment: i64,
    ) -> Fetched<Option<i64>> {
        let path = format!("/portfolios/{portfolio}/comments/{comment}");
        let comment = self.get_once(&path, token)?;
        let is_evidence = comment["commentable_type"] == "Evidence";
        let evidence = comment["commentable_id"].as_i64();
        Ok(evidence.filter(|_| is_evidence))
    }

    fn comments_on_evidence(
        &self,
        token: &Token,
        portfolio: i64,
        evidence: i64,
    ) -> Fetched<Vec<AskedComment>> {
        let path = format!("/portfolios/{portfolio}/evidence/{evidence}/comments");
        self.asked_comments(&path, token, evidence)
    }

    fn comments_on_collection(
        &self,
        token: &Token,
        portfolio: i64,
        collection: i64,
    ) -> Fetched<Vec<AskedComment>> {
        let path = format!("/portfolios/{portfolio}/collections/{collection}/comments");
        self.asked_comments(&path, token, collection)
    }

    fn answer_feedback(&self, token: &Token, answer: &FeedbackAnswer) -> Result<(), ReviewError> {
        let path = format!(
            "/portfolios/{}/feedback-requests/{}/responses",
            answer.portfolio, answer.request
        );
        let answer = self.send(Method::POST, &path, token, Some(&body(answer)));
        accepted(answer.status, &ALL_GOOD)
    }

    fn complete_feedback(&self, token: &Token, invitation: i64) -> Result<(), ReviewError> {
        let path = format!("/feedback-request/invitations/{invitation}");
        let body = json!({"completed": true});
        let answer = self.send(Method::PUT, &path, token, Some(&body));
        accepted(answer.status, &ALL_GOOD)
    }
}

impl Portflow {
    /// `on` is the evidence or the collection that they are about.
    fn asked_comments(&self, path: &str, token: &Token, on: i64) -> Fetched<Vec<AskedComment>> {
        let comments = self.fetch_until_repeated(path, token)?;
        let comments = comments.iter().filter_map(|raw| asked_comment(raw, on));
        Ok(comments.collect())
    }
}

fn invitation(raw: &Value) -> Option<FeedbackInvitation> {
    let request = &raw["request"];
    let portfolio = raw["portfolio_id"].as_i64();
    let created_at = [&raw["created_at"], &request["created_at"]].map(text);
    let created_at = created_at.into_iter().find(|moment| !moment.is_empty());
    let due_date = text(&request["suggested_due_date"]);
    Some(FeedbackInvitation {
        id: raw["id"].as_i64()?,
        request: request["id"].as_i64()?,
        comment: request["comment_id"].as_i64(),
        portfolio: portfolio.or_else(|| request["portfolio_id"].as_i64())?,
        recipient: raw["recipient_id"].as_i64(),
        student_portflow_id: request["portfolio_owner_id"].as_i64(),
        student_name: text(&request["portfolio_owner_name"]).trim().into(),
        resource_type: text(&request["resource_type"]),
        resource: request["resource_id"].as_i64(),
        resource_name: text(&request["resource_name"]).trim().into(),
        is_completed: raw["completed"] == true,
        created_at: created_at.unwrap_or_default(),
        due_date: (!due_date.is_empty()).then_some(due_date),
    })
}

fn asked_comment(raw: &Value, on: i64) -> Option<AskedComment> {
    let request = &raw["feedback_request"];
    let invitations = list(&request["invitations"]);
    let completed: HashMap<i64, bool> = invitations
        .filter_map(|raw| Some((raw["recipient_id"].as_i64()?, raw["completed"] == true)))
        .collect();
    let goals = list(&request["goals"]).filter_map(|raw| {
        let sub_goals = list(&raw["sub_goals"]).filter_map(|raw| raw["id"].as_i64());
        Some(AskedGoal {
            id: raw["id"].as_i64()?,
            name: text(&raw["name"]).trim().into(),
            sub_goals: sub_goals.collect(),
        })
    });
    let invitees = list(&request["invitees"]).filter_map(|raw| {
        let id = raw["id"].as_i64()?;
        Some(Invitee {
            id,
            name: text(&raw["name"]).trim().into(),
            role: text(&raw["current_role"]),
            is_completed: completed.get(&id).copied().unwrap_or_default(),
        })
    });
    Some(AskedComment {
        found: FoundComment {
            comment: comment(raw, on, None)?,
            has_replies: raw["child_count"].as_i64().is_some_and(|count| count > 0),
        },
        goals: goals.collect(),
        invitees: invitees.collect(),
    })
}

fn body(answer: &FeedbackAnswer) -> Value {
    let goals = answer.goals.iter().map(|goal| {
        let sub_goals = goal.sub_goals.iter();
        let sub_goals = sub_goals.map(|id| json!({"requested_sub_goal_id": id, "text": ""}));
        json!({
            "requested_goal_id": goal.goal,
            "text": goal.text,
            "sub_goal_responses": sub_goals.collect::<Value>(),
        })
    });
    json!({
        "text": answer.text,
        "attachments": [],
        "created_by_role": match answer.role {
            SubmitRole::Coach => "coach",
            SubmitRole::Assessor => "assessor",
        },
        "goal_responses": goals.collect::<Value>(),
    })
}
