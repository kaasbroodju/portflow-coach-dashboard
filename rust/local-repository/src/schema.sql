CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value TEXT
);

-- Coaches and guild masters: one person, one or both roles (specs 006, 007).
CREATE TABLE IF NOT EXISTS staff (
    id              INTEGER PRIMARY KEY,
    name            TEXT NOT NULL UNIQUE,   -- full name: first_name + ' ' + last_name, as in Portflow
    first_name      TEXT NOT NULL DEFAULT '',
    last_name       TEXT NOT NULL DEFAULT '',
    is_coach        INTEGER NOT NULL DEFAULT 0,
    is_guild_master INTEGER NOT NULL DEFAULT 0,
    is_demo         INTEGER NOT NULL DEFAULT 0
);

-- Assessors whose evaluations do not count (spec 019, F12, F13), by normalised name, so that
-- the choice is kept when the person is removed from the list.
CREATE TABLE IF NOT EXISTS excluded_assessors (
    name_key TEXT PRIMARY KEY,
    name     TEXT NOT NULL
);

-- Projects (squads), spec 012. full_name is derived: "NN name", or the name without a number.
CREATE TABLE IF NOT EXISTS squads (
    id        INTEGER PRIMARY KEY,
    number    TEXT,                          -- two digits, unique when filled
    name      TEXT NOT NULL,
    client    TEXT NOT NULL DEFAULT '',      -- opdrachtgever
    display_name TEXT NOT NULL DEFAULT '',   -- weergavenaam, shown in the overviews (spec 012, F10-F12)
    full_name TEXT NOT NULL,
    is_demo   INTEGER NOT NULL DEFAULT 0
);

-- Choice lists (spec 024): Invulling, Rol in de squad, Tribe (spec 072), and one list per choice column.
CREATE TABLE IF NOT EXISTS choice_lists (
    id        INTEGER PRIMARY KEY,
    kind      TEXT NOT NULL,                 -- 'track', 'squad_role', 'tribe' or 'column'
    column_id INTEGER UNIQUE REFERENCES custom_columns(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS choice_items (
    id          INTEGER PRIMARY KEY,
    list_id     INTEGER NOT NULL REFERENCES choice_lists(id) ON DELETE CASCADE,
    code        TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    position    INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS students (
    id               INTEGER PRIMARY KEY,
    name             TEXT NOT NULL,
    student_number   TEXT,
    semester         INTEGER,                -- 1..8, NULL = nog in te delen
    start_date       TEXT,                   -- own start of the semester period
    end_date         TEXT,                   -- own end of the semester period (spec 083)
    squad_id         INTEGER REFERENCES squads(id) ON DELETE SET NULL,
    squad_role_id    INTEGER REFERENCES choice_items(id) ON DELETE SET NULL,  -- rol in de squad (spec 024)
    track_id         INTEGER REFERENCES choice_items(id) ON DELETE SET NULL,  -- invulling (spec 024)
    tribe_id         INTEGER REFERENCES choice_items(id) ON DELETE SET NULL,  -- tribe (spec 072)
    coach_id         INTEGER REFERENCES staff(id) ON DELETE SET NULL,
    portflow_user_id INTEGER,                -- Portflow's inviter.id (spec 004), unique per student
    has_access       INTEGER NOT NULL DEFAULT 1,  -- 0 = portfolio not shared (n/b)
    fetched_at       TEXT,                   -- last successful fetch from Portflow (spec 005)
    notes            TEXT,                   -- free text; Excel import puts unknown columns here (spec 013)
    is_hidden        INTEGER NOT NULL DEFAULT 0,  -- hidden in the overview, not removed (spec 019, F4)
    is_demo          INTEGER NOT NULL DEFAULT 0
);

-- A student can have more than one shared portfolio (docs/gegevensmodel.md#student).
CREATE TABLE IF NOT EXISTS student_portfolios (
    student_id   INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    portfolio_id INTEGER NOT NULL,
    signature    TEXT,                     -- spec 047: fingerprint of reviews and requests at the last full fetch
    PRIMARY KEY (student_id, portfolio_id)
);

-- Guilds, each with its professional role (spec 006, F12-F19; spec 018; docs/gegevensmodel.md#gilde).
CREATE TABLE IF NOT EXISTS guilds (
    id          INTEGER PRIMARY KEY,
    code        TEXT NOT NULL UNIQUE,
    name        TEXT NOT NULL,
    role_name   TEXT NOT NULL DEFAULT '',       -- beroepsrol, e.g. "Front-end developer"
    description TEXT NOT NULL DEFAULT '',       -- of the professional role
    color       TEXT NOT NULL DEFAULT '#909DB9',
    is_demo     INTEGER NOT NULL DEFAULT 0
);

-- The guilds of a student (spec 016, spec 018): zero or more guilds, each with its own
-- guild master. No order and no "primary" guild.
CREATE TABLE IF NOT EXISTS student_guilds (
    student_id      INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    guild_id        INTEGER NOT NULL REFERENCES guilds(id) ON DELETE CASCADE,
    guild_master_id INTEGER REFERENCES staff(id) ON DELETE SET NULL,
    PRIMARY KEY (student_id, guild_id)
);

-- The guilds of a guild master (spec 006, F7, F18).
CREATE TABLE IF NOT EXISTS staff_guilds (
    staff_id INTEGER NOT NULL REFERENCES staff(id) ON DELETE CASCADE,
    guild_id INTEGER NOT NULL REFERENCES guilds(id) ON DELETE CASCADE,
    PRIMARY KEY (staff_id, guild_id)
);

-- Semesters with the assessment programme as free text (spec 009; docs/gegevensmodel.md#semester).
-- A student's semester stays a number in students.semester.
CREATE TABLE IF NOT EXISTS semesters (
    id          INTEGER PRIMARY KEY,
    number      INTEGER NOT NULL UNIQUE,     -- 1..8
    osiris_code TEXT NOT NULL DEFAULT '',
    min_level   TEXT NOT NULL DEFAULT '',    -- minimum niveau toetsing (LEF)
    kpm_level   TEXT NOT NULL DEFAULT '',    -- niveau KPM
    mastery     TEXT NOT NULL DEFAULT '',    -- beheersingsniveau (Taakgericht, ...)
    is_demo     INTEGER NOT NULL DEFAULT 0
);

-- Custom columns (docs/gegevensmodel.md#kolommen); managed in the spec Kolommen.
CREATE TABLE IF NOT EXISTS custom_columns (
    id          INTEGER PRIMARY KEY,
    code        TEXT NOT NULL,
    name        TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    type        TEXT NOT NULL,               -- 'percentage', 'text' or 'choice' (spec 024)
    position    INTEGER NOT NULL DEFAULT 0,
    is_demo     INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS custom_values (
    student_id INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    column_id  INTEGER NOT NULL REFERENCES custom_columns(id) ON DELETE CASCADE,
    value      TEXT NOT NULL,
    PRIMARY KEY (student_id, column_id)
);

-- Local copy of Portflow feedback items, one row per skill (spec 005).
CREATE TABLE IF NOT EXISTS evaluations (
    id                    INTEGER PRIMARY KEY,
    student_id            INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    skill                 TEXT NOT NULL,      -- OC, KO, ... RE
    kind                  TEXT NOT NULL,      -- 'assessed' or 'self'
    level                 TEXT,               -- '0' (startniveau) .. '4', NULL if not assessed
    date                  TEXT NOT NULL,      -- ISO date, '' if unknown
    assessor              TEXT,
    review_request_id     INTEGER,
    review_request_title  TEXT,
    review_request_status TEXT,               -- not_started, in_progress, submitted, scored, denied,
                                              -- or 'not_scored' (Portflow: review_request_scored false)
    text                  TEXT,               -- the comment (HTML) of the student or assessor, spec 037
    open_reviewers        TEXT,               -- spec 046, F11: JSON list of names still to review (self rows of open requests)
    is_demo               INTEGER NOT NULL DEFAULT 0
);
-- Spec 047: without these, every lookup per student or per request reads the whole table.
CREATE INDEX IF NOT EXISTS idx_evaluations_student ON evaluations (student_id);
CREATE INDEX IF NOT EXISTS idx_evaluations_request ON evaluations (review_request_id);

-- Evidence of a student (spec 034), fetched when his page is opened; replaced per student.
-- skills: the codes OC ... RE it is linked to, comma separated; other = 1 when linked to no skill.
CREATE TABLE IF NOT EXISTS evidence_items (
    student_id   INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    evidence_id  INTEGER NOT NULL,
    name         TEXT NOT NULL DEFAULT '',
    kind         TEXT NOT NULL DEFAULT '',     -- file, free_text, url
    created_at   TEXT NOT NULL DEFAULT '',
    updated_at   TEXT NOT NULL DEFAULT '',
    collections  TEXT NOT NULL DEFAULT '',     -- collection names, "; " separated
    skills       TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (student_id, evidence_id)
);

-- Comments on evidence (spec 035): feedback requests (and plain comments) and, with parent_id,
-- the replies to them. Replaced per student with the evidence.
CREATE TABLE IF NOT EXISTS evidence_comments (
    comment_id   INTEGER PRIMARY KEY,
    student_id   INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    evidence_id  INTEGER NOT NULL,
    parent_id    INTEGER,                      -- NULL for a request or comment, set for a reply
    kind         TEXT NOT NULL DEFAULT '',     -- feedback_request, comment
    text         TEXT NOT NULL DEFAULT '',
    created_at   TEXT NOT NULL DEFAULT '',
    author_id    INTEGER,
    author_name  TEXT NOT NULL DEFAULT '',
    author_role  TEXT NOT NULL DEFAULT '',     -- as Portflow gives it (student, coach, ...)
    version      INTEGER                       -- version of the evidence it belongs to (spec 043, F1)
);

-- When the evidence of a student was last fetched (spec 034, F1), and the last problem if any.
CREATE TABLE IF NOT EXISTS evidence_fetches (
    student_id  INTEGER PRIMARY KEY REFERENCES students(id) ON DELETE CASCADE,
    fetched_at  TEXT NOT NULL DEFAULT '',
    collections INTEGER NOT NULL DEFAULT 0,
    error       TEXT NOT NULL DEFAULT ''
);

-- Review requests sent to the user (spec 030), replaced on every fetch round. No note, no due date.
CREATE TABLE IF NOT EXISTS received_requests (
    review_request_id  INTEGER PRIMARY KEY,
    title              TEXT NOT NULL DEFAULT '',
    student_name       TEXT NOT NULL DEFAULT '',
    student_portflow_id INTEGER,                  -- requester.id, = students.portflow_user_id
    portfolio_id       INTEGER,
    status             TEXT NOT NULL,             -- not_started, in_progress, submitted, scored, denied
    created_at         TEXT NOT NULL DEFAULT '',  -- ISO timestamp (UTC)
    note               TEXT,                      -- the student's note (HTML), spec 039
    invitation_id      INTEGER                    -- the invitation to the user (API §4.6 `id`), spec 073
);

-- Spec 084: review requests of a student with a denial (API §4.12, §4.14). `invitations/received`
-- leaves out what the user denied, so it is looked up per request; `mine` = 1 when the user denied.
CREATE TABLE IF NOT EXISTS denied_requests (
    review_request_id  INTEGER PRIMARY KEY,
    student_id         INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    portfolio_id       INTEGER NOT NULL,
    denied_count       INTEGER NOT NULL,      -- denied_invitations_count; a change is looked up again
    mine               INTEGER NOT NULL,
    created_at         TEXT NOT NULL DEFAULT '',
    skills             TEXT NOT NULL DEFAULT '[]'   -- JSON: the codes OC ... RE asked about
);

-- Spec 037, F7: the note of every review request of a student (API §4.12), replaced per portfolio
-- on every fetch round. Only requests with a note that has visible text.
CREATE TABLE IF NOT EXISTS request_notes (
    review_request_id  INTEGER PRIMARY KEY,
    student_id         INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    portfolio_id       INTEGER NOT NULL,
    note               TEXT NOT NULL DEFAULT ''   -- HTML
);

-- Spec 037, F7: the general comment of every submitted review, by the student (role self) or an
-- assessor (API §4.15), replaced per portfolio on every fetch round. Only comments with visible text.
CREATE TABLE IF NOT EXISTS review_comments (
    review_id          INTEGER PRIMARY KEY,
    student_id         INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    portfolio_id       INTEGER NOT NULL,
    review_request_id  INTEGER NOT NULL,
    role               TEXT NOT NULL DEFAULT '',  -- as Portflow gives it: self, coach, teacher, ...
    author             TEXT NOT NULL DEFAULT '',
    date               TEXT NOT NULL DEFAULT '',  -- ISO timestamp of submitting
    text               TEXT NOT NULL DEFAULT ''   -- HTML
);

-- Spec 055, F8: the user's own draft assessment of a review request, per skill. Stays on the
-- laptop; nothing is sent to Portflow (F9).
CREATE TABLE IF NOT EXISTS review_drafts (
    review_request_id  INTEGER NOT NULL,
    skill              TEXT NOT NULL,             -- OC ... RE
    level              INTEGER,                   -- 0 (startniveau) .. 4, NULL if not chosen
    text               TEXT NOT NULL DEFAULT '',
    updated_at         TEXT NOT NULL,             -- ISO timestamp (UTC)
    PRIMARY KEY (review_request_id, skill)
);

-- Spec 073: per review request the own general comment (F0) and when the draft was last sent to Portflow (F7).
CREATE TABLE IF NOT EXISTS review_draft_extras (
    review_request_id  INTEGER PRIMARY KEY,
    general            TEXT NOT NULL DEFAULT '',
    sent_at            TEXT,                      -- ISO timestamp (UTC), NULL = never sent
    submitted_at       TEXT                       -- spec 074, F6: submitted by the dashboard (UTC), NULL = not
);

-- Spec 040, F9: the last AI advice per review request (stays on the laptop).
CREATE TABLE IF NOT EXISTS ai_advice (
    review_request_id  INTEGER PRIMARY KEY,
    model              TEXT NOT NULL,
    created_at         TEXT NOT NULL,             -- ISO timestamp (UTC)
    advice             TEXT NOT NULL,             -- JSON: per skill code, level, reasoning, missing
    counts             TEXT NOT NULL,             -- JSON: what was sent (F2)
    service            TEXT NOT NULL DEFAULT 'lokaal',  -- lokaal or claude (F14)
    seconds            INTEGER,                   -- how long the model took (F20)
    prompt             TEXT,                      -- what was sent, names replaced, for follow-up questions (F21)
    conversation       TEXT NOT NULL DEFAULT '[]', -- JSON: follow-up questions and answers (F21)
    names              TEXT NOT NULL DEFAULT '{}', -- JSON: the name replacement used, to restore the real names (F23)
    judgment           TEXT NOT NULL DEFAULT '{}'  -- JSON: the assessor's own judgment sent with it (F25)
);

-- Spec 042: what the dashboard did for the AI advice (no names, no content, no secrets).
CREATE TABLE IF NOT EXISTS ai_log (
    id                 INTEGER PRIMARY KEY AUTOINCREMENT,
    at                 TEXT NOT NULL,             -- ISO timestamp (UTC) of the last occurrence
    topic              TEXT NOT NULL,             -- Ollama, Downloaden, Proefvraag, Advies, Vervolgvraag, Instellingen
    ok                 INTEGER NOT NULL,          -- 1: worked, 0: failed
    text               TEXT NOT NULL,             -- what happened, in plain Dutch
    detail             TEXT NOT NULL DEFAULT '',  -- the technical message of the system
    times              INTEGER NOT NULL DEFAULT 1 -- the same check repeated (F1: not a line per page view)
);

-- Spec 058: notes about exactly one student or one project (squad); they go when their subject goes.
CREATE TABLE IF NOT EXISTS notes (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    student_id  INTEGER REFERENCES students(id) ON DELETE CASCADE,
    squad_id    INTEGER REFERENCES squads(id) ON DELETE CASCADE,
    text        TEXT NOT NULL,                     -- Markdown
    created_at  TEXT NOT NULL,                     -- ISO timestamp (UTC)
    updated_at  TEXT,                              -- ISO timestamp (UTC) of the last change, F7
    CHECK ((student_id IS NULL) != (squad_id IS NULL))
);

-- Spec 071: a meeting (bijeenkomst) with its own list of students; who takes part is recorded when
-- it is made, so that a student who changes coach or guild does not change the past.
CREATE TABLE IF NOT EXISTS meetings (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    name        TEXT NOT NULL,
    date        TEXT NOT NULL,                     -- ISO date
    start_time  TEXT NOT NULL,                     -- HH:MM
    end_time    TEXT NOT NULL,
    group_key   TEXT NOT NULL DEFAULT '',          -- the group it was made for (attendance.groups)
    closed_at   TEXT                               -- F15: local ISO timestamp; NULL = open
);

CREATE TABLE IF NOT EXISTS attendance (
    meeting_id   INTEGER NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
    student_id   INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    status       TEXT,                             -- attendance.STATUSES; NULL = not filled in yet
    minutes_late INTEGER,                          -- only with status 'late'; NULL = unknown ("?")
    left_early   INTEGER NOT NULL DEFAULT 0,       -- only with status 'present'
    note         TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (meeting_id, student_id)
);
CREATE INDEX IF NOT EXISTS idx_attendance_student ON attendance (student_id);

-- Spec 040, F26: the assessor's own judgment per review request, kept when the advice is asked.
-- Spec 079, F6, F7: fields the dashboard filled from Portflow, each at most once per student.
CREATE TABLE IF NOT EXISTS autofilled (
    student_id INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    field      TEXT NOT NULL,                     -- semester, track, coach, guild, guild_master
    value      TEXT NOT NULL,                     -- what was filled (an id; guild_master: "guild:staff")
    filled_at  TEXT NOT NULL,                     -- ISO timestamp (local)
    PRIMARY KEY (student_id, field)
);

CREATE TABLE IF NOT EXISTS ai_judgment (
    review_request_id  INTEGER PRIMARY KEY,
    judgment           TEXT NOT NULL,             -- JSON: {code: {"level": 0-4, "text": "..."}}
    saved_at           TEXT NOT NULL              -- ISO timestamp (UTC)
);

-- Spec 080: feedback requests to the user (API §4.17): the open ones and the completed ones asked in
-- the last 30 days, replaced on every fetch round. The details (from the comment) stay until fetched again.
CREATE TABLE IF NOT EXISTS feedback_invitations (
    invitation_id       INTEGER PRIMARY KEY,          -- the user's invitation (`id`)
    request_id          INTEGER NOT NULL,             -- the feedback request (`request.id`)
    comment_id          INTEGER,                      -- the comment with the question
    portfolio_id        INTEGER NOT NULL,             -- the student's portfolio
    recipient_id        INTEGER,                      -- the user (Portflow user id)
    student_portflow_id INTEGER,                      -- = students.portflow_user_id
    student_name        TEXT NOT NULL DEFAULT '',
    resource_type       TEXT NOT NULL DEFAULT '',     -- EvidenceVersion or Collection
    resource_id         INTEGER,                      -- the evidence version or the collection
    resource_name       TEXT NOT NULL DEFAULT '',
    completed           INTEGER NOT NULL DEFAULT 0,
    created_at          TEXT NOT NULL DEFAULT '',     -- ISO timestamp (UTC)
    due_date            TEXT,                         -- suggested by the student, or NULL
    details_at          TEXT,                         -- when the details were fetched; NULL = not yet
    details_error       TEXT NOT NULL DEFAULT '',     -- why they could not be fetched (Dutch)
    text                TEXT,                         -- the question (HTML)
    evidence_id         INTEGER,                      -- the piece of evidence (not the version), NULL for a collection
    version             INTEGER,                      -- the version of the evidence
    goals               TEXT NOT NULL DEFAULT '[]',   -- JSON: [{requested_goal_id, name, code}], the skills asked about
    invitees            TEXT NOT NULL DEFAULT '[]'    -- JSON: [{id, name, role, completed}], everyone asked
);

-- Spec 080, F5 (D1): the replies under the question, and the other remarks on the same evidence or
-- collection (with their replies), per invitation; replaced when the details are fetched.
CREATE TABLE IF NOT EXISTS feedback_messages (
    invitation_id  INTEGER NOT NULL,
    comment_id     INTEGER NOT NULL,
    parent_id      INTEGER,                    -- the comment it replies to; NULL for a remark
    kind           TEXT NOT NULL,              -- reply (under the question) or remark
    text           TEXT NOT NULL DEFAULT '',   -- HTML
    created_at     TEXT NOT NULL DEFAULT '',
    author_id      INTEGER,
    author_name    TEXT NOT NULL DEFAULT '',
    author_role    TEXT NOT NULL DEFAULT '',   -- as Portflow gives it (student, coach, assessor, ...)
    PRIMARY KEY (invitation_id, comment_id)
);

-- Spec 080, F6: the user's own answer, kept on the laptop until it is sent. part: 'algemeen' or the
-- requested goal id (API §4.17, `goals[].id`).
CREATE TABLE IF NOT EXISTS feedback_drafts (
    invitation_id  INTEGER NOT NULL,
    part           TEXT NOT NULL,
    text           TEXT NOT NULL DEFAULT '',
    updated_at     TEXT NOT NULL,
    PRIMARY KEY (invitation_id, part)
);
