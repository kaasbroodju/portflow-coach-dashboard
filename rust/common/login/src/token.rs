//! Reading a Portflow token (a JWT). Whether it is real, only Portflow can tell.

use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
use domain::Token;
use jiff::Timestamp;
use serde_json::{Map, Value};

fn payload(token: &Token) -> Option<Map<String, Value>> {
    let mut parts = token.expose().split('.');
    let (_, payload, _) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    let json = BASE64_URL_SAFE_NO_PAD
        .decode(payload.trim_end_matches('='))
        .ok()?;
    serde_json::from_slice(&json).ok()
}

pub fn looks_like_token(token: &Token) -> bool {
    payload(token).is_some()
}

/// When the token expires, if it says so.
pub fn expires_at(token: &Token) -> Option<Timestamp> {
    let seconds = payload(token)?.get("exp")?.as_f64()?;
    Timestamp::from_second(seconds as i64).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token(payload: &str) -> Token {
        Token::new(format!("e30.{}.x", BASE64_URL_SAFE_NO_PAD.encode(payload)))
    }

    #[test]
    fn expiry_from_jwt() {
        let expected = Timestamp::from_second(1_794_250_800).ok();
        assert_eq!(expires_at(&token(r#"{"exp":1794250800}"#)), expected);
        assert_eq!(expires_at(&token(r#"{"exp":1794250800.5}"#)), expected);
        assert_eq!(expires_at(&token(r#"{"exp":"morgen"}"#)), None);
    }

    #[test]
    fn other_text_is_not_a_token() {
        for text in ["geen-token", "a.b", "a.b.c", "e30.e30.x.y", "e30.W10.x"] {
            assert!(!looks_like_token(&Token::new(text)), "{text}");
        }
        assert!(looks_like_token(&token("{}")));
    }
}
