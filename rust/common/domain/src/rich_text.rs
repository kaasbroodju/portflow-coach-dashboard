//! The texts that students and assessors write in Portflow: HTML, of which only simple formatting
//! stays (spec 036, F3; spec 037, F4). Nothing in it can do anything but be read.

#[cfg(test)]
mod tests;

/// A piece of text with one look.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub is_bold: bool,
    pub is_italic: bool,
    pub is_code: bool,
    /// What this is about.
    pub is_marked: bool,
    /// Only http and https.
    pub link: Option<String>,
    /// The piece of evidence that the text names.
    pub evidence: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextBlock {
    /// A line across, without text.
    pub is_rule: bool,
    pub is_heading: bool,
    pub is_quote: bool,
    /// "•" or "2."; only in the first block of an item.
    pub marker: Option<String>,
    /// In how many lists it is.
    pub depth: usize,
    /// A "\n" in it starts a new line.
    pub spans: Vec<Span>,
}

impl TextBlock {
    pub fn text(&self) -> String {
        let text = |span: &Span| match span.evidence {
            Some(_) => format!("[{}]", span.text),
            None => span.text.clone(),
        };
        self.spans.iter().map(text).collect()
    }
}

/// Without formatting: a line per block, and evidence as "@name".
pub fn plain_text(blocks: &[TextBlock]) -> String {
    let line = |block: &TextBlock| {
        let marker = block.marker.as_deref().map(|marker| match marker {
            "•" => "- ".to_string(),
            number => format!("{number} "),
        });
        let spans = block.spans.iter().map(|span| match span.evidence {
            Some(_) => format!("@{}", span.text),
            None => span.text.clone(),
        });
        marker.into_iter().chain(spans).collect::<String>()
    };
    let lines: Vec<String> = blocks.iter().map(line).collect();
    lines.join("\n")
}

/// Whether there is anything to read: "<p></p>" is empty.
pub fn has_text(html: &str) -> bool {
    !rich_text(html).is_empty()
}

/// The pieces of evidence that these texts name, in that order, each once (spec 055, F2).
pub fn mentions<'a>(texts: impl IntoIterator<Item = &'a str>) -> Vec<(i64, String)> {
    let blocks: Vec<TextBlock> = texts.into_iter().flat_map(rich_text).collect();
    mentioned(&blocks)
}

/// As `mentions`, for texts that were read already.
pub(crate) fn mentioned<'a>(blocks: impl IntoIterator<Item = &'a TextBlock>) -> Vec<(i64, String)> {
    let mut found: Vec<(i64, String)> = Vec::new();
    for span in blocks.into_iter().flat_map(|block| &block.spans) {
        if let Some(id) = span.evidence
            && found.iter().all(|(known, _)| *known != id)
        {
            found.push((id, span.text.clone()));
        }
    }
    found
}

pub fn rich_text(html: &str) -> Vec<TextBlock> {
    let mut reader = Reader::default();
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        reader.text(&rest[..start]);
        rest = &rest[start..];
        let Some((tag, after)) = Tag::read(rest) else {
            reader.text("<");
            rest = &rest[1..];
            continue;
        };
        if let Some(tag) = tag {
            reader.tag(&tag);
        }
        rest = after;
    }
    reader.text(rest);
    reader.end_block();
    reader.blocks
}

#[derive(Default)]
struct Tag {
    /// Lower case.
    name: String,
    is_end: bool,
    attributes: Vec<(String, String)>,
}

impl Tag {
    /// The tag at the start of the text, and what follows it. The inner None is something like a
    /// comment; the outer None is a "<" that is just text.
    fn read(html: &str) -> Option<(Option<Self>, &str)> {
        if let Some(comment) = html.strip_prefix("<!--") {
            let after = comment.split_once("-->").map_or("", |(_, after)| after);
            return Some((None, after));
        }
        if html.starts_with("<!") || html.starts_with("<?") {
            return Some((None, html.split_once('>').map_or("", |(_, after)| after)));
        }
        let inside = html.strip_prefix('<')?;
        let (is_end, inside) = match inside.strip_prefix('/') {
            Some(inside) => (true, inside),
            None => (false, inside),
        };
        if !inside.starts_with(|first: char| first.is_ascii_alphabetic()) {
            return None;
        }
        let ends_name = |c: char| c.is_whitespace() || c == '>' || c == '/';
        let (name, mut rest) = inside.split_at(inside.find(ends_name).unwrap_or(inside.len()));
        let mut tag = Self {
            name: name.to_lowercase(),
            is_end,
            attributes: Vec::new(),
        };
        loop {
            rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
            if rest.is_empty() {
                return Some((Some(tag), rest));
            }
            if let Some(after) = rest.strip_prefix('>') {
                return Some((Some(tag), after));
            }
            let ends_key = |c: char| c.is_whitespace() || matches!(c, '=' | '>' | '/');
            // At least one letter, so that this always gets further.
            let first = rest.chars().next().map_or(1, char::len_utf8);
            let end = rest[first..].find(ends_key);
            let (key, after) = rest.split_at(end.map_or(rest.len(), |end| end + first));
            let (value, after) = match after.trim_start().strip_prefix('=') {
                Some(value) => attribute_value(value.trim_start()),
                None => ("", after),
            };
            tag.attributes.push((key.to_lowercase(), decoded(value)));
            rest = after;
        }
    }

    fn attribute(&self, key: &str) -> Option<&str> {
        let mut attributes = self.attributes.iter();
        let (_, value) = attributes.find(|(known, _)| known == key)?;
        Some(value)
    }
}

fn attribute_value(text: &str) -> (&str, &str) {
    for quote in ['"', '\''] {
        if let Some(value) = text.strip_prefix(quote) {
            return value.split_once(quote).unwrap_or((value, ""));
        }
    }
    let end = text.find(|c: char| c.is_whitespace() || c == '>');
    text.split_at(end.unwrap_or(text.len()))
}

#[derive(Default)]
struct Reader {
    blocks: Vec<TextBlock>,
    /// None until there is text for it.
    block: Option<TextBlock>,
    bold: usize,
    italic: usize,
    heading: usize,
    quote: usize,
    /// None for a link that is not shown as one.
    links: Vec<Option<String>>,
    /// The number of the next item, or None for bullets.
    lists: Vec<Option<usize>>,
    /// Of the item that has no text yet.
    marker: Option<String>,
    /// The tag of which the inside is not shown, and how many deep.
    hidden: Option<(String, usize)>,
}

impl Reader {
    fn tag(&mut self, tag: &Tag) {
        if let Some((name, depth)) = &mut self.hidden {
            if *name == tag.name {
                *depth = if tag.is_end { *depth - 1 } else { *depth + 1 };
                if *depth == 0 {
                    self.hidden = None;
                }
            }
            return;
        }
        let change = |count: &mut usize| {
            *count = if tag.is_end {
                count.saturating_sub(1)
            } else {
                *count + 1
            };
        };
        match &*tag.name {
            "script" | "style" if !tag.is_end => self.hidden = Some((tag.name.clone(), 1)),
            "b" | "strong" => change(&mut self.bold),
            "i" | "em" => change(&mut self.italic),
            "br" => self.add("\n"),
            "p" | "div" => self.end_block(),
            "h1" | "h2" | "h3" | "h4" => {
                self.end_block();
                change(&mut self.heading);
            }
            "blockquote" => {
                self.end_block();
                change(&mut self.quote);
            }
            "ul" | "ol" => {
                self.end_block();
                if tag.is_end {
                    self.lists.pop();
                } else {
                    self.lists.push((tag.name == "ol").then_some(1));
                }
            }
            "li" => {
                self.end_block();
                self.marker = (!tag.is_end).then(|| match self.lists.last_mut() {
                    Some(Some(number)) => {
                        *number += 1;
                        format!("{}.", *number - 1)
                    }
                    _ => "•".into(),
                });
            }
            "a" if tag.is_end => {
                self.links.pop();
            }
            "a" => {
                let link = tag.attribute("href").filter(|link| {
                    let link = link.to_lowercase();
                    link.starts_with("http://") || link.starts_with("https://")
                });
                self.links.push(link.map(Into::into));
            }
            "span" if !tag.is_end => {
                let label = tag
                    .attribute("data-label")
                    .filter(|label| !label.is_empty());
                if let Some(label) = label
                    && tag.attribute("data-mention-type") == Some("evidence")
                {
                    let id = tag.attribute("data-id").and_then(|id| id.parse().ok());
                    match id {
                        Some(id) => self.add_span(label, Some(id)),
                        None => self.add(&format!("[{label}]")),
                    }
                    self.hidden = Some((tag.name.clone(), 1));
                }
            }
            _ => {}
        }
    }

    /// As it is in the HTML: line breaks and more spaces are one space.
    fn text(&mut self, html: &str) {
        if self.hidden.is_some() || html.is_empty() {
            return;
        }
        let is_space = |c: char| matches!(c, ' ' | '\n' | '\r' | '\t');
        let mut text = String::new();
        for (place, word) in html.split(is_space).enumerate() {
            if place > 0 && !text.ends_with(' ') {
                text.push(' ');
            }
            text += word;
        }
        self.add(&decoded(&text));
    }

    fn add(&mut self, text: &str) {
        self.add_span(text, None);
    }

    fn add_span(&mut self, text: &str, evidence: Option<i64>) {
        let end = self.block.as_ref().and_then(|block| block.spans.last());
        let ends_in_space = end.is_none_or(|span| span.text.ends_with([' ', '\n']));
        let text = if ends_in_space {
            text.trim_start_matches(' ')
        } else {
            text
        };
        if self.block.is_none() && text.trim().is_empty() {
            return;
        }
        let block = self.block.get_or_insert_with(|| TextBlock {
            is_rule: false,
            is_heading: self.heading > 0,
            is_quote: self.quote > 0,
            marker: self.marker.take(),
            depth: self.lists.len(),
            spans: Vec::new(),
        });
        let span = Span {
            text: text.into(),
            is_bold: self.bold > 0,
            is_italic: self.italic > 0,
            is_code: false,
            is_marked: false,
            link: self.links.last().cloned().flatten(),
            evidence,
        };
        match block.spans.last_mut() {
            Some(last)
                if evidence.is_none()
                    && (last.is_bold, last.is_italic, &last.link, last.evidence)
                        == (span.is_bold, span.is_italic, &span.link, None) =>
            {
                last.text += &span.text;
            }
            _ if span.text.is_empty() => {}
            _ => block.spans.push(span),
        }
    }

    fn end_block(&mut self) {
        let Some(mut block) = self.block.take() else {
            return;
        };
        while let Some(last) = block.spans.last_mut() {
            last.text.truncate(last.text.trim_end().len());
            if !last.text.is_empty() {
                break;
            }
            block.spans.pop();
        }
        if !block.spans.is_empty() {
            self.blocks.push(block);
        }
    }
}

/// With "&amp;" and the like as the character they stand for.
fn decoded(text: &str) -> String {
    let mut decoded = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        decoded += &rest[..start];
        rest = &rest[start..];
        let end = rest.find(';').filter(|end| *end <= 10);
        match end.and_then(|end| Some((character(&rest[1..end])?, end))) {
            Some((character, end)) => {
                decoded.push(character);
                rest = &rest[end + 1..];
            }
            None => {
                decoded.push('&');
                rest = &rest[1..];
            }
        }
    }
    decoded + rest
}

fn character(name: &str) -> Option<char> {
    if let Some(number) = name.strip_prefix('#') {
        let number = match number.strip_prefix(['x', 'X']) {
            Some(number) => u32::from_str_radix(number, 16),
            None => number.parse(),
        };
        return char::from_u32(number.ok()?).filter(|c| !c.is_control());
    }
    // Portflow writes other characters as they are.
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        "euro" => '€',
        "hellip" => '…',
        "ndash" => '–',
        "mdash" => '—',
        "lsquo" => '‘',
        "rsquo" => '’',
        "ldquo" => '“',
        "rdquo" => '”',
        "eacute" => 'é',
        "egrave" => 'è',
        "euml" => 'ë',
        "iuml" => 'ï',
        "ouml" => 'ö',
        "uuml" => 'ü',
        _ => return None,
    })
}
