//! A fake Portflow on this computer.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use domain::Token;
use serde_json::Value;

use crate::Portflow;

pub fn token() -> Token {
    Token::new("nep.token.x")
}

/// What was asked: "PUT /portfolios/1", with the JSON that went with it.
pub struct Question {
    pub line: String,
    pub body: Value,
}

/// Gives these answers one after the other, and tells the paths that were asked.
pub fn server(answers: Vec<(u16, Value)>) -> (Portflow, Receiver<String>) {
    let (portflow, questions) = conversation(answers);
    let (asked, paths) = channel();
    std::thread::spawn(move || {
        for question in questions {
            let (_, path) = question.line.split_once(' ').unwrap();
            // The test may not want to know.
            let _ = asked.send(path.to_string());
        }
    });
    (portflow, paths)
}

/// Gives these answers one after the other, and tells what was asked.
pub fn conversation(answers: Vec<(u16, Value)>) -> (Portflow, Receiver<Question>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let (asked, questions) = channel();
    std::thread::spawn(move || {
        for (status, body) in answers {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(&stream);
            let head = reader.by_ref().lines().map(Result::unwrap);
            let head: Vec<String> = head.take_while(|line| !line.is_empty()).collect();
            let length = head.iter().find_map(|line| {
                let (name, value) = line.split_once(": ")?;
                let is_length = name.eq_ignore_ascii_case("content-length");
                is_length.then(|| value.parse().unwrap())
            });
            let mut sent = vec![0; length.unwrap_or_default()];
            reader.read_exact(&mut sent).unwrap();
            let line = head[0].trim_end_matches(" HTTP/1.1").to_string();
            let sent = serde_json::from_slice(&sent).unwrap_or_default();
            let _ = asked.send(Question { line, body: sent });
            let (body, mut stream) = (body.to_string(), &stream);
            let head = format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\n", body.len());
            write!(stream, "{head}Connection: close\r\n\r\n{body}").unwrap();
        }
    });
    (Portflow::at(&address, Duration::ZERO).unwrap(), questions)
}
