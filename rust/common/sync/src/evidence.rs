//! The evidence of one student, fetched when their page opens, and the files in it
//! (specs 034, 035, 036, 038).

#[cfg(test)]
mod tests;

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use domain::{
    DownloadError, Evidence, EvidenceComment, EvidenceContents, EvidenceDetail, EvidenceStore,
    FetchError, KeptFiles, Period, PortflowEvidence, Session, Skill, StoreError, Token, local_day,
    skills_of_goals,
};
use jiff::Timestamp;
use jiff::tz::TimeZone;

/// A student easily has a hundred pieces of evidence.
const AT_ONCE: usize = 6;

/// Of a file that the AI reads.
const MOST_BYTES: u64 = 50 * 1024 * 1024;

const REFUSED: &str = "Portflow accepteert de verbinding niet meer; verbind opnieuw.";
const GONE: &str = "Dit bewijsstuk is niet (meer) te openen; misschien is het niet meer gedeeld.";
const NOT_SHOWN: &str = "Dit bestand kan niet in het dashboard worden getoond.";

/// Every error is a text for the user.
#[derive(Clone)]
pub struct EvidenceReader {
    pub store: Arc<dyn EvidenceStore>,
    pub portflow: Arc<dyn PortflowEvidence>,
    pub session: Arc<dyn Session>,
    pub files: Arc<dyn KeptFiles>,
    pub skills: &'static [Skill],
}

/// A piece of evidence with the portfolio that it is in.
struct Found {
    portfolio: i64,
    item: Evidence,
    collections: Vec<String>,
    goals: Vec<String>,
}

fn store_problem(error: StoreError) -> String {
    format!("Er ging iets mis met de database: {error}")
}

impl EvidenceReader {
    /// Fetches the evidence, and the feedback on what was added or changed in the period. After
    /// an error everything that is stored stays.
    pub fn fetch(&self, student: i64, period: Period) -> Result<(), String> {
        let token = self.token("de bewijsstukken zijn niet opgehaald")?;
        let portfolios = self.store.portfolios(student).map_err(store_problem)?;
        if portfolios.is_empty() {
            return Err("Deze student is niet gekoppeld aan een Portflow-portfolio.".into());
        }
        let (found, collections) = self
            .collect(&token, &portfolios)
            .map_err(|error| self.problem(error))?;
        let zone = TimeZone::system();
        let is_recent = |found: &&Found| {
            let moments = [&found.item.created_at, &found.item.updated_at];
            let mut days = moments
                .into_iter()
                .filter_map(|text| local_day(text, &zone));
            days.any(|day| period.start <= day && day <= period.end)
        };
        let recent: Vec<&Found> = found.iter().filter(is_recent).collect();
        let comments = self.all_comments(&token, &recent);
        let items: Vec<Evidence> = found.into_iter().map(|found| found.item).collect();
        let now = Timestamp::now().to_string();
        self.store
            .save_evidence(student, &now, collections, &items, &comments)
            .map_err(store_problem)
    }

    fn token(&self, consequence: &str) -> Result<Token, String> {
        let token = self.session.token();
        token.ok_or_else(|| format!("Niet verbonden met Portflow: {consequence}."))
    }

    fn problem(&self, error: FetchError) -> String {
        if error == FetchError::Unauthorized {
            self.session.mark_unauthorized();
            return REFUSED.into();
        }
        "De bewijsstukken konden niet worden opgehaald. Probeer het later opnieuw.".into()
    }

    /// Each piece of evidence once, with all its collections, and the number of collections.
    fn collect(&self, token: &Token, portfolios: &[i64]) -> Result<(Vec<Found>, i64), FetchError> {
        let mut found: Vec<Found> = Vec::new();
        let mut count = 0;
        for portfolio in portfolios {
            let collections = match self.portflow.collections(token, *portfolio) {
                Err(FetchError::NotFound | FetchError::Forbidden) => continue,
                collections => collections?,
            };
            for (collection, name) in collections {
                count += 1;
                let evidence = match self.portflow.collected(token, *portfolio, collection) {
                    Err(FetchError::Unauthorized) => return Err(FetchError::Unauthorized),
                    evidence => evidence.unwrap_or_default(),
                };
                for evidence in evidence {
                    let known = found.iter().position(|found| found.item.id == evidence.id);
                    let index = known.unwrap_or_else(|| {
                        found.push(Found {
                            portfolio: *portfolio,
                            item: Evidence {
                                id: evidence.id,
                                name: evidence.name,
                                kind: evidence.kind,
                                created_at: evidence.created_at,
                                updated_at: evidence.updated_at,
                                ..Evidence::default()
                            },
                            collections: Vec::new(),
                            goals: Vec::new(),
                        });
                        found.len() - 1
                    });
                    let known = &mut found[index];
                    if !name.is_empty() && !known.collections.contains(&name) {
                        known.collections.push(name.clone());
                    }
                    known.goals.extend(evidence.goals);
                }
            }
        }
        for found in &mut found {
            found.item.collections = found.collections.join("; ");
            found.item.skills = skills_of_goals(self.skills, &found.goals);
        }
        Ok((found, count))
    }

    fn all_comments(&self, token: &Token, evidence: &[&Found]) -> Vec<EvidenceComment> {
        let next = AtomicUsize::new(0);
        let all = Mutex::new(Vec::new());
        std::thread::scope(|scope| {
            for _ in 0..AT_ONCE.min(evidence.len()) {
                scope.spawn(|| {
                    while let Some(found) = evidence.get(next.fetch_add(1, Ordering::Relaxed)) {
                        let comments = self.comments(token, found);
                        let mut all = all.lock().unwrap_or_else(PoisonError::into_inner);
                        all.extend(comments);
                    }
                });
            }
        });
        all.into_inner().unwrap_or_else(PoisonError::into_inner)
    }

    fn comments(&self, token: &Token, found: &Found) -> Vec<EvidenceComment> {
        let comments = self
            .portflow
            .comments(token, found.portfolio, found.item.id);
        let mut all = Vec::new();
        for found_comment in comments.unwrap_or_default() {
            let comment = found_comment.comment;
            let replies = if found_comment.has_replies {
                let replies = self.portflow.replies(token, found.portfolio, &comment);
                replies.unwrap_or_default()
            } else {
                Vec::new()
            };
            all.push(comment);
            all.extend(replies);
        }
        all
    }

    /// The last version of a piece of evidence; it is not stored (spec 036, F3).
    pub fn detail(&self, student: i64, evidence: i64) -> Result<EvidenceDetail, String> {
        let token = self.token("het bewijsstuk kan niet worden opgehaald")?;
        let portfolios = self.store.portfolios(student).map_err(store_problem)?;
        for portfolio in portfolios {
            match self.portflow.evidence_detail(&token, portfolio, evidence) {
                Ok(detail) => return Ok(detail),
                Err(FetchError::Unauthorized) => {
                    return Err(self.problem(FetchError::Unauthorized));
                }
                Err(_) => {}
            }
        }
        Err(GONE.into())
    }

    /// Of a student who is not in the dashboard (spec 080, F11).
    pub fn detail_in(&self, portfolio: i64, evidence: i64) -> Result<EvidenceDetail, String> {
        let token = self.token("het bewijsstuk kan niet worden opgehaald")?;
        let detail = self.portflow.evidence_detail(&token, portfolio, evidence);
        detail.map_err(|error| match error {
            FetchError::Unauthorized => self.problem(error),
            _ => GONE.into(),
        })
    }

    /// The file as it can be shown; fetched only the first time (spec 038).
    pub fn shown_file(&self, student: i64, portfolio: i64, file: i64) -> Result<PathBuf, String> {
        self.check_portfolio(student, portfolio)?;
        if let Some(path) = self.files.find(portfolio, file) {
            return Ok(path);
        }
        let link = self.links(portfolio, file)?.shown.ok_or(NOT_SHOWN)?;
        let not_kept = |error| format!("Het bestand kon niet worden bewaard: {error}");
        let download = self.files.new_download().map_err(not_kept)?;
        let mime = self.portflow.download(&link, &download);
        let mime = mime.map_err(|error| match error {
            DownloadError::NotShown => NOT_SHOWN.to_string(),
            DownloadError::TooLarge => {
                "Dit bestand is te groot om in het dashboard te tonen.".to_string()
            }
            DownloadError::Failed => {
                "Het bestand kon niet worden opgehaald; probeer het later opnieuw.".to_string()
            }
        })?;
        let kept = self.files.keep(portfolio, file, &mime, &download);
        kept.map_err(not_kept)?.ok_or_else(|| NOT_SHOWN.into())
    }

    /// A link to the original that works for half an hour (spec 038, F4). It is not stored.
    pub fn original(&self, student: i64, portfolio: i64, file: i64) -> Result<String, String> {
        self.check_portfolio(student, portfolio)?;
        let original = self.links(portfolio, file)?.original;
        original.ok_or_else(|| "Dit bestand kan niet worden gedownload.".into())
    }

    fn read_original(&self, student: i64, portfolio: i64, file: i64) -> Result<Vec<u8>, String> {
        const FAILED: &str = "Het bestand kon niet worden opgehaald.";
        let link = self.original(student, portfolio, file)?;
        let download = self.files.new_download().map_err(|_| FAILED)?;
        let read = self.portflow.download(&link, &download);
        let read = read.map_err(|_| FAILED.to_string()).and_then(|_| {
            let size = fs::metadata(&download).map_err(|_| FAILED)?.len();
            if size > MOST_BYTES {
                return Err("Dit bestand is te groot.".into());
            }
            fs::read(&download).map_err(|_| FAILED.into())
        });
        // It may be gone already, after an error.
        let _ = fs::remove_file(&download);
        read
    }

    fn check_portfolio(&self, student: i64, portfolio: i64) -> Result<(), String> {
        let portfolios = self.store.portfolios(student).map_err(store_problem)?;
        if portfolios.contains(&portfolio) {
            Ok(())
        } else {
            Err("Dit bestand hoort niet bij deze student.".into())
        }
    }

    fn links(&self, portfolio: i64, file: i64) -> Result<domain::FileLinks, String> {
        let token = self.token("het bestand kan niet worden opgehaald")?;
        let links = self.portflow.file_links(&token, portfolio, file);
        links.map_err(|error| match error {
            FetchError::Unauthorized => self.problem(error),
            FetchError::Failed => "Portflow is niet bereikbaar; probeer het later opnieuw.".into(),
            FetchError::NotFound | FetchError::Forbidden => {
                "Dit bestand is niet (meer) te openen; misschien is het niet meer gedeeld.".into()
            }
        })
    }
}

/// For the AI (spec 040, F7).
impl EvidenceContents for EvidenceReader {
    fn detail(&self, student: i64, evidence: i64) -> Result<EvidenceDetail, String> {
        self.detail(student, evidence)
    }
    fn shown_file(&self, student: i64, portfolio: i64, file: i64) -> Result<PathBuf, String> {
        self.shown_file(student, portfolio, file)
    }
    fn original_bytes(&self, student: i64, portfolio: i64, file: i64) -> Result<Vec<u8>, String> {
        self.read_original(student, portfolio, file)
    }
}
