//! What Portflow tells about the students (docs/portflow-API-reverse-engineer.md).

#[cfg(test)]
mod tests;

use domain::{
    FeedbackItem, FetchError, Fetched, Goal, InvitationCounts, Kind, PortflowStudents,
    ReceivedRequest, RequestResults, Review, ReviewRequest, SharedStudent, Token,
};
use serde_json::Value;

use crate::Portflow;

/// In real answers the date is in `date`; the others are from the console app (API §4.5, §8).
const DATES: [&str; 9] = [
    "date",
    "submitted_at",
    "evaluated_at",
    "evaluation_date",
    "graded_at",
    "reviewed_at",
    "assessed_at",
    "created_at",
    "updated_at",
];
const ASSESSORS: [&str; 6] = [
    "reviewer",
    "user",
    "author",
    "creator",
    "evaluator",
    "created_by",
];
const ASSESSOR_NAMES: [&str; 4] = [
    "reviewer_name",
    "user_name",
    "author_name",
    "evaluator_name",
];

impl PortflowStudents for Portflow {
    fn shared_students(&self, token: &Token) -> Fetched<Vec<SharedStudent>> {
        // This list has 20 per page, whatever is asked (API §3).
        let path = "/shares/shared-with-me?order_by=created_at&order_direction=desc";
        Ok(shared_students(&self.fetch_until_empty(path, token)?))
    }

    fn goals(&self, token: &Token, portfolio: i64) -> Fetched<Vec<Goal>> {
        let goals = self.fetch_pages(&format!("/portfolios/{portfolio}/goals"), token)?;
        let goal = |goal: &Value| {
            Some(Goal {
                id: goal["id"].as_i64()?,
                name: text(&goal["name"]),
            })
        };
        Ok(goals.iter().filter_map(goal).collect())
    }

    fn feedback_items(
        &self,
        token: &Token,
        portfolio: i64,
        goal: i64,
    ) -> Fetched<Vec<FeedbackItem>> {
        let path = format!("/portfolios/{portfolio}/goals/{goal}/feedback-items");
        let items = self.fetch_pages(&path, token)?;
        Ok(items.iter().filter_map(feedback_item).collect())
    }

    fn reviews(&self, token: &Token, portfolio: i64) -> Fetched<Vec<Review>> {
        let path = format!("/portfolios/{portfolio}/progress-review/reviews");
        let review = |review: &Value| {
            Some(Review {
                id: review["id"].as_i64()?,
                updated_at: text(&review["updated_at"]),
                request_id: review["invitation"]["review_request_id"].as_i64(),
                role: text(&review["role"]),
                author: text(&review["reviewer"]["name"]),
                date: match text(&review["invitation"]["submitted_at"]) {
                    submitted if submitted.is_empty() => text(&review["created_at"]),
                    submitted => submitted,
                },
                comment: text(&review["comment"]),
            })
        };
        all(&self.fetch_pages(&path, token)?, review)
    }

    fn review_requests(&self, token: &Token, portfolio: i64) -> Fetched<Vec<ReviewRequest>> {
        let path = format!(
            "/portfolios/{portfolio}/progress-review/requests\
             ?order_by=created_at&order_direction=desc"
        );
        all(&self.fetch_pages(&path, token)?, review_request)
    }

    fn request_results(
        &self,
        token: &Token,
        portfolio: i64,
        request: i64,
    ) -> Fetched<RequestResults> {
        let path = format!("/portfolios/{portfolio}/progress-review/requests/{request}/results");
        Ok(request_results(&self.fetch(&path, token)?))
    }

    fn received_requests(
        &self,
        token: &Token,
        own_portfolio: &str,
    ) -> Fetched<Vec<ReceivedRequest>> {
        let path = format!(
            "/portfolios/{own_portfolio}/progress-review/invitations/received\
             ?order_by=created_at&order_direction=desc"
        );
        let requests = self.fetch_pages(&path, token)?;
        Ok(requests.iter().filter_map(received_request).collect())
    }
}

/// Fails when one item is of no use: with an item missing, a change could go unseen (spec 047, F3).
fn all<T>(items: &[Value], parse: impl Fn(&Value) -> Option<T>) -> Fetched<Vec<T>> {
    let items: Option<Vec<T>> = items.iter().map(parse).collect();
    items.ok_or(FetchError::Failed)
}

/// Nothing when it is not a list.
pub(crate) fn list(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

pub(crate) fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().into()
}

/// The first ten characters: "2026-11-09".
fn day(moment: &str) -> Option<String> {
    let day = moment.get(..10)?;
    (day.as_bytes()[4] == b'-').then(|| day.into())
}

/// A name without extra spaces.
fn name(value: &Value) -> Option<String> {
    let words: Vec<&str> = value.as_str()?.split_whitespace().collect();
    (!words.is_empty()).then(|| words.join(" "))
}

/// One per student, also when a student shares more than one portfolio (spec 004, F6).
fn shared_students(shares: &[Value]) -> Vec<SharedStudent> {
    let mut students: Vec<SharedStudent> = Vec::new();
    for share in shares {
        let inviter = &share["inviter"];
        let (Some(portflow_id), Some(name)) = (inviter["id"].as_i64(), inviter["name"].as_str())
        else {
            continue;
        };
        if inviter["current_role"] != "student" || name.trim().is_empty() {
            continue;
        }
        let known = students
            .iter()
            .position(|student| student.portflow_id == portflow_id);
        let index = known.unwrap_or_else(|| {
            students.push(SharedStudent {
                portflow_id,
                name: name.trim().into(),
                portfolios: Vec::new(),
            });
            students.len() - 1
        });
        let portfolios = &mut students[index].portfolios;
        if let Some(portfolio) = share["portfolio_id"].as_i64()
            && !portfolios.contains(&portfolio)
        {
            portfolios.push(portfolio);
        }
    }
    students.sort_by_key(|student| student.name.to_lowercase());
    students
}

/// None for something else than an evaluation of the goal itself, such as a professional task.
fn feedback_item(item: &Value) -> Option<FeedbackItem> {
    let evaluation = &item["evaluation"];
    if item["type"] != "criterion_evaluation" || !evaluation.is_object() {
        return None;
    }
    let kind = if item["role"] == "self" {
        Kind::SelfEvaluation
    } else {
        Kind::Assessed
    };
    Some(FeedbackItem {
        kind,
        level: level(evaluation),
        date: date(item),
        assessor: match kind {
            Kind::SelfEvaluation => None,
            Kind::Assessed => assessor(item),
        },
        request_id: evaluation["review_request_id"].as_i64(),
        request_title: evaluation["review_request_title"]
            .as_str()
            .map(String::from),
        request_scored: evaluation["review_request_scored"] == true,
        text: evaluation["comment"].as_str().map(String::from),
    })
}

/// `level` is the id of one of the options in `level_set`.
fn level(evaluation: &Value) -> Option<String> {
    let id = |value: &Value| match value {
        Value::String(id) if !id.is_empty() => Some(id.clone()),
        Value::Number(id) => Some(id.to_string()),
        _ => None,
    };
    let level = id(&evaluation["level"])?;
    let mut options = evaluation["level_set"].as_array()?.iter();
    let option = options.find(|option| id(&option["id"]).as_ref() == Some(&level))?;
    let label = match &option["label"] {
        Value::Number(label) => label.to_string(),
        label => label.as_str()?.trim().into(),
    };
    if label.to_lowercase() == "startniveau" {
        return Some("0".into());
    }
    (!label.is_empty()).then_some(label)
}

fn date(item: &Value) -> String {
    let sources = [item, &item["evaluation"]].into_iter();
    let mut dates = sources.flat_map(|source| DATES.map(|key| source[key].as_str().and_then(day)));
    dates.find_map(|date| date).unwrap_or_default()
}

fn assessor(item: &Value) -> Option<String> {
    [&item["evaluation"], item].into_iter().find_map(|source| {
        let people = ASSESSORS.iter().map(|key| &source[*key]["name"]);
        let names = ASSESSOR_NAMES.iter().map(|key| &source[*key]);
        people.chain(names).find_map(name)
    })
}

fn review_request(request: &Value) -> Option<ReviewRequest> {
    let count = |status| request[format!("{status}_invitations_count")].as_i64();
    let counts = || {
        Some(InvitationCounts {
            not_started: count("not_started")?,
            in_progress: count("in_progress")?,
            submitted: count("submitted")?,
            denied: count("denied")?,
        })
    };
    Some(ReviewRequest {
        id: request["id"].as_i64()?,
        updated_at: text(&request["updated_at"]),
        invitations: counts(),
        note: text(&request["note"]),
    })
}

fn request_results(results: &Value) -> RequestResults {
    // The goals are also known when the student chose no level, or is not ready yet.
    let is_goal = |criterion: &&Value| {
        criterion["excluded"] != true
            && (criterion["type"].is_null() || criterion["type"] == "goal")
    };
    let is_open = |status: &Value| *status == "not_started" || *status == "in_progress";
    let mut open_reviewers: Vec<String> = Vec::new();
    for entry in list(&results["reviewers"]) {
        let reviewer = &entry["reviewer"];
        if is_open(&entry["status"])
            && reviewer["id"] != results["requester"]["id"]
            && let Some(name) = name(&reviewer["name"])
            && !open_reviewers.contains(&name)
        {
            open_reviewers.push(name);
        }
    }
    let denied_by = list(&results["reviewers"])
        .filter(|entry| entry["status"] == "denied")
        .filter_map(|entry| name(&entry["reviewer"]["name"]));
    let student = list(&results["reviewers"]).find(|entry| {
        let id = &entry["reviewer"]["id"];
        !id.is_null() && *id == results["requester"]["id"]
    });
    RequestResults {
        is_unfinished: student.is_some_and(|student| is_open(&student["status"])),
        denied_by: denied_by.collect(),
        title: results["title"].as_str().map(String::from),
        created: results["created_at"]
            .as_str()
            .and_then(day)
            .unwrap_or_default(),
        goals: list(&results["criteria"])
            .filter(is_goal)
            .map(|goal| text(&goal["name"]))
            .collect(),
        open_reviewers,
    }
}

fn received_request(item: &Value) -> Option<ReceivedRequest> {
    Some(ReceivedRequest {
        request_id: item["review_request_id"].as_i64()?,
        invitation_id: item["id"].as_i64(),
        title: text(&item["review_request_title"]),
        student_name: text(&item["requester"]["name"]),
        student_portflow_id: item["requester"]["id"].as_i64(),
        portfolio_id: item["portfolio_id"].as_i64(),
        status: item["status"].as_str()?.into(),
        created_at: text(&item["created_at"]),
        note: text(&item["review_request_note"]),
    })
}
