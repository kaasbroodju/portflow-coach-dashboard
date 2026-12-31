//! The LEF texts per skill and level, taken literally from docs/vaardigheden-niveaus-LEF.md
//! (specs 039 F10 and 055 F5).

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::{TextBlock, rich_text};

const SOURCE: &str = include_str!("../../../../docs/vaardigheden-niveaus-LEF.md");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LevelText {
    pub title: String,
    pub text: Vec<TextBlock>,
    /// As it is in the document.
    pub markdown: String,
}

#[derive(Default)]
struct SkillTexts {
    /// Before the first level.
    intro: String,
    levels: HashMap<u8, LevelText>,
}

static TEXTS: LazyLock<HashMap<&'static str, SkillTexts>> = LazyLock::new(|| read(SOURCE));

/// Of level 1 to 4: LEF has no text for the start level.
pub fn level_text(skill: &str, level: u8) -> Option<&'static LevelText> {
    TEXTS.get(skill)?.levels.get(&level)
}

/// What the skill is about, over all levels.
pub fn skill_intro(skill: &str) -> &'static str {
    TEXTS.get(skill).map_or("", |texts| &texts.intro)
}

fn read(document: &'static str) -> HashMap<&'static str, SkillTexts> {
    let mut texts = HashMap::new();
    // "## OC – Overzicht creëren"
    for section in document.split("\n## ").skip(1) {
        let (heading, body) = section.split_once('\n').unwrap_or((section, ""));
        let Some((code, _)) = heading.split_once(" – ") else {
            continue;
        };
        // The next section can belong to another category, with a heading of its own.
        let body = body.split("\n# ").next().unwrap_or_default();
        // "### Niveau 1 · Taakgericht overzicht creëren"
        let mut parts = body.split("\n### ");
        let intro = without_anchors(parts.next().unwrap_or_default());
        let levels = parts.filter_map(|part| {
            let (heading, body) = part.split_once('\n')?;
            let (level, title) = heading.strip_prefix("Niveau ")?.split_once(" · ")?;
            let markdown = without_anchors(body);
            let text = LevelText {
                title: title.trim().into(),
                text: rich_text(&html(&markdown)),
                markdown,
            };
            Some((level.parse().ok()?, text))
        });
        let levels = levels.collect();
        texts.insert(code, SkillTexts { intro, levels });
    }
    texts
}

fn without_anchors(text: &str) -> String {
    let is_text = |line: &&str| !line.starts_with("<a id=") && line.trim() != "---";
    let lines: Vec<&str> = text.lines().filter(is_text).collect();
    lines.join("\n").trim().into()
}

/// The document only has paragraphs of one line, bullets, quotes, bold text and links.
fn html(markdown: &str) -> String {
    let line = |line: &str| {
        let (is_quote, line) = match line.strip_prefix('>') {
            Some(line) => (true, line.trim()),
            None => (false, line.trim()),
        };
        let line = match line.strip_prefix("- ") {
            Some(item) => format!("<ul><li>{}</li></ul>", inline(item)),
            None => format!("<p>{}</p>", inline(line)),
        };
        if is_quote {
            format!("<blockquote>{line}</blockquote>")
        } else {
            line
        }
    };
    markdown.lines().map(line).collect()
}

fn inline(text: &str) -> String {
    // "\*" is a star; it must not look like bold text.
    const STAR: &str = "&#42;";
    let text = text
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace("\\*", STAR);
    let mut html = String::new();
    for (place, part) in text.split("**").enumerate() {
        if place % 2 == 1 {
            html += &format!("<b>{}</b>", links(part));
        } else {
            html += &links(part);
        }
    }
    html
}

/// "[label](address)". The address of a place in the document itself is no use here.
fn links(text: &str) -> String {
    let mut html = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('[') {
        let Some((label, address, after)) = after.split_once("](").and_then(|(label, after)| {
            let (address, after) = after.split_once(')')?;
            Some((label, address, after))
        }) else {
            break;
        };
        // `rich_text` only makes links of web addresses.
        html += &format!("{before}<a href=\"{address}\">{label}</a>");
        rest = after;
    }
    html + rest
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LEF;

    #[test]
    fn every_skill_has_four_levels() {
        for skill in LEF {
            assert!(!skill_intro(skill.code).is_empty(), "{}", skill.code);
            for level in 1..=4 {
                let text = level_text(skill.code, level).unwrap();
                assert!(!text.title.is_empty() && !text.text.is_empty());
                let all: String = text.text.iter().map(TextBlock::text).collect();
                assert!(!all.contains("**") && !all.contains("]("), "{all}");
            }
            assert_eq!(level_text(skill.code, 0), None);
        }
        assert_eq!(level_text("XX", 1), None);
        let title = &level_text("PL", 2).unwrap().title;
        assert_eq!(title, "Plannen afstemmen met anderen");
    }

    #[test]
    fn the_formatting_of_the_document() {
        let texts = read(
            "# Titel\n\n## OC – Overzicht\n\nDeel een.\n\nDeel twee.\n\n\
             ### Niveau 1 · Taakgericht\n\n- Een **vette** regel\\*\n- [Site](https://lef.hu.nl)\n\n\
             > **Extra**\n>\n> zie [hier](#plek) & <daar>\n\n---\n\n# Andere categorie\n\nWeg",
        );
        let oc = &texts["OC"];
        assert_eq!(oc.intro, "Deel een.\n\nDeel twee.");
        let level = &oc.levels[&1];
        assert_eq!(level.title, "Taakgericht");
        let lines: Vec<String> = level.text.iter().map(TextBlock::text).collect();
        assert_eq!(
            lines,
            ["Een vette regel*", "Site", "Extra", "zie hier & <daar>"]
        );
        let marks = level
            .text
            .iter()
            .map(|block| (block.marker.is_some(), block.is_quote));
        let marks: Vec<_> = marks.collect();
        assert_eq!(
            marks,
            [(true, false), (true, false), (false, true), (false, true)]
        );
        assert!(level.text[0].spans[1].is_bold);
        let link = level.text[1].spans[0].link.as_deref();
        assert_eq!(link, Some("https://lef.hu.nl"));
        assert_eq!(level.text[3].spans[0].link, None);
    }
}
