-- Spec 089: what the user always looks for. As in the Python app on the branch feature/agentic.
CREATE TABLE IF NOT EXISTS themes (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    title       TEXT NOT NULL,
    description TEXT NOT NULL,                 -- the user's own words; this is what the model reads
    skills      TEXT NOT NULL,                 -- codes, comma separated
    active      INTEGER NOT NULL DEFAULT 1,
    created_at  TEXT NOT NULL,
    updated_at  TEXT NOT NULL                  -- an outcome of an earlier version no longer counts
);

-- Per request and skill whether a theme was found. Only for this app.
CREATE TABLE IF NOT EXISTS theme_checks (
    theme_id          INTEGER NOT NULL REFERENCES themes(id) ON DELETE CASCADE,
    review_request_id INTEGER NOT NULL,
    skill             TEXT NOT NULL,
    outcome           TEXT NOT NULL,           -- gevonden, niet gevonden, niet te zeggen
    quote             TEXT NOT NULL,           -- literally from the text, when found
    source            TEXT NOT NULL,           -- where it was found, or what was read
    unreadable        TEXT NOT NULL,           -- JSON: the texts that could not be read
    model             TEXT NOT NULL,
    theme_version     TEXT NOT NULL,           -- updated_at of the theme when checked
    material_version  TEXT NOT NULL,           -- of the texts when checked
    PRIMARY KEY (theme_id, review_request_id, skill)
);
