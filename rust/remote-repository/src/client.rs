use std::time::Duration;

use domain::{FetchError, Fetched, Token};
use reqwest::blocking::Client;
use reqwest::{Method, redirect::Policy};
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

    pub(crate) fn client(&self) -> &Client {
        &self.client
    }

    #[cfg(test)]
    pub(crate) fn base_url(&self) -> &str {
        &self.base_url
    }

    pub(crate) fn get(&self, path: &str, token: &Token) -> Answer {
        self.send(Method::GET, path, token, None)
    }

    /// Once: what changes something in Portflow is never tried again by itself.
    pub(crate) fn send(
        &self,
        method: Method,
        path: &str,
        token: &Token,
        body: Option<&Value>,
    ) -> Answer {
        let url = format!("{}{path}", self.base_url);
        let mut request = self.client.request(method, url).bearer_auth(token.expose());
        if let Some(body) = body {
            request = request
                .header("Content-Type", "application/json")
                .body(body.to_string());
        }
        let Ok(response) = request.send() else {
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

    /// Without trying again, for something that the user waits for.
    pub(crate) fn get_once(&self, path: &str, token: &Token) -> Fetched<Value> {
        let answer = self.get(path, token);
        match (answer.status, answer.body) {
            (Some(200), Some(body)) => Ok(body),
            (Some(401), _) => Err(FetchError::Unauthorized),
            (Some(403), _) => Err(FetchError::Forbidden),
            (Some(404), _) => Err(FetchError::NotFound),
            _ => Err(FetchError::Failed),
        }
    }

    /// Tries again after an error, but not when Portflow says that it may not or does not exist.
    pub(crate) fn fetch(&self, path: &str, token: &Token) -> Fetched<Value> {
        for _ in 1..ATTEMPTS {
            match self.get_once(path, token) {
                Err(FetchError::Failed | FetchError::Forbidden) => {
                    std::thread::sleep(self.retry_delay);
                }
                fetched => return fetched,
            }
        }
        self.get_once(path, token)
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
