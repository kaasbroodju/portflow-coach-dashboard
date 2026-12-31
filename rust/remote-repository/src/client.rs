use std::time::Duration;

use domain::Token;
use reqwest::blocking::Client;
use reqwest::redirect::Policy;
use serde_json::Value;

const BASE_URL: &str = "https://portfolio.drieam.app/api/v1";
const TIMEOUT: Duration = Duration::from_secs(15);

/// Talks to Portflow, and with the token to nothing else.
pub struct Portflow {
    client: Client,
    base_url: String,
}

/// What Portflow answered; `None` when it could not be reached.
pub(crate) struct Answer {
    pub status: Option<u16>,
    pub body: Option<Value>,
}

impl Portflow {
    pub fn new() -> reqwest::Result<Self> {
        Self::at(BASE_URL)
    }

    /// Only the tests use another address.
    pub(crate) fn at(base_url: &str) -> reqwest::Result<Self> {
        let client = Client::builder()
            .redirect(Policy::none())
            .timeout(TIMEOUT)
            .user_agent("Mozilla/5.0")
            .build()?;
        Ok(Self {
            client,
            base_url: base_url.into(),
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
}
