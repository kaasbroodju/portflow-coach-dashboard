//! The formatting that an AI writes, and people in their notes (specs 058 and 064). Links and
//! HTML stay text; what is not known stays as it was written.

#[cfg(test)]
mod tests;

use crate::{Span, TextBlock};

pub fn markdown(text: &str) -> Vec<TextBlock> {
    let mut reader = Reader::default();
    for line in text.lines() {
        reader.line(line);
    }
    reader.end_code();
    reader.end_block();
    reader.blocks
}

#[derive(Default)]
struct Reader {
    blocks: Vec<TextBlock>,
    /// The paragraph or the item that may go on.
    block: Option<TextBlock>,
    /// The number of the last item, in a numbered list.
    number: usize,
    /// The lines between "```" and "```".
    code: Option<Vec<String>>,
}

impl Reader {
    fn line(&mut self, whole: &str) {
        let line = whole.trim();
        if line.starts_with("```") {
            if !self.end_code() {
                self.end_block();
                self.code = Some(Vec::new());
            }
            return;
        }
        if let Some(code) = &mut self.code {
            code.push(whole.trim_end().into());
            return;
        }
        if line.is_empty() {
            self.end_block();
            self.number = 0;
        } else if is_rule(line) {
            self.end_block();
            self.number = 0;
            self.blocks.push(TextBlock {
                is_rule: true,
                ..TextBlock::default()
            });
        } else if let Some(heading) = heading(line) {
            self.number = 0;
            self.start(TextBlock {
                is_heading: true,
                spans: inline(heading),
                ..TextBlock::default()
            });
            self.end_block();
        } else if let Some(item) = bullet(line) {
            self.number = 0;
            self.item("•".into(), item);
        } else if let Some(item) = numbered(line) {
            self.number += 1;
            self.item(format!("{}.", self.number), item);
        } else {
            let is_indented = whole.starts_with([' ', '\t']);
            let goes_on = match &mut self.block {
                Some(block) if block.depth == 0 => Some((block, "\n")),
                Some(block) if is_indented => Some((block, " ")),
                _ => None,
            };
            match goes_on {
                Some((block, between)) => {
                    add(&mut block.spans, between, Look::default());
                    for span in inline(line) {
                        block.spans.push(span);
                    }
                }
                None => {
                    self.number = 0;
                    self.start(TextBlock {
                        spans: inline(line),
                        ..TextBlock::default()
                    });
                }
            }
        }
    }

    fn start(&mut self, block: TextBlock) {
        self.end_block();
        self.block = Some(block);
    }

    fn item(&mut self, marker: String, text: &str) {
        self.start(TextBlock {
            marker: Some(marker),
            depth: 1,
            spans: inline(text),
            ..TextBlock::default()
        });
    }

    fn end_block(&mut self) {
        self.blocks.extend(self.block.take());
    }

    /// False when there was none.
    fn end_code(&mut self) -> bool {
        let Some(lines) = self.code.take() else {
            return false;
        };
        let mut block = TextBlock::default();
        let look = Look {
            is_code: true,
            ..Look::default()
        };
        add(&mut block.spans, &lines.join("\n"), look);
        self.blocks.push(block);
        true
    }
}

fn is_rule(line: &str) -> bool {
    ['-', '*', '_']
        .iter()
        .any(|mark| line.len() >= 3 && line.chars().all(|c| c == *mark))
}

fn heading(line: &str) -> Option<&str> {
    let text = line.trim_start_matches('#');
    let marks = line.len() - text.len();
    let is_heading = (1..=6).contains(&marks) && text.starts_with(char::is_whitespace);
    is_heading.then(|| text.trim_end_matches('#').trim())
}

fn bullet(line: &str) -> Option<&str> {
    let item = line.strip_prefix(['-', '*', '•'])?;
    item.starts_with(char::is_whitespace).then(|| item.trim())
}

fn numbered(line: &str) -> Option<&str> {
    let text = line.trim_start_matches(|c: char| c.is_ascii_digit());
    if text.len() == line.len() {
        return None;
    }
    let item = text.strip_prefix(['.', ')'])?;
    item.starts_with(char::is_whitespace).then(|| item.trim())
}

#[derive(Clone, Copy, Default)]
struct Look {
    is_bold: bool,
    is_italic: bool,
    is_code: bool,
}

fn add(spans: &mut Vec<Span>, text: &str, look: Look) {
    if text.is_empty() {
        return;
    }
    match spans.last_mut() {
        Some(last)
            if (last.is_bold, last.is_italic, last.is_code)
                == (look.is_bold, look.is_italic, look.is_code) =>
        {
            last.text += text;
        }
        _ => spans.push(Span {
            text: text.into(),
            is_bold: look.is_bold,
            is_italic: look.is_italic,
            is_code: look.is_code,
            ..Span::default()
        }),
    }
}

fn inline(line: &str) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut rest = line;
    // Nothing is changed between two "`".
    while let Some((before, code, after)) = code(rest) {
        bold(&mut spans, before);
        let look = Look {
            is_code: true,
            ..Look::default()
        };
        add(&mut spans, code, look);
        rest = after;
    }
    bold(&mut spans, rest);
    spans
}

fn code(text: &str) -> Option<(&str, &str, &str)> {
    let mut from = 0;
    loop {
        let start = from + text[from..].find('`')?;
        let length = text[start + 1..].find('`')?;
        if length > 0 {
            let end = start + 1 + length;
            return Some((&text[..start], &text[start + 1..end], &text[end + 1..]));
        }
        from = start + 1;
    }
}

fn bold(spans: &mut Vec<Span>, text: &str) {
    let found = ["**", "__"].iter().filter_map(|mark| between(text, mark));
    match found.min_by_key(|(before, ..)| before.len()) {
        Some((before, inside, after)) => {
            italic(spans, before, false);
            italic(spans, inside, true);
            bold(spans, after);
        }
        None => italic(spans, text, false),
    }
}

/// Not with a space right after the first mark, or right before the second.
fn between<'a>(text: &'a str, mark: &str) -> Option<(&'a str, &'a str, &'a str)> {
    let starts = text.match_indices(mark);
    for (start, _) in starts {
        let inside = &text[start + mark.len()..];
        if inside.starts_with(char::is_whitespace) {
            continue;
        }
        let mut ends = inside.match_indices(mark).map(|(end, _)| end);
        let end = ends.find(|end| *end > 0 && !inside[..*end].ends_with(char::is_whitespace));
        if let Some(end) = end {
            let after = &inside[end + mark.len()..];
            return Some((&text[..start], &inside[..end], after));
        }
    }
    None
}

fn italic(spans: &mut Vec<Span>, text: &str, is_bold: bool) {
    let look = Look {
        is_bold,
        ..Look::default()
    };
    // A star in a word or a sum is a star.
    let sticks = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '*');
    let mut from = 0;
    while let Some(found) = text[from..].find('*') {
        let start = from + found;
        from = start + 1;
        let inside = &text[start + 1..];
        let Some(end) = inside.find('*') else {
            break;
        };
        let (text_in_it, after) = (&inside[..end], &inside[end + 1..]);
        let is_italic = !sticks(text[..start].chars().next_back())
            && !text_in_it.is_empty()
            && !text_in_it.starts_with(char::is_whitespace)
            && !text_in_it.ends_with(char::is_whitespace)
            && !sticks(after.chars().next());
        if is_italic {
            add(spans, &text[..start], look);
            let look = Look {
                is_italic: true,
                ..look
            };
            add(spans, text_in_it, look);
            return italic(spans, after, is_bold);
        }
    }
    add(spans, text, look);
}
