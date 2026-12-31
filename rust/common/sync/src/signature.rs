//! The fingerprint of a portfolio (spec 047, F1, F2).

use std::hash::{DefaultHasher, Hash, Hasher};

use domain::{Review, ReviewRequest};

/// Changes when a review or a request is added, changed or removed.
///
/// Another version of Rust may give another number. That is harmless: every student is then
/// fetched fully once.
pub fn signature(reviews: &[Review], requests: &[ReviewRequest]) -> String {
    let mut reviews: Vec<_> = reviews.iter().map(|r| (r.id, &r.updated_at)).collect();
    let requests = requests.iter();
    let mut requests: Vec<_> = requests
        .map(|r| (r.id, &r.updated_at, r.invitations))
        .collect();
    reviews.sort();
    requests.sort_by_key(|request| request.0);
    let mut hasher = DefaultHasher::new();
    (reviews, requests).hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}
