//! Evidence with its feedback and files (docs/portflow-API-reverse-engineer.md, §4.7-§4.11).

#[cfg(test)]
mod tests;

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

use domain::{
    CollectedEvidence, DownloadError, EvidenceComment, EvidenceDetail, EvidenceFile, FetchError,
    Fetched, FileLinks, FoundComment, PortflowEvidence, Token,
};
use reqwest::Url;
use serde_json::Value;

use crate::Portflow;
use crate::students::{list, text};

/// A video can be large, on a slow connection.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(15 * 60);
const MOST_BYTES: u64 = 1024 * 1024 * 1024;
const CHUNK: usize = 1024 * 1024;
/// The pages of comments are never full, so this only guards against going on forever.
const MOST_PAGES: usize = 20;

impl PortflowEvidence for Portflow {
    fn collections(&self, token: &Token, portfolio: i64) -> Fetched<Vec<(i64, String)>> {
        let path = format!("/portfolios/{portfolio}/collections");
        let collections = self.fetch_pages(&path, token)?;
        let collections = collections
            .iter()
            .filter_map(|found| Some((found["id"].as_i64()?, text(&found["name"]))));
        Ok(collections.collect())
    }

    fn collected(
        &self,
        token: &Token,
        portfolio: i64,
        collection: i64,
    ) -> Fetched<Vec<CollectedEvidence>> {
        let path = format!("/portfolios/{portfolio}/collections/{collection}/evidence");
        let entries = self.fetch_pages(&path, token)?;
        Ok(entries.iter().filter_map(collected).collect())
    }

    fn comments(&self, token: &Token, portfolio: i64, evidence: i64) -> Fetched<Vec<FoundComment>> {
        let path = format!("/portfolios/{portfolio}/evidence/{evidence}/comments");
        let comments = self.fetch_until_repeated(&path, token)?;
        let comments = comments.iter().filter_map(|raw| {
            Some(FoundComment {
                comment: comment(raw, evidence, None)?,
                has_replies: raw["child_count"].as_i64().is_some_and(|count| count > 0),
            })
        });
        Ok(comments.collect())
    }

    fn replies(
        &self,
        token: &Token,
        portfolio: i64,
        to: &EvidenceComment,
    ) -> Fetched<Vec<EvidenceComment>> {
        let path = format!("/portfolios/{portfolio}/comments/{}/children", to.id);
        let replies = self.fetch_until_repeated(&path, token)?;
        let replies = replies
            .iter()
            .filter_map(|raw| comment(raw, to.evidence_id, Some(to)));
        Ok(replies.filter(|reply| reply.id != to.id).collect())
    }

    fn evidence_detail(
        &self,
        token: &Token,
        portfolio: i64,
        evidence: i64,
    ) -> Fetched<EvidenceDetail> {
        let path = format!("/portfolios/{portfolio}/evidence/{evidence}");
        let answer = self.get_once(&path, token)?;
        Ok(detail(&answer, portfolio))
    }

    fn file_links(&self, token: &Token, portfolio: i64, file: i64) -> Fetched<FileLinks> {
        let path = format!("/portfolios/{portfolio}/evidence-version-files/{file}/preview-url");
        Ok(file_links(&self.get_once(&path, token)?))
    }

    fn download(&self, link: &str, to: &Path) -> Result<String, DownloadError> {
        if !is_storage(link) {
            return Err(DownloadError::NotShown);
        }
        self.save(link, to)
    }
}

impl Portflow {
    /// Without the token, and without following redirects. Gives the type of the file.
    fn save(&self, link: &str, to: &Path) -> Result<String, DownloadError> {
        let request = self.client().get(link).timeout(DOWNLOAD_TIMEOUT);
        let mut response = request.send().map_err(|_| DownloadError::Failed)?;
        if response.status().as_u16() != 200 {
            return Err(DownloadError::Failed);
        }
        let mime = response.headers().get("content-type");
        let mime = mime.and_then(|mime| mime.to_str().ok()).unwrap_or_default();
        let mime = mime.split(';').next().unwrap_or_default().trim();
        let mime = mime.to_lowercase();
        let copied = copy(&mut response, to);
        if copied.is_err() {
            let _ = fs::remove_file(to);
        }
        copied.map(|()| mime)
    }
}

fn copy(from: &mut impl Read, to: &Path) -> Result<(), DownloadError> {
    let mut file = File::create(to).map_err(|_| DownloadError::Failed)?;
    let mut chunk = vec![0; CHUNK];
    let mut size = 0;
    loop {
        let read = from.read(&mut chunk).map_err(|_| DownloadError::Failed)?;
        if read == 0 {
            return Ok(());
        }
        size += read as u64;
        if size > MOST_BYTES {
            return Err(DownloadError::TooLarge);
        }
        file.write_all(&chunk[..read])
            .map_err(|_| DownloadError::Failed)?;
    }
}

/// Only the signed links of Portflow's own storage are followed.
fn is_storage(link: &str) -> bool {
    let Ok(link) = Url::parse(link) else {
        return false;
    };
    let host = link.host_str().unwrap_or_default();
    link.scheme() == "https" && host.starts_with("portflow-") && host.ends_with(".amazonaws.com")
}

fn collected(entry: &Value) -> Option<CollectedEvidence> {
    let evidence = &entry["evidence"];
    Some(CollectedEvidence {
        id: evidence["id"].as_i64()?,
        name: text(&evidence["name"]),
        kind: text(&evidence["latest_version_type"]),
        created_at: text(&evidence["created_at"]),
        updated_at: text(&evidence["latest_version_created_at"]),
        goals: list(&evidence["goals"])
            .map(|goal| text(&goal["name"]))
            .collect(),
    })
}

/// None for a hidden comment. A reply without a version has the one of its parent (spec 043, F1).
pub(crate) fn comment(
    raw: &Value,
    evidence: i64,
    parent: Option<&EvidenceComment>,
) -> Option<EvidenceComment> {
    if raw["hidden"] == true {
        return None;
    }
    Some(EvidenceComment {
        id: raw["id"].as_i64()?,
        evidence_id: evidence,
        parent_id: parent.map(|parent| parent.id),
        kind: text(&raw["comment_type"]),
        text: text(&raw["text"]),
        created_at: text(&raw["created_at"]),
        author_id: raw["created_by"]["id"].as_i64(),
        author_name: text(&raw["created_by"]["name"]),
        author_role: text(&raw["created_by_role"]),
        version: raw["evidence_version"]["version_number"]
            .as_i64()
            .or_else(|| parent?.version),
    })
}

fn detail(evidence: &Value, portfolio: i64) -> EvidenceDetail {
    let version = &evidence["latest_version"];
    let kind = match text(&evidence["latest_version_type"]) {
        kind if kind.is_empty() => text(&version["version_type"]),
        kind => kind,
    };
    let mut detail = EvidenceDetail {
        portfolio,
        name: text(&evidence["name"]),
        kind,
        description: text(&evidence["description"]),
        ..EvidenceDetail::default()
    };
    for part in list(&version["files"]) {
        let written = &part["free_text"];
        detail.text += &text(&written["free_text"]);
        detail.images += list(&written["images"]).count();
        let urls = ["url", "link"].map(|key| &part[key]);
        let mut urls = urls.into_iter().flat_map(|url| [url, &url["url"]]);
        let url = urls.find_map(|url| {
            let url = url.as_str()?;
            (url.starts_with("http://") || url.starts_with("https://")).then_some(url)
        });
        detail.url = url.map(Into::into).or(detail.url);
        let file = &part["file"];
        if let Some(id) = part["id"].as_i64().filter(|_| file.is_object()) {
            let names = [&file["file_name"], &part["display_name"]].map(text);
            let name = names.into_iter().find(|name| !name.is_empty());
            detail.files.push(EvidenceFile {
                id,
                name: name.unwrap_or_else(|| "bestand".into()),
                mime: text(&file["type"]),
            });
        }
    }
    detail
}

/// For a video, of which Portflow makes no preview, the original is shown.
fn file_links(answer: &Value) -> FileLinks {
    let link = |key: &str| {
        let link = answer[key].as_str().filter(|link| is_storage(link))?;
        Some(link.to_string())
    };
    let preview = || link("preview_url").or_else(|| link("object_url"));
    let shown = if answer["preview_state"] == "available" {
        preview()
    } else {
        None
    };
    let is_video = answer["mime_class"] == "video";
    FileLinks {
        shown: shown.or_else(|| link("download_url").filter(|_| is_video)),
        original: link("download_url"),
    }
}

impl Portflow {
    /// For lists that ignore the number of the page: goes on until a page is the same as the
    /// one before it.
    pub(crate) fn fetch_until_repeated(&self, path: &str, token: &Token) -> Fetched<Vec<Value>> {
        let mut items: Vec<Value> = Vec::new();
        let mut before = 0;
        for page in 1..=MOST_PAGES {
            let path = format!("{path}?page={page}&per_page=50");
            let Value::Array(found) = self.fetch(&path, token)? else {
                return Err(FetchError::Failed);
            };
            let ids = |items: &[Value]| -> Vec<Value> {
                items.iter().map(|item| item["id"].clone()).collect()
            };
            if found.is_empty() || (page > 1 && ids(&found) == ids(&items[before..])) {
                break;
            }
            before = items.len();
            items.extend(found);
        }
        Ok(items)
    }
}
