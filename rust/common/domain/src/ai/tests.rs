//! Translated from tests/test_ai_log.py: `test_shown_copied_and_cleared`.

use super::*;

#[test]
fn the_log_as_text() {
    let line = LoggedLine {
        at: "2026-10-09T12:05:33.5Z".into(),
        topic: "Ollama".into(),
        is_ok: false,
        text: "Vraag naar de versie".into(),
        detail: "Connection refused".into(),
        times: 3,
    };
    let zone = TimeZone::UTC;
    assert_eq!(line.time(&zone), "9-10 12:05:33");
    let about = ["Portflow coach dashboard 1".to_string()];
    assert_eq!(
        log_text(&about, &[line], &zone),
        "Portflow coach dashboard 1\n\n9-10 12:05:33  Ollama       FOUT Vraag naar de versie \
         [Connection refused] (3×)"
    );
    assert!(log_text(&about, &[], &zone).ends_with("(nog niets vastgelegd)"));
}
