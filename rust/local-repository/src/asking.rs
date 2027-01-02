//! The conversations of the page Vragen, and what its cards need (spec 088).

use domain::{
    AskedQuestion, AskingStore, AskingTalk, CardStore, Fit, FoundResult, QuestionEnd,
    QuestionState, SearchStep, SearchedNote, StoreError, StudentLine, ThemeProposal,
    WrittenEvaluation, talk_title,
};
use jiff::Timestamp;
use rusqlite::{OptionalExtension, Row, params};
use serde_json::{Map, Value, json};

use crate::Database;
use crate::database::all;
use crate::requests::written_where;
use crate::searching::{NOTES, note};
use crate::themes::{proposal, proposal_json};

const CLOSED: &str = "Het dashboard is afgesloten terwijl deze vraag liep.";

fn state_text(state: QuestionState) -> &'static str {
    match state {
        QuestionState::Running => "running",
        QuestionState::Done => "done",
        QuestionState::Stopped => "stopped",
        QuestionState::Failed => "error",
    }
}

impl AskingStore for Database {
    fn asking_talks(&self) -> Result<Vec<AskingTalk>, StoreError> {
        let db = self.shown_connection();
        let sql = "SELECT id, title, used_at FROM ask_talks ORDER BY used_at DESC, id DESC";
        Ok(all(&db, sql, |row| {
            Ok(AskingTalk {
                id: row.get(0)?,
                title: row.get(1)?,
                used_at: row.get(2)?,
            })
        })?)
    }

    fn questions(&self, talk: i64) -> Result<Vec<AskedQuestion>, StoreError> {
        let db = self.shown_connection();
        let mut questions = db.prepare(
            "SELECT id, talk_id, question, state, answer, error, steps, items FROM ask_turns
             WHERE talk_id = ?1 ORDER BY id",
        )?;
        let questions = questions.query_map([talk], question)?;
        Ok(questions.collect::<rusqlite::Result<_>>()?)
    }

    fn add_question(
        &self,
        talk: Option<i64>,
        question: &str,
        model: &str,
        now: Timestamp,
    ) -> Result<(i64, i64), StoreError> {
        let now = now.to_string();
        let mut connection = self.connection();
        let db = connection.transaction()?;
        let talk = match talk {
            Some(talk) => {
                let used = "UPDATE ask_talks SET used_at = ?1 WHERE id = ?2";
                db.execute(used, params![now, talk])?;
                talk
            }
            None => {
                let new = "INSERT INTO ask_talks (title, used_at) VALUES (?1, ?2)";
                db.execute(new, params![talk_title(question), now])?;
                db.last_insert_rowid()
            }
        };
        db.execute(
            "INSERT INTO ask_turns (talk_id, question, state, model, asked_at)
             VALUES (?1, ?2, 'running', ?3, ?4)",
            params![talk, question, model, now],
        )?;
        let question = db.last_insert_rowid();
        db.commit()?;
        Ok((talk, question))
    }

    fn save_progress(
        &self,
        question: i64,
        steps: &[SearchStep],
        found: &[FoundResult],
        proposals: &[ThemeProposal],
    ) -> Result<(), StoreError> {
        let steps = Value::from_iter(steps.iter().map(step_json)).to_string();
        let found = found.iter().map(found_json);
        let found = Value::from_iter(found.chain(proposals.iter().map(proposal_json))).to_string();
        self.connection().execute(
            "UPDATE ask_turns SET steps = ?1, items = ?2 WHERE id = ?3",
            params![steps, found, question],
        )?;
        Ok(())
    }

    fn end_question(&self, question: i64, end: &QuestionEnd) -> Result<(), StoreError> {
        let seconds = i64::try_from(end.seconds).ok();
        let state = state_text(end.state);
        self.connection().execute(
            "UPDATE ask_turns SET state = ?1, answer = ?2, error = ?3, seconds = ?4 WHERE id = ?5",
            params![state, end.answer, end.problem, seconds, question],
        )?;
        Ok(())
    }

    fn close_unfinished(&self) -> Result<(), StoreError> {
        self.connection().execute(
            "UPDATE ask_turns SET state = 'stopped', error = ?1 WHERE state = 'running'",
            [CLOSED],
        )?;
        Ok(())
    }

    fn delete_talk(&self, talk: i64) -> Result<(), StoreError> {
        let sql = "DELETE FROM ask_talks WHERE id = ?1";
        self.connection().execute(sql, [talk])?;
        Ok(())
    }
}

impl CardStore for Database {
    fn loose_evaluation(&self, id: i64) -> Result<Option<(i64, WrittenEvaluation)>, StoreError> {
        let db = self.shown_connection();
        let sql = "SELECT student_id FROM evaluations WHERE id = ?1";
        let student = db.query_row(sql, [id], |row| row.get(0)).optional()?;
        let written = written_where(&db, "id = ?1", [id])?.into_iter().next();
        Ok(student.zip(written))
    }

    fn place_of_comment(&self, id: i64) -> Result<Option<(i64, i64)>, StoreError> {
        let db = self.shown_connection();
        let sql = "SELECT student_id, evidence_id FROM evidence_comments WHERE comment_id = ?1";
        let place = db.query_row(sql, [id], |row| Ok((row.get(0)?, row.get(1)?)));
        Ok(place.optional()?)
    }

    fn note(&self, id: i64) -> Result<Option<SearchedNote>, StoreError> {
        let db = self.shown_connection();
        let sql = format!("{NOTES} WHERE n.id = ?1");
        Ok(db.query_row(&sql, [id], note).optional()?)
    }

    fn student_line(&self, id: i64) -> Result<Option<StudentLine>, StoreError> {
        let db = self.shown_connection();
        let student = db.query_row(
            "SELECT s.name, s.semester, q.full_name, c.name FROM students s
             LEFT JOIN squads q ON q.id = s.squad_id LEFT JOIN staff c ON c.id = s.coach_id
             WHERE s.id = ?1",
            [id],
            |row| {
                Ok(StudentLine {
                    name: row.get(0)?,
                    semester: row.get(1)?,
                    squad: row.get(2)?,
                    coach: row.get(3)?,
                })
            },
        );
        Ok(student.optional()?)
    }
}

fn question(row: &Row) -> rusqlite::Result<AskedQuestion> {
    let list = |place| -> rusqlite::Result<Vec<Value>> {
        let text: String = row.get(place)?;
        // What cannot be read is left out.
        Ok(serde_json::from_str(&text).unwrap_or_default())
    };
    let state: String = row.get(3)?;
    let items = list(7)?;
    Ok(AskedQuestion {
        id: row.get(0)?,
        talk: row.get(1)?,
        question: row.get(2)?,
        state: match &*state {
            "running" => QuestionState::Running,
            "done" => QuestionState::Done,
            "stopped" => QuestionState::Stopped,
            _ => QuestionState::Failed,
        },
        answer: row.get(4)?,
        problem: row.get(5)?,
        steps: list(6)?.iter().map(step).collect(),
        found: items.iter().filter_map(found).collect(),
        proposals: items.iter().filter_map(proposal).collect(),
    })
}

fn text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(values) => values.iter().map(text).collect::<Vec<_>>().join(", "),
        Value::Null => String::new(),
        value => value.to_string(),
    }
}

fn step(saved: &Value) -> SearchStep {
    let count = |key: &str| usize::try_from(saved[key].as_u64()?).ok();
    let values = saved["waarden"].as_object().into_iter().flatten();
    SearchStep {
        function: text(&saved["functie"]),
        values: values
            .map(|(key, value)| (key.clone(), text(value)))
            .collect(),
        total: count("totaal"),
        read: count("gelezen"),
        without_text: count("zonder_tekst").unwrap_or_default(),
        not_looked_at: saved["niet_bekeken"].as_str().map(Into::into),
        // The Python app has the message here.
        has_failed: !matches!(saved["fout"], Value::Null | Value::Bool(false)),
    }
}

fn step_json(step: &SearchStep) -> Value {
    let values = step.values.iter();
    let values = values.map(|(key, value)| (key.clone(), json!(value)));
    json!({
        "functie": step.function, "waarden": Value::Object(Map::from_iter(values)),
        "totaal": step.total, "fout": step.has_failed, "gelezen": step.read,
        "zonder_tekst": step.without_text, "niet_bekeken": step.not_looked_at,
    })
}

fn found(saved: &Value) -> Option<FoundResult> {
    Some(FoundResult {
        number: saved["nummer"].as_str()?.into(),
        fit: saved["uitkomst"].as_str().map(|verdict| Fit {
            is_sure: verdict == "ja",
            quote: text(&saved["citaat"]),
            criterion: text(&saved["criterium"]),
        }),
    })
}

fn found_json(found: &FoundResult) -> Value {
    let number = &found.number;
    match &found.fit {
        Some(fit) => json!({
            "nummer": number, "uitkomst": if fit.is_sure { "ja" } else { "mogelijk" },
            "citaat": fit.quote, "criterium": fit.criterion,
        }),
        None => json!({"nummer": number}),
    }
}
