//! One database for this app and the Python app (spec 085, F4). Before, this app worked on a copy.

use std::fs;
use std::path::Path;

use domain::{LEF, StoreError, ThemeOutcome, ThemeResult, ThemeStore, request_themes};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use rusqlite::{Connection, params};

use crate::Database;
use crate::database::all;

const MERGE: &str = include_str!("merge.sql");
/// As the Python app names it.
const BACKUPS: &str = "reservekopieen";

impl Database {
    /// Opens the database `shared`. What is in `own`, the copy that this app used before, comes
    /// to it once. Both are kept as a backup without the token.
    pub fn open_shared(shared: &Path, own: &Path, now: Timestamp) -> Result<Self, StoreError> {
        if own.exists() {
            if shared.exists() {
                let folder = shared.parent().unwrap_or(Path::new("")).join(BACKUPS);
                let moment = TimeZone::system().to_datetime(now);
                let moment = moment.strftime("%Y-%m-%d-%H%M%S%.3f");
                for (path, what) in [(shared, "samenvoegen"), (own, "samenvoegen-rust")] {
                    Self::copy(
                        path,
                        &folder.join(format!("dashboard-{moment}-{what}.sqlite3")),
                    )?;
                }
                // The same tables and columns in both.
                drop(Self::open(shared)?);
                drop(Self::open(own)?);
                merge(shared, own)?;
                fs::remove_file(own)?;
            } else {
                fs::rename(own, shared)?;
            }
        }
        let database = Self::open(shared)?;
        database.take_over_theme_results()?;
        Ok(database)
    }

    /// What the Python app found about the themes, so that it need not be done again. That app did
    /// not look whether a text had changed, so it counts for the texts as they are now.
    fn take_over_theme_results(&self) -> Result<(), StoreError> {
        const DONE: &str = "theme_results_taken_over";
        let results: Vec<(i64, ThemeResult)> = {
            let db = self.connection();
            let has_work =
                "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE name = 'theme_results')
                            AND NOT EXISTS (SELECT 1 FROM settings WHERE key = ?1)";
            if !db.query_row(has_work, [DONE], |row| row.get(0))? {
                return Ok(());
            }
            all(
                &db,
                "SELECT review_request_id, theme_id, skill, outcome, quote, source, unreadable,
                        model, theme_updated
                 FROM theme_results r WHERE NOT EXISTS (SELECT 1 FROM theme_checks c
                     WHERE c.theme_id = r.theme_id AND c.skill = r.skill
                         AND c.review_request_id = r.review_request_id)
                 ORDER BY review_request_id",
                |row| {
                    let unreadable: String = row.get(6)?;
                    let outcome: String = row.get(3)?;
                    let result = ThemeResult {
                        theme: row.get(1)?,
                        skill: row.get(2)?,
                        outcome: ThemeOutcome::of(&outcome),
                        quote: row.get(4)?,
                        source: row.get(5)?,
                        unreadable: serde_json::from_str(&unreadable).unwrap_or_default(),
                        model: row.get(7)?,
                        theme_version: row.get(8)?,
                        material_version: String::new(),
                    };
                    Ok((row.get(0)?, result))
                },
            )?
        };
        for of_request in results.chunk_by(|one, other| one.0 == other.0) {
            let request = of_request[0].0;
            for skill in request_themes(self, &LEF, request)?.skills {
                let code = skill.material.skill.code;
                for (_, result) in of_request.iter().filter(|(_, result)| result.skill == code) {
                    let result = ThemeResult {
                        material_version: skill.material.version.clone(),
                        ..result.clone()
                    };
                    self.save_theme_result(request, &result)?;
                }
            }
        }
        let sql = "INSERT INTO settings (key, value) VALUES (?1, '1')";
        self.connection().execute(sql, [DONE])?;
        Ok(())
    }
}

/// All or nothing.
fn merge(shared: &Path, own: &Path) -> Result<(), StoreError> {
    let mut connection = Connection::open(shared)?;
    connection.pragma_update(None, "foreign_keys", true)?;
    connection.pragma_update(None, "secure_delete", true)?;
    let own = own.to_str().ok_or("the path is not valid text")?;
    connection.execute("ATTACH ?1 AS own", params![own])?;
    let db = connection.transaction()?;
    db.execute_batch(MERGE)?;
    Ok(db.commit()?)
}
