//! What the Portflow connection needs from the database and from Portflow.

use std::error::Error;
use std::fmt;

use jiff::Timestamp;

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

/// The settings in the database.
pub trait Settings: Send + Sync {
    fn setting(&self, key: &str) -> Option<String>;
    fn set_setting(&self, key: &str, value: &str) -> Result<(), StoreError>;
}

/// The settings and the token in the database.
pub trait ConnectionStore: Settings {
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
    /// The type and the bytes of the profile picture, if there is one that can be used.
    fn own_picture(&self, token: &Token, portfolio_id: &str) -> Option<(String, Vec<u8>)>;
    fn ownership(&self, token: &Token, portfolio_id: &str) -> Ownership;
}

/// The connection as a fetch round sees it.
pub trait Session: Send + Sync {
    /// None when there is no token that can be used.
    fn token(&self) -> Option<Token>;
    fn expires(&self) -> Option<Timestamp>;
    /// Whether the user is logging in, or the token is being refreshed.
    fn is_busy(&self) -> bool;
    fn user_name(&self) -> Option<String>;
    /// For when Portflow answers that the token is no longer valid.
    fn mark_unauthorized(&self);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_does_not_show_itself() {
        assert!(!format!("{:?}", Token::new("geheim")).contains("geheim"));
    }
}
