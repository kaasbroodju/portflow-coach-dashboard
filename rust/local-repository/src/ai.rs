//! What the AI gets to read, the overviews that it made, and what the dashboard did for it
//! (specs 040, 042, 067, 075).

use std::collections::{BTreeSet, HashMap};

use domain::{
    AiRequest, AiStore, KnownPeople, LogLine, LoggedLine, SavedOverview, SavedSkill, SavedText,
    SentCounts, Settings, StoreError, StoredTexts, Turn,
};
use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Map, Value, json};

use crate::Database;
use crate::database::all;
use crate::evidence::{evidence, staff_roles};
use crate::overview::USER_NAME;
use crate::requests::{comments, note, written_where};

const KEPT_LINES: i64 = 500;
/// Of a line in the log, in characters.
const LONGEST: usize = 300;

impl AiStore for Database {
    fn ai_request(&self, request: i64) -> Result<Option<AiRequest>, StoreError> {
        let user = self.setting(USER_NAME);
        let mut connection = self.shown_connection();
        let db = connection.transaction()?;
        let sql = "SELECT s.id, s.name FROM evaluations e JOIN students s ON s.id = e.student_id
                   WHERE e.review_request_id = ?1 LIMIT 1";
        let student = db.query_row(sql, [request], |row| Ok((row.get(0)?, row.get(1)?)));
        let Some((student, student_name)) = student.optional()? else {
            return Ok(None);
        };
        let evaluations = written_where(&db, "student_id = ?1", [student])?;
        let requests = evaluations.iter();
        let requests: BTreeSet<i64> = requests
            .filter_map(|written| written.evaluation.request_id)
            .collect();
        let mut notes = HashMap::new();
        let mut general = Vec::new();
        for request in requests {
            notes.extend(note(&db, student, request)?.map(|note| (request, note)));
            general.extend(comments(&db, student, request)?);
        }
        Ok(Some(AiRequest {
            id: request,
            student,
            texts: StoredTexts {
                student_name,
                staff: staff_roles(&db)?,
                evaluations,
                notes,
                comments: general,
            },
            evidence: evidence(&db, student)?,
            people: known_people(&db, user)?,
        }))
    }

    fn overview(&self, request: i64) -> Result<Option<SavedOverview>, StoreError> {
        let db = self.shown_connection();
        let sql = "SELECT model, service, created_at, seconds, advice, counts, prompt,
                          conversation, names, judgment
                   FROM ai_advice WHERE review_request_id = ?1";
        let overview = db.query_row(sql, [request], |row| {
            let json = |place| -> rusqlite::Result<Value> {
                let text: Option<String> = row.get(place)?;
                // What cannot be read is left out; asking again replaces it.
                Ok(serde_json::from_str(&text.unwrap_or_default()).unwrap_or_default())
            };
            let own = json(9)?;
            let skills = json(4)?;
            let skills = skills.as_array().into_iter().flatten();
            let turns = json(7)?;
            let turns = turns.as_array().into_iter().flatten();
            let names = json(8)?;
            let names = names.as_object().into_iter().flatten();
            Ok(SavedOverview {
                model: row.get(0)?,
                service: row.get(1)?,
                created_at: row.get(2)?,
                seconds: row.get(3)?,
                skills: skills.map(|skill| saved_skill(skill, &own)).collect(),
                counts: counts(&json(5)?),
                prompt: row.get(6)?,
                turns: turns.map(turn).collect(),
                names: names
                    .map(|(name, stands_for)| (name.clone(), text(stands_for)))
                    .collect(),
            })
        });
        Ok(overview.optional()?)
    }

    fn save_overview(&self, request: i64, overview: &SavedOverview) -> Result<(), StoreError> {
        let skills = overview.skills.iter().map(|skill| match &skill.text {
            SavedText::Overview(text) => {
                json!({"code": skill.code, "name": skill.name, "text": text})
            }
            SavedText::Advice {
                level,
                reasoning,
                missing,
                difference,
                ..
            } => json!({
                "code": skill.code, "name": skill.name, "level": level,
                "reasoning": reasoning, "missing": missing, "difference": difference,
            }),
        });
        let names = overview.names.iter();
        let names = names.map(|(name, stands_for)| (name.clone(), json!(stands_for)));
        let sent = &overview.counts;
        let counts = json!({
            "skills": sent.skills, "evidence": sent.evidence, "files": sent.files,
            "earlier": sent.earlier, "feedback": sent.feedback, "remarks": sent.remarks,
            "cut": sent.cut, "names_only": sent.names_only, "images": sent.images,
            "images_dropped": sent.images_dropped, "shortened": sent.shortened,
        });
        self.connection().execute(
            "INSERT OR REPLACE INTO ai_advice (review_request_id, model, created_at, advice,
                 counts, service, seconds, prompt, conversation, names, judgment)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, '{}')",
            params![
                request,
                overview.model,
                overview.created_at,
                Value::from_iter(skills).to_string(),
                counts.to_string(),
                overview.service,
                overview.seconds,
                overview.prompt,
                Value::from_iter(overview.turns.iter().map(turn_json)).to_string(),
                Value::Object(Map::from_iter(names)).to_string(),
            ],
        )?;
        Ok(())
    }

    fn add_turn(&self, request: i64, turn: &Turn) -> Result<(), StoreError> {
        self.connection().execute(
            "UPDATE ai_advice SET conversation = json_insert(conversation, '$[#]', json(?2))
             WHERE review_request_id = ?1",
            params![request, turn_json(turn).to_string()],
        )?;
        Ok(())
    }

    fn log(&self, line: &LogLine) -> Result<(), StoreError> {
        let now = Timestamp::now().to_string();
        let (topic, text, detail) = (line.topic.text(), short(&line.text), short(&line.detail));
        let mut connection = self.connection();
        let db = connection.transaction()?;
        let is_same = "id = (SELECT MAX(id) FROM ai_log)
                       AND topic = ?2 AND ok = ?3 AND text = ?4 AND detail = ?5";
        let values = params![now, topic, line.is_ok, text, detail];
        let sql = format!("UPDATE ai_log SET at = ?1, times = times + 1 WHERE {is_same}");
        if !line.repeats || db.execute(&sql, values)? == 0 {
            db.execute(
                "INSERT INTO ai_log (at, topic, ok, text, detail) VALUES (?1, ?2, ?3, ?4, ?5)",
                values,
            )?;
            db.execute(
                "DELETE FROM ai_log WHERE id <= (SELECT MAX(id) FROM ai_log) - ?1",
                [KEPT_LINES],
            )?;
        }
        Ok(db.commit()?)
    }

    fn log_lines(&self) -> Result<Vec<LoggedLine>, StoreError> {
        let sql = "SELECT at, topic, ok, text, detail, times FROM ai_log ORDER BY id DESC";
        Ok(all(&self.shown_connection(), sql, |row| {
            Ok(LoggedLine {
                at: row.get(0)?,
                topic: row.get(1)?,
                is_ok: row.get(2)?,
                text: row.get(3)?,
                detail: row.get(4)?,
                times: row.get(5)?,
            })
        })?)
    }

    fn clear_log(&self) -> Result<(), StoreError> {
        self.connection().execute("DELETE FROM ai_log", [])?;
        Ok(())
    }
}

/// On one line.
fn short(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let text = words.join(" ");
    if text.chars().count() <= LONGEST {
        return text;
    }
    text.chars().take(LONGEST - 1).chain(['…']).collect()
}

/// A level can be stored as a number.
fn text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn saved_skill(skill: &Value, own: &Value) -> SavedSkill {
    let code = text(&skill["code"]);
    let own_level = &own[&code]["level"];
    SavedSkill {
        name: text(&skill["name"]),
        text: match &skill["text"] {
            Value::String(overview) => SavedText::Overview(overview.clone()),
            _ => SavedText::Advice {
                level: text(&skill["level"]),
                reasoning: text(&skill["reasoning"]),
                missing: text(&skill["missing"]),
                difference: text(&skill["difference"]),
                own_level: (!own_level.is_null()).then(|| text(own_level)),
            },
        },
        code,
    }
}

fn counts(stored: &Value) -> SentCounts {
    let count = |key: &str| stored[key].as_u64().unwrap_or_default() as usize;
    let names = stored["names_only"].as_array().into_iter().flatten();
    SentCounts {
        skills: count("skills"),
        evidence: count("evidence"),
        files: count("files"),
        earlier: count("earlier"),
        feedback: count("feedback"),
        remarks: count("remarks"),
        cut: count("cut"),
        names_only: names.map(text).collect(),
        images: count("images"),
        images_dropped: count("images_dropped"),
        shortened: count("shortened"),
    }
}

fn turn(stored: &Value) -> Turn {
    let question = text(&stored["question"]);
    Turn {
        sent: match &stored["question_anon"] {
            Value::String(sent) => sent.clone(),
            _ => question.clone(),
        },
        question,
        answer: text(&stored["answer"]),
        date: text(&stored["date"]),
        seconds: stored["seconds"].as_i64(),
    }
}

fn turn_json(turn: &Turn) -> Value {
    json!({
        "question": turn.question, "question_anon": turn.sent, "answer": turn.answer,
        "date": turn.date, "seconds": turn.seconds,
    })
}

/// Everyone whose name can be in what the AI reads.
pub(crate) fn known_people(db: &Connection, user: Option<String>) -> rusqlite::Result<KnownPeople> {
    let names = |sql: &str| all(db, sql, |row| row.get::<_, String>(0));
    Ok(KnownPeople {
        user,
        students: names("SELECT name FROM students ORDER BY id")?,
        staff: staff_roles(db)?,
        others: names(
            "SELECT name FROM (
                 SELECT 1 AS place, review_request_id AS a, 0 AS b, student_name AS name
                 FROM received_requests
                 UNION ALL SELECT 2, comment_id, 0, author_name FROM evidence_comments
                 UNION ALL SELECT 3, e.id, r.key, r.value
                 FROM evaluations e, json_each(e.open_reviewers) r
                 WHERE json_valid(e.open_reviewers) AND r.type = 'text'
                 UNION ALL SELECT 4, review_id, 0, author FROM review_comments
                 WHERE role != 'self'
                 UNION ALL SELECT 5, id, 0, assessor FROM evaluations WHERE assessor IS NOT NULL
                 UNION ALL SELECT 6, invitation_id, 0, student_name FROM feedback_invitations
                 UNION ALL SELECT 7, invitation_id, comment_id, author_name
                 FROM feedback_messages
                 UNION ALL SELECT 8, f.invitation_id, p.key, json_extract(p.value, '$.name')
                 FROM feedback_invitations f, json_each(f.invitees) p
                 WHERE json_valid(f.invitees) AND json_extract(p.value, '$.name') IS NOT NULL
             ) WHERE name != '' ORDER BY place, a, b",
        )?,
    })
}
