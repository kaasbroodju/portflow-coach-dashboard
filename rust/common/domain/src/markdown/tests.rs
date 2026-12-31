//! Translated from tests/test_markdown_text.py.

use super::*;

/// As HTML would show it: "<h>…</h>", "• …", "**…**", "*…*", "`…`".
fn shown(text: &str) -> Vec<String> {
    let span = |span: &Span| match (span.is_bold, span.is_italic, span.is_code) {
        (true, ..) => format!("<b>{}</b>", span.text),
        (_, true, _) => format!("<i>{}</i>", span.text),
        (.., true) => format!("<code>{}</code>", span.text),
        _ => span.text.clone(),
    };
    let block = |block: &TextBlock| {
        let text: String = block.spans.iter().map(span).collect();
        match &block.marker {
            _ if block.is_rule => "---".into(),
            _ if block.is_heading => format!("<h>{text}</h>"),
            Some(marker) => format!("{marker} {text}"),
            None => text,
        }
    };
    markdown(text).iter().map(block).collect()
}

#[test]
fn bold_italic_and_code() {
    assert_eq!(
        shown("Dit is **sterk** en *mooi* met `git push`."),
        ["Dit is <b>sterk</b> en <i>mooi</i> met <code>git push</code>."]
    );
}

#[test]
fn headings_lists_and_a_rule() {
    let text = "## Onderbouwing\n- eerste punt\n* tweede punt\n• derde punt\n\n\
                1. stap een\n2) stap twee\n\n---\nKlaar.";
    assert_eq!(
        shown(text),
        [
            "<h>Onderbouwing</h>",
            "• eerste punt",
            "• tweede punt",
            "• derde punt",
            "1. stap een",
            "2. stap twee",
            "---",
            "Klaar."
        ]
    );
    assert_eq!(shown("1. een\n- los"), ["1. een", "• los"]);
    assert_eq!(
        shown("- een\n  gaat door\nnieuw"),
        ["• een gaat door", "nieuw"]
    );
}

#[test]
fn paragraphs_and_line_breaks() {
    let text = "Regel een\r\nregel twee\r\n\r\nNieuwe alinea";
    assert_eq!(shown(text), ["Regel een\nregel twee", "Nieuwe alinea"]);
    assert!(shown("").is_empty());
}

#[test]
fn html_and_links_stay_text() {
    let text = "<script>alert(1)</script> <b>x</b> [klik](javascript:alert(1))";
    assert_eq!(shown(text), [text]);
    assert!(
        markdown(text)[0]
            .spans
            .iter()
            .all(|span| span.link.is_none())
    );
}

#[test]
fn nothing_changes_in_code() {
    assert_eq!(
        shown("`**niet vet** <i>`"),
        ["<code>**niet vet** <i></code>"]
    );
    assert_eq!(
        shown("Zo:\n```\nif x:\n    - y\n```\nKlaar"),
        ["Zo:", "<code>if x:\n    - y</code>", "Klaar"]
    );
}

#[test]
fn what_is_not_known_stays_readable() {
    for text in [
        "3 * 4 = 12",
        "a*b*c",
        "** los **",
        "#geen kop",
        "> citaat",
        "| Vaardigheid | Niveau |\n|---|---|\n| PL | 2 |",
        "`",
        "``",
        "****",
    ] {
        assert_eq!(
            shown(text),
            [if text == "****" { "---" } else { text }],
            "{text}"
        );
    }
}
