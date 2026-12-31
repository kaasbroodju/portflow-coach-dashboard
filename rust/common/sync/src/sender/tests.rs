//! Translated from the class SendCase in tests/test_portflow_send.py and the parts of
//! tests/test_naar_portflow.py about submitting. All data is invented.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use domain::{
    Criterion, CriterionEvaluation, DraftSkill, LEF, LevelId, Note, StoredRequest, SubmitRole,
};

use super::*;

/// What went to Portflow: "start 555", "save 101", "submit 101 coach".
#[derive(Default)]
struct Fake {
    review: Mutex<Option<OwnReview>>,
    error_at: Mutex<Option<(&'static str, ReviewError)>>,
    calls: Mutex<Vec<String>>,
    sent: Mutex<Vec<OwnReview>>,
    marks: Mutex<Vec<&'static str>>,
    is_unauthorized: AtomicBool,
    has_no_token: AtomicBool,
}

impl Fake {
    fn call(&self, step: &'static str, about: String) -> Result<(), ReviewError> {
        self.calls.lock().unwrap().push(format!("{step} {about}"));
        match *self.error_at.lock().unwrap() {
            Some((at, error)) if at == step => Err(error),
            _ => Ok(()),
        }
    }
}

impl PortflowReviews for Fake {
    fn start_review(&self, _: &Token, invitation: i64) -> Result<OwnReview, ReviewError> {
        self.call("start", invitation.to_string())?;
        let review = self.review.lock().unwrap().clone();
        Ok(review.unwrap_or_else(|| review_with(None, "")))
    }
    fn save_review(&self, _: &Token, portfolio: i64, new: &OwnReview) -> Result<(), ReviewError> {
        self.sent.lock().unwrap().push(new.clone());
        self.call("save", portfolio.to_string())
    }
    fn submit_review(
        &self,
        _: &Token,
        portfolio: i64,
        new: &OwnReview,
        role: SubmitRole,
    ) -> Result<(), ReviewError> {
        self.sent.lock().unwrap().push(new.clone());
        self.call("submit", format!("{portfolio} {}", role.text()))
    }
}

impl AssessmentStore for Fake {
    fn stored_request(&self, _: i64) -> Result<Option<StoredRequest>, StoreError> {
        unreachable!("the page has it already")
    }
    fn save_draft(&self, _: i64, _: &Draft) -> Result<(), StoreError> {
        unreachable!("the form does that")
    }
    fn mark_sent(&self, _: i64, _: &str) -> Result<(), StoreError> {
        self.marks.lock().unwrap().push("sent");
        Ok(())
    }
    fn mark_submitted(&self, _: i64, _: &str) -> Result<(), StoreError> {
        self.marks.lock().unwrap().push("submitted");
        Ok(())
    }
}

impl Session for Fake {
    fn token(&self) -> Option<Token> {
        let has_token = !self.has_no_token.load(Ordering::Relaxed);
        has_token.then(|| Token::new("nep"))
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
        self.is_unauthorized.store(true, Ordering::Relaxed);
    }
}

/// PL and BD; PL may have something already.
fn review_with(level: Option<&str>, comment: &str) -> OwnReview {
    let levels = (1..=5).map(|level: u8| (LevelId::Text(level.to_string()), level.to_string()));
    let criterion = |id, name: &str| Criterion {
        id,
        name: name.into(),
        is_excluded: false,
        levels: levels.clone().collect(),
    };
    let own = |id, criterion, level: Option<&str>, comment: &str| CriterionEvaluation {
        id: Some(id),
        criterion: Some(criterion),
        level: level.map(|level| LevelId::Text(level.into())),
        comment: comment.into(),
    };
    OwnReview {
        id: 900,
        comment: String::new(),
        criteria: vec![criterion(31, "Plannen"), criterion(32, "Boodschap Delen")],
        evaluations: vec![own(41, 31, level, comment), own(42, 32, None, "")],
        sub_evaluations: Vec::new(),
    }
}

fn request() -> EvaluationPage {
    EvaluationPage {
        request_id: 70,
        title: "PL & BD".into(),
        student: Some(1),
        student_name: "Lotte Bakker".into(),
        state: RequestState::ToFillIn,
        note: Note::NotFetched,
        general: Vec::new(),
        skills: Vec::new(),
        no_skills: None,
        mentions: Vec::new(),
        ids: Some(PortflowIds {
            invitation: 555,
            portfolio: 101,
        }),
        role: SubmitRole::Coach,
        draft: Draft::default(),
        sent: None,
        submitted: None,
    }
}

fn draft(skills: &[(&str, Option<u8>, &str)]) -> Draft {
    let skills = skills.iter().map(|(code, level, text)| {
        let part = DraftSkill {
            level: *level,
            text: (*text).into(),
        };
        ((*code).into(), part)
    });
    Draft {
        skills: skills.collect(),
        ..Draft::default()
    }
}

fn sender(fake: &Arc<Fake>) -> ReviewSender {
    ReviewSender {
        store: fake.clone(),
        portflow: fake.clone(),
        session: fake.clone(),
        skills: &LEF,
    }
}

fn send(fake: &Arc<Fake>, draft: &Draft, overwrite: &[Field], submits: bool) -> Sent {
    let overwrite = overwrite.iter().copied().collect();
    let sent = sender(fake).send(&request(), draft, &overwrite, submits);
    sent.unwrap()
}

fn calls(fake: &Fake) -> Vec<String> {
    std::mem::take(&mut fake.calls.lock().unwrap())
}

fn last_comments(fake: &Fake) -> Vec<String> {
    let sent = fake.sent.lock().unwrap();
    let evaluations = sent.last().unwrap().evaluations.iter();
    evaluations.map(|own| own.comment.clone()).collect()
}

#[test]
fn a_summary_only_starts_the_review() {
    let fake = Arc::new(Fake::default());
    let summary = sender(&fake).summary(&request(), &Draft::default());
    assert!(!summary.unwrap().can_send);
    assert_eq!(calls(&fake), ["start 555"]);
}

#[test]
fn a_draft_is_never_submitted() {
    let fake = Arc::new(Fake::default());
    let sent = send(&fake, &draft(&[("PL", Some(2), "Plant goed")]), &[], false);
    assert_eq!(sent.result, SendResult::Draft);
    assert_eq!(calls(&fake), ["start 555", "save 101"]);
    assert_eq!(last_comments(&fake), ["<p>Plant goed</p>", ""]);
    assert_eq!(*fake.marks.lock().unwrap(), ["sent"]);
}

#[test]
fn only_overwrites_what_the_user_agreed_to() {
    let fake = Arc::new(Fake::default());
    *fake.review.lock().unwrap() = Some(review_with(None, "<p>Oud</p>"));
    let new = draft(&[("PL", Some(2), "Nieuw"), ("BD", Some(1), "Ook nieuw")]);
    let sent = send(&fake, &new, &[], false);
    assert_eq!(sent.kept, ["PL Plannen"]);
    assert_eq!(last_comments(&fake), ["<p>Oud</p>", "<p>Ook nieuw</p>"]);
    let sent = send(&fake, &new, &[Field::Skill("PL")], false);
    assert!(sent.kept.is_empty());
    assert_eq!(last_comments(&fake), ["<p>Nieuw</p>", "<p>Ook nieuw</p>"]);

    // Nothing is left to send.
    calls(&fake);
    let sent = send(&fake, &draft(&[("PL", None, "Nieuw")]), &[], false);
    assert_eq!(sent.result, SendResult::Nothing);
    assert_eq!(calls(&fake), ["start 555"]);
}

#[test]
fn saves_first_and_then_submits_with_the_role() {
    let fake = Arc::new(Fake::default());
    let sent = send(&fake, &draft(&[("PL", None, "Plant")]), &[], true);
    assert_eq!(sent.result, SendResult::Submitted);
    assert_eq!(calls(&fake), ["start 555", "save 101", "submit 101 coach"]);
    assert_eq!(last_comments(&fake)[0], "<p>Plant</p>");
    assert_eq!(*fake.marks.lock().unwrap(), ["sent", "submitted"]);

    // Also when everything in Portflow stays as it is.
    *fake.review.lock().unwrap() = Some(review_with(Some("1"), "<p>Oud</p>"));
    send(&fake, &draft(&[("PL", Some(2), "Nieuw")]), &[], true);
    assert_eq!(calls(&fake), ["start 555", "submit 101 coach"]);
    assert_eq!(last_comments(&fake)[0], "<p>Oud</p>");
}

#[test]
fn when_portflow_does_not_submit_the_draft_is_there() {
    let fake = Arc::new(Fake::default());
    *fake.error_at.lock().unwrap() = Some(("submit", ReviewError::Refused(422)));
    let sent = send(&fake, &draft(&[("PL", Some(2), "")]), &[], true);
    let reason = "Portflow wilde de beoordeling niet indienen (status 422).".into();
    let expected = SendResult::NotSubmitted {
        reason,
        has_draft: true,
    };
    assert_eq!(sent.result, expected);
    assert_eq!(*fake.marks.lock().unwrap(), ["sent"]);
    *fake.error_at.lock().unwrap() = Some(("submit", ReviewError::Unauthorized));
    send(&fake, &draft(&[("PL", Some(2), "")]), &[], true);
    assert!(fake.is_unauthorized.load(Ordering::Relaxed));
}

#[test]
fn errors_are_told_and_nothing_is_marked() {
    let fake = Arc::new(Fake::default());
    let new = draft(&[("PL", Some(2), "x")]);
    let failed = |request: &EvaluationPage, draft: &Draft| {
        let sent = sender(&fake).send(request, draft, &BTreeSet::new(), false);
        sent.unwrap_err()
    };
    assert!(failed(&request(), &Draft::default()).contains("niets ingevuld"));
    let unknown = EvaluationPage {
        ids: None,
        ..request()
    };
    assert!(failed(&unknown, &new).contains("Klik op Verversen"));
    let of_colleague = EvaluationPage {
        state: RequestState::WithColleague,
        ..request()
    };
    assert!(failed(&of_colleague, &new).contains("niet (meer) open"));
    fake.has_no_token.store(true, Ordering::Relaxed);
    assert!(failed(&request(), &new).contains("geen verbinding"));
    fake.has_no_token.store(false, Ordering::Relaxed);
    assert!(calls(&fake).is_empty());

    for (at, error, message) in [
        ("start", ReviewError::Unauthorized, "verlopen"),
        ("start", ReviewError::Unexpected, "onverwacht antwoord"),
        ("save", ReviewError::Refused(422), "status 422"),
        ("save", ReviewError::Unreachable, "niet bereikbaar"),
    ] {
        *fake.error_at.lock().unwrap() = Some((at, error));
        assert!(failed(&request(), &new).contains(message), "{message}");
    }
    let impossible = draft(&[("KO", Some(2), "x")]);
    *fake.error_at.lock().unwrap() = None;
    assert!(failed(&request(), &impossible).contains("KO staat niet in dit verzoek"));
    assert!(fake.marks.lock().unwrap().is_empty());
}
