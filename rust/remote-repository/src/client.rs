use std::time::Duration;

use domain::{FetchError, Fetched, Token};
use reqwest::blocking::Client;
use reqwest::redirect::Policy;
use serde_json::Value;

const BASE_URL: &str = "https://portfolio.drieam.app/api/v1";
const TIMEOUT: Duration = Duration::from_secs(15);
const ATTEMPTS: usize = 3;
const RETRY_DELAY: Duration = Duration::from_secs(5);
const PAGE_SIZE: usize = 50;

/// Talks to Portflow, and with the token to nothing else.
pub struct Portflow {
    client: Client,
    base_url: String,
    retry_delay: Duration,
}

/// What Portflow answered; `None` when it could not be reached.
pub(crate) struct Answer {
    pub status: Option<u16>,
    pub body: Option<Value>,
}

impl Portflow {
    pub fn new() -> reqwest::Result<Self> {
        Self::at(BASE_URL, RETRY_DELAY)
    }

    /// Only the tests use another address.
    pub(crate) fn at(base_url: &str, retry_delay: Duration) -> reqwest::Result<Self> {
        let client = Client::builder()
            .redirect(Policy::none())
            .timeout(TIMEOUT)
            .user_agent("Mozilla/5.0")
            .build()?;
        Ok(Self {
            client,
            base_url: base_url.into(),
            retry_delay,
        })
    }

    #[cfg(test)]
    pub(crate) fn base_url(&self) -> &str {
        &self.base_url
    }

    pub(crate) fn get(&self, path: &str, token: &Token) -> Answer {
        let url = format!("{}{path}", self.base_url);
        let Ok(response) = self.client.get(url).bearer_auth(token.expose()).send() else {
            return Answer {
                status: None,
                body: None,
            };
        };
        let status = response.status().as_u16();
        let body = if status == 200 {
            response.bytes().ok()
        } else {
            None
        };
        let body = body.and_then(|body| serde_json::from_slice(&body).ok());
        Answer {
            status: Some(status),
            body,
        }
    }

    /// Tries again after an error, but not when Portflow says that it may not or does not exist.
    pub(crate) fn fetch(&self, path: &str, token: &Token) -> Fetched<Value> {
        for attempt in 1..=ATTEMPTS {
            let answer = self.get(path, token);
            match (answer.status, answer.body) {
                (Some(401), _) => return Err(FetchError::Unauthorized),
                (Some(404), _) => return Err(FetchError::NotFound),
                (Some(200), Some(body)) => return Ok(body),
                _ if attempt < ATTEMPTS => std::thread::sleep(self.retry_delay),
                _ => {}
            }
        }
        Err(FetchError::Failed)
    }

    /// All pages of a list. A page that is not full is the last one (spec 047).
    pub(crate) fn fetch_pages(&self, path: &str, token: &Token) -> Fetched<Vec<Value>> {
        self.pages(path, token, |page| page.len() < PAGE_SIZE)
    }

    /// For a list with pages of a size of its own: goes on until a page is empty.
    pub(crate) fn fetch_until_empty(&self, path: &str, token: &Token) -> Fetched<Vec<Value>> {
        self.pages(path, token, |page| page.is_empty())
    }

    fn pages(
        &self,
        path: &str,
        token: &Token,
        is_last: impl Fn(&[Value]) -> bool,
    ) -> Fetched<Vec<Value>> {
        let separator = if path.contains('?') { '&' } else { '?' };
        let mut items = Vec::new();
        for page in 1.. {
            let path = format!("{path}{separator}page={page}&per_page={PAGE_SIZE}");
            let Value::Array(found) = self.fetch(&path, token)? else {
                return Err(FetchError::Failed);
            };
            let last = is_last(&found);
            items.extend(found);
            if last {
                break;
            }
        }
        Ok(items)
    }
}
