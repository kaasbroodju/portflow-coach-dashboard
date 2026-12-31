//! The user's own assessment in Portflow: starting, saving and submitting it
//! (docs/portflow-API-reverse-engineer.md, §4.16).

#[cfg(test)]
mod tests;

use domain::{
    Criterion, CriterionEvaluation, LevelId, OwnReview, PortflowReviews, ReviewError, SubmitRole,
    Token,
};
use reqwest::Method;
use serde_json::{Value, json};

use crate::Portflow;
use crate::students::{list, text};

impl PortflowReviews for Portflow {
    fn start_review(&self, token: &Token, invitation: i64) -> Result<OwnReview, ReviewError> {
        let path = format!("/progress-review/invitations/{invitation}/start-review");
        let answer = self.send(Method::POST, &path, token, None);
        accepted(answer.status, &[200])?;
        answer
            .body
            .as_ref()
            .and_then(own_review)
            .ok_or(ReviewError::Unexpected)
    }

    fn save_review(
        &self,
        token: &Token,
        portfolio: i64,
        review: &OwnReview,
    ) -> Result<(), ReviewError> {
        let path = format!(
            "/portfolios/{portfolio}/progress-review/reviews/{}",
            review.id
        );
        let answer = self.send(Method::PUT, &path, token, Some(&body(review)));
        accepted(answer.status, &[200])
    }

    fn submit_review(
        &self,
        token: &Token,
        portfolio: i64,
        review: &OwnReview,
        role: SubmitRole,
    ) -> Result<(), ReviewError> {
        let path = format!(
            "/portfolios/{portfolio}/progress-review/reviews/{}/submit",
            review.id
        );
        let mut body = body(review);
        body["role"] = json!(match role {
            SubmitRole::Coach => "coach",
            SubmitRole::Assessor => "assessor",
        });
        let answer = self.send(Method::POST, &path, token, Some(&body));
        accepted(answer.status, &[200, 201, 204])
    }
}

pub(crate) fn accepted(status: Option<u16>, good: &[u16]) -> Result<(), ReviewError> {
    match status {
        Some(status) if good.contains(&status) => Ok(()),
        Some(401) => Err(ReviewError::Unauthorized),
        Some(status) => Err(ReviewError::Refused(status)),
        None => Err(ReviewError::Unreachable),
    }
}

fn level_id(value: &Value) -> Option<LevelId> {
    match value {
        Value::String(id) => Some(LevelId::Text(id.clone())),
        value => value.as_i64().map(LevelId::Number),
    }
}

fn own_review(raw: &Value) -> Option<OwnReview> {
    let evaluations = raw["criterion_evaluations"].as_array()?;
    Some(OwnReview {
        id: raw["id"].as_i64()?,
        comment: text(&raw["comment"]),
        criteria: list(&raw["criteria"]).filter_map(criterion).collect(),
        evaluations: evaluations.iter().filter_map(evaluation).collect(),
        sub_evaluations: list(&raw["sub_criterion_evaluations"])
            .filter_map(evaluation)
            .collect(),
    })
}

fn criterion(raw: &Value) -> Option<Criterion> {
    let levels = list(&raw["level_set"]);
    let levels = levels.filter_map(|raw| {
        let label = match &raw["label"] {
            Value::Number(label) => label.to_string(),
            label => text(label),
        };
        Some((level_id(&raw["id"])?, label))
    });
    Some(Criterion {
        id: raw["id"].as_i64()?,
        name: text(&raw["name"]),
        is_excluded: raw["excluded"].as_bool().unwrap_or_default(),
        levels: levels.collect(),
    })
}

fn evaluation(raw: &Value) -> Option<CriterionEvaluation> {
    raw.is_object().then(|| CriterionEvaluation {
        id: raw["id"].as_i64(),
        criterion: raw["criterion_id"].as_i64(),
        level: level_id(&raw["level"]),
        comment: text(&raw["comment"]),
    })
}

fn body(review: &OwnReview) -> Value {
    let evaluations = |evaluations: &[CriterionEvaluation]| -> Value {
        let evaluations = evaluations.iter().map(|own| {
            let level = match &own.level {
                Some(LevelId::Number(id)) => json!(id),
                Some(LevelId::Text(id)) => json!(id),
                None => Value::Null,
            };
            json!({"id": own.id, "level": level, "comment": own.comment})
        });
        evaluations.collect()
    };
    json!({
        "comment": review.comment,
        "criterion_evaluations": evaluations(&review.evaluations),
        "sub_criterion_evaluations": evaluations(&review.sub_evaluations),
    })
}
