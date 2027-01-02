-- Spec 088, F11: the conversations of the page Vragen, kept until the user deletes them. Of a result
-- only its number is kept (E.., F.., B.., N.., S.., L..); the page takes the text from the other tables
-- (F5). As in the Python app on the branch feature/agentic, so that its conversations can be read.
CREATE TABLE IF NOT EXISTS ask_talks (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    title       TEXT NOT NULL,                 -- the first question
    used_at     TEXT NOT NULL                  -- ISO timestamp (UTC) of the last question
);
CREATE TABLE IF NOT EXISTS ask_turns (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    talk_id     INTEGER NOT NULL REFERENCES ask_talks(id) ON DELETE CASCADE,
    question    TEXT NOT NULL,
    state       TEXT NOT NULL,                 -- running, done, stopped, error
    answer      TEXT NOT NULL DEFAULT '',      -- of the model (Markdown, with numbers)
    error       TEXT NOT NULL DEFAULT '',      -- Dutch, shown to the user
    steps       TEXT NOT NULL DEFAULT '[]',    -- JSON: what was looked up, with counts (F3)
    items       TEXT NOT NULL DEFAULT '[]',    -- JSON: [{nummer[, uitkomst, citaat, criterium]}]
    model       TEXT NOT NULL DEFAULT '',
    seconds     INTEGER,
    asked_at    TEXT NOT NULL                  -- ISO timestamp (UTC)
);
CREATE INDEX IF NOT EXISTS idx_ask_turns_talk ON ask_turns (talk_id);
