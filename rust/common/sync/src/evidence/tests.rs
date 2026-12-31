//! Translated from tests/test_evidence.py, test_feedback.py, test_evidence_detail.py and
//! test_evidence_files.py, as far as they are about fetching. All names are invented.

use std::collections::HashMap;
use std::io;
use std::path::Path;

use domain::{CollectedEvidence, Fetched, FileLinks, FoundComment, LEF, Settings, StudentEvidence};
use jiff::civil::date;

use super::*;

const PERIOD: Period = Period {
    start: date(2026, 9, 1),
    end: date(2027, 1, 31),
};

type Saved = (Vec<Evidence>, Vec<EvidenceComment>, i64);

#[derive(Default)]
struct Fake {
    is_connected: bool,
    was_refused: Mutex<bool>,
    collections: Option<FetchError>,
    asked: Mutex<Vec<String>>,
    /// The items, the comments and the number of collections.
    saved: Mutex<Option<Saved>>,
    kept: Mutex<HashMap<i64, PathBuf>>,
}

impl Fake {
    fn ask(&self, what: String) {
        self.asked.lock().unwrap().push(what);
    }

    fn asked(&self, what: &str) -> Vec<String> {
        let mut asked = self.asked.lock().unwrap().clone();
        asked.retain(|asked| asked.starts_with(what));
        asked.sort();
        asked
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
        *self.was_refused.lock().unwrap() = true;
    }
}

impl Settings for Fake {
    fn setting(&self, _: &str) -> Option<String> {
        None
    }
    fn set_setting(&self, _: &str, _: &str) -> Result<(), StoreError> {
        Ok(())
    }
}

impl EvidenceStore for Fake {
    fn portfolios(&self, student: i64) -> Result<Vec<i64>, StoreError> {
        Ok(match student {
            1 => vec![101],
            2 => vec![404, 101],
            _ => vec![],
        })
    }
    fn evidence(&self, _: i64) -> Result<StudentEvidence, StoreError> {
        unreachable!()
    }
    fn save_evidence(
        &self,
        _: i64,
        _: &str,
        collections: i64,
        items: &[Evidence],
        comments: &[EvidenceComment],
    ) -> Result<(), StoreError> {
        let saved = (items.to_vec(), comments.to_vec(), collections);
        *self.saved.lock().unwrap() = Some(saved);
        Ok(())
    }
}

fn collected(id: i64, day: &str, goals: &[&str]) -> CollectedEvidence {
    CollectedEvidence {
        id,
        name: format!("Verslag {id}"),
        kind: "file".into(),
        created_at: format!("{day}T09:00:00Z"),
        updated_at: format!("{day}T09:00:00Z"),
        goals: goals.iter().map(|goal| (*goal).into()).collect(),
    }
}

impl PortflowEvidence for Fake {
    fn collections(&self, _: &Token, portfolio: i64) -> Fetched<Vec<(i64, String)>> {
        match (portfolio, self.collections) {
            (404, _) => Err(FetchError::NotFound),
            (_, Some(error)) => Err(error),
            _ => Ok(vec![(1, "Semester 3".into()), (2, "Gilde".into())]),
        }
    }
    fn collected(&self, _: &Token, _: i64, collection: i64) -> Fetched<Vec<CollectedEvidence>> {
        let both = collected(1, "2026-10-07", &["Samenwerken", "Plannen"]);
        Ok(match collection {
            1 => vec![both],
            _ => vec![both, collected(2, "2026-05-01", &["Beroepstaak SW-RE"])],
        })
    }
    fn comments(&self, _: &Token, _: i64, evidence: i64) -> Fetched<Vec<FoundComment>> {
        self.ask(format!("comments {evidence}"));
        let comment = |id, has_replies| FoundComment {
            comment: EvidenceComment {
                id,
                evidence_id: evidence,
                ..EvidenceComment::default()
            },
            has_replies,
        };
        Ok(vec![comment(100, true), comment(101, false)])
    }
    fn replies(&self, _: &Token, _: i64, to: &EvidenceComment) -> Fetched<Vec<EvidenceComment>> {
        self.ask(format!("replies {}", to.id));
        Ok(vec![EvidenceComment {
            id: 200,
            parent_id: Some(to.id),
            ..to.clone()
        }])
    }
    fn evidence_detail(&self, _: &Token, portfolio: i64, id: i64) -> Fetched<EvidenceDetail> {
        if portfolio != 101 || id != 5 {
            return Err(FetchError::NotFound);
        }
        Ok(EvidenceDetail {
            portfolio,
            name: "Reflectie".into(),
            ..EvidenceDetail::default()
        })
    }
    fn file_links(&self, _: &Token, _: i64, file: i64) -> Fetched<FileLinks> {
        self.ask(format!("links {file}"));
        Ok(FileLinks {
            shown: (file != 24).then(|| "getoond".into()),
            original: Some("origineel".into()),
        })
    }
    fn download(&self, link: &str, _: &Path) -> Result<String, DownloadError> {
        self.ask(format!("download {link}"));
        Ok("application/pdf".into())
    }
}

impl KeptFiles for Fake {
    fn find(&self, _: i64, file: i64) -> Option<PathBuf> {
        self.kept.lock().unwrap().get(&file).cloned()
    }
    fn new_download(&self) -> io::Result<PathBuf> {
        Ok("deel".into())
    }
    fn keep(&self, _: i64, file: i64, _: &str, _: &Path) -> io::Result<Option<PathBuf>> {
        let path = PathBuf::from(format!("{file}.pdf"));
        self.kept.lock().unwrap().insert(file, path.clone());
        Ok(Some(path))
    }
}

fn reader(fake: Fake) -> (Arc<Fake>, EvidenceReader) {
    let fake = Arc::new(fake);
    let reader = EvidenceReader {
        store: fake.clone(),
        portflow: fake.clone(),
        session: fake.clone(),
        files: fake.clone(),
        skills: &LEF,
    };
    (fake, reader)
}

fn connected() -> Fake {
    Fake {
        is_connected: true,
        ..Fake::default()
    }
}

#[test]
fn each_piece_of_evidence_once_with_its_collections_and_skills() {
    let (fake, reader) = reader(connected());
    assert_eq!(
        reader.fetch(2, PERIOD),
        Ok(()),
        "one portfolio is not shared"
    );
    let (items, _, collections) = fake.saved.lock().unwrap().take().unwrap();
    assert_eq!(collections, 2);
    let shown: Vec<_> = items
        .iter()
        .map(|item| (item.id, &*item.collections, item.skills.join(",")))
        .collect();
    assert_eq!(
        shown,
        [
            (1, "Semester 3; Gilde", "PL,SW".into()),
            (2, "Gilde", String::new())
        ]
    );
}

#[test]
fn feedback_only_on_evidence_of_the_period() {
    let (fake, reader) = reader(connected());
    reader.fetch(1, PERIOD).unwrap();
    assert_eq!(fake.asked("comments"), ["comments 1"]);
    assert_eq!(fake.asked("replies"), ["replies 100"]);
    let (_, comments, _) = fake.saved.lock().unwrap().take().unwrap();
    let ids: Vec<i64> = comments.iter().map(|comment| comment.id).collect();
    assert_eq!(ids, [100, 200, 101]);
}

#[test]
fn after_a_problem_everything_stays() {
    let problem = |fake: Fake, student| {
        let (fake, reader) = reader(fake);
        let problem = reader.fetch(student, PERIOD).unwrap_err();
        assert!(fake.saved.lock().unwrap().is_none());
        (problem, *fake.was_refused.lock().unwrap())
    };
    assert!(problem(Fake::default(), 1).0.contains("Niet verbonden"));
    assert!(problem(connected(), 3).0.contains("niet gekoppeld"));
    let refused = |error| Fake {
        collections: Some(error),
        ..connected()
    };
    let (text, was_refused) = problem(refused(FetchError::Unauthorized), 1);
    assert!(text.contains("verbind opnieuw") && was_refused);
    let (text, was_refused) = problem(refused(FetchError::Failed), 1);
    assert!(text.contains("konden niet worden opgehaald") && !was_refused);
}

#[test]
fn a_piece_of_evidence_from_any_portfolio_of_the_student() {
    let (_, connected) = reader(connected());
    assert_eq!(connected.detail(2, 5).unwrap().name, "Reflectie");
    assert!(
        connected
            .detail(2, 99)
            .unwrap_err()
            .contains("niet (meer) te openen")
    );
    let (_, not_connected) = reader(Fake::default());
    assert!(
        not_connected
            .detail(1, 5)
            .unwrap_err()
            .contains("Niet verbonden")
    );
}

#[test]
fn fetches_a_file_once() {
    let (fake, reader) = reader(connected());
    for _ in 0..2 {
        assert_eq!(reader.shown_file(1, 101, 21), Ok("21.pdf".into()));
    }
    assert_eq!(fake.asked("download"), ["download getoond"]);
    assert_eq!(reader.original(1, 101, 21), Ok("origineel".into()));
}

#[test]
fn files_that_are_not_shown() {
    let (fake, reader) = reader(connected());
    let problem = reader.shown_file(1, 101, 24).unwrap_err();
    assert_eq!(problem, NOT_SHOWN);
    let problem = reader.shown_file(1, 202, 21).unwrap_err();
    assert!(problem.contains("hoort niet bij deze student"));
    assert_eq!(fake.asked("links"), ["links 24"]);
}
