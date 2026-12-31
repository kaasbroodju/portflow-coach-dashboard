//! What the Portflow connection needs from the database and from Portflow.

use std::error::Error;
use std::fmt;

/// The Portflow bearer token. A secret: it does not show itself in logs or errors.
#[derive(Clone, PartialEq, Eq)]
pub struct Token(String);

impl Token {
    pub fn new(token: impl Into<String>) -> Self {
        Self(token.into())
    }

    /// The token itself, only for a request to Portflow or for the database.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Token(hidden)")
    }
}

pub type StoreError = Box<dyn Error + Send + Sync>;

/// The settings and the token in the database.
pub trait ConnectionStore: Send + Sync {
    fn setting(&self, key: &str) -> Option<String>;
    fn set_setting(&self, key: &str, value: &str) -> Result<(), StoreError>;
    fn token(&self) -> Option<Token>;
    fn save_token(&self, token: &Token) -> Result<(), StoreError>;
    fn delete_token(&self) -> Result<(), StoreError>;
    /// Only once: a user who removed themself is not added again (spec 007, F2a).
    fn add_user_as_coach(&self, name: &str) -> Result<(), StoreError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenCheck {
    Accepted,
    Refused,
    Unreachable,
}

/// Whether a portfolio is the user's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ownership {
    Own,
    OfSomeoneElse,
    NotFound,
    Unreachable,
}

/// What Portflow tells about the user who is logged in.
pub trait PortflowAccount: Send + Sync {
    fn check_token(&self, token: &Token) -> TokenCheck;
    fn own_name(&self, token: &Token, portfolio_id: &str) -> Option<String>;
    fn ownership(&self, token: &Token, portfolio_id: &str) -> Ownership;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_does_not_show_itself() {
        assert!(!format!("{:?}", Token::new("geheim")).contains("geheim"));
    }
}
