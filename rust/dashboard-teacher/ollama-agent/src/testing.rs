//! An invented request with its evidence.

use std::path::PathBuf;

use domain::{
    AiReading, AiRequest, Evaluation, EvidenceContents, EvidenceDetail, EvidenceFile, Kind,
    KnownPeople, LEF, Period, StoredTexts, WrittenEvaluation,
};
use jiff::tz::TimeZone;

/// A Word file with one paragraph, without compression so that it is easy to make.
pub fn word(text: &str) -> Vec<u8> {
    let name = b"word/document.xml";
    let text = format!("<w:d xmlns:w='w'><w:p><w:t>{text}</w:t></w:p></w:d>");
    let size = u32::try_from(text.len()).unwrap().to_le_bytes();
    let length = [name.len() as u8, 0, 0, 0];
    let about = [&[0; 14], &size[..], &size, &length].concat();
    let file = [b"PK\x03\x04", &*about, name, text.as_bytes()].concat();
    let list = [b"PK\x01\x02\0\0", &*about, &[0; 14], name].concat();
    let place = u32::try_from(file.len()).unwrap().to_le_bytes();
    let listed = [1, 0, 1, 0, list.len() as u8, 0, 0, 0];
    let end = [b"PK\x05\x06\0\0\0\0", &listed[..], &place, &[0; 2]].concat();
    [file, list, end].concat()
}

const DOCX: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";

/// Evidence 501 has a text, a Word file, an image and a video; 502 has nothing; the rest cannot
/// be opened.
pub struct FakeContents {
    image: tempfile::TempDir,
}

impl FakeContents {
    pub fn new() -> Self {
        let image = tempfile::tempdir().unwrap();
        std::fs::write(image.path().join("bord.png"), b"beeld").unwrap();
        Self { image }
    }
}

impl EvidenceContents for FakeContents {
    fn detail(&self, _: i64, evidence: i64) -> Result<EvidenceDetail, String> {
        let file = |(id, name, mime): (i64, &str, &str)| EvidenceFile {
            id,
            name: name.into(),
            mime: mime.into(),
        };
        let files = [
            (1, "plan.docx", DOCX),
            (2, "bord.png", "image/png"),
            (3, "demo.mp4", "video/mp4"),
        ];
        match evidence {
            501 => Ok(EvidenceDetail {
                text: "<p>Mijn uitleg</p>".into(),
                files: files.map(file).into(),
                url: Some("https://voorbeeld.nl".into()),
                ..EvidenceDetail::default()
            }),
            502 => Ok(EvidenceDetail::default()),
            _ => Err("Niet te openen".into()),
        }
    }
    fn shown_file(&self, _: i64, _: i64, file: i64) -> Result<PathBuf, String> {
        assert_eq!(file, 2, "only the image");
        Ok(self.image.path().join("bord.png"))
    }
    fn original_bytes(&self, _: i64, _: i64, file: i64) -> Result<Vec<u8>, String> {
        assert_eq!(file, 1, "only what has text");
        Ok(word("Planning sprint 3"))
    }
}

fn written(skill: &str, text: &str) -> WrittenEvaluation {
    WrittenEvaluation {
        evaluation: Evaluation {
            id: 1,
            skill: skill.into(),
            kind: Kind::SelfEvaluation,
            level: Some("2".into()),
            date: "2026-12-10".into(),
            assessor: None,
            request_id: Some(70),
            request_title: Some("PL & BD".into()),
            request_status: None,
            open_reviewers: Vec::new(),
        },
        text: text.into(),
    }
}

/// Request 70 of Lotte Bakker, about PL and BD.
pub fn request() -> AiRequest {
    let mention = |(id, name): (i64, &str)| {
        format!(
            "<span data-type=\"mention\" data-id=\"{id}\" data-label=\"{name}\" \
             data-mention-type=\"evidence\">@{name}</span>"
        )
    };
    let planning = mention((501, "Sprintplanning"));
    let retro = mention((502, "Retro"));
    let old = mention((503, "Oud verslag"));
    AiRequest {
        id: 70,
        student: 1,
        texts: StoredTexts {
            student_name: "Lotte Bakker".into(),
            evaluations: vec![
                written("PL", &format!("<p>Lotte plant met {planning}</p>")),
                written("BD", &format!("<p>{planning}, {retro} en {old}</p>")),
            ],
            ..StoredTexts::default()
        },
        people: KnownPeople {
            user: Some("Kees de Wit".into()),
            ..KnownPeople::default()
        },
        ..AiRequest::default()
    }
}

pub fn reading() -> AiReading {
    let day = jiff::civil::date(2026, 12, 10);
    let period = Period::running_semester(day);
    request().reading(&LEF, period, &TimeZone::UTC).unwrap()
}
