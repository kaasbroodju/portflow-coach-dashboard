//! Translated from the parts of tests/test_evidence.py, test_feedback.py, test_evidence_detail.py
//! and test_evidence_files.py about reading the answers of Portflow. All names are invented.

use serde_json::json;
use tempfile::TempDir;

use super::*;
use crate::testing::{server, token};

const STORAGE: &str = "https://portflow-euw1-production-storage.s3.eu-west-1.amazonaws.com/x?s=1";

#[test]
fn evidence_with_its_goals() {
    let entries = json!([
        {"id": 1001, "evidence": {
            "id": 1, "name": "Verslag", "latest_version_type": "file",
            "created_at": "2026-10-07T09:00:00Z", "latest_version_created_at": "2026-10-08T09:00:00Z",
            "goals": [{"id": 0, "name": "Plannen"}, {"id": 1, "name": "Samenwerken"}]}},
        {"id": 1002, "evidence": null},
    ]);
    let (portflow, asked) = server(vec![(200, entries)]);
    let expected = CollectedEvidence {
        id: 1,
        name: "Verslag".into(),
        kind: "file".into(),
        created_at: "2026-10-07T09:00:00Z".into(),
        updated_at: "2026-10-08T09:00:00Z".into(),
        goals: vec!["Plannen".into(), "Samenwerken".into()],
    };
    assert_eq!(portflow.collected(&token(), 101, 5), Ok(vec![expected]));
    let path = asked.recv().unwrap();
    assert!(path.starts_with("/portfolios/101/collections/5/evidence?"));
}

fn raw_comment(id: i64, children: i64) -> Value {
    json!({
        "id": id, "comment_type": "comment", "text": "<p>Mooi</p>", "child_count": children,
        "created_at": "2026-10-02T10:00:00Z", "created_by_role": "coach",
        "created_by": {"id": 50, "name": "Joost Visser"}, "parent_id": null,
    })
}

#[test]
fn comments_with_their_version_until_a_page_is_the_same() {
    let mut versioned = raw_comment(300, 1);
    versioned["evidence_version"] = json!({"evidence_id": 10, "version_number": 2});
    let mut hidden = raw_comment(302, 0);
    hidden["hidden"] = json!(true);
    let page = json!([versioned, raw_comment(301, 0), hidden]);
    // These lists ignore the number of the page.
    let (portflow, asked) = server(vec![(200, page.clone()), (200, page)]);
    let found = portflow.comments(&token(), 101, 10).unwrap();
    assert_eq!(asked.iter().count(), 2);
    let shown: Vec<_> = found
        .iter()
        .map(|found| (found.comment.id, found.comment.version, found.has_replies))
        .collect();
    assert_eq!(shown, [(300, Some(2), true), (301, None, false)]);
    assert_eq!(found[0].comment.author_role, "coach");

    // A reply has the version of its parent.
    let answers = vec![(200, json!([raw_comment(400, 0)])), (200, json!([]))];
    let (portflow, _asked) = server(answers);
    let parent = &found[0].comment;
    let replies = portflow.replies(&token(), 101, parent).unwrap();
    assert_eq!(
        (replies[0].parent_id, replies[0].version),
        (Some(300), Some(2))
    );
    assert_eq!(replies[0].evidence_id, 10);
}

#[test]
fn the_text_of_a_piece_of_evidence() {
    let answer = json!({
        "id": 5, "name": "Reflectie week 6", "description": "", "latest_version_type": "free_text",
        "latest_version": {"files": [{"id": 1, "free_text": {
            "free_text": "<p>Ik heb <b>geleerd</b></p>", "images": [{"id": 1}]}}]},
    });
    let (portflow, _asked) = server(vec![(200, answer)]);
    let detail = portflow.evidence_detail(&token(), 101, 5).unwrap();
    assert_eq!((&*detail.kind, detail.images), ("free_text", 1));
    assert_eq!(detail.text_blocks()[0].text(), "Ik heb geleerd");
    assert!(detail.images_text().unwrap().contains("1 afbeelding;"));
    assert!(detail.files.is_empty());
    let (portflow, asked) = server(vec![(404, Value::Null)]);
    let missing = portflow.evidence_detail(&token(), 101, 5);
    assert_eq!(
        (missing, asked.iter().count()),
        (Err(FetchError::NotFound), 1)
    );
}

#[test]
fn the_files_and_the_link_of_a_piece_of_evidence() {
    let answer = json!({"name": "Demo", "latest_version_type": "file", "latest_version": {"files": [
        {"id": 21, "display_name": "x", "file": {"file_name": "sprint3.pptx", "type": "application/x"}},
        {"id": 22, "display_name": "bord.png", "file": {"type": "image/png"}},
        {"id": 23, "url": {"url": "https://voorbeeld.nl"}},
        {"id": 24, "link": "javascript:x()"},
    ]}});
    let detail = detail(&answer, 101);
    let files: Vec<_> = detail
        .files
        .iter()
        .map(|file| (file.id, &*file.name))
        .collect();
    assert_eq!(files, [(21, "sprint3.pptx"), (22, "bord.png")]);
    assert_eq!(detail.url.as_deref(), Some("https://voorbeeld.nl"));
}

#[test]
fn which_link_shows_a_file() {
    let original = format!("{STORAGE}&original");
    let pdf = json!({"mime_class": "ppt", "preview_state": "available",
        "download_url": original, "preview_url": STORAGE});
    let expected = FileLinks {
        shown: Some(STORAGE.into()),
        original: Some(original.clone()),
    };
    assert_eq!(file_links(&pdf), expected);
    let video = json!({"mime_class": "video", "preview_state": "inconvertible",
        "download_url": original});
    assert_eq!(file_links(&video).shown, Some(original.clone()));
    let zip = json!({"mime_class": "other", "preview_state": "inconvertible",
        "download_url": original});
    assert_eq!(file_links(&zip).shown, None);
    let elsewhere = json!({"preview_state": "available", "preview_url": "https://example.org/x"});
    assert_eq!(file_links(&elsewhere), FileLinks::default());
}

#[test]
fn only_the_storage_of_portflow() {
    assert!(is_storage(STORAGE));
    assert!(!is_storage("http://portflow-x.s3.amazonaws.com/a"));
    assert!(!is_storage(
        "https://evil.example.org/portflow-.amazonaws.com"
    ));
    assert!(!is_storage("https://portflow-x.amazonaws.com.example.org/"));
    let (portflow, asked) = server(vec![]);
    let folder = TempDir::new().unwrap();
    let to = folder.path().join("x");
    let refused = portflow.download("https://example.org/x", &to);
    assert_eq!(refused, Err(DownloadError::NotShown));
    assert_eq!(asked.iter().count(), 0);
}

#[test]
fn saves_a_file() {
    let folder = TempDir::new().unwrap();
    let to = folder.path().join("x");
    let (portflow, _asked) = server(vec![(200, json!("inhoud")), (403, Value::Null)]);
    let link = format!("{}/bestand", portflow.base_url());
    assert!(portflow.save(&link, &to).is_ok());
    assert_eq!(fs::read_to_string(&to).unwrap(), "\"inhoud\"");
    assert_eq!(portflow.save(&link, &to), Err(DownloadError::Failed));
}
