//! The text of a file that a student handed in (spec 040, F7). A file that cannot be read has no
//! text; then only its name goes to the AI.

mod office;
mod pdf;
#[cfg(test)]
mod tests;
mod zip;

use std::panic::catch_unwind;

const DOCX: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
const PPTX: &str = "application/vnd.openxmlformats-officedocument.presentationml.presentation";
const XLSX: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
const PDF: &str = "application/pdf";

pub fn has_text(mime: &str) -> bool {
    [DOCX, PPTX, XLSX, PDF].contains(&mime)
}

/// The file comes from someone else, so an error in a library must not stop the overview.
pub fn text_of(file: Vec<u8>, mime: &str) -> Option<String> {
    let read = match mime {
        DOCX => office::word,
        PPTX => office::powerpoint,
        XLSX => office::excel,
        PDF => pdf::text,
        _ => return None,
    };
    let text = catch_unwind(move || read(file)).ok()??;
    let text = tidy(&text);
    (!text.is_empty()).then_some(text)
}

/// Single spaces, and at most one empty line.
fn tidy(text: &str) -> String {
    let mut tidy = String::new();
    let mut empty = 0;
    for line in text.trim().lines() {
        let words = line.split([' ', '\u{a0}']).filter(|word| !word.is_empty());
        let line = words.collect::<Vec<_>>().join(" ");
        empty = if line.is_empty() { empty + 1 } else { 0 };
        if empty <= 1 {
            tidy += &line;
            tidy.push('\n');
        }
    }
    tidy.truncate(tidy.trim_end().len());
    tidy
}
