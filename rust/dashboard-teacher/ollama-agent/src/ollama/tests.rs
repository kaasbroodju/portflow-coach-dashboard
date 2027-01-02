//! Translated from tests/test_ai_advice.py: `TestOllama`, `TestLaptopLimits`,
//! `TestWaitAndProgress` and `TestFitsTheModel`, as far as they are about Ollama.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::{Receiver, channel};
use std::thread::{self, sleep};

use domain::MaterialSize;

use super::*;

const LIMITS: LaptopLimits = LaptopLimits {
    threads: 3,
    material: MaterialSize::Little,
    unloads: true,
    wait_minutes: 5,
};

fn milliseconds(count: u64) -> Duration {
    Duration::from_millis(count)
}

/// An Ollama that answers once: a status, and then these lines, each after so long.
fn server(status: u16, lines: Vec<(u64, Value)>) -> (String, Receiver<(String, Value)>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (asked, questions) = channel();
    thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(&stream);
        let head = reader.by_ref().lines().map(Result::unwrap);
        let head: Vec<String> = head.take_while(|line| !line.is_empty()).collect();
        let length = head.iter().find_map(|line| {
            let line = line.to_lowercase();
            line.strip_prefix("content-length: ")?.parse().ok()
        });
        let mut body = vec![0; length.unwrap_or_default()];
        reader.read_exact(&mut body).unwrap();
        let body = serde_json::from_slice(&body).unwrap_or_default();
        let line = head[0].trim_end_matches(" HTTP/1.1").to_string();
        let _ = asked.send((line, body));
        let mut stream = &stream;
        // The client may be gone already.
        let _ = write!(stream, "HTTP/1.1 {status} X\r\nConnection: close\r\n\r\n");
        for (after, line) in lines {
            sleep(milliseconds(after));
            let _ = writeln!(stream, "{line}");
        }
    });
    (url, questions)
}

fn chat() -> Chat {
    Chat {
        model: "m".into(),
        instruction: "opdracht".into(),
        question: "vraag".into(),
        images: Vec::new(),
        conversation: Vec::new(),
        codes: Vec::new(),
        tokens: 8192,
        limits: LIMITS,
    }
}

fn word(after: u64, word: &str, is_done: bool) -> (u64, Value) {
    let line = json!({"message": {"content": word}, "done": is_done});
    (after, line)
}

#[test]
fn only_an_address_on_this_computer() {
    for url in [
        "http://127.0.0.1:11434",
        "http://localhost:11434/",
        "http://[::1]:11434",
    ] {
        assert!(is_on_this_computer(url), "{url}");
    }
    for url in [
        "",
        "http://example.org:11434",
        "https://127.0.0.1:11434",
        "http://127.0.0.1:11434/x",
        "http://127.0.0.1:11434?x",
        "ftp://localhost",
        "http://127.0.0.1@example.org",
        "http://localhost.example.org",
    ] {
        assert!(!is_on_this_computer(url), "{url}");
        assert!(Ollama.version(url).is_err(), "{url}");
        let answer = Ollama.chat(url, &chat(), &Stop::default(), &mut |_| {});
        assert!(answer.unwrap_err().message.contains("op deze laptop"));
    }
}

#[test]
fn not_running() {
    // Nothing listens there any more.
    let free = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", free.local_addr().unwrap());
    drop(free);
    let asked = Ollama.version(&url).unwrap_err();
    let chatted = Ollama.chat(&url, &chat(), &Stop::default(), &mut |_| {});
    for error in [asked, chatted.unwrap_err()] {
        assert!(error.message.contains("niet bereikbaar"), "{error:?}");
        assert!(!error.detail.is_empty());
    }
}

#[test]
fn what_is_installed() {
    let tags = json!({"models": [{"name": "gemma4:latest", "size": 7_200_000_000_u64}]});
    let (url, _) = server(200, vec![(0, tags)]);
    let models = Ollama.models(&url).unwrap();
    assert_eq!(
        (&*models[0].name, models[0].size_gb),
        ("gemma4:latest", 7.2)
    );
    assert!(has_model(&models, "gemma4"));
    assert!(!has_model(&models, "gemma4:e4b"));

    let (url, asked) = server(200, vec![(0, json!({"capabilities": ["vision"]}))]);
    assert!(Ollama.reads_images(&url, "gemma4"));
    let expected = ("POST /api/show".to_string(), json!({"model": "gemma4"}));
    assert_eq!(asked.recv().unwrap(), expected);
    let (url, _) = server(404, vec![]);
    assert!(!Ollama.reads_images(&url, "gemma4"));
}

#[test]
fn the_question_and_the_answer_word_by_word() {
    let lines = vec![
        word(0, "Hal", false),
        word(30, "lo", false),
        word(0, "", true),
    ];
    let (url, asked) = server(200, lines);
    let mut so_far = Vec::new();
    let mut chat = chat();
    chat.images = vec![b"abc".to_vec()];
    chat.codes = vec!["PL"];
    chat.conversation = vec![AiMessage {
        is_ai: true,
        text: "overzicht".into(),
    }];
    let answer = Ollama.chat(&url, &chat, &Stop::default(), &mut |text| {
        so_far.push(text.to_string());
    });
    assert_eq!(answer.as_deref(), Ok("Hallo"));
    assert_eq!(so_far, ["Hal", "Hallo", "Hallo"]);
    let (line, body) = asked.recv().unwrap();
    assert_eq!(line, "POST /api/chat");
    let messages = json!([
        {"role": "system", "content": "opdracht"},
        {"role": "user", "content": "vraag", "images": ["YWJj"]},
        {"role": "assistant", "content": "overzicht"},
    ]);
    assert_eq!(body["messages"], messages);
    let options = json!({"temperature": 0.2, "num_ctx": 8192, "num_thread": 3});
    assert_eq!(
        (&body["options"], &body["keep_alive"]),
        (&options, &json!(0))
    );
    let skill = &body["format"]["properties"]["vaardigheden"]["items"]["properties"];
    assert_eq!(skill["code"]["enum"], json!(["PL"]));
}

#[test]
fn waits_again_after_every_word() {
    let lines = vec![
        word(150, "a", false),
        word(150, "b", false),
        word(150, "", true),
    ];
    let (url, _) = server(200, lines);
    let body = chat().body();
    let mut words = 0;
    let stop = Stop::default();
    let read = |part: Value| {
        words += 1;
        Ok(part["done"] == true)
    };
    let done = stream(
        &url,
        "/api/chat",
        body.clone(),
        milliseconds(300),
        &stop,
        read,
    );
    assert!(matches!(done, Ok(true)));
    assert_eq!(words, 3);

    let (url, _) = server(200, vec![word(2000, "te laat", true)]);
    let wait = milliseconds(100);
    let silent = stream(&url, "/api/chat", body, wait, &stop, |_| Ok(false));
    let error = silent.err().unwrap().error(Duration::from_secs(900), true);
    assert!(error.message.contains("15 minuten geen teken van leven"));
}

#[test]
fn a_stop_does_not_wait_for_the_model() {
    let (url, asked) = server(200, vec![word(5000, "te laat", true)]);
    let stop = Stop::default();
    let stopper = stop.clone();
    thread::spawn(move || {
        asked.recv().unwrap();
        stopper.stop();
    });
    let started = Instant::now();
    let error = Ollama.chat(&url, &chat(), &stop, &mut |_| {}).unwrap_err();
    assert_eq!(error.message, "Gestopt.");
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn what_ollama_says_when_it_fails() {
    let why = "request (20950 tokens) exceeds the available context size (16384 tokens), try \
               increasing it";
    let (url, _) = server(400, vec![(0, json!({"error": why}))]);
    let error = Ollama
        .chat(&url, &chat(), &Stop::default(), &mut |_| {})
        .unwrap_err();
    assert_eq!(error.detail, "HTTP 400 op /api/chat");
    assert_eq!(error.too_large(), Some((20950, 16384)));
    assert_eq!(OllamaError::new("Iets anders").too_large(), None);

    let (url, _) = server(200, vec![(0, json!({"error": "geen geheugen"}))]);
    let error = Ollama
        .chat(&url, &chat(), &Stop::default(), &mut |_| {})
        .unwrap_err();
    assert_eq!(error.message, "Het model gaf een fout: geen geheugen");

    let (url, _) = server(200, vec![word(0, "half", false)]);
    let error = Ollama
        .chat(&url, &chat(), &Stop::default(), &mut |_| {})
        .unwrap_err();
    assert!(error.message.contains("viel weg"));
}

#[test]
fn downloads_a_model() {
    let part = json!({"status": "pulling", "total": 100, "completed": 40});
    let lines = vec![(0, part), (0, json!({"status": "success"}))];
    let (url, _) = server(200, lines);
    let mut seen = Vec::new();
    let pulled = Ollama.pull(&url, "m", &mut |progress| seen.push(progress));
    assert_eq!(pulled, Ok(()));
    assert_eq!((seen[0].done, seen[0].total), (40, 100));

    let (url, _) = server(200, vec![(0, json!({"error": "bestaat niet"}))]);
    let error = Ollama.pull(&url, "m", &mut |_| {}).unwrap_err();
    assert_eq!(error.message, "Downloaden is niet gelukt: bestaat niet");
}

#[test]
fn the_texts_in_an_answer() {
    let answer = r#"{"vaardigheden": [{"code": "PL", "tekst": "Plant."}, {"code": "BD"}]}"#;
    let texts = texts_per_skill(answer).unwrap();
    assert_eq!(texts, [("PL".to_string(), "Plant.".to_string())]);
    assert_eq!(texts_per_skill("{}"), Ok(vec![]));
    let error = texts_per_skill("{\"geheim").unwrap_err();
    assert_eq!(error.detail, "antwoord van 8 tekens was geen geldige JSON");
}

fn function_chat() -> FunctionChat {
    FunctionChat {
        model: "m".into(),
        messages: vec![json!({"role": "user", "content": "hoi"})],
        functions: vec![json!({"type": "function"})],
        format: None,
        tokens: 4096,
        limits: LIMITS,
    }
}

#[test]
fn the_functions_go_along_and_the_calls_come_back() {
    let call = json!({"function": {"name": "zoek_notities", "arguments": {"over": "Horizon"}}});
    let lines = vec![
        word(0, "Even ", false),
        (
            0,
            json!({"message": {"content": "zoeken", "tool_calls": [call]}, "done": false}),
        ),
        word(0, "", true),
    ];
    let (url, asked) = server(200, lines);
    let chat = function_chat();
    let message = Ollama.chat_with_functions(&url, &chat, &Stop::default(), &mut |_| {});
    let expected = json!({"role": "assistant", "content": "Even zoeken", "tool_calls": [call]});
    assert_eq!(message, Ok(expected));
    let (_, body) = asked.recv().unwrap();
    assert_eq!(body["tools"], json!(chat.functions));
    assert_eq!(body["messages"], json!(chat.messages));
    assert_eq!(body["options"]["num_ctx"], 4096);
    assert!(body["format"].is_null());

    let (url, asked) = server(200, vec![word(0, "{}", true)]);
    let chat = FunctionChat {
        functions: Vec::new(),
        format: Some(json!({"type": "object"})),
        ..chat
    };
    let message = Ollama.chat_with_functions(&url, &chat, &Stop::default(), &mut |_| {});
    assert_eq!(message, Ok(json!({"role": "assistant", "content": "{}"})));
    let (_, body) = asked.recv().unwrap();
    assert!(body["tools"].is_null());
    assert_eq!(body["format"], json!({"type": "object"}));

    let far = "http://voorbeeld.nl:11434";
    let message = Ollama.chat_with_functions(far, &chat, &Stop::default(), &mut |_| {});
    assert!(message.unwrap_err().message.contains("op deze laptop"));
}

#[test]
fn a_second_question_waits_and_can_be_stopped() {
    let (slow, _asked) = server(
        200,
        vec![(600, json!({"message": {"content": "ja"}, "done": true}))],
    );
    let first = thread::spawn(move || Ollama.chat(&slow, &chat(), &Stop::default(), &mut |_| {}));
    while !Ollama.is_busy() {
        sleep(milliseconds(5));
    }
    let stop = Stop::default();
    stop.stop();
    // Nothing listens at this address: it does not even try.
    let second = Ollama.chat("http://127.0.0.1:9", &chat(), &stop, &mut |_| {});
    assert_eq!(second, Err(OllamaError::stopped()));
    assert_eq!(first.join().unwrap(), Ok("ja".into()));
}

#[test]
fn a_vector_for_each_text() {
    let answer = json!({"embeddings": [[1, 0.5], [0, 2]]});
    let (url, asked) = server(200, vec![(0, answer)]);
    let texts = ["een".to_string(), "twee".to_string()];
    let vectors = Ollama.embed(&url, "bge-m3", &texts, 3, &Stop::default());
    assert_eq!(vectors.unwrap(), [[1., 0.5], [0., 2.]]);
    let (line, body) = asked.recv().unwrap();
    assert_eq!(line, "POST /api/embed");
    let options = json!({"num_thread": 3});
    let expected = json!({"model": "bge-m3", "input": texts, "truncate": true, "options": options});
    assert_eq!(body, expected);
}

#[test]
fn a_vector_too_few_is_an_error() {
    let (url, _asked) = server(200, vec![(0, json!({"embeddings": [[1]]}))]);
    let texts = ["een".to_string(), "twee".to_string()];
    let problem = Ollama.embed(&url, "m", &texts, 1, &Stop::default());
    let problem = problem.unwrap_err().message;
    assert_eq!(problem, "Het embeddingmodel gaf een onverwacht antwoord.");
}
