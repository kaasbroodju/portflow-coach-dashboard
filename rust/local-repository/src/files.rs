//! The files of students that were opened, in a folder next to the database (spec 038).

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use domain::KeptFiles;
use serde_json::{Value, json};

const KEPT: Duration = Duration::from_secs(30 * 24 * 3600);
/// A file without a description may be one that is being downloaded.
const BUSY: Duration = Duration::from_secs(3600);

/// What may be opened in the dashboard, with its extension.
const TYPES: [(&str, &str); 10] = [
    ("application/pdf", "pdf"),
    ("image/png", "png"),
    ("image/jpeg", "jpg"),
    ("image/gif", "gif"),
    ("image/webp", "webp"),
    ("image/bmp", "bmp"),
    ("video/mp4", "mp4"),
    ("video/webm", "webm"),
    ("video/quicktime", "mov"),
    ("video/ogg", "ogv"),
];

/// Each file has a description next to it: "101-21.json". Its time says when the file was last
/// opened.
pub struct FileFolder {
    folder: PathBuf,
    downloads: AtomicUsize,
}

impl FileFolder {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            downloads: AtomicUsize::new(0),
        }
    }

    fn description(&self, portfolio: i64, file: i64) -> PathBuf {
        self.folder.join(format!("{portfolio}-{file}.json"))
    }

    /// Removes the files that were not opened for 30 days (F7). Gives how many.
    pub fn clean_up(&self, now: SystemTime) -> io::Result<usize> {
        let age = |path: &Path| {
            let changed = fs::metadata(path).and_then(|data| data.modified()).ok();
            changed.and_then(|changed| now.duration_since(changed).ok())
        };
        let paths = match fs::read_dir(&self.folder) {
            Ok(entries) => entries.map(|entry| Ok(entry?.path())),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(0),
            Err(error) => return Err(error),
        };
        let paths: Vec<PathBuf> = paths.collect::<io::Result<_>>()?;
        let is_description = |path: &Path| path.extension().is_some_and(|kind| kind == "json");
        let mut removed = 0;
        for path in paths.iter().filter(|path| is_description(path)) {
            if age(path).is_some_and(|age| age > KEPT) {
                fs::remove_file(path)?;
                removed += 1;
            }
        }
        for path in paths.iter().filter(|path| !is_description(path)) {
            let is_described = path.with_extension("json").exists();
            if !is_described && age(path).is_some_and(|age| age > BUSY) {
                fs::remove_file(path)?;
            }
        }
        Ok(removed)
    }
}

impl KeptFiles for FileFolder {
    fn find(&self, portfolio: i64, file: i64) -> Option<PathBuf> {
        let description = self.description(portfolio, file);
        let known: Value = serde_json::from_slice(&fs::read(&description).ok()?).ok()?;
        let mime = known["mime"].as_str()?;
        let (_, extension) = TYPES.iter().find(|(known, _)| *known == mime)?;
        let path = description.with_extension(extension);
        if !path.exists() {
            return None;
        }
        // Opened now.
        let opened = File::options().write(true).open(&description);
        let _ = opened.and_then(|file| file.set_modified(SystemTime::now()));
        Some(path)
    }

    fn new_download(&self) -> io::Result<PathBuf> {
        fs::create_dir_all(&self.folder)?;
        let number = self.downloads.fetch_add(1, Ordering::Relaxed);
        let name = format!("{}-{number}.deel", std::process::id());
        Ok(self.folder.join(name))
    }

    fn keep(
        &self,
        portfolio: i64,
        file: i64,
        mime: &str,
        download: &Path,
    ) -> io::Result<Option<PathBuf>> {
        let Some((_, extension)) = TYPES.iter().find(|(known, _)| *known == mime) else {
            fs::remove_file(download)?;
            return Ok(None);
        };
        let description = self.description(portfolio, file);
        let path = description.with_extension(extension);
        fs::rename(download, &path)?;
        let name = path.file_name().map(|name| name.to_string_lossy());
        fs::write(
            &description,
            json!({"file": name, "mime": mime}).to_string(),
        )?;
        Ok(Some(path))
    }
}

#[cfg(test)]
mod tests {
    //! Translated from tests/test_evidence_files.py.

    use tempfile::TempDir;

    use super::*;

    const DAY: Duration = Duration::from_secs(24 * 3600);

    fn kept(files: &FileFolder, file: i64) -> PathBuf {
        let download = files.new_download().unwrap();
        fs::write(&download, "inhoud").unwrap();
        let kept = files.keep(101, file, "application/pdf", &download);
        kept.unwrap().unwrap()
    }

    #[test]
    fn keeps_a_file_without_a_name_of_a_student() {
        let folder = TempDir::new().unwrap();
        let files = FileFolder::new(folder.path().join("bestanden"));
        assert_eq!(files.find(101, 21), None);
        let path = kept(&files, 21);
        assert_eq!(path.file_name().unwrap(), "101-21.pdf");
        assert_eq!(files.find(101, 21), Some(path));
        assert_eq!(files.find(202, 21), None);
    }

    #[test]
    fn does_not_keep_what_cannot_be_shown() {
        let folder = TempDir::new().unwrap();
        let files = FileFolder::new(folder.path().into());
        let download = files.new_download().unwrap();
        fs::write(&download, "<html>").unwrap();
        assert!(files.keep(1, 2, "text/html", &download).unwrap().is_none());
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);
    }

    #[test]
    fn files_that_were_not_opened_for_30_days_go() {
        let folder = TempDir::new().unwrap();
        let files = FileFolder::new(folder.path().into());
        let (old, recent) = (kept(&files, 21), kept(&files, 22));
        let opened = |file: i64, days: u32| {
            let description = files.description(101, file);
            let description = File::options().write(true).open(description).unwrap();
            let moment = SystemTime::now() - DAY * days;
            description.set_modified(moment).unwrap();
        };
        opened(21, 31);
        opened(22, 1);
        assert_eq!(files.clean_up(SystemTime::now()).unwrap(), 1);
        assert!(recent.exists());
        // The file itself was made just now.
        files.clean_up(SystemTime::now() + 2 * BUSY).unwrap();
        assert!(!old.exists() && recent.exists());

        opened(22, 31);
        files.find(101, 22).unwrap();
        assert_eq!(files.clean_up(SystemTime::now()).unwrap(), 0, "just opened");
    }

    #[test]
    fn there_may_be_no_folder() {
        let folder = TempDir::new().unwrap();
        let files = FileFolder::new(folder.path().join("bestanden"));
        assert_eq!(files.clean_up(SystemTime::now()).unwrap(), 0);
    }
}
