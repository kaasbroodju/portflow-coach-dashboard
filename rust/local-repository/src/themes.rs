//! The themes of the user, and what was found of them (spec 089).

use domain::{
    Skill, StoreError, Theme, ThemeDraft, ThemeOutcome, ThemeProposal, ThemeResult, ThemeStore,
    WaitingRequest, hides_unready_requests,
};
use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde_json::{Value, json};

use crate::Database;
use crate::database::all;
use crate::requests::unready;

const THEMES: &str = "SELECT id, title, description, skills, active, updated_at FROM themes";

fn theme(row: &Row) -> rusqlite::Result<Theme> {
    let skills: String = row.get(3)?;
    let skills = skills.split(',').filter(|code| !code.is_empty());
    Ok(Theme {
        id: row.get(0)?,
        title: row.get(1)?,
        description: row.get(2)?,
        skills: skills.map(Into::into).collect(),
        is_active: row.get(4)?,
        updated_at: row.get(5)?,
    })
}

pub fn themes(db: &Connection) -> rusqlite::Result<Vec<Theme>> {
    all(
        db,
        &format!("{THEMES} ORDER BY title COLLATE NOCASE, id"),
        theme,
    )
}

fn save(
    db: &Connection,
    id: Option<i64>,
    draft: &ThemeDraft,
    now: Timestamp,
) -> rusqlite::Result<i64> {
    let (skills, now) = (draft.skills.join(","), now.to_string());
    let values = params![
        draft.title,
        draft.description,
        skills,
        draft.is_active,
        now,
        id
    ];
    if id.is_some() {
        let changed = db.execute(
            "UPDATE themes SET title = ?1, description = ?2, skills = ?3, active = ?4,
                 updated_at = ?5 WHERE id = ?6",
            values,
        )?;
        if changed > 0 {
            return Ok(id.unwrap_or_default());
        }
    }
    db.execute(
        "INSERT INTO themes (title, description, skills, active, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
        &values[..5],
    )?;
    Ok(db.last_insert_rowid())
}

fn delete(db: &Connection, id: i64) -> rusqlite::Result<()> {
    db.execute("DELETE FROM themes WHERE id = ?1", [id])?;
    Ok(())
}

impl ThemeStore for Database {
    fn themes(&self) -> Result<Vec<Theme>, StoreError> {
        Ok(themes(&self.shown_connection())?)
    }

    fn theme_as_written(&self, id: i64) -> Result<Option<Theme>, StoreError> {
        let db = self.connection();
        let found = db.query_row(&format!("{THEMES} WHERE id = ?1"), [id], theme);
        Ok(found.optional()?)
    }

    fn save_theme(
        &self,
        id: Option<i64>,
        draft: &ThemeDraft,
        now: Timestamp,
    ) -> Result<i64, StoreError> {
        Ok(save(&self.connection(), id, draft, now)?)
    }

    fn delete_theme(&self, id: i64) -> Result<(), StoreError> {
        Ok(delete(&self.connection(), id)?)
    }

    fn theme_results(&self, request: i64) -> Result<Vec<ThemeResult>, StoreError> {
        let db = self.shown_connection();
        let mut results = db.prepare(
            "SELECT theme_id, skill, outcome, quote, source, unreadable, model, theme_version,
                 material_version
             FROM theme_checks WHERE review_request_id = ?1",
        )?;
        let results = results.query_map([request], |row| {
            let (outcome, unreadable): (String, String) = (row.get(2)?, row.get(5)?);
            Ok(ThemeResult {
                theme: row.get(0)?,
                skill: row.get(1)?,
                outcome: ThemeOutcome::of(&outcome),
                quote: row.get(3)?,
                source: row.get(4)?,
                unreadable: serde_json::from_str(&unreadable).unwrap_or_default(),
                model: row.get(6)?,
                theme_version: row.get(7)?,
                material_version: row.get(8)?,
            })
        })?;
        Ok(results.collect::<rusqlite::Result<_>>()?)
    }

    fn save_theme_result(&self, request: i64, result: &ThemeResult) -> Result<(), StoreError> {
        self.connection().execute(
            "INSERT OR REPLACE INTO theme_checks (theme_id, review_request_id, skill, outcome,
                 quote, source, unreadable, model, theme_version, material_version)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                result.theme,
                request,
                result.skill,
                result.outcome.key(),
                result.quote,
                result.source,
                json!(result.unreadable).to_string(),
                result.model,
                result.theme_version,
                result.material_version,
            ],
        )?;
        Ok(())
    }

    fn accept_proposal(
        &self,
        question: i64,
        place: usize,
        skills: &[Skill],
        now: Timestamp,
    ) -> Result<(), StoreError> {
        let mut connection = self.connection();
        let db = connection.transaction()?;
        let sql = "SELECT items FROM ask_turns WHERE id = ?1";
        let items: String = db.query_row(sql, [question], |row| row.get(0))?;
        let mut items: Vec<Value> = serde_json::from_str(&items)?;
        let mut proposals = items
            .iter_mut()
            .filter(|item| item.get("voorstel").is_some());
        let item = proposals
            .nth(place)
            .ok_or("Dit voorstel bestaat niet meer.")?;
        let Some(proposal) = proposal(item).filter(|proposal| !proposal.is_saved) else {
            return Ok(());
        };
        let saved = match (proposal.is_removal, proposal.replaces) {
            (true, replaces) => {
                if let Some(theme) = replaces {
                    delete(&db, theme)?;
                }
                json!("verwijderd")
            }
            (false, replaces) => {
                let draft = proposal.draft.checked(skills)?;
                // A theme that is gone meanwhile comes back as a new one.
                json!(save(&db, replaces, &draft, now)?)
            }
        };
        item["opgeslagen"] = saved;
        let items = Value::from(items).to_string();
        let sql = "UPDATE ask_turns SET items = ?1 WHERE id = ?2";
        db.execute(sql, params![items, question])?;
        Ok(db.commit()?)
    }

    fn waiting_requests(&self) -> Result<Vec<WaitingRequest>, StoreError> {
        let hides = hides_unready_requests(self);
        let sql = "SELECT review_request_id, title,
                       EXISTS (SELECT 1 FROM ai_advice a
                               WHERE a.review_request_id = r.review_request_id)
                   FROM received_requests r
                   WHERE status IN ('not_started', 'in_progress')
                       AND EXISTS (SELECT 1 FROM evaluations e
                                   WHERE e.review_request_id = r.review_request_id)
                   ORDER BY created_at, review_request_id";
        let db = self.shown_connection();
        let unready = unready(&db, hides)?;
        let mut waiting = all(&db, sql, |row| {
            Ok(WaitingRequest {
                id: row.get(0)?,
                title: row.get(1)?,
                has_overview: row.get(2)?,
            })
        })?;
        waiting.retain(|request| !unready.contains(&request.id));
        Ok(waiting)
    }
}

/// As the Python app keeps it, among the results of a question.
pub fn proposal(item: &Value) -> Option<ThemeProposal> {
    let proposal = item.get("voorstel")?;
    let text = |key: &str| proposal[key].as_str().unwrap_or_default().into();
    let skills = proposal["vaardigheden"].as_array().into_iter().flatten();
    Some(ThemeProposal {
        draft: ThemeDraft {
            title: text("titel"),
            description: text("beschrijving"),
            skills: skills
                .filter_map(|code| Some(code.as_str()?.into()))
                .collect(),
            is_active: true,
        },
        replaces: proposal["vervangt"].as_i64(),
        is_removal: proposal["verwijderen"] == true,
        is_saved: item.get("opgeslagen").is_some_and(|saved| !saved.is_null()),
    })
}

pub fn proposal_json(proposal: &ThemeProposal) -> Value {
    let draft = &proposal.draft;
    let mut item = json!({"voorstel": {
        "titel": draft.title, "beschrijving": draft.description, "vaardigheden": draft.skills,
        "vervangt": proposal.replaces, "verwijderen": proposal.is_removal,
    }});
    if proposal.is_saved {
        item["opgeslagen"] = true.into();
    }
    item
}
