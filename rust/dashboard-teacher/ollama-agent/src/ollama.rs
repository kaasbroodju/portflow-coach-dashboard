//! Talks to Ollama, and only on this computer: nothing about students leaves it (spec 040, F11).

#[cfg(test)]
mod tests;

use std::error::Error;
use std::pin::pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};
use std::thread::sleep;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use domain::{AiMessage, LaptopLimits};
use reqwest::redirect::Policy;
use reqwest::{Client, Response, Url};
use serde_json::{Value, json};
use tokio::runtime::{Builder, Runtime};

/// For a short question.
const WAIT: Duration = Duration::from_secs(5);
/// Ollama can be silent for long while it puts a downloaded model together.
const PULL_WAIT: Duration = Duration::from_secs(600);
/// The model may have to come from the disk first.
const EMBED_WAIT: Duration = Duration::from_secs(600);
/// How soon it notices that the user stopped.
const TICK: Duration = Duration::from_millis(200);

/// The user stopped it.
#[derive(Clone, Debug, Default)]
pub struct Stop(Arc<AtomicBool>);

impl Stop {
    pub fn stop(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_stopped(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OllamaError {
    /// For the user.
    pub message: String,
    /// For the log: what the system said.
    pub detail: String,
}

impl OllamaError {
    pub fn new(message: impl Into<String>) -> Self {
        Self::with(message, "")
    }

    fn with(message: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            detail: detail.into(),
        }
    }

    pub(crate) fn stopped() -> Self {
        Self::new("Gestopt.")
    }

    /// How many tokens were asked, and for how many there is room, when that was the problem.
    pub(crate) fn too_large(&self) -> Option<(usize, usize)> {
        // "request (20950 tokens) exceeds the available context size (16384 tokens)"
        let (_, asked) = self.message.split_once("request (")?;
        let (asked, room) = asked.split_once(" tokens) exceeds the available context size (")?;
        let (room, _) = room.split_once(" tokens)")?;
        Some((asked.parse().ok()?, room.parse().ok()?))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct InstalledModel {
    pub name: String,
    pub size_gb: f64,
}

/// "gemma4" is "gemma4:latest".
pub fn has_model(installed: &[InstalledModel], name: &str) -> bool {
    let latest = format!("{name}:latest");
    let mut installed = installed.iter();
    installed.any(|model| model.name == name || (!name.contains(':') && model.name == latest))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PullProgress {
    pub status: String,
    /// In bytes.
    pub done: u64,
    pub total: u64,
}

/// Everything that goes to a model at once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chat {
    pub model: String,
    pub instruction: String,
    pub question: String,
    pub images: Vec<Vec<u8>>,
    /// What was said after the question.
    pub conversation: Vec<AiMessage>,
    /// The codes of the skills, when the answer has to be a text for each.
    pub codes: Vec<&'static str>,
    pub tokens: usize,
    pub limits: LaptopLimits,
}

impl Chat {
    fn body(&self) -> Value {
        let mut first = json!({"role": "user", "content": self.question});
        if !self.images.is_empty() {
            let images = self.images.iter();
            first["images"] = images.map(|image| BASE64_STANDARD.encode(image)).collect();
        }
        let system = json!({"role": "system", "content": self.instruction});
        let later = self.conversation.iter().map(|message| {
            let role = if message.is_ai { "assistant" } else { "user" };
            json!({"role": role, "content": message.text})
        });
        let messages: Value = [system, first].into_iter().chain(later).collect();
        let mut body = chat_body(&self.model, messages, self.tokens, self.limits);
        if !self.codes.is_empty() {
            body["format"] = answer_format(&self.codes);
        }
        body
    }
}

/// One turn of a conversation in which the model may call functions (spec 088).
#[derive(Clone, Debug, PartialEq)]
pub struct FunctionChat {
    pub model: String,
    /// As Ollama has them.
    pub messages: Vec<Value>,
    pub functions: Vec<Value>,
    /// The form of the answer, when it has to be JSON.
    pub format: Option<Value>,
    pub tokens: usize,
    pub limits: LaptopLimits,
}

impl FunctionChat {
    fn body(&self) -> Value {
        let messages = self.messages.clone().into();
        let mut body = chat_body(&self.model, messages, self.tokens, self.limits);
        if !self.functions.is_empty() {
            body["tools"] = self.functions.clone().into();
        }
        if let Some(format) = &self.format {
            body["format"] = format.clone();
        }
        body
    }
}

fn chat_body(model: &str, messages: Value, tokens: usize, limits: LaptopLimits) -> Value {
    let mut body = json!({
        "model": model,
        "stream": true,
        "think": false,
        "messages": messages,
        "options": {
            "temperature": 0.2,
            "num_ctx": tokens,
            "num_thread": limits.threads,
        },
    });
    if limits.unloads {
        body["keep_alive"] = 0.into();
    }
    body
}

fn answer_format(codes: &[&str]) -> Value {
    json!({
        "type": "object",
        "required": ["vaardigheden"],
        "additionalProperties": false,
        "properties": {"vaardigheden": {
            "type": "array",
            "items": {
                "type": "object",
                "required": ["code", "tekst"],
                "additionalProperties": false,
                "properties": {
                    "code": {"type": "string", "enum": codes},
                    "tekst": {"type": "string"},
                },
            },
        }},
    })
}

/// Every address has to be on this computer.
pub trait LanguageModels: Send + Sync {
    fn version(&self, url: &str) -> Result<String, OllamaError>;
    fn models(&self, url: &str) -> Result<Vec<InstalledModel>, OllamaError>;
    fn reads_images(&self, url: &str, model: &str) -> bool;
    fn pull(
        &self,
        url: &str,
        model: &str,
        progress: &mut dyn FnMut(PullProgress),
    ) -> Result<(), OllamaError>;
    /// `wrote` gets the answer so far. A stop closes the connection, so that the model stops too.
    fn chat(
        &self,
        url: &str,
        chat: &Chat,
        stop: &Stop,
        wrote: &mut dyn FnMut(&str),
    ) -> Result<String, OllamaError>;
    /// The message of the model, with "content" and maybe "tool_calls".
    fn chat_with_functions(
        &self,
        url: &str,
        chat: &FunctionChat,
        stop: &Stop,
        wrote: &mut dyn FnMut(&str),
    ) -> Result<Value, OllamaError>;
    /// A vector for each text, from a model that only does that.
    fn embed(
        &self,
        url: &str,
        model: &str,
        texts: &[String],
        threads: usize,
        stop: &Stop,
    ) -> Result<Vec<Vec<f32>>, OllamaError>;
    /// Whether the model is answering something already. The next question waits for it.
    fn is_busy(&self) -> bool;
}

pub fn is_on_this_computer(url: &str) -> bool {
    let Ok(url) = Url::parse(url) else {
        return false;
    };
    url.scheme() == "http"
        && matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))
        && url.path() == "/"
        && url.query().is_none()
        && url.username().is_empty()
        && url.password().is_none()
}

pub struct Ollama;

impl LanguageModels for Ollama {
    fn version(&self, url: &str) -> Result<String, OllamaError> {
        let answer = ask(url, "/api/version", None)?;
        let version = answer["version"].as_str().filter(|text| !text.is_empty());
        Ok(version.unwrap_or("onbekend").into())
    }

    fn models(&self, url: &str) -> Result<Vec<InstalledModel>, OllamaError> {
        let answer = ask(url, "/api/tags", None)?;
        let models = answer["models"].as_array().into_iter().flatten();
        let models = models.filter_map(|model| {
            Some(InstalledModel {
                name: model["name"]
                    .as_str()
                    .filter(|name| !name.is_empty())?
                    .into(),
                size_gb: model["size"].as_f64().unwrap_or_default() / 1e9,
            })
        });
        Ok(models.collect())
    }

    fn reads_images(&self, url: &str, model: &str) -> bool {
        let Ok(answer) = ask(url, "/api/show", Some(json!({"model": model}))) else {
            return false;
        };
        let mut can = answer["capabilities"].as_array().into_iter().flatten();
        can.any(|can| can == "vision")
    }

    fn pull(
        &self,
        url: &str,
        model: &str,
        progress: &mut dyn FnMut(PullProgress),
    ) -> Result<(), OllamaError> {
        let body = json!({"model": model, "stream": true});
        let mut now = PullProgress::default();
        let lines = stream(
            url,
            "/api/pull",
            body,
            PULL_WAIT,
            &Stop::default(),
            |part| {
                if let Some(error) = part["error"].as_str() {
                    let message = format!("Downloaden is niet gelukt: {error}");
                    return Err(OllamaError::new(message));
                }
                now.status = part["status"].as_str().unwrap_or_default().into();
                if let Some(total) = part["total"].as_u64() {
                    now.total = total;
                    now.done = part["completed"].as_u64().unwrap_or_default();
                }
                progress(now.clone());
                Ok(now.status == "success")
            },
        );
        match lines {
            Ok(true) => Ok(()),
            Ok(false) => Err(connection_lost("de stroom stopte zonder klaar-melding")),
            Err(problem) => Err(problem.error(PULL_WAIT, true)),
        }
    }

    fn chat(
        &self,
        url: &str,
        chat: &Chat,
        stop: &Stop,
        wrote: &mut dyn FnMut(&str),
    ) -> Result<String, OllamaError> {
        let (answer, _) = answered(url, chat.body(), chat.limits.wait(), stop, wrote)?;
        Ok(answer)
    }

    fn chat_with_functions(
        &self,
        url: &str,
        chat: &FunctionChat,
        stop: &Stop,
        wrote: &mut dyn FnMut(&str),
    ) -> Result<Value, OllamaError> {
        let (answer, calls) = answered(url, chat.body(), chat.limits.wait(), stop, wrote)?;
        let mut message = json!({"role": "assistant", "content": answer});
        if !calls.is_empty() {
            message["tool_calls"] = calls.into();
        }
        Ok(message)
    }

    fn embed(
        &self,
        url: &str,
        model: &str,
        texts: &[String],
        threads: usize,
        stop: &Stop,
    ) -> Result<Vec<Vec<f32>>, OllamaError> {
        let body = json!({
            "model": model,
            "input": texts,
            "truncate": true,
            "options": {"num_thread": threads},
        });
        let _turn = my_turn(stop)?;
        let mut vectors = Vec::new();
        // The answer is one line.
        let is_done = stream(url, "/api/embed", body, EMBED_WAIT, stop, |part| {
            let found = part["embeddings"].as_array().into_iter().flatten();
            vectors = found.map(vector).collect();
            Ok(true)
        });
        match is_done {
            Ok(_) if vectors.len() == texts.len() && vectors.iter().all(|one| !one.is_empty()) => {
                Ok(vectors)
            }
            Ok(_) => Err(OllamaError::new(
                "Het embeddingmodel gaf een onverwacht antwoord.",
            )),
            Err(problem) => Err(problem.error(EMBED_WAIT, true)),
        }
    }

    fn is_busy(&self) -> bool {
        matches!(ONE_AT_A_TIME.try_lock(), Err(TryLockError::WouldBlock))
    }
}

fn vector(value: &Value) -> Vec<f32> {
    let parts = value.as_array().into_iter().flatten();
    parts
        .filter_map(|part| Some(part.as_f64()? as f32))
        .collect()
}

/// Two answers at once do not fit in the memory of a laptop.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn my_turn(stop: &Stop) -> Result<MutexGuard<'static, ()>, OllamaError> {
    loop {
        match ONE_AT_A_TIME.try_lock() {
            Ok(turn) => return Ok(turn),
            Err(TryLockError::Poisoned(turn)) => return Ok(turn.into_inner()),
            Err(TryLockError::WouldBlock) if stop.is_stopped() => {
                return Err(OllamaError::stopped());
            }
            Err(TryLockError::WouldBlock) => sleep(TICK),
        }
    }
}

/// The whole answer, and the functions that the model wants to call.
fn answered(
    url: &str,
    body: Value,
    wait: Duration,
    stop: &Stop,
    wrote: &mut dyn FnMut(&str),
) -> Result<(String, Vec<Value>), OllamaError> {
    let _turn = my_turn(stop)?;
    let (mut answer, mut calls) = (String::new(), Vec::new());
    let is_done = stream(url, "/api/chat", body, wait, stop, |part| {
        if let Some(error) = part["error"].as_str() {
            return Err(OllamaError::new(format!("Het model gaf een fout: {error}")));
        }
        let message = &part["message"];
        answer += message["content"].as_str().unwrap_or_default();
        calls.extend(
            message["tool_calls"]
                .as_array()
                .into_iter()
                .flatten()
                .cloned(),
        );
        // While the model still reads there is nothing to tell.
        if !answer.is_empty() {
            wrote(&answer);
        }
        Ok(part["done"] == true)
    });
    match is_done {
        Ok(true) => Ok((answer.trim().into(), calls)),
        Ok(false) => Err(connection_lost("de stroom stopte zonder klaar-melding")),
        Err(problem) => Err(problem.error(wait, answer.is_empty())),
    }
}

/// The text per skill of an answer in the form of `answer_format`.
pub(crate) fn texts_per_skill(answer: &str) -> Result<Vec<(String, String)>, OllamaError> {
    let json: Value = serde_json::from_str(answer).map_err(|_| {
        // The size, but not what is in it.
        let letters = answer.chars().count();
        OllamaError::with(
            "Het model gaf geen geldig antwoord. Probeer het opnieuw.",
            format!("antwoord van {letters} tekens was geen geldige JSON"),
        )
    })?;
    let skills = json["vaardigheden"].as_array().into_iter().flatten();
    let texts = skills.filter_map(|skill| {
        Some((
            skill["code"].as_str()?.into(),
            skill["tekst"].as_str()?.into(),
        ))
    });
    Ok(texts.collect())
}

/// Why there is no (whole) answer.
enum Problem {
    Told(OllamaError),
    Stopped,
    Silent,
    Lost(reqwest::Error),
}

impl Problem {
    fn error(self, wait: Duration, is_first: bool) -> OllamaError {
        match self {
            Self::Told(error) => error,
            Self::Stopped => OllamaError::stopped(),
            Self::Silent => {
                let minutes = (wait.as_secs() + 30) / 60;
                let unit = if minutes <= 1 { "minuut" } else { "minuten" };
                OllamaError::with(
                    format!(
                        "Het model gaf {} {unit} geen teken van leven. Kies een lichter model, \
                         minder materiaal (Instellingen), of wacht langer.",
                        minutes.max(1)
                    ),
                    format!("timed out na {} s", wait.as_secs()),
                )
            }
            Self::Lost(error) if is_first && error.is_connect() => not_running(reason(&error)),
            Self::Lost(error) => connection_lost(&reason(&error)),
        }
    }
}

fn not_running(detail: String) -> OllamaError {
    OllamaError::with("Ollama is niet bereikbaar. Is Ollama gestart?", detail)
}

fn connection_lost(detail: &str) -> OllamaError {
    OllamaError::with(
        "De verbinding met Ollama viel weg. Probeer het opnieuw.",
        detail,
    )
}

/// The first cause: "Connection refused (os error 111)"
fn reason(error: &reqwest::Error) -> String {
    let mut cause: &dyn Error = error;
    while let Some(earlier) = cause.source() {
        cause = earlier;
    }
    cause.to_string()
}

/// An address on this computer, with a client that goes nowhere else.
fn client(url: &str, path: &str) -> Result<(Client, String), OllamaError> {
    if !is_on_this_computer(url) {
        return Err(OllamaError::new(
            "Het adres van Ollama moet op deze laptop zijn (bijvoorbeeld http://127.0.0.1:11434).",
        ));
    }
    let client = Client::builder()
        .redirect(Policy::none())
        .no_proxy()
        .build();
    let client = client.map_err(|error| unexpected(&error))?;
    Ok((client, format!("{}{path}", url.trim_end_matches('/'))))
}

fn unexpected(error: &dyn Error) -> OllamaError {
    OllamaError::with(
        "Het dashboard kan geen verbinding maken.",
        error.to_string(),
    )
}

fn runtime() -> Result<Runtime, OllamaError> {
    let runtime = Builder::new_current_thread().enable_all().build();
    runtime.map_err(|error| unexpected(&error))
}

/// A short question with one answer.
fn ask(url: &str, path: &str, body: Option<Value>) -> Result<Value, OllamaError> {
    let (client, url) = client(url, path)?;
    let request = match body {
        Some(body) => posted(&client, &url, &body),
        None => client.get(url),
    };
    let answered = runtime()?.block_on(async {
        let response = request.timeout(WAIT).send().await?;
        Ok((response.status().as_u16(), response.text().await?))
    });
    let (status, answer) = answered.map_err(|error: reqwest::Error| {
        not_running(if error.is_timeout() {
            format!("timed out na {} s", WAIT.as_secs())
        } else {
            reason(&error)
        })
    })?;
    if status != 200 {
        return Err(refused(status, &answer, path));
    }
    serde_json::from_str(&answer)
        .map_err(|_| OllamaError::new("Ollama gaf een onverwacht antwoord."))
}

fn posted(client: &Client, url: &str, body: &Value) -> reqwest::RequestBuilder {
    let request = client.post(url).header("Content-Type", "application/json");
    request.body(body.to_string())
}

fn refused(status: u16, answer: &str, path: &str) -> OllamaError {
    let answer: Value = serde_json::from_str(answer).unwrap_or_default();
    let why = answer["error"].as_str();
    let why = why.map_or(String::new(), |why| format!(": {why}"));
    OllamaError::with(
        format!("Ollama gaf een fout ({status}){why}."),
        format!("HTTP {status} op {path}"),
    )
}

/// Gives every line to `read`, until that says that it was the last one. False when Ollama stopped
/// before that.
fn stream(
    url: &str,
    path: &str,
    body: Value,
    wait: Duration,
    stop: &Stop,
    mut read: impl FnMut(Value) -> Result<bool, OllamaError>,
) -> Result<bool, Problem> {
    let (client, url) = client(url, path).map_err(Problem::Told)?;
    let runtime = runtime().map_err(Problem::Told)?;
    runtime.block_on(async {
        let request = posted(&client, &url, &body);
        let mut response: Response = within(request.send(), wait, stop).await?;
        let status = response.status().as_u16();
        if status != 200 {
            let answer = within(response.text(), WAIT, stop).await?;
            return Err(Problem::Told(refused(status, &answer, path)));
        }
        let mut line = Vec::new();
        while let Some(chunk) = within(response.chunk(), wait, stop).await? {
            for byte in chunk {
                if byte != b'\n' {
                    line.push(byte);
                    continue;
                }
                let part = serde_json::from_slice(&line);
                line.clear();
                if let Ok(part) = part
                    && read(part).map_err(Problem::Told)?
                {
                    return Ok(true);
                }
            }
        }
        match serde_json::from_slice(&line) {
            Ok(part) => read(part).map_err(Problem::Told),
            Err(_) => Ok(false),
        }
    })
}

/// The waiting starts again with each part. Whether the user stopped is looked at in between.
async fn within<T>(
    asked: impl Future<Output = reqwest::Result<T>>,
    wait: Duration,
    stop: &Stop,
) -> Result<T, Problem> {
    let mut asked = pin!(asked);
    let until = Instant::now() + wait;
    loop {
        if stop.is_stopped() {
            return Err(Problem::Stopped);
        }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(Problem::Silent);
        }
        if let Ok(answer) = tokio::time::timeout(TICK.min(left), asked.as_mut()).await {
            return answer.map_err(Problem::Lost);
        }
    }
}
