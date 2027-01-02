//! One fetch round.

use std::collections::HashMap;
use std::panic::resume_unwind;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use domain::{
    Denial, FeedbackItem, FetchError, Fetched, Kind, NewEvaluation, Outcome, RequestResults,
    Review, ReviewRequest, StoreError, Token, TrackedStudent, moment, normalize_name,
    skill_of_goal,
};
use jiff::Timestamp;

use crate::fetcher::{Parts, Scope, setting};
use crate::progress::Step;
use crate::signature::signature;

/// The number of requests to Portflow at the same time (docs/architectuur.md, "Verversen").
const WORKERS: usize = 8;

/// Why a round stopped before the end.
pub enum Stop {
    Unauthorized,
    Store(StoreError),
}

impl From<StoreError> for Stop {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

/// Stops the round when the token is no longer valid; other errors are for the caller.
fn unless_unauthorized<T>(fetched: Fetched<T>) -> Result<Fetched<T>, Stop> {
    match fetched {
        Err(FetchError::Unauthorized) => Err(Stop::Unauthorized),
        fetched => Ok(fetched),
    }
}

/// The status of a review request, by its id.
type Statuses = HashMap<i64, String>;

/// What the check of one portfolio gave. None after an error.
#[derive(Default)]
struct Checked {
    signature: Option<String>,
    requests: Option<Vec<ReviewRequest>>,
    reviews: Option<Vec<Review>>,
}

pub struct Round<'a> {
    pub parts: &'a Parts,
    pub token: &'a Token,
    pub full: bool,
    pub progress: &'a (dyn Fn(Step) + Sync),
}

impl Round<'_> {
    pub fn run(&self, scope: &Scope, automatic: bool) -> Result<(), Stop> {
        let store = &self.parts.store;
        store.set_setting(setting::LAST_AUTOMATIC, if automatic { "1" } else { "0" })?;
        let last = store.setting(setting::LAST_FETCH);
        let is_first = last.and_then(|last| moment(&last)).is_none();

        let mut added = match unless_unauthorized(self.parts.portflow.shared_students(self.token))?
        {
            Ok(shared) => store.link_shared(&shared)?,
            Err(_) => Vec::new(), // The links stay as they are.
        };
        added.sort();
        // Before choosing the students: whoever just sent a request comes along (spec 041, F9).
        let statuses = self.received_requests()?;
        // Something wrong with the feedback requests does not stop the round (spec 080, F2).
        let _ = unless_unauthorized((self.parts.feedback)(self.token, self.now()))?;
        let students = self.students(scope, is_first, added)?;

        let (mut skipped, mut failed) = (0, Vec::new());
        (self.progress)(Step::Start(students.len()));
        let mut checked = self.check(&students)?;
        for student in &students {
            self.save_general_texts(student, &checked)?;
            self.save_denials(student, &checked)?;
            if !self.full && is_unchanged(student, &checked) {
                store.mark_checked(student.id, self.now())?;
                skipped += 1;
            } else {
                let outcome = self.fetch(student, &statuses, &mut checked)?;
                if outcome == Outcome::Failed {
                    failed.push(&student.name);
                }
                store.save_outcome(student.id, &outcome, self.now())?;
                (self.progress)(Step::Fetched);
            }
        }
        let user = self.parts.session.user_name();
        store.add_found_assessors(self.parts.skills, user.as_deref())?;

        let changed = students.len() - skipped - failed.len();
        let changed = if self.full {
            String::new()
        } else {
            changed.to_string()
        };
        let failed = serde_json::to_string(&failed).map_err(StoreError::from)?;
        store.set_setting(setting::LAST_CHANGED, &changed)?;
        store.set_setting(setting::LAST_FAILED, &failed)?;
        Ok(store.set_setting(setting::LAST_FETCH, &self.now().to_string())?)
    }

    /// Also of a student who did not change: these texts are no part of the fingerprint's data.
    fn save_general_texts(
        &self,
        student: &TrackedStudent,
        checked: &HashMap<i64, Checked>,
    ) -> Result<(), StoreError> {
        for (portfolio, _) in &student.portfolios {
            let Some(checked) = checked.get(portfolio) else {
                continue;
            };
            let (requests, reviews) = (checked.requests.as_deref(), checked.reviews.as_deref());
            let store = &self.parts.store;
            store.save_general_texts(student.id, *portfolio, requests, reviews)?;
        }
        Ok(())
    }

    /// Which requests the user denied (spec 084). Only new denials are looked up; after an error the
    /// next round tries again.
    fn save_denials(
        &self,
        student: &TrackedStudent,
        checked: &HashMap<i64, Checked>,
    ) -> Result<(), Stop> {
        let user = self.parts.session.user_name();
        let user = user.map(|user| normalize_name(&user)).unwrap_or_default();
        if user.is_empty() {
            return Ok(());
        }
        let store = &self.parts.store;
        for (portfolio, _) in &student.portfolios {
            let requests = checked.get(portfolio).and_then(|it| it.requests.as_deref());
            let denied = requests.unwrap_or_default().iter().filter_map(|request| {
                let count = request.invitations?.denied;
                (count > 0).then_some((request.id, count))
            });
            let denied: Vec<(i64, i64)> = denied.collect();
            if denied.is_empty() {
                continue;
            }
            let known = store.known_denials()?;
            let is_new = |(id, count): &(i64, i64)| known.get(id) != Some(count);
            let new: Vec<(i64, i64)> = denied.into_iter().filter(is_new).collect();
            let portflow = &self.parts.portflow;
            let found = parallel(&new, |(id, _)| {
                unless_unauthorized(portflow.request_results(self.token, *portfolio, *id))
            });
            for ((id, count), results) in new.iter().zip(found) {
                let Ok(results) = results? else {
                    continue;
                };
                let skills = results.goals.iter().filter_map(|goal| self.skill(goal));
                let denial = Denial {
                    request: *id,
                    student: student.id,
                    created: results.created.clone(),
                    skills: skills.map(Into::into).collect(),
                };
                let mut denied_by = results.denied_by.iter();
                let by_user = denied_by.any(|name| normalize_name(name) == user);
                store.save_denial(*portfolio, &denial, *count, by_user)?;
            }
        }
        Ok(())
    }

    fn now(&self) -> Timestamp {
        (self.parts.now)()
    }

    /// Stores the requests to the user (spec 030) and gives their statuses. After an error the
    /// stored ones stay.
    fn received_requests(&self) -> Result<Statuses, Stop> {
        let store = &self.parts.store;
        let own = store
            .setting(setting::PORTFOLIO_ID)
            .filter(|own| !own.is_empty());
        let Some(own) = own else {
            return Ok(Statuses::new());
        };
        let received = self.parts.portflow.received_requests(self.token, &own);
        let Ok(received) = unless_unauthorized(received)? else {
            return Ok(Statuses::new());
        };
        store.save_received_requests(&received)?;
        store.set_setting(setting::REQUESTS_FETCHED, &self.now().to_string())?;
        let statuses = received
            .into_iter()
            .map(|request| (request.request_id, request.status));
        Ok(statuses.collect())
    }

    /// The students of the round, in order (spec 019, F14; spec 041).
    fn students(
        &self,
        scope: &Scope,
        is_first: bool,
        added: Vec<i64>,
    ) -> Result<Vec<TrackedStudent>, Stop> {
        let tracked = self.parts.store.tracked_students()?;
        let mut order = match scope {
            Scope::Screen(students) if !is_first => [students.clone(), added].concat(),
            _ => {
                let visible = tracked.iter().filter(|student| !student.is_hidden);
                added
                    .into_iter()
                    .chain(visible.map(|student| student.id))
                    .collect()
            }
        };
        order.extend(self.parts.store.students_behind()?);
        let mut tracked: HashMap<i64, TrackedStudent> = tracked
            .into_iter()
            .map(|student| (student.id, student))
            .collect();
        // Taking a student out leaves nobody for the second time.
        Ok(order.iter().filter_map(|id| tracked.remove(id)).collect())
    }

    /// The reviews and requests of all portfolios, to see who changed (spec 047).
    fn check(&self, students: &[TrackedStudent]) -> Result<HashMap<i64, Checked>, Stop> {
        let checks = parallel(students, |student| {
            let portfolios = student.portfolios.iter();
            let checked = portfolios.map(|(portfolio, _)| self.check_portfolio(*portfolio));
            let checked: HashMap<i64, Checked> = checked.collect::<Result<_, Stop>>()?;
            let is_unchanged = !self.full && is_unchanged(student, &checked);
            (self.progress)(Step::Checked { is_unchanged });
            Ok(checked)
        });
        let checks: Vec<HashMap<i64, Checked>> = checks.into_iter().collect::<Result<_, Stop>>()?;
        Ok(checks.into_iter().flatten().collect())
    }

    fn check_portfolio(&self, portfolio: i64) -> Result<(i64, Checked), Stop> {
        let portflow = &self.parts.portflow;
        let reviews = unless_unauthorized(portflow.reviews(self.token, portfolio))?;
        let requests = unless_unauthorized(portflow.review_requests(self.token, portfolio))?;
        let (reviews, requests) = (reviews.ok(), requests.ok());
        let signature = match (&reviews, &requests) {
            (Some(reviews), Some(requests)) => Some(signature(reviews, requests)),
            _ => None,
        };
        let checked = Checked {
            signature,
            requests,
            reviews,
        };
        Ok((portfolio, checked))
    }

    fn fetch(
        &self,
        student: &TrackedStudent,
        statuses: &Statuses,
        checked: &mut HashMap<i64, Checked>,
    ) -> Result<Outcome, Stop> {
        let (mut evaluations, mut signatures) = (Vec::new(), HashMap::new());
        let mut unfinished = Vec::new();
        let (mut has_access, mut has_failed) = (false, false);
        for (portfolio, _) in &student.portfolios {
            let checked = checked.remove(portfolio).unwrap_or_default();
            signatures.insert(*portfolio, checked.signature);
            match self.fetch_portfolio(*portfolio, statuses, checked.requests)? {
                Ok((found, open)) => {
                    has_access = true;
                    evaluations.extend(found);
                    unfinished.extend(open);
                }
                Err(FetchError::NotFound) => {}
                Err(_) => has_failed = true,
            }
        }
        Ok(if has_failed {
            Outcome::Failed
        } else if has_access {
            Outcome::Fetched {
                evaluations,
                signatures,
                unfinished,
            }
        } else {
            Outcome::NoAccess
        })
    }

    fn fetch_portfolio(
        &self,
        portfolio: i64,
        statuses: &Statuses,
        requests: Option<Vec<ReviewRequest>>,
    ) -> Result<Fetched<FromPortfolio>, Stop> {
        let (portflow, token) = (&self.parts.portflow, self.token);
        let goals = match unless_unauthorized(portflow.goals(token, portfolio))? {
            Ok(goals) => goals,
            Err(error) => return Ok(Err(error)),
        };
        let requests = match requests {
            Some(requests) => requests,
            None => {
                unless_unauthorized(portflow.review_requests(token, portfolio))?.unwrap_or_default()
            }
        };
        // The status of the whole request comes before that of the user's part (spec 046, F10).
        let mut statuses = statuses.clone();
        for request in &requests {
            if let Some(invitations) = request.invitations {
                statuses.insert(request.id, invitations.status().into());
            }
        }
        let is_open = |id: &i64| {
            let status = statuses.get(id).map(String::as_str);
            matches!(status, Some("not_started" | "in_progress"))
        };
        let open: Vec<i64> = requests
            .iter()
            .map(|request| request.id)
            .filter(is_open)
            .collect();
        let results = parallel(&open, |id| {
            let results = unless_unauthorized(portflow.request_results(token, portfolio, *id))?;
            Ok(results.ok().map(|results| (*id, results)))
        });
        let results: Result<Vec<_>, Stop> = results.into_iter().collect();
        let results: Vec<(i64, RequestResults)> = results?.into_iter().flatten().collect();

        let goals: Vec<(i64, &'static str)> = goals
            .iter()
            .filter_map(|goal| Some((goal.id, self.skill(&goal.name)?)))
            .collect();
        let items = parallel(&goals, |(goal, _)| {
            unless_unauthorized(portflow.feedback_items(token, portfolio, *goal))
        });
        let mut evaluations = Vec::new();
        let mut failure = None;
        for ((_, skill), items) in goals.iter().zip(items) {
            match items? {
                Ok(items) => {
                    let new = |item| evaluation(item, skill, &statuses, &results);
                    evaluations.extend(items.into_iter().map(new));
                }
                Err(FetchError::NotFound) => {} // Nothing for the user on this goal.
                Err(error) => failure = Some(error),
            }
        }
        if let Some(error) = failure {
            return Ok(Err(error));
        }
        for (id, results) in &results {
            self.add_missing(*id, results, statuses.get(id), &mut evaluations);
        }
        let unfinished = results.iter().filter(|(_, results)| results.is_unfinished);
        Ok(Ok((evaluations, unfinished.map(|(id, _)| *id).collect())))
    }

    fn skill(&self, goal: &str) -> Option<&'static str> {
        skill_of_goal(self.parts.skills, goal).map(|skill| skill.code)
    }

    /// The skills of an open request for which Portflow gives no self-evaluation: the student
    /// chose no level, or is not ready yet (docs/voortgangsregels.md#openstaand).
    fn add_missing(
        &self,
        request: i64,
        results: &RequestResults,
        status: Option<&String>,
        evaluations: &mut Vec<NewEvaluation>,
    ) {
        for skill in results.goals.iter().filter_map(|goal| self.skill(goal)) {
            let is_there = evaluations.iter().any(|evaluation| {
                evaluation.kind == Kind::SelfEvaluation
                    && evaluation.skill == skill
                    && evaluation.request_id == Some(request)
            });
            if !is_there {
                evaluations.push(NewEvaluation {
                    skill,
                    kind: Kind::SelfEvaluation,
                    level: None,
                    date: results.created.clone(),
                    assessor: None,
                    request_id: Some(request),
                    request_title: results.title.clone(),
                    request_status: status.cloned(),
                    text: None,
                    open_reviewers: results.open_reviewers.clone(),
                });
            }
        }
    }
}

/// The evaluations, and the requests of which the self-evaluation is not submitted.
type FromPortfolio = (Vec<NewEvaluation>, Vec<i64>);

fn evaluation(
    item: FeedbackItem,
    skill: &'static str,
    statuses: &Statuses,
    results: &[(i64, RequestResults)],
) -> NewEvaluation {
    let id = item.request_id;
    // The last resort: Portflow says "scored" about open requests too (spec 046, F10).
    let otherwise = if item.request_scored {
        "scored"
    } else {
        "not_scored"
    };
    let status = id.and_then(|id| statuses.get(&id).cloned());
    let results = results.iter().find(|(request, _)| Some(*request) == id);
    let open_reviewers = match results {
        Some((_, results)) if item.kind == Kind::SelfEvaluation => results.open_reviewers.clone(),
        _ => Vec::new(),
    };
    NewEvaluation {
        skill,
        kind: item.kind,
        level: item.level,
        date: item.date,
        assessor: item.assessor,
        request_id: id,
        request_title: item.request_title,
        request_status: Some(status.unwrap_or_else(|| otherwise.into())),
        text: item.text,
        open_reviewers,
    }
}

/// Whether the student can be skipped: fetched before, and every portfolio is as it was then
/// (spec 047, F1, F3).
fn is_unchanged(student: &TrackedStudent, checked: &HashMap<i64, Checked>) -> bool {
    student.was_fetched
        && student.portfolios.iter().all(|(portfolio, before)| {
            let now = checked
                .get(portfolio)
                .and_then(|checked| checked.signature.as_ref());
            now.is_some() && now == before.as_ref()
        })
}

/// Does the work for all items, a few at the same time, and keeps their order.
fn parallel<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let worker = || {
        let mut results = Vec::new();
        loop {
            let index = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(index) else {
                return results;
            };
            results.push((index, work(item)));
        }
    };
    let mut results: Vec<(usize, R)> = thread::scope(|scope| {
        let workers = 0..WORKERS.min(items.len());
        let workers: Vec<_> = workers.map(|_| scope.spawn(worker)).collect();
        let results = workers.into_iter().map(|worker| worker.join());
        results
            .flat_map(|result| result.unwrap_or_else(|panic| resume_unwind(panic)))
            .collect()
    });
    results.sort_by_key(|(index, _)| *index);
    results.into_iter().map(|(_, result)| result).collect()
}
