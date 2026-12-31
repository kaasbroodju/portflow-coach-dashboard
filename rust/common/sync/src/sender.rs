//! Sends the own assessment of a request to Portflow, after the user agreed (specs 073 and 074).

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::sync::Arc;

use domain::{
    AssessmentStore, Draft, EvaluationPage, Field, NewContent, OwnReview, PortflowIds,
    PortflowReviews, RequestState, ReviewError, SendSummary, Session, Skill, StoreError, Token,
};
use jiff::Timestamp;

/// Every error is a text for the user.
#[derive(Clone)]
pub struct ReviewSender {
    pub store: Arc<dyn AssessmentStore + Send + Sync>,
    pub portflow: Arc<dyn PortflowReviews>,
    pub session: Arc<dyn Session>,
    pub skills: &'static [Skill],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SendResult {
    /// The user chose nothing to overwrite.
    Nothing,
    Draft,
    Submitted,
    /// Portflow did not submit it, for this reason. The draft may be there.
    NotSubmitted {
        reason: String,
        has_draft: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sent {
    pub result: SendResult,
    /// The names of the parts that stayed as they were in Portflow.
    pub kept: Vec<String>,
    pub remarks: Vec<String>,
}

const EXPIRED: &str = "Verbinding met Portflow verlopen, log opnieuw in.";
const UNREACHABLE: &str =
    "Portflow is niet bereikbaar. Controleer je internetverbinding en probeer het opnieuw.";

fn store_problem(error: StoreError) -> String {
    format!("Er ging iets mis met de database: {error}")
}

impl ReviewSender {
    /// What will happen. Starts the review in Portflow, but fills in nothing.
    pub fn summary(&self, request: &EvaluationPage, draft: &Draft) -> Result<SendSummary, String> {
        let (_, _, review) = self.start(request)?;
        Ok(review.summary(self.skills, &request.skills, draft))
    }

    /// Fills in the draft, and submits it if the user asked for that. Of what Portflow has
    /// already, only the parts in `overwrite` are replaced; everything else stays as it is.
    pub fn send(
        &self,
        request: &EvaluationPage,
        draft: &Draft,
        overwrite: &BTreeSet<Field>,
        submits: bool,
    ) -> Result<Sent, String> {
        if draft.is_empty() {
            return Err("Er is nog niets ingevuld om te versturen.".into());
        }
        let (token, ids, review) = self.start(request)?;
        let plan = review.plan(self.skills, draft);
        if plan.contents.is_empty() && !submits {
            return Err(plan.remarks.join(" "));
        }
        let may_go = |new: &NewContent| !new.is_conflict || overwrite.contains(&new.field);
        let (chosen, kept): (Vec<_>, Vec<_>) = plan.contents.into_iter().partition(may_go);
        let filled_in = review.filled_in(&chosen);
        let sent = |result| Sent {
            result,
            kept: kept.into_iter().map(|new| new.label).collect(),
            remarks: plan.remarks,
        };
        let now = || Timestamp::now().to_string();
        let has_draft = !chosen.is_empty();
        if has_draft {
            let saved = self.portflow.save_review(&token, ids.portfolio, &filled_in);
            saved.map_err(|error| self.problem(error))?;
            let marked = self.store.mark_sent(request.request_id, &now());
            marked.map_err(store_problem)?;
        } else if !submits {
            return Ok(sent(SendResult::Nothing));
        }
        if !submits {
            return Ok(sent(SendResult::Draft));
        }
        let submitted =
            self.portflow
                .submit_review(&token, ids.portfolio, &filled_in, request.role);
        if let Err(error) = submitted {
            let reason = match error {
                ReviewError::Refused(status) => {
                    format!("Portflow wilde de beoordeling niet indienen (status {status}).")
                }
                error => self.problem(error),
            };
            return Ok(sent(SendResult::NotSubmitted { reason, has_draft }));
        }
        let marked = self.store.mark_submitted(request.request_id, &now());
        marked.map_err(store_problem)?;
        Ok(sent(SendResult::Submitted))
    }

    fn start(&self, request: &EvaluationPage) -> Result<(Token, PortflowIds, OwnReview), String> {
        if request.state != RequestState::ToFillIn {
            return Err("Dit verzoek staat niet (meer) open voor jouw beoordeling.".into());
        }
        let token = self
            .session
            .token()
            .ok_or("Er is geen verbinding met Portflow. Log eerst in via Portflow verbinden.")?;
        let ids = request.ids.ok_or(
            "Het dashboard kent dit verzoek in Portflow nog niet. Klik op Verversen en probeer \
             het daarna opnieuw.",
        )?;
        let review = self.portflow.start_review(&token, ids.invitation);
        let review = review.map_err(|error| self.problem(error))?;
        Ok((token, ids, review))
    }

    fn problem(&self, error: ReviewError) -> String {
        match error {
            ReviewError::Unauthorized => {
                self.session.mark_unauthorized();
                EXPIRED.into()
            }
            ReviewError::Unreachable => UNREACHABLE.into(),
            ReviewError::Refused(status) => format!(
                "Portflow gaf een fout (status {status}). Je concept staat er nog; kopieer je \
                 tekst als het blijft mislukken."
            ),
            ReviewError::Unexpected => {
                "Portflow gaf een onverwacht antwoord; misschien is Portflow veranderd. Je \
                 concept staat er nog; kopieer je tekst naar Portflow."
                    .into()
            }
        }
    }
}
