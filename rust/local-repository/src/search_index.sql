-- To search on words and on meaning (spec 088, F12 and F13). Only for this app.

-- The content of evidence, as it was read in Portflow.
CREATE TABLE IF NOT EXISTS index_evidence (
    evidence_id        INTEGER NOT NULL,
    student_id         INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    version            TEXT NOT NULL,             -- updated_at of the evidence when it was read
    text               TEXT NOT NULL,             -- '' when nothing in it can be read
    PRIMARY KEY (student_id, evidence_id)
);

-- Every text in pieces, with the names replaced.
CREATE TABLE IF NOT EXISTS index_pieces (
    id                 INTEGER PRIMARY KEY,
    student_id         INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    item               TEXT NOT NULL,             -- E12-RE, L7, B3-45 or F8
    source             TEXT NOT NULL,             -- evidence, self, assessment, feedback
    part               INTEGER NOT NULL,
    context            TEXT NOT NULL,             -- where the text belongs
    text               TEXT NOT NULL,
    model              TEXT,                      -- of the vector
    vector             BLOB,                      -- of the context and the text: float32, length 1
    UNIQUE (item, source, part)
);
CREATE INDEX IF NOT EXISTS idx_index_pieces_student ON index_pieces (student_id);

-- The words. It has no copy of the texts; the triggers keep it equal, also when a student is
-- deleted, and secure-delete really removes the words from the file.
CREATE VIRTUAL TABLE IF NOT EXISTS index_words USING fts5(
    context, text, content='index_pieces', content_rowid='id',
    tokenize='unicode61 remove_diacritics 2'
);
INSERT INTO index_words (index_words, rank) VALUES ('secure-delete', 1);
CREATE TRIGGER IF NOT EXISTS index_words_insert AFTER INSERT ON index_pieces BEGIN
    INSERT INTO index_words (rowid, context, text) VALUES (new.id, new.context, new.text);
END;
CREATE TRIGGER IF NOT EXISTS index_words_delete AFTER DELETE ON index_pieces BEGIN
    INSERT INTO index_words (index_words, rowid, context, text)
    VALUES ('delete', old.id, old.context, old.text);
END;
CREATE TRIGGER IF NOT EXISTS index_words_update AFTER UPDATE OF context, text ON index_pieces BEGIN
    INSERT INTO index_words (index_words, rowid, context, text)
    VALUES ('delete', old.id, old.context, old.text);
    INSERT INTO index_words (rowid, context, text) VALUES (new.id, new.context, new.text);
END;
