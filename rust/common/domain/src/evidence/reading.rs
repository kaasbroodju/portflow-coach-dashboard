//! Evidence to read, with everything that was said about it (specs 036, 037 F3, 038, 043 F2).

use jiff::tz::TimeZone;

use super::{EvidenceKind, StudentEvidence, Talk};
use crate::TextBlock;

/// How a file can be shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileDisplay {
    /// Also Word, Excel and PowerPoint, of which Portflow makes a pdf.
    Pdf,
    Image,
    Video,
    None,
}

impl FileDisplay {
    pub fn of(mime: &str) -> Self {
        let mime = mime.to_lowercase();
        match &*mime {
            "application/pdf"
            | "application/msword"
            | "application/vnd.ms-excel"
            | "application/vnd.ms-powerpoint" => Self::Pdf,
            // Not svg.
            "image/png" | "image/jpeg" | "image/gif" | "image/webp" | "image/bmp" => Self::Image,
            "video/mp4" | "video/webm" | "video/quicktime" | "video/ogg" => Self::Video,
            office
                if office.starts_with("application/vnd.openxmlformats-officedocument.")
                    || office.starts_with("application/vnd.oasis.opendocument.") =>
            {
                Self::Pdf
            }
            _ => Self::None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvidenceFile {
    pub id: i64,
    pub name: String,
    pub mime: String,
}

/// The last version of a piece of evidence, live from Portflow. It is not stored.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EvidenceDetail {
    pub portfolio: i64,
    pub name: String,
    pub kind: String,
    /// HTML, like the text.
    pub description: String,
    pub text: String,
    /// The number of images in the text; they are only in Portflow.
    pub images: usize,
    pub url: Option<String>,
    pub files: Vec<EvidenceFile>,
}

/// A piece of evidence with the talks about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvidenceTalks {
    pub evidence_id: i64,
    pub name: String,
    /// None when it is not stored.
    pub kind: Option<EvidenceKind>,
    pub skills: Vec<String>,
    pub requests: Vec<Talk>,
    pub remarks: Vec<Talk>,
}

impl EvidenceTalks {
    pub fn is_empty(&self) -> bool {
        self.requests.is_empty() && self.remarks.is_empty()
    }
}

impl StudentEvidence {
    fn talks_about(&self, evidence_id: i64, talks: Vec<Talk>) -> EvidenceTalks {
        let item = self.item(evidence_id);
        let (requests, remarks) = talks.into_iter().partition(|talk| talk.is_request);
        EvidenceTalks {
            evidence_id,
            name: item.map_or("Bewijsstuk", |item| item.shown_name()).into(),
            kind: item.map(|item| item.kind()),
            skills: item.map(|item| item.skills.clone()).unwrap_or_default(),
            requests,
            remarks,
        }
    }

    /// These pieces of evidence with everything that was said about them, whenever that was.
    pub fn read(&self, evidence: &[i64], zone: &TimeZone) -> Vec<EvidenceTalks> {
        let talks = self.talks(zone);
        let evidence = evidence.iter().map(|id| {
            let talks = talks.iter().filter(|talk| talk.evidence_id == *id);
            self.talks_about(*id, talks.cloned().collect())
        });
        evidence.collect()
    }

    /// Only these feedback requests and remarks, each with its evidence.
    pub fn read_talks(&self, talks: &[i64], zone: &TimeZone) -> Vec<EvidenceTalks> {
        let chosen = self.talks(zone).into_iter();
        chosen
            .filter(|talk| talks.contains(&talk.id))
            .map(|talk| self.talks_about(talk.evidence_id, vec![talk]))
            .collect()
    }
}

impl EvidenceDetail {
    pub fn text_blocks(&self) -> Vec<TextBlock> {
        crate::rich_text(&self.text)
    }

    /// "Deze tekst bevat 2 afbeeldingen; die zijn alleen in Portflow te zien."
    pub fn images_text(&self) -> Option<String> {
        let images = self.images;
        let unit = if images == 1 {
            "afbeelding"
        } else {
            "afbeeldingen"
        };
        let text =
            format!("Deze tekst bevat {images} {unit}; die zijn alleen in Portflow te zien.");
        (images > 0).then_some(text)
    }
}
