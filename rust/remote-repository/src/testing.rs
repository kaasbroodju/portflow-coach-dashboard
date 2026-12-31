//! A fake Portflow on this computer.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use domain::Token;
use serde_json::Value;

use crate::Portflow;

pub fn token() -> Token {
    Token::new("nep.token.x")
}

/// Gives these answers one after the other, and tells what was asked.
pub fn server(answers: Vec<(u16, Value)>) -> (Portflow, Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let (asked, questions) = channel();
    std::thread::spawn(move || {
        for (status, body) in answers {
            let (stream, _) = listener.accept().unwrap();
            let mut lines = BufReader::new(&stream).lines().map(Result::unwrap);
            let question = lines.next().unwrap();
            let path = question.split(' ').nth(1).unwrap().to_string();
            asked.send(path).unwrap();
            lines
                .by_ref()
                .take_while(|line| !line.is_empty())
                .for_each(drop);
            let (body, mut stream) = (body.to_string(), &stream);
            let head = format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\n", body.len());
            write!(stream, "{head}Connection: close\r\n\r\n{body}").unwrap();
        }
    });
    (Portflow::at(&address, Duration::ZERO).unwrap(), questions)
}
