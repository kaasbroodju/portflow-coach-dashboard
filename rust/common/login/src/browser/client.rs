//! Commands and events over a web socket. The Chrome DevTools Protocol and WebDriver BiDi are the
//! same here: a command has an id, its answer has that id, and an event has none.

use std::collections::VecDeque;
use std::io::ErrorKind;
use std::net::{Ipv4Addr, TcpStream};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tungstenite::{Message, WebSocket};

/// How long one look for a message takes, so an attempt can be stopped in between.
const RECEIVE_TIMEOUT: Duration = Duration::from_millis(200);
const ANSWER_TIMEOUT: Duration = Duration::from_secs(15);

/// The browser is gone.
#[derive(Debug, PartialEq, Eq)]
pub struct Closed;

pub trait Socket: Send {
    fn send(&mut self, text: String) -> Result<(), Closed>;
    /// None when there is no message yet.
    fn receive(&mut self) -> Result<Option<String>, Closed>;
}

pub struct BrowserSocket(WebSocket<TcpStream>);

impl BrowserSocket {
    pub fn connect(port: u16, path: &str) -> Option<Self> {
        let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).ok()?;
        stream.set_read_timeout(Some(ANSWER_TIMEOUT)).ok()?;
        let url = format!("ws://127.0.0.1:{port}{path}");
        let (socket, _) = tungstenite::client(url, stream).ok()?;
        socket
            .get_ref()
            .set_read_timeout(Some(RECEIVE_TIMEOUT))
            .ok()?;
        Some(Self(socket))
    }
}

impl Socket for BrowserSocket {
    fn send(&mut self, text: String) -> Result<(), Closed> {
        self.0.send(Message::text(text)).map_err(|_| Closed)
    }

    fn receive(&mut self) -> Result<Option<String>, Closed> {
        match self.0.read() {
            Ok(Message::Text(text)) => Ok(Some(text.as_str().into())),
            Ok(Message::Close(_)) => Err(Closed),
            Ok(_) => Ok(None),
            Err(tungstenite::Error::Io(error))
                if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
            {
                Ok(None)
            }
            Err(_) => Err(Closed),
        }
    }
}

pub struct Client<S> {
    socket: S,
    last_id: u64,
    events: VecDeque<Value>,
}

impl<S: Socket> Client<S> {
    pub fn new(socket: S) -> Self {
        Self {
            socket,
            last_id: 0,
            events: VecDeque::new(),
        }
    }

    /// Sends a command without waiting for the answer. `session` is the page or frame, for Chrome.
    pub fn post(
        &mut self,
        method: &str,
        params: Value,
        session: Option<&str>,
    ) -> Result<u64, Closed> {
        self.last_id += 1;
        let mut message = json!({"id": self.last_id, "method": method, "params": params});
        if let Some(session) = session {
            message["sessionId"] = session.into();
        }
        self.socket.send(message.to_string())?;
        Ok(self.last_id)
    }

    /// Sends a command and waits. None when the browser refuses it or does not answer.
    pub fn command(
        &mut self,
        method: &str,
        params: Value,
        session: Option<&str>,
    ) -> Result<Option<Value>, Closed> {
        let id = self.post(method, params, session)?;
        let deadline = Instant::now() + ANSWER_TIMEOUT;
        while Instant::now() < deadline {
            let Some(mut message) = self.receive()? else {
                continue;
            };
            if message["id"] == id {
                let refused = message.get("error").is_some();
                return Ok((!refused).then(|| message["result"].take()));
            }
            self.keep_event(message);
        }
        Ok(None)
    }

    /// The next event, or None when there is none yet.
    pub fn next_event(&mut self) -> Result<Option<Value>, Closed> {
        if self.events.is_empty()
            && let Some(message) = self.receive()?
        {
            self.keep_event(message);
        }
        Ok(self.events.pop_front())
    }

    fn keep_event(&mut self, message: Value) {
        if message.get("id").is_none() && message.get("method").is_some() {
            self.events.push_back(message);
        }
    }

    fn receive(&mut self) -> Result<Option<Value>, Closed> {
        let text = self.socket.receive()?;
        Ok(text.and_then(|text| serde_json::from_str(&text).ok()))
    }
}
