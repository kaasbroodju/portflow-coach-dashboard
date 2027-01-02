//! The index to search on words and on meaning (spec 088, F12 and F13).

use std::collections::{HashMap, HashSet};

use domain::{
    IndexCounts, IndexSource, IndexStore, IndexedStudent, Piece, ReadEvidence, Settings, Source,
    StoreError, joined_order, name_key, stem,
};
use rusqlite::{Connection, params};

use crate::Database;
use crate::ai::known_people;
use crate::database::all;
use crate::evidence::evidence;
use crate::requests::written_where;

impl IndexStore for Database {
    fn index_source(&self) -> Result<IndexSource, StoreError> {
        let user = self.setting("portflow_user_name");
        let mut connection = self.connection();
        let db = connection.transaction()?;
        let sql = "SELECT id, name FROM students WHERE is_demo = 0 ORDER BY id";
        let students = all(&db, sql, |row| Ok((row.get(0)?, row.get(1)?)))?;
        let students = students.into_iter().map(|(id, name)| {
            let own = "student_id = ?1 AND is_demo = 0 ORDER BY date, id";
            Ok(IndexedStudent {
                id,
                name,
                evaluations: written_where(&db, own, [id])?,
                evidence: evidence(&db, id)?,
            })
        });
        let waiting = "SELECT review_request_id FROM received_requests
                       WHERE status IN ('not_started', 'in_progress')";
        Ok(IndexSource {
            people: known_people(&db, user)?,
            students: students.collect::<rusqlite::Result<_>>()?,
            waiting: all(&db, waiting, |row| row.get(0))?.into_iter().collect(),
        })
    }

    fn read_evidence(&self) -> Result<Vec<ReadEvidence>, StoreError> {
        let sql = "SELECT student_id, evidence_id, version, text FROM index_evidence";
        Ok(all(&self.connection(), sql, |row| {
            Ok(ReadEvidence {
                student: row.get(0)?,
                evidence: row.get(1)?,
                version: row.get(2)?,
                text: row.get(3)?,
            })
        })?)
    }

    fn save_read_evidence(&self, read: &ReadEvidence) -> Result<(), StoreError> {
        self.connection().execute(
            "INSERT OR REPLACE INTO index_evidence (student_id, evidence_id, version, text)
             VALUES (?1, ?2, ?3, ?4)",
            params![read.student, read.evidence, read.version, read.text],
        )?;
        Ok(())
    }

    fn forget_read_evidence(&self, evidence: &[(i64, i64)]) -> Result<(), StoreError> {
        let mut connection = self.connection();
        let db = connection.transaction()?;
        for (student, evidence) in evidence {
            db.execute(
                "DELETE FROM index_evidence WHERE student_id = ?1 AND evidence_id = ?2",
                [student, evidence],
            )?;
        }
        Ok(db.commit()?)
    }

    fn save_pieces(&self, pieces: &[Piece]) -> Result<(), StoreError> {
        type Key = (String, String, u32);
        let mut connection = self.connection();
        let db = connection.transaction()?;
        let sql = "SELECT item, source, part, id, context, text FROM index_pieces";
        let known = all(&db, sql, |row| {
            let key: Key = (row.get(0)?, row.get(1)?, row.get(2)?);
            let value: (i64, String, String) = (row.get(3)?, row.get(4)?, row.get(5)?);
            Ok((key, value))
        })?;
        let mut known: HashMap<Key, (i64, String, String)> = known.into_iter().collect();
        let mut changed = Vec::new();
        let mut added = Vec::new();
        for piece in pieces {
            let key = (piece.item.clone(), piece.source.key().into(), piece.part);
            match known.remove(&key) {
                Some((_, context, text)) if context == piece.context && text == piece.text => {}
                Some((id, ..)) => changed.push((id, piece)),
                None => added.push(piece),
            }
        }
        for (id, ..) in known.values() {
            db.execute("DELETE FROM index_pieces WHERE id = ?1", [id])?;
        }
        for (id, piece) in changed {
            db.execute(
                "UPDATE index_pieces SET student_id = ?1, context = ?2, text = ?3, model = NULL,
                     vector = NULL WHERE id = ?4",
                params![piece.student, piece.context, piece.text, id],
            )?;
        }
        for piece in added {
            db.execute(
                "INSERT INTO index_pieces (student_id, item, source, part, context, text)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    piece.student,
                    piece.item,
                    piece.source.key(),
                    piece.part,
                    piece.context,
                    piece.text,
                ],
            )?;
        }
        take_over_vectors(&db)?;
        Ok(db.commit()?)
    }

    fn without_vector(&self, model: &str) -> Result<Vec<(i64, String)>, StoreError> {
        let db = self.connection();
        let mut pieces = db.prepare(
            "SELECT id, context || char(10, 10) || text FROM index_pieces
             WHERE vector IS NULL OR model != ?1 ORDER BY id",
        )?;
        let pieces = pieces.query_map([model], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(pieces.collect::<rusqlite::Result<_>>()?)
    }

    fn save_vectors(&self, model: &str, vectors: &[(i64, Vec<f32>)]) -> Result<(), StoreError> {
        let mut connection = self.connection();
        let db = connection.transaction()?;
        for (id, vector) in vectors {
            db.execute(
                "UPDATE index_pieces SET model = ?1, vector = ?2 WHERE id = ?3",
                params![model, stored(vector), id],
            )?;
        }
        Ok(db.commit()?)
    }

    fn forget_vectors(&self) -> Result<(), StoreError> {
        let sql = "UPDATE index_pieces SET model = NULL, vector = NULL";
        self.connection().execute(sql, [])?;
        Ok(())
    }

    fn index_counts(&self, model: &str) -> Result<IndexCounts, StoreError> {
        let sql = "SELECT COUNT(*), COUNT(*) FILTER (WHERE vector IS NOT NULL AND model = ?1)
                   FROM index_pieces";
        let counts = self.connection().query_row(sql, [model], |row| {
            Ok(IndexCounts {
                total: row.get(0)?,
                ready: row.get(1)?,
            })
        });
        Ok(counts?)
    }
}

/// The vectors that the Python app made of the same text in the same place. It is the same model,
/// so they need not be made again.
fn take_over_vectors(db: &Connection) -> rusqlite::Result<()> {
    let exists = "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE name = 'emb_chunks')";
    if !db.query_row(exists, [], |row| row.get(0))? {
        return Ok(());
    }
    type Found = (i64, [String; 4], String, Vec<u8>);
    let found: Vec<Found> = all(
        db,
        "SELECT p.id, p.context, p.text, c.context, c.text, c.model, c.search_vector
         FROM index_pieces p JOIN emb_chunks c
             ON c.item = p.item AND c.source = p.source AND c.part = p.part
         WHERE p.vector IS NULL AND c.search_vector IS NOT NULL AND c.model IS NOT NULL",
        |row| {
            let texts = [row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?];
            Ok((row.get(0)?, texts, row.get(5)?, row.get(6)?))
        },
    )?;
    let mut save = db.prepare("UPDATE index_pieces SET model = ?1, vector = ?2 WHERE id = ?3")?;
    for (id, texts, model, vector) in found {
        let [context, text, its_context, its_text] = texts.map(|text| without_numbers(&text));
        if context == its_context && text == its_text {
            let (parts, _) = vector.as_chunks::<4>();
            let parts: Vec<f32> = parts.iter().map(|part| f32::from_le_bytes(*part)).collect();
            save.execute(params![model, stored(&parts), id])?;
        }
    }
    Ok(())
}

/// The Python app gives a replaced name a number: "Medestudent 3".
fn without_numbers(text: &str) -> String {
    const LABELS: [&str; 3] = ["student", "Coach", "Gildemeester"];
    let mut short = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(digit) = rest.find(|letter: char| letter.is_ascii_digit()) {
        let (before, number) = rest.split_at(digit);
        let end = number.find(|letter: char| !letter.is_ascii_digit());
        let (number, after) = number.split_at(end.unwrap_or(number.len()));
        let label = before.strip_suffix(' ');
        let label = label.filter(|before| LABELS.iter().any(|label| before.ends_with(label)));
        short.push_str(label.unwrap_or(before));
        if label.is_none() {
            short.push_str(number);
        }
        rest = after;
    }
    short + rest
}

fn with_length_one(vector: &[f32]) -> impl Iterator<Item = f32> {
    let length = vector.iter().map(|part| part * part).sum::<f32>().sqrt();
    vector
        .iter()
        .map(move |part| if length > 0. { part / length } else { 0. })
}

fn stored(vector: &[f32]) -> Vec<u8> {
    with_length_one(vector).flat_map(f32::to_le_bytes).collect()
}

/// How much the two are alike; both have length 1. None for vectors of different models.
fn likeness(stored: &[u8], query: &[f32]) -> Option<f32> {
    let (parts, _) = stored.as_chunks::<4>();
    (parts.len() == query.len()).then(|| {
        let parts = parts.iter().map(|part| f32::from_le_bytes(*part));
        parts.zip(query).map(|(one, other)| one * other).sum()
    })
}

pub fn has_vectors(db: &Connection, model: &str) -> rusqlite::Result<bool> {
    let sql = "SELECT 1 FROM index_pieces WHERE vector IS NOT NULL AND model = ?1 LIMIT 1";
    db.prepare(sql)?.exists([model])
}

pub fn ranked(
    db: &Connection,
    query: &str,
    vector: Option<(&str, &[f32])>,
    sources: &[Source],
) -> rusqlite::Result<Vec<String>> {
    let sources: HashSet<&str> = sources.iter().map(|source| source.key()).collect();
    let by_words = by_words(db, query, &sources)?;
    let by_meaning = match vector {
        Some((model, vector)) => by_meaning(db, model, vector, &sources)?,
        None => Vec::new(),
    };
    Ok(joined_order([by_words, by_meaning]))
}

fn by_words(
    db: &Connection,
    query: &str,
    sources: &HashSet<&str>,
) -> rusqlite::Result<Vec<String>> {
    let query = name_key(query);
    let words = query.split(|letter: char| !letter.is_alphanumeric());
    let words = words.filter(|word| word.chars().count() > 1);
    // Only letters and numbers, so nothing in it is an operator.
    let words: HashSet<String> = words.map(|word| format!("\"{}\"*", stem(word))).collect();
    if words.is_empty() {
        return Ok(Vec::new());
    }
    let words = words.into_iter().collect::<Vec<_>>().join(" OR ");
    let mut found = db.prepare(
        "SELECT p.item, p.source FROM index_words JOIN index_pieces p ON p.id = index_words.rowid
         WHERE index_words MATCH ?1 ORDER BY bm25(index_words), p.id",
    )?;
    let mut found = found.query([words])?;
    let mut items = Vec::new();
    while let Some(row) = found.next()? {
        if sources.contains(row.get_ref(1)?.as_str()?) {
            items.push(row.get(0)?);
        }
    }
    Ok(items)
}

fn by_meaning(
    db: &Connection,
    model: &str,
    vector: &[f32],
    sources: &HashSet<&str>,
) -> rusqlite::Result<Vec<String>> {
    let query: Vec<f32> = with_length_one(vector).collect();
    let mut pieces = db.prepare(
        "SELECT item, source, vector FROM index_pieces
         WHERE vector IS NOT NULL AND model = ?1 ORDER BY id",
    )?;
    let mut pieces = pieces.query([model])?;
    let mut found: Vec<(f32, String)> = Vec::new();
    while let Some(row) = pieces.next()? {
        if sources.contains(row.get_ref(1)?.as_str()?)
            && let Some(likeness) = likeness(row.get_ref(2)?.as_blob()?, &query)
        {
            found.push((likeness, row.get(0)?));
        }
    }
    found.sort_by(|(one, _), (other, _)| other.total_cmp(one));
    Ok(found.into_iter().map(|(_, item)| item).collect())
}
