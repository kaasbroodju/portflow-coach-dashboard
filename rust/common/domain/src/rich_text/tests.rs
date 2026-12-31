//! Translated from the parts about texts in tests/test_evaluation_panel.py, test_general_texts.py
//! and test_evidence.py.

use super::*;

/// The blocks as text, with the look of the parts: **bold**, _italic_ and [link](address).
fn shown(html: &str) -> Vec<String> {
    let block = |block: &TextBlock| {
        let mut shown = "  ".repeat(block.depth.saturating_sub(1));
        if block.is_heading {
            shown += "# ";
        }
        if block.is_quote {
            shown += "> ";
        }
        if let Some(marker) = &block.marker {
            shown += &format!("{marker} ");
        }
        for span in &block.spans {
            let mut text = match span.evidence {
                Some(id) => format!("[{} {id}]", span.text),
                None => span.text.clone(),
            };
            if span.is_bold {
                text = format!("**{text}**");
            }
            if span.is_italic {
                text = format!("_{text}_");
            }
            if let Some(link) = &span.link {
                text = format!("[{text}]({link})");
            }
            shown += &text;
        }
        shown
    };
    rich_text(html).iter().map(block).collect()
}

#[test]
fn simple_formatting() {
    let html = "<h2>Kop</h2><p>Ik heb <b>overzicht</b> en <em>rust</em>.</p><p>Regel<br>twee</p>";
    assert_eq!(
        shown(html),
        ["# Kop", "Ik heb **overzicht** en _rust_.", "Regel\ntwee"]
    );
    assert_eq!(
        shown("<blockquote><p>Citaat</p></blockquote>"),
        ["> Citaat"]
    );
    assert_eq!(shown("Zonder opmaak"), ["Zonder opmaak"]);
}

#[test]
fn lists_in_lists() {
    let html = "<ol><li><p>Een</p><p>vervolg</p></li><li>Twee<ul><li>Binnen</li></ul></li></ol>\
                <p>Erna</p>";
    assert_eq!(
        shown(html),
        ["1. Een", "vervolg", "2. Twee", "  • Binnen", "Erna"]
    );
}

#[test]
fn nothing_that_can_do_something() {
    assert_eq!(shown("<p>Voor<script>x()</script> na</p>"), ["Voor na"]);
    assert_eq!(
        shown("<style>p { color: red }</style><img src=x onerror=y>"),
        [""; 0]
    );
    assert_eq!(shown("<p>a<!-- <b>weg</b> -->b</p>"), ["ab"]);
    assert_eq!(shown("<a href=\"javascript:x()\">klik</a>"), ["klik"]);
    assert_eq!(
        shown("<a target=_blank href='https://voorbeeld.nl/?a=1&amp;b=2'>klik</a>"),
        ["[klik](https://voorbeeld.nl/?a=1&b=2)"]
    );
}

#[test]
fn a_mention_of_evidence() {
    let html = "Zie <span data-mention-type=\"evidence\" data-id=\"5\" data-label=\"Planning\">\
                <span>@Planning</span></span> hier";
    assert_eq!(shown(html), ["Zie [Planning 5] hier"]);
    assert_eq!(rich_text(html)[0].text(), "Zie [Planning] hier");
    let without_id = html.replace("data-id=\"5\"", "");
    assert_eq!(shown(&without_id), ["Zie [Planning] hier"]);
}

#[test]
fn characters_and_spaces() {
    assert_eq!(
        shown("<p>R&amp;D &lt;b&gt; &#39;x&#x27; &onzin; 1 < 2</p>"),
        ["R&D <b> 'x' &onzin; 1 < 2"]
    );
    assert_eq!(shown("<p>\n  Een\n  <b> twee</b> </p>"), ["Een **twee**"]);
}

#[test]
fn html_that_is_not_finished() {
    assert_eq!(shown("<p>Een <b>twee"), ["Een **twee**"]);
    assert_eq!(shown("<p>Een</p></p></b></ul><p title=\"x"), ["Een"]);
    assert_eq!(shown("tekst <a hréf=é"), ["tekst"]);
}

#[test]
fn whether_there_is_anything_to_read() {
    assert!(!has_text("") && !has_text("<p></p>") && !has_text("<p>&nbsp; </p>"));
    assert!(has_text("<p>x</p>"));
}

/// Translated from tests/test_evaluation_page.py.
#[test]
fn mentions_in_the_order_of_the_texts() {
    let mention = |id: i64, label: &str| {
        format!(
            "<span data-id=\"{id}\" data-label=\"{label}\" data-mention-type=\"evidence\">x</span>"
        )
    };
    let texts = [
        mention(8, "B &amp; C"),
        String::new(),
        mention(7, "A") + &mention(8, "B"),
    ];
    let found = mentions(texts.iter().map(String::as_str));
    assert_eq!(found, [(8, "B & C".into()), (7, "A".into())]);
}
