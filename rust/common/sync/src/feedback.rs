//! The feedback requests to the user: fetching them in every round, and answering or completing
//! one after the user agreed to it (spec 080).

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::sync::Arc;

use domain::{
    AskedComment, FeedbackComment, FeedbackDetails, FeedbackOn, FeedbackRequest, FeedbackRequests,
    FeedbackStore, FetchError, Fetched, PortflowFeedback, ReviewError, Session, StoreError, Token,
    is_recent, uses_feedback_requests,
};
use jiff::Timestamp;

const NO_ACCESS: &str = "Dit verzoek is niet meer te openen in het dashboard; misschien deelt de \
                         student het niet meer met je.";
const GONE: &str =
    "De vraag staat niet meer in Portflow; misschien heeft de student hem verwijderd.";
const FAILED: &str = "De details konden niet worden opgehaald; probeer Verversen.";
const UNKNOWN: &str = "Dit feedbackverzoek is niet (meer) bekend in het dashboard.";
const REMARK: &str = "comment";

#[derive(Clone)]
pub struct FeedbackDesk {
    pub store: Arc<dyn FeedbackStore + Send + Sync>,
    pub portflow: Arc<dyn PortflowFeedback>,
    pub session: Arc<dyn Session>,
}

/// Why the details are not there: a reason for the user, or an expired token.
enum Missing {
    Unauthorized,
    Because(&'static str),
}

impl From<FetchError> for Missing {
    fn from(error: FetchError) -> Self {
        match error {
            FetchError::Unauthorized => Self::Unauthorized,
            FetchError::Forbidden | FetchError::NotFound => Self::Because(NO_ACCESS),
            FetchError::Failed => Self::Because(FAILED),
        }
    }
}

fn store_problem(error: StoreError) -> String {
    format!("Er ging iets mis met de database: {error}")
}

/// What goes wrong in the database shows itself elsewhere; the stored requests stay.
fn ignored(error: StoreError) -> FetchError {
    eprintln!("The feedback requests could not be stored: {error}");
    FetchError::Failed
}

impl FeedbackDesk {
    /// The open requests, and the completed ones of the last month (F2, F9). After an error
    /// what is stored stays.
    pub fn fetch(&self, token: &Token, now: Timestamp) -> Fetched<()> {
        if !uses_feedback_requests(&*self.store) {
            return Ok(());
        }
        let mut found = self.portflow.feedback_invitations(token, false)?;
        let completed = match self.portflow.feedback_invitations(token, true) {
            Err(FetchError::Unauthorized) => return Err(FetchError::Unauthorized),
            completed => completed.ok(),
        };
        let keeps_completed = completed.is_none();
        let completed = completed.unwrap_or_default().into_iter();
        found.extend(completed.filter(|invitation| is_recent(invitation, now)));
        let saved = self
            .store
            .save_feedback_invitations(&found, keeps_completed);
        saved.map_err(ignored)?;
        let stored = self.store.feedback_requests().map_err(ignored)?;
        for request in stored.requests {
            // A completed one does not change any more.
            if !request.invitation.is_completed || request.fetched.is_none() {
                self.fetch_details(token, &request)?;
            }
        }
        Ok(())
    }

    /// Only an expired token is an error; anything else is stored, for the user to see.
    fn fetch_details(&self, token: &Token, request: &FeedbackRequest) -> Fetched<()> {
        let details = match self.details(token, request) {
            Ok(details) => Ok(details),
            Err(Missing::Because(reason)) => Err(reason.into()),
            Err(Missing::Unauthorized) => return Err(FetchError::Unauthorized),
        };
        let id = request.invitation.id;
        let saved = self.store.save_feedback_details(id, &details);
        saved.map_err(ignored)
    }

    fn details(
        &self,
        token: &Token,
        request: &FeedbackRequest,
    ) -> Result<FeedbackDetails, Missing> {
        let (invitation, portflow) = (&request.invitation, &self.portflow);
        let portfolio = invitation.portfolio;
        let mut evidence = None;
        let comments = if FeedbackOn::of(&invitation.resource_type) == FeedbackOn::Collection {
            let collection = invitation.resource.ok_or(Missing::Because(NO_ACCESS))?;
            portflow.comments_on_collection(token, portfolio, collection)?
        } else {
            let known = match (request.details.evidence, invitation.comment) {
                (Some(known), _) => known,
                (None, Some(comment)) => portflow
                    .evidence_of_comment(token, portfolio, comment)?
                    .ok_or(Missing::Because(NO_ACCESS))?,
                (None, None) => return Err(Missing::Because(NO_ACCESS)),
            };
            evidence = Some(known);
            portflow.comments_on_evidence(token, portfolio, known)?
        };
        let is_question = |asked: &AskedComment| Some(asked.found.comment.id) == invitation.comment;
        let question = comments.iter().find(|asked| is_question(asked));
        let question = question.ok_or(Missing::Because(GONE))?;
        let mut said = self.replies(token, portfolio, question, true)?;
        for remark in &comments {
            let comment = &remark.found.comment;
            // Some answer with a remark of its own on the same thing (option D1).
            let is_after = comment.created_at >= question.found.comment.created_at;
            if is_question(remark) || comment.kind != REMARK || !is_after {
                continue;
            }
            said.push(FeedbackComment {
                is_reply: false,
                comment: comment.clone(),
            });
            said.extend(self.replies(token, portfolio, remark, false)?);
        }
        Ok(FeedbackDetails {
            question: question.found.comment.text.clone(),
            evidence,
            version: question.found.comment.version,
            goals: question.goals.clone(),
            invitees: question.invitees.clone(),
            comments: said,
        })
    }

    fn replies(
        &self,
        token: &Token,
        portfolio: i64,
        to: &AskedComment,
        is_reply: bool,
    ) -> Result<Vec<FeedbackComment>, Missing> {
        if !to.found.has_replies {
            return Ok(Vec::new());
        }
        let replies = match self.portflow.replies(token, portfolio, &to.found.comment) {
            Err(FetchError::Unauthorized) => return Err(Missing::Unauthorized),
            replies => replies.unwrap_or_default().into_iter(),
        };
        let replies = replies.map(|comment| FeedbackComment { is_reply, comment });
        Ok(replies.collect())
    }

    /// The draft becomes the answer (F7). Only after the user agreed. Errors are for the user.
    pub fn answer(&self, id: i64, draft: &BTreeMap<String, String>) -> Result<(), String> {
        let (token, requests) = self.open(id)?;
        let request = requests.find(id).ok_or(UNKNOWN)?;
        if draft.values().all(|text| text.trim().is_empty()) {
            return Err("Je antwoord is nog leeg.".into());
        }
        let answer = request.answer(draft, requests.role(request));
        let sent = self.portflow.answer_feedback(&token, &answer);
        sent.map_err(|error| self.problem(error, "versturen"))?;
        let nothing = BTreeMap::new();
        let removed = self.store.save_feedback_draft(id, &nothing);
        removed.map_err(store_problem)?;
        self.completed(&token, request)
    }

    /// Without an answer (F8). Only after the user agreed; the draft stays.
    pub fn complete(&self, id: i64) -> Result<(), String> {
        let (token, requests) = self.open(id)?;
        let request = requests.find(id).ok_or(UNKNOWN)?;
        let completed = self.portflow.complete_feedback(&token, id);
        completed.map_err(|error| self.problem(error, "afronden"))?;
        self.completed(&token, request)
    }

    fn open(&self, id: i64) -> Result<(Token, FeedbackRequests), String> {
        let token = self
            .session
            .token()
            .ok_or("Er is geen verbinding met Portflow. Log eerst in via Portflow verbinden.")?;
        let requests = self.store.feedback_requests().map_err(store_problem)?;
        match requests.find(id) {
            None => Err(UNKNOWN.into()),
            Some(request) if request.invitation.is_completed => {
                Err("Dit verzoek is al afgerond.".into())
            }
            Some(_) => Ok((token, requests)),
        }
    }

    /// What was said is fetched again. It was sent, so whatever goes wrong now can wait for the
    /// next round.
    fn completed(&self, token: &Token, request: &FeedbackRequest) -> Result<(), String> {
        let marked = self.store.mark_feedback_completed(request.invitation.id);
        marked.map_err(store_problem)?;
        let _ = self.fetch_details(token, request);
        Ok(())
    }

    fn problem(&self, error: ReviewError, what: &str) -> String {
        let why = match error {
            ReviewError::Unauthorized => {
                self.session.mark_unauthorized();
                return "Portflow accepteert de verbinding niet meer. Log opnieuw in via Portflow \
                        verbinden; je antwoord blijft bewaard."
                    .into();
            }
            ReviewError::Unreachable => "Portflow is niet bereikbaar".to_string(),
            ReviewError::Refused(status) => format!("Portflow weigerde het (fout {status})"),
            ReviewError::Unexpected => "Portflow gaf een onverwacht antwoord".into(),
        };
        format!("{why}; {what} is niet gelukt. Je antwoord blijft bewaard.")
    }
}
