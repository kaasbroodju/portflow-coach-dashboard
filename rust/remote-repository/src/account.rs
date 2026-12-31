use std::io::Read;

use domain::{Ownership, PortflowAccount, Token, TokenCheck};
use serde_json::Value;

use crate::Portflow;

const MOST_PICTURE_BYTES: u64 = 1_000_000;

impl PortflowAccount for Portflow {
    fn check_token(&self, token: &Token) -> TokenCheck {
        match self.get("/capabilities", token).status {
            Some(200) => TokenCheck::Accepted,
            Some(_) => TokenCheck::Refused,
            None => TokenCheck::Unreachable,
        }
    }

    fn own_name(&self, token: &Token, portfolio_id: &str) -> Option<String> {
        let body = self
            .get(&format!("/portfolios/{portfolio_id}"), token)
            .body?;
        let names = ["name", "full_name", "email"].into_iter();
        let mut names = names.filter_map(|key| body["user"][key].as_str().map(str::trim));
        names.find(|name| !name.is_empty()).map(String::from)
    }

    fn own_picture(&self, token: &Token, portfolio_id: &str) -> Option<(String, Vec<u8>)> {
        let portfolio = self.get(&format!("/portfolios/{portfolio_id}"), token);
        let body = portfolio.body?;
        let link = body["user"]["profile_picture_url"].as_str()?;
        link.starts_with("https://")
            .then(|| self.picture(link))
            .flatten()
    }

    fn ownership(&self, token: &Token, portfolio_id: &str) -> Ownership {
        let answer = self.get(&format!("/portfolios/{portfolio_id}"), token);
        match (answer.status, answer.body) {
            (None, _) => Ownership::Unreachable,
            (Some(200), Some(Value::Object(portfolio))) => {
                if portfolio
                    .get("access_type")
                    .is_some_and(|access| access == "owner")
                {
                    Ownership::Own
                } else {
                    Ownership::OfSomeoneElse
                }
            }
            _ => Ownership::NotFound,
        }
    }
}

impl Portflow {
    /// From a temporary link to a file store, so without the token.
    fn picture(&self, link: &str) -> Option<(String, Vec<u8>)> {
        let response = self.client().get(link).send().ok()?;
        if response.status().as_u16() != 200 {
            return None;
        }
        let mime = response.headers().get("content-type")?.to_str().ok()?;
        let mime = mime.split(';').next()?.trim().to_lowercase();
        let mut bytes = Vec::new();
        let mut body = response.take(MOST_PICTURE_BYTES + 1);
        body.read_to_end(&mut bytes).ok()?;
        let fits = !bytes.is_empty() && bytes.len() as u64 <= MOST_PICTURE_BYTES;
        (mime.starts_with("image/") && fits).then_some((mime, bytes))
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread::JoinHandle;
    use std::time::Duration;

    use super::*;

    /// Answers one request, and gives back what was asked.
    fn server(status: &str, body: &str) -> (Portflow, JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let portflow = Portflow::at(
            &format!("http://{}", listener.local_addr().unwrap()),
            Duration::ZERO,
        );
        let length = body.len();
        let answer = format!(
            "HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
        );
        let asked = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                let mut byte = [0];
                stream.read_exact(&mut byte).unwrap();
                request.push(byte[0]);
            }
            stream.write_all(answer.as_bytes()).unwrap();
            String::from_utf8(request).unwrap()
        });
        (portflow.unwrap(), asked)
    }

    fn token() -> Token {
        Token::new("nep.token.x")
    }

    #[test]
    fn sends_the_token_and_accepts_only_200() {
        let (portflow, asked) = server("200 OK", "{}");
        assert_eq!(portflow.check_token(&token()), TokenCheck::Accepted);
        let asked = asked.join().unwrap();
        assert!(asked.starts_with("GET /capabilities "));
        assert!(
            asked
                .to_lowercase()
                .contains("authorization: bearer nep.token.x")
        );

        let (portflow, _) = server("401 Unauthorized", "");
        assert_eq!(portflow.check_token(&token()), TokenCheck::Refused);
    }

    #[test]
    fn the_token_does_not_follow_a_redirect() {
        let elsewhere = TcpListener::bind("127.0.0.1:0").unwrap();
        elsewhere.set_nonblocking(true).unwrap();
        let status = format!(
            "302 Found\r\nLocation: http://{}/",
            elsewhere.local_addr().unwrap()
        );
        let (portflow, _) = server(&status, "");
        assert_eq!(portflow.check_token(&token()), TokenCheck::Refused);
        let visited = elsewhere.accept();
        assert_eq!(visited.unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
    }

    #[test]
    fn without_a_connection_portflow_is_unreachable() {
        let closed = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap();
        let portflow = Portflow::at(&format!("http://{closed}"), Duration::ZERO).unwrap();
        assert_eq!(portflow.check_token(&token()), TokenCheck::Unreachable);
        assert_eq!(portflow.ownership(&token(), "1"), Ownership::Unreachable);
    }

    #[test]
    fn the_real_address_is_portflow_over_https() {
        let portflow = Portflow::new().unwrap();
        assert!(format!("{}/", portflow.base_url()).starts_with("https://portfolio.drieam.app/"));
    }

    #[test]
    fn name_from_the_own_portfolio() {
        let (portflow, asked) = server(
            "200 OK",
            r#"{"user":{"name":" ","email":"a@voorbeeld.nl"}}"#,
        );
        let name = portflow.own_name(&token(), "23588");
        assert_eq!(name.as_deref(), Some("a@voorbeeld.nl"));
        assert!(asked.join().unwrap().starts_with("GET /portfolios/23588 "));
        let (portflow, _) = server("404 Not Found", "");
        assert_eq!(portflow.own_name(&token(), "23588"), None);
    }

    /// Spec 060, F3.
    #[test]
    fn downloads_a_picture_without_the_token() {
        let picture = |head: &str, body: &str| {
            let (portflow, asked) = server(&format!("{head}\r\nX: y"), body);
            let link = format!("{}/foto", portflow.base_url());
            (portflow.picture(&link), asked.join().unwrap())
        };
        let png = "200 OK\r\nContent-Type: image/png; x=y";
        let (found, asked) = picture(png, "PNG");
        assert_eq!(found, Some(("image/png".into(), b"PNG".to_vec())));
        assert!(!asked.to_lowercase().contains("authorization"));
        assert_eq!(picture("200 OK\r\nContent-Type: text/html", "x").0, None);
        assert_eq!(picture(png, "").0, None);
        assert_eq!(picture(png, &"x".repeat(1_000_001)).0, None);
        let insecure = r#"{"user":{"profile_picture_url":"http://voorbeeld.nl/a.png"}}"#;
        let (portflow, _) = server("200 OK", insecure);
        assert_eq!(portflow.own_picture(&token(), "1"), None);
    }

    #[test]
    fn whose_portfolio_it_is() {
        for (status, body, expected) in [
            ("200 OK", r#"{"access_type":"owner"}"#, Ownership::Own),
            (
                "200 OK",
                r#"{"access_type":"viewer"}"#,
                Ownership::OfSomeoneElse,
            ),
            ("404 Not Found", "", Ownership::NotFound),
        ] {
            let (portflow, _) = server(status, body);
            assert_eq!(
                portflow.ownership(&token(), "1"),
                expected,
                "{status} {body}"
            );
        }
    }
}
