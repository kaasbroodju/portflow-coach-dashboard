//! Gets the evidence from Portflow that the AI reads (spec 040, F7; spec 067, F10 and F11).

#[cfg(test)]
mod tests;

use std::fs;
use std::path::Path;

use domain::{
    AiReading, ContentPart, EvidenceContent, EvidenceContents, EvidenceDetail, EvidenceFile,
    FileDisplay, Material, MaterialImage, plain_text, rich_text,
};

use crate::file_text::{has_text, text_of};

pub const MOST_IMAGES: usize = 6;
const MOST_IMAGE_BYTES: u64 = 4 * 1024 * 1024;

pub struct Collecting<'a> {
    pub contents: &'a dyn EvidenceContents,
    pub student: i64,
    /// Whether the model does.
    pub reads_images: bool,
}

/// The description, the text and what is in the files, for a question about it (spec 088). None
/// when nothing can be read.
pub fn evidence_text(
    contents: &dyn EvidenceContents,
    student: i64,
    evidence: i64,
) -> Option<String> {
    read_evidence(contents, student, evidence).ok()?
}

/// The same, with an error when it cannot be opened now.
pub fn read_evidence(
    contents: &dyn EvidenceContents,
    student: i64,
    evidence: i64,
) -> Result<Option<String>, String> {
    let detail = contents.detail(student, evidence)?;
    let collecting = Collecting {
        contents,
        student,
        reads_images: false,
    };
    let own = [&detail.description, &detail.text];
    let own = own.map(|html| plain_text(&rich_text(html))).into_iter();
    let files = detail.files.iter().filter_map(|file| {
        let text = collecting.text(detail.portfolio, file)?;
        Some(format!("[bestand {}]\n{text}", file.name))
    });
    let parts: Vec<String> = own
        .chain(files)
        .filter(|part| !part.trim().is_empty())
        .collect();
    Ok((!parts.is_empty()).then(|| parts.join("\n\n")))
}

impl Collecting<'_> {
    /// `step` gets the number of the evidence, and how many there are. It can stop the work.
    pub fn material<E>(
        &self,
        reading: AiReading,
        additions: Vec<(&'static str, String)>,
        mut step: impl FnMut(usize, usize) -> Result<(), E>,
    ) -> Result<Material, E> {
        let mut evidence: Vec<(i64, &str)> = Vec::new();
        for named in reading.skills.iter().flat_map(|skill| &skill.evidence) {
            if evidence.iter().all(|(id, _)| *id != named.id) {
                evidence.push((named.id, &named.name));
            }
        }
        let mut contents = Vec::new();
        let mut images = Vec::new();
        let mut names_only = Vec::new();
        for (place, (id, name)) in evidence.iter().enumerate() {
            step(place + 1, evidence.len())?;
            let Ok(detail) = self.contents.detail(self.student, *id) else {
                names_only.push((*name).into());
                continue;
            };
            contents.push(EvidenceContent {
                name: (*name).into(),
                parts: self.parts(name, &detail, &mut images, &mut names_only),
            });
        }
        Ok(Material {
            reading,
            additions,
            contents,
            images,
            names_only,
        })
    }

    fn parts(
        &self,
        name: &str,
        detail: &EvidenceDetail,
        images: &mut Vec<MaterialImage>,
        names_only: &mut Vec<String>,
    ) -> Vec<ContentPart> {
        let files = &detail.files;
        let mut parts = Vec::new();
        if !files.is_empty() {
            let unit = if files.len() == 1 {
                "bestand"
            } else {
                "bestanden"
            };
            let names: Vec<&str> = files.iter().map(|file| &*file.name).collect();
            let (count, names) = (files.len(), names.join(", "));
            let about = format!("Dit bewijsstuk heeft {count} {unit}: {names}.");
            parts.push(ContentPart::Text(about));
        }
        let text = plain_text(&rich_text(&detail.text));
        if !text.trim().is_empty() {
            let text = format!("[tekst van het bewijsstuk]\n{text}");
            parts.push(ContentPart::Text(text));
        }
        for file in files {
            let file_name = &file.name;
            if images.len() < MOST_IMAGES
                && let Some(data) = self.image(detail.portfolio, file)
            {
                parts.push(ContentPart::Image(file_name.clone()));
                images.push(MaterialImage {
                    name: format!("{name} – {file_name}"),
                    data,
                });
            } else if let Some(text) = self.text(detail.portfolio, file) {
                parts.push(ContentPart::Text(format!("[bestand {file_name}]\n{text}")));
            } else {
                let unread = format!("[bestand {file_name}: inhoud niet gelezen]");
                parts.push(ContentPart::Text(unread));
                names_only.push(format!("{name} – {file_name}"));
            }
        }
        if let Some(url) = &detail.url {
            parts.push(ContentPart::Text(format!("[link naar {url}]")));
        }
        parts
    }

    fn image(&self, portfolio: i64, file: &EvidenceFile) -> Option<Vec<u8>> {
        if !self.reads_images || FileDisplay::of(&file.mime) != FileDisplay::Image {
            return None;
        }
        let path = self.contents.shown_file(self.student, portfolio, file.id);
        let path = path.ok()?;
        let is_small = fs::metadata(&path).ok()?.len() <= MOST_IMAGE_BYTES;
        (is_small && is_known_image(&path)).then(|| fs::read(&path).ok())?
    }

    fn text(&self, portfolio: i64, file: &EvidenceFile) -> Option<String> {
        if !has_text(&file.mime) {
            return None;
        }
        let bytes = self
            .contents
            .original_bytes(self.student, portfolio, file.id);
        text_of(bytes.ok()?, &file.mime)
    }
}

/// Of a type that a model can read.
fn is_known_image(path: &Path) -> bool {
    let extension = path.extension().and_then(|extension| extension.to_str());
    matches!(extension, Some("png" | "jpg" | "jpeg" | "gif" | "webp"))
}
