//! Translated from tests/test_feedback_requests.py, as far as it is about fetching and sending.
//! All names are invented.

use std::path::Path;
use std::sync::Mutex;

use domain::{
    AskedGoal, CollectedEvidence, DownloadError, EvidenceComment, EvidenceDetail, FeedbackAnswer,
    FeedbackInvitation, FileLinks, FoundComment, Settings, SubmitRole,
};

use super::*;

/// Two open requests, on evidence and on a collection, and two completed ones: ten and forty
/// days old.
struct Fake {
    is_off: bool,
    is_connected: bool,
    refused: Mutex<bool>,
    open: Mutex<Fetched<Vec<FeedbackInvitation>>>,
    completed: Mutex<Fetched<Vec<FeedbackInvitation>>>,
    sending: Mutex<Result<(), ReviewError>>,
    calls: Mutex<Vec<String>>,
    answers: Mutex<Vec<FeedbackAnswer>>,
    stored: Mutex<Vec<FeedbackRequest>>,
}

fn invitation(id: i64, day: &str, is_completed: bool) -> FeedbackInvitation {
    FeedbackInvitation {
        id,
        request: 70 + id,
        comment: Some((70 + id) * 10),
        portfolio: 100 + id,
        recipient: Some(500),
        student_portflow_id: Some(11),
        resource_type: "EvidenceVersion".into(),
        resource: Some(900),
        is_completed,
        created_at: format!("{day}T10:00:00Z"),
        ..FeedbackInvitation::default()
    }
}

fn comment(id: i64, kind: &str, day: &str, has_replies: bool) -> AskedComment {
    AskedComment {
        found: FoundComment {
            comment: EvidenceComment {
                id,
                kind: kind.into(),
                text: format!("<p>{id}</p>"),
                created_at: format!("{day}T11:00:00Z"),
                ..EvidenceComment::default()
            },
            has_replies,
        },
        ..AskedComment::default()
    }
}

impl Fake {
    fn new() -> Self {
        let on_collection = FeedbackInvitation {
            resource_type: "Collection".into(),
            resource: Some(300),
            ..invitation(2, "2026-12-01", false)
        };
        Self {
            is_off: false,
            is_connected: true,
            refused: Mutex::default(),
            open: Mutex::new(Ok(vec![invitation(1, "2026-12-10", false), on_collection])),
            completed: Mutex::new(Ok(vec![
                invitation(3, "2026-12-06", true),
                invitation(4, "2026-11-06", true),
            ])),
            sending: Mutex::new(Ok(())),
            calls: Mutex::default(),
            answers: Mutex::default(),
            stored: Mutex::default(),
        }
    }

    fn called(&self, what: &str, id: i64) {
        self.calls.lock().unwrap().push(format!("{what} {id}"));
    }

    fn calls(&self) -> Vec<String> {
        std::mem::take(&mut self.calls.lock().unwrap())
    }

    fn stored(&self, id: i64) -> FeedbackRequest {
        let stored = self.stored.lock().unwrap();
        let mut stored = stored.iter();
        stored
            .find(|request| request.invitation.id == id)
            .unwrap()
            .clone()
    }
}

impl Session for Fake {
    fn token(&self) -> Option<Token> {
        self.is_connected.then(|| Token::new("nep"))
    }
    fn expires(&self) -> Option<Timestamp> {
        None
    }
    fn is_busy(&self) -> bool {
        false
    }
    fn user_name(&self) -> Option<String> {
        None
    }
    fn mark_unauthorized(&self) {
        *self.refused.lock().unwrap() = true;
    }
}

impl Settings for Fake {
    fn setting(&self, _: &str) -> Option<String> {
        self.is_off.then(|| "0".into())
    }
    fn set_setting(&self, _: &str, _: &str) -> Result<(), StoreError> {
        Ok(())
    }
}

impl FeedbackStore for Fake {
    fn save_feedback_invitations(
        &self,
        invitations: &[FeedbackInvitation],
        keeps_completed: bool,
    ) -> Result<(), StoreError> {
        let mut stored = self.stored.lock().unwrap();
        stored.retain(|request| {
            let id = request.invitation.id;
            let is_there = invitations.iter().any(|invitation| invitation.id == id);
            is_there || (keeps_completed && request.invitation.is_completed)
        });
        for invitation in invitations {
            let known = stored
                .iter_mut()
                .find(|request| request.invitation.id == invitation.id);
            match known {
                Some(known) => known.invitation = invitation.clone(),
                None => stored.push(FeedbackRequest {
                    invitation: invitation.clone(),
                    ..FeedbackRequest::default()
                }),
            }
        }
        Ok(())
    }
    fn save_feedback_details(
        &self,
        id: i64,
        details: &Result<FeedbackDetails, String>,
    ) -> Result<(), StoreError> {
        let mut stored = self.stored.lock().unwrap();
        let mut stored = stored.iter_mut();
        let request = stored.find(|request| request.invitation.id == id).unwrap();
        request.fetched = Some(details.as_ref().map(|_| ()).map_err(String::clone));
        if let Ok(details) = details {
            request.details = details.clone();
        }
        Ok(())
    }
    fn feedback_requests(&self) -> Result<FeedbackRequests, StoreError> {
        Ok(FeedbackRequests {
            requests: self.stored.lock().unwrap().clone(),
            ..FeedbackRequests::default()
        })
    }
    fn save_feedback_draft(
        &self,
        id: i64,
        draft: &BTreeMap<String, String>,
    ) -> Result<(), StoreError> {
        assert!(draft.is_empty());
        self.called("remove draft", id);
        Ok(())
    }
    fn mark_feedback_completed(&self, id: i64) -> Result<(), StoreError> {
        let mut stored = self.stored.lock().unwrap();
        for request in stored.iter_mut() {
            request.invitation.is_completed |= request.invitation.id == id;
        }
        Ok(())
    }
}

/// Only the replies are asked for.
impl domain::PortflowEvidence for Fake {
    fn collections(&self, _: &Token, _: i64) -> Fetched<Vec<(i64, String)>> {
        unimplemented!()
    }
    fn collected(&self, _: &Token, _: i64, _: i64) -> Fetched<Vec<CollectedEvidence>> {
        unimplemented!()
    }
    fn comments(&self, _: &Token, _: i64, _: i64) -> Fetched<Vec<FoundComment>> {
        unimplemented!()
    }
    fn replies(&self, _: &Token, _: i64, to: &EvidenceComment) -> Fetched<Vec<EvidenceComment>> {
        let id = if to.id == 710 { 900 } else { 901 };
        let mut reply = comment(id, REMARK, "2026-12-12", false).found.comment;
        reply.parent_id = Some(to.id);
        Ok(vec![reply])
    }
    fn evidence_detail(&self, _: &Token, _: i64, _: i64) -> Fetched<EvidenceDetail> {
        unimplemented!()
    }
    fn file_links(&self, _: &Token, _: i64, _: i64) -> Fetched<FileLinks> {
        unimplemented!()
    }
    fn download(&self, _: &str, _: &Path) -> Result<String, DownloadError> {
        unimplemented!()
    }
}

impl PortflowFeedback for Fake {
    fn feedback_invitations(&self, _: &Token, done: bool) -> Fetched<Vec<FeedbackInvitation>> {
        self.called("list", i64::from(done));
        let list = if done { &self.completed } else { &self.open };
        list.lock().unwrap().clone()
    }
    fn evidence_of_comment(&self, _: &Token, _: i64, comment: i64) -> Fetched<Option<i64>> {
        self.called("comment", comment);
        Ok(Some(77))
    }
    fn comments_on_evidence(
        &self,
        _: &Token,
        portfolio: i64,
        evidence: i64,
    ) -> Fetched<Vec<AskedComment>> {
        assert_eq!(evidence, 77);
        self.called("evidence", portfolio);
        if portfolio != 101 {
            return Ok(vec![comment(730, "feedback_request", "2026-12-06", false)]);
        }
        let mut question = comment(710, "feedback_request", "2026-12-10", true);
        question.goals = vec![AskedGoal {
            id: 5,
            name: "Boodschap delen".into(),
            sub_goals: vec![],
        }];
        Ok(vec![
            question,
            comment(800, REMARK, "2026-12-11", true),
            comment(801, REMARK, "2026-12-01", false),
            comment(802, "feedback_request", "2026-12-12", false),
        ])
    }
    fn comments_on_collection(&self, _: &Token, _: i64, id: i64) -> Fetched<Vec<AskedComment>> {
        self.called("collection", id);
        Err(FetchError::Forbidden)
    }
    fn answer_feedback(&self, _: &Token, answer: &FeedbackAnswer) -> Result<(), ReviewError> {
        self.answers.lock().unwrap().push(answer.clone());
        *self.sending.lock().unwrap()
    }
    fn complete_feedback(&self, _: &Token, id: i64) -> Result<(), ReviewError> {
        self.called("complete", id);
        *self.sending.lock().unwrap()
    }
}

fn desk(fake: Fake) -> (Arc<Fake>, FeedbackDesk) {
    let fake = Arc::new(fake);
    let desk = FeedbackDesk {
        store: fake.clone(),
        portflow: fake.clone(),
        session: fake.clone(),
    };
    (fake, desk)
}

fn fetch(desk: &FeedbackDesk) -> Fetched<()> {
    let now = "2026-12-16T12:00:00Z".parse().unwrap();
    desk.fetch(&Token::new("nep"), now)
}

fn fetched() -> (Arc<Fake>, FeedbackDesk) {
    let (fake, desk) = desk(Fake::new());
    fetch(&desk).unwrap();
    fake.calls();
    (fake, desk)
}

fn draft(text: &str) -> BTreeMap<String, String> {
    [("algemeen".to_string(), text.to_string())].into()
}

#[test]
fn nothing_is_asked_when_it_is_off() {
    let (fake, desk) = desk(Fake {
        is_off: true,
        ..Fake::new()
    });
    fetch(&desk).unwrap();
    assert!(fake.calls().is_empty());
}

#[test]
fn the_open_and_the_recent_completed_ones_with_details() {
    let (fake, _) = fetched();
    let stored = fake.stored.lock().unwrap().clone();
    let ids: Vec<i64> = stored.iter().map(|request| request.invitation.id).collect();
    assert_eq!(ids, [1, 2, 3], "4 was asked forty days ago");
    let details = &stored[0].details;
    assert_eq!(
        (&*details.question, details.evidence),
        ("<p>710</p>", Some(77))
    );
    let said = details.comments.iter();
    let said: Vec<_> = said.map(|said| (said.comment.id, said.is_reply)).collect();
    // 801 was before the question, and 802 is another question.
    assert_eq!(said, [(900, true), (800, false), (901, false)]);
    let problem = stored[1].fetched.clone().unwrap().unwrap_err();
    assert!(problem.contains("niet meer te openen"));
}

#[test]
fn a_completed_one_is_fetched_only_once() {
    let (fake, desk) = fetched();
    fetch(&desk).unwrap();
    let calls = fake.calls();
    assert!(!calls.contains(&"evidence 103".into()));
    assert!(calls.contains(&"evidence 101".into()), "every round");
    assert!(!calls.contains(&"comment 710".into()), "it is known");
}

#[test]
fn a_list_that_fails_keeps_what_is_stored() {
    let (fake, desk) = fetched();
    *fake.completed.lock().unwrap() = Err(FetchError::Failed);
    fetch(&desk).unwrap();
    assert_eq!(fake.stored.lock().unwrap().len(), 3);
    *fake.open.lock().unwrap() = Err(FetchError::Failed);
    assert_eq!(fetch(&desk), Err(FetchError::Failed));
    assert_eq!(fake.stored.lock().unwrap().len(), 3);
    *fake.open.lock().unwrap() = Err(FetchError::Unauthorized);
    assert_eq!(fetch(&desk), Err(FetchError::Unauthorized));
}

#[test]
fn a_question_that_is_gone() {
    let (fake, desk) = desk(Fake::new());
    let mut gone = invitation(1, "2026-12-10", false);
    gone.comment = Some(1);
    *fake.open.lock().unwrap() = Ok(vec![gone]);
    fetch(&desk).unwrap();
    assert_eq!(fake.stored(1).fetched, Some(Err(GONE.into())));
}

#[test]
fn sends_an_answer() {
    let (fake, desk) = fetched();
    assert_eq!(desk.answer(1, &draft("Goed verhaal")), Ok(()));
    let answers = fake.answers.lock().unwrap().clone();
    assert_eq!(answers.len(), 1);
    assert_eq!((answers[0].portfolio, answers[0].request), (101, 71));
    assert_eq!(answers[0].text, "<p>Goed verhaal</p>");
    assert_eq!(answers[0].role, SubmitRole::Assessor);
    assert_eq!(
        (answers[0].goals[0].goal, &*answers[0].goals[0].text),
        (5, "")
    );
    assert!(fake.stored(1).invitation.is_completed);
    assert_eq!(fake.calls(), ["remove draft 1", "evidence 101"]);

    let again = desk.answer(1, &draft("Nog een keer"));
    assert_eq!(again, Err("Dit verzoek is al afgerond.".into()));
    assert_eq!(fake.answers.lock().unwrap().len(), 1);
}

#[test]
fn an_empty_answer_is_not_sent() {
    let (fake, desk) = fetched();
    let empty = desk.answer(1, &draft("  "));
    assert_eq!(empty, Err("Je antwoord is nog leeg.".into()));
    assert!(fake.answers.lock().unwrap().is_empty());
}

#[test]
fn a_failure_keeps_the_draft_and_the_request_open() {
    let (fake, desk) = fetched();
    for (error, why) in [
        (ReviewError::Refused(500), "fout 500"),
        (ReviewError::Unreachable, "niet bereikbaar"),
        (ReviewError::Unauthorized, "Log opnieuw in"),
    ] {
        *fake.sending.lock().unwrap() = Err(error);
        let problem = desk.answer(1, &draft("Prima")).unwrap_err();
        assert!(problem.contains(why), "{problem}");
        assert!(problem.contains("je antwoord blijft bewaard") || problem.contains("Je antwoord"));
        assert!(!fake.stored(1).invitation.is_completed);
    }
    assert!(*fake.refused.lock().unwrap());
    assert!(fake.calls().is_empty(), "the draft is still there");
}

#[test]
fn completes_without_an_answer() {
    let (fake, desk) = fetched();
    assert_eq!(desk.complete(1), Ok(()));
    assert!(fake.answers.lock().unwrap().is_empty());
    assert_eq!(
        fake.calls(),
        ["complete 1", "evidence 101"],
        "the draft stays"
    );
    assert!(fake.stored(1).invitation.is_completed);
    assert!(desk.complete(1).is_err());
    assert!(desk.complete(99).is_err());
}

#[test]
fn without_a_connection_nothing_is_sent() {
    let (fake, desk) = desk(Fake {
        is_connected: false,
        ..Fake::new()
    });
    assert!(desk.answer(1, &draft("Prima")).is_err());
    assert!(desk.complete(1).is_err());
    assert!(fake.calls().is_empty());
}
