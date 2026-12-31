//! Word, PowerPoint and Excel.

use roxmltree::{Document, Node};

use super::zip::Zip;

pub fn word(file: Vec<u8>) -> Option<String> {
    let text = Zip::open(file)?.text("word/document.xml")?;
    let document = Document::parse(&text).ok()?;
    Some(paragraphs(&document).join("\n"))
}

pub fn powerpoint(file: Vec<u8>) -> Option<String> {
    let zip = Zip::open(file)?;
    let slides = zip.names().filter_map(|name| {
        let number = name.strip_prefix("ppt/slides/slide")?;
        Some((number.strip_suffix(".xml")?.parse().ok()?, name))
    });
    let mut slides: Vec<(u32, &str)> = slides.collect();
    slides.sort_unstable();
    let mut texts = Vec::new();
    for (number, name) in slides {
        let text = zip.text(name)?;
        let mut lines = paragraphs(&Document::parse(&text).ok()?);
        lines.retain(|line| !line.trim().is_empty());
        texts.push(format!("Dia {number}:\n{}", lines.join("\n")));
    }
    Some(texts.join("\n\n"))
}

/// In Word and in PowerPoint a paragraph is a "p" with its text in "t".
fn paragraphs(document: &Document) -> Vec<String> {
    let all = document.descendants();
    let paragraphs = all.filter(|node| node.tag_name().name() == "p");
    let text = |paragraph: Node| {
        // The text of a paragraph in this one, like a text box, has its own line.
        let own = |node: &Node| {
            let mut parents = node.ancestors().skip(1);
            parents.find(|parent| parent.tag_name().name() == "p") == Some(paragraph)
        };
        let parts = paragraph.descendants().filter(own);
        let parts = parts.filter_map(|node| match node.tag_name().name() {
            "t" => node.text(),
            "tab" if node.parent()?.tag_name().name() == "r" => Some(" "),
            "br" | "cr" => Some("\n"),
            _ => None,
        });
        parts.collect::<String>()
    };
    paragraphs.map(text).collect()
}

pub fn excel(file: Vec<u8>) -> Option<String> {
    let zip = Zip::open(file)?;
    let shared = zip.text("xl/sharedStrings.xml").unwrap_or_default();
    let shared = match &*shared {
        "" => Vec::new(),
        text => {
            let document = Document::parse(text).ok()?;
            children(document.root_element(), "si")
                .map(cell_text)
                .collect()
        }
    };
    let places = zip.text("xl/_rels/workbook.xml.rels")?;
    let places = Document::parse(&places).ok()?;
    let workbook = zip.text("xl/workbook.xml")?;
    let workbook = Document::parse(&workbook).ok()?;
    let sheets = children(workbook.root_element(), "sheets").next()?;
    let mut texts = Vec::new();
    for sheet in children(sheets, "sheet") {
        let id = sheet.attributes().find(|a| a.name() == "id")?.value();
        let mut places = places.root_element().children();
        let place = places.find(|place| place.attribute("Id") == Some(id))?;
        let place = place.attribute("Target")?.trim_start_matches('/');
        let text = zip
            .text(place)
            .or_else(|| zip.text(&format!("xl/{place}")))?;
        let rows = rows(&Document::parse(&text).ok()?, &shared);
        let name = sheet.attribute("name")?;
        texts.push(format!("Blad {name}:\n{}", rows.join("\n")));
    }
    Some(texts.join("\n\n"))
}

fn children<'a, 'input>(
    node: Node<'a, 'input>,
    name: &'static str,
) -> impl Iterator<Item = Node<'a, 'input>> {
    let children = node.children();
    children.filter(move |child| child.tag_name().name() == name)
}

/// Every "t" in it, but not how it is pronounced.
fn cell_text(node: Node) -> String {
    let texts = node.descendants().filter(|node| {
        let mut parents = node.ancestors();
        node.tag_name().name() == "t" && parents.all(|parent| parent.tag_name().name() != "rPh")
    });
    texts.filter_map(|node| node.text()).collect()
}

/// The cells that have a value, for each row that has one.
fn rows(sheet: &Document, shared: &[String]) -> Vec<String> {
    let rows = sheet.descendants();
    let rows = rows.filter(|node| node.tag_name().name() == "row");
    let rows = rows.map(|row| {
        let cells = children(row, "c").map(|cell| {
            let value = children(cell, "v").next().and_then(|value| value.text());
            let value = value.unwrap_or_default();
            match cell.attribute("t") {
                Some("s") => {
                    let place: Option<usize> = value.parse().ok();
                    place
                        .and_then(|place| shared.get(place))
                        .cloned()
                        .unwrap_or_default()
                }
                Some("inlineStr") => cell_text(cell),
                Some("b") => if value == "1" { "WAAR" } else { "ONWAAR" }.into(),
                Some(_) => value.into(),
                None => value.parse::<f64>().map_or(value.into(), |n| n.to_string()),
            }
        });
        let cells: Vec<String> = cells.filter(|cell| !cell.trim().is_empty()).collect();
        cells.join("\t")
    });
    rows.filter(|row| !row.is_empty()).collect()
}
