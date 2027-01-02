-- Brings what was made in the own database of this app (attached as `own`) to the database that it
-- shares with the Python app (`main`). People and lists are matched on what they are, because both
-- databases gave out their own ids. Where both have something, the one of this app counts, unless
-- it is empty or has a moment that is older. Doing it again changes nothing.

-- Lists ------------------------------------------------------------------------------------------

INSERT INTO main.staff (name, first_name, last_name, is_coach, is_guild_master, is_demo)
SELECT name, first_name, last_name, is_coach, is_guild_master, is_demo FROM own.staff o
WHERE NOT EXISTS (SELECT 1 FROM main.staff m WHERE m.name = o.name);
CREATE TEMP TABLE staff_of AS
SELECT o.id AS old, m.id AS new FROM own.staff o JOIN main.staff m ON m.name = o.name;
UPDATE main.staff SET is_coach = o.is_coach, is_guild_master = o.is_guild_master,
    first_name = o.first_name, last_name = o.last_name
FROM own.staff o WHERE o.name = staff.name;
INSERT OR IGNORE INTO main.excluded_assessors SELECT * FROM own.excluded_assessors;

INSERT INTO main.guilds (code, name, role_name, description, color, is_demo)
SELECT code, name, role_name, description, color, is_demo FROM own.guilds o
WHERE NOT EXISTS (SELECT 1 FROM main.guilds m WHERE m.code = o.code);
CREATE TEMP TABLE guild_of AS
SELECT o.id AS old, m.id AS new FROM own.guilds o JOIN main.guilds m ON m.code = o.code;
UPDATE main.guilds SET name = o.name, role_name = o.role_name, description = o.description,
    color = o.color
FROM own.guilds o WHERE o.code = guilds.code;
INSERT OR IGNORE INTO main.staff_guilds (staff_id, guild_id)
SELECT s.new, g.new FROM own.staff_guilds o
JOIN staff_of s ON s.old = o.staff_id JOIN guild_of g ON g.old = o.guild_id;

CREATE TEMP TABLE squad_key AS
SELECT 'own' AS place, id, COALESCE(NULLIF(number, ''), full_name) AS name FROM own.squads
UNION ALL
SELECT 'main', id, COALESCE(NULLIF(number, ''), full_name) FROM main.squads;
INSERT INTO main.squads (number, name, client, display_name, full_name, is_demo)
SELECT number, name, client, display_name, full_name, is_demo FROM own.squads o
WHERE NOT EXISTS (SELECT 1 FROM squad_key a JOIN squad_key b ON b.name = a.name
                  WHERE a.place = 'own' AND a.id = o.id AND b.place = 'main');
CREATE TEMP TABLE squad_of AS
SELECT o.id AS old, MIN(m.id) AS new FROM own.squads o JOIN main.squads m
    ON COALESCE(NULLIF(m.number, ''), m.full_name) = COALESCE(NULLIF(o.number, ''), o.full_name)
GROUP BY o.id;
UPDATE main.squads SET name = o.name, client = o.client, display_name = o.display_name,
    full_name = o.full_name
FROM own.squads o JOIN squad_of s ON s.old = o.id WHERE s.new = squads.id;

INSERT OR IGNORE INTO main.semesters
    (number, osiris_code, min_level, kpm_level, mastery, is_demo)
SELECT number, osiris_code, min_level, kpm_level, mastery, is_demo FROM own.semesters;
UPDATE main.semesters SET osiris_code = o.osiris_code, min_level = o.min_level,
    kpm_level = o.kpm_level, mastery = o.mastery
FROM own.semesters o WHERE o.number = semesters.number;

INSERT INTO main.custom_columns (code, name, description, type, position, is_demo)
SELECT code, name, description, type, position, is_demo FROM own.custom_columns o
WHERE NOT EXISTS (SELECT 1 FROM main.custom_columns m WHERE m.code = o.code AND m.type = o.type);
CREATE TEMP TABLE column_of AS
SELECT o.id AS old, MIN(m.id) AS new FROM own.custom_columns o JOIN main.custom_columns m
    ON m.code = o.code AND m.type = o.type GROUP BY o.id;
UPDATE main.custom_columns SET name = o.name, description = o.description, position = o.position
FROM own.custom_columns o JOIN column_of c ON c.old = o.id WHERE c.new = custom_columns.id;

INSERT INTO main.choice_lists (kind, column_id)
SELECT o.kind, c.new FROM own.choice_lists o LEFT JOIN column_of c ON c.old = o.column_id
WHERE NOT EXISTS (SELECT 1 FROM main.choice_lists m
                  WHERE m.kind = o.kind AND m.column_id IS c.new);
CREATE TEMP TABLE list_of AS
SELECT o.id AS old, m.id AS new FROM own.choice_lists o
LEFT JOIN column_of c ON c.old = o.column_id
JOIN main.choice_lists m ON m.kind = o.kind AND m.column_id IS c.new;
INSERT INTO main.choice_items (list_id, code, description, position)
SELECT l.new, o.code, o.description, o.position FROM own.choice_items o
JOIN list_of l ON l.old = o.list_id
WHERE NOT EXISTS (SELECT 1 FROM main.choice_items m
                  WHERE m.list_id = l.new AND lower(m.code) = lower(o.code));
CREATE TEMP TABLE item_of AS
SELECT o.id AS old, MIN(m.id) AS new FROM own.choice_items o JOIN list_of l ON l.old = o.list_id
JOIN main.choice_items m ON m.list_id = l.new AND lower(m.code) = lower(o.code) GROUP BY o.id;
UPDATE main.choice_items SET description = o.description, position = o.position
FROM own.choice_items o JOIN item_of i ON i.old = o.id WHERE i.new = choice_items.id;

-- Students: on the number in Portflow, or else on the name when one of them has no number ---------

CREATE TEMP TABLE student_of (old INTEGER PRIMARY KEY, new INTEGER NOT NULL);
INSERT INTO student_of SELECT o.id, m.id FROM own.students o
JOIN main.students m ON m.portflow_user_id = o.portflow_user_id;
INSERT OR IGNORE INTO student_of
SELECT o.id, m.id FROM own.students o
JOIN main.students m ON m.name = o.name AND m.is_demo = o.is_demo
WHERE (m.portflow_user_id IS NULL OR o.portflow_user_id IS NULL)
    AND m.id NOT IN (SELECT new FROM student_of)
ORDER BY m.id != o.id, m.id;
-- Two with the same name do not become one.
DELETE FROM student_of WHERE old NOT IN (SELECT MIN(old) FROM student_of GROUP BY new);
CREATE TEMP TABLE added AS SELECT o.id AS old, 0 AS new FROM own.students o
WHERE o.id NOT IN (SELECT old FROM student_of) ORDER BY o.id;
UPDATE added SET new = rowid + (SELECT COALESCE(MAX(id), 0) FROM main.students);
INSERT INTO main.students (id, name, portflow_user_id, has_access, is_demo)
SELECT a.new, o.name, o.portflow_user_id, o.has_access, o.is_demo
FROM added a JOIN own.students o ON o.id = a.old;
INSERT INTO student_of SELECT old, new FROM added;

UPDATE main.students SET
    name = o.name,
    student_number = COALESCE(NULLIF(o.student_number, ''), students.student_number),
    semester = COALESCE(o.semester, students.semester),
    start_date = COALESCE(o.start_date, students.start_date),
    end_date = COALESCE(o.end_date, students.end_date),
    squad_id = COALESCE((SELECT new FROM squad_of WHERE old = o.squad_id), students.squad_id),
    squad_role_id =
        COALESCE((SELECT new FROM item_of WHERE old = o.squad_role_id), students.squad_role_id),
    track_id = COALESCE((SELECT new FROM item_of WHERE old = o.track_id), students.track_id),
    tribe_id = COALESCE((SELECT new FROM item_of WHERE old = o.tribe_id), students.tribe_id),
    coach_id = COALESCE((SELECT new FROM staff_of WHERE old = o.coach_id), students.coach_id),
    portflow_user_id = COALESCE(students.portflow_user_id, o.portflow_user_id),
    notes = COALESCE(NULLIF(o.notes, ''), students.notes),
    is_hidden = o.is_hidden
FROM own.students o JOIN student_of s ON s.old = o.id WHERE s.new = students.id;

-- The guilds of a student are one choice: those of this app, when it has any.
DELETE FROM main.student_guilds WHERE student_id IN
    (SELECT s.new FROM own.student_guilds o JOIN student_of s ON s.old = o.student_id);
INSERT INTO main.student_guilds (student_id, guild_id, guild_master_id)
SELECT s.new, g.new, (SELECT new FROM staff_of WHERE old = o.guild_master_id)
FROM own.student_guilds o
JOIN student_of s ON s.old = o.student_id JOIN guild_of g ON g.old = o.guild_id;
INSERT OR REPLACE INTO main.custom_values (student_id, column_id, value)
SELECT s.new, c.new, o.value FROM own.custom_values o
JOIN student_of s ON s.old = o.student_id JOIN column_of c ON c.old = o.column_id;
-- A choice is the number of an item, as text.
UPDATE main.custom_values SET value = CAST(i.new AS TEXT)
FROM own.custom_values o
JOIN student_of s ON s.old = o.student_id JOIN column_of c ON c.old = o.column_id
JOIN own.custom_columns k ON k.id = o.column_id AND k.type = 'choice'
JOIN item_of i ON CAST(i.old AS TEXT) = o.value
WHERE custom_values.student_id = s.new AND custom_values.column_id = c.new;
INSERT OR IGNORE INTO main.student_portfolios (student_id, portfolio_id)
SELECT s.new, o.portfolio_id FROM own.student_portfolios o JOIN student_of s ON s.old = o.student_id;
INSERT OR IGNORE INTO main.autofilled (student_id, field, value, filled_at)
SELECT s.new, o.field, o.value, o.filled_at FROM own.autofilled o
JOIN student_of s ON s.old = o.student_id;

-- What the user wrote ----------------------------------------------------------------------------

INSERT INTO main.review_drafts SELECT * FROM own.review_drafts WHERE true
ON CONFLICT DO UPDATE SET level = excluded.level, text = excluded.text,
    updated_at = excluded.updated_at
WHERE julianday(excluded.updated_at) > julianday(review_drafts.updated_at);
INSERT INTO main.review_draft_extras (review_request_id, general, sent_at, submitted_at)
SELECT review_request_id, general, sent_at, submitted_at FROM own.review_draft_extras WHERE true
ON CONFLICT DO UPDATE SET general = COALESCE(NULLIF(excluded.general, ''), general),
    sent_at = COALESCE(excluded.sent_at, sent_at),
    submitted_at = COALESCE(excluded.submitted_at, submitted_at);
INSERT INTO main.feedback_drafts SELECT * FROM own.feedback_drafts WHERE true
ON CONFLICT DO UPDATE SET text = excluded.text, updated_at = excluded.updated_at
WHERE julianday(excluded.updated_at) > julianday(feedback_drafts.updated_at);
INSERT INTO main.ai_judgment SELECT * FROM own.ai_judgment WHERE true
ON CONFLICT DO UPDATE SET judgment = excluded.judgment, saved_at = excluded.saved_at
WHERE julianday(excluded.saved_at) > julianday(ai_judgment.saved_at);

-- What the AI made -------------------------------------------------------------------------------

INSERT OR REPLACE INTO main.ai_advice (review_request_id, model, created_at, advice, counts,
    service, seconds, prompt, conversation, names, judgment)
SELECT review_request_id, model, created_at, advice, counts, service, seconds, prompt,
    conversation, names, judgment
FROM own.ai_advice o
WHERE NOT EXISTS (SELECT 1 FROM main.ai_advice m WHERE m.review_request_id = o.review_request_id
                      AND julianday(m.created_at) >= julianday(o.created_at));

INSERT INTO main.themes (title, description, skills, active, created_at, updated_at)
SELECT title, description, skills, active, created_at, updated_at FROM own.themes o
WHERE NOT EXISTS (SELECT 1 FROM main.themes m WHERE lower(m.title) = lower(o.title));
CREATE TEMP TABLE theme_of AS
SELECT o.id AS old, MIN(m.id) AS new FROM own.themes o
JOIN main.themes m ON lower(m.title) = lower(o.title) GROUP BY o.id;
UPDATE main.themes SET description = o.description, skills = o.skills, active = o.active,
    updated_at = o.updated_at
FROM own.themes o JOIN theme_of t ON t.old = o.id
WHERE t.new = themes.id AND julianday(o.updated_at) > julianday(themes.updated_at);
INSERT OR REPLACE INTO main.theme_checks (theme_id, review_request_id, skill, outcome, quote,
    source, unreadable, model, theme_version, material_version)
SELECT t.new, o.review_request_id, o.skill, o.outcome, o.quote, o.source, o.unreadable, o.model,
    o.theme_version, o.material_version
FROM own.theme_checks o JOIN theme_of t ON t.old = o.theme_id
JOIN main.themes m ON m.id = t.new AND m.updated_at = o.theme_version;

-- A talk that is in both can have gone on in this app.
CREATE TEMP TABLE talk_of AS SELECT o.id AS old, (
    SELECT MIN(m.id) FROM main.ask_talks m WHERE m.title = o.title AND EXISTS (
        SELECT 1 FROM own.ask_turns a JOIN main.ask_turns b ON b.asked_at = a.asked_at
        WHERE a.talk_id = o.id AND b.talk_id = m.id)) AS new
FROM own.ask_talks o ORDER BY o.id;
UPDATE main.ask_talks SET used_at = max(ask_talks.used_at, o.used_at)
FROM own.ask_talks o JOIN talk_of t ON t.old = o.id WHERE t.new = ask_talks.id;
CREATE TEMP TABLE talk_added AS SELECT old FROM talk_of WHERE new IS NULL ORDER BY old;
UPDATE talk_of SET new = a.rowid + (SELECT COALESCE(MAX(id), 0) FROM main.ask_talks)
FROM talk_added a WHERE a.old = talk_of.old;
INSERT INTO main.ask_talks (id, title, used_at)
SELECT t.new, o.title, o.used_at FROM talk_added a JOIN talk_of t ON t.old = a.old
JOIN own.ask_talks o ON o.id = a.old;
INSERT INTO main.ask_turns (talk_id, question, state, answer, error, steps, items, model, seconds,
    asked_at)
SELECT t.new, o.question, o.state, o.answer, o.error, o.steps, o.items, o.model, o.seconds,
    o.asked_at
FROM own.ask_turns o JOIN talk_of t ON t.old = o.talk_id
WHERE NOT EXISTS (SELECT 1 FROM main.ask_turns m
                  WHERE m.talk_id = t.new AND m.asked_at = o.asked_at) ORDER BY o.id;

-- What came from Portflow: of the students that this app fetched last ------------------------------

CREATE TEMP TABLE fresher AS SELECT s.old, s.new, o.fetched_at FROM student_of s
JOIN own.students o ON o.id = s.old JOIN main.students m ON m.id = s.new
WHERE o.fetched_at IS NOT NULL
    AND (m.fetched_at IS NULL OR julianday(o.fetched_at) > julianday(m.fetched_at));
DELETE FROM main.evaluations WHERE student_id IN (SELECT new FROM fresher);
INSERT INTO main.evaluations (student_id, skill, kind, level, date, assessor, review_request_id,
    review_request_title, review_request_status, text, open_reviewers, is_demo)
SELECT f.new, skill, kind, level, date, assessor, review_request_id, review_request_title,
    review_request_status, text, open_reviewers, is_demo
FROM own.evaluations o JOIN fresher f ON f.old = o.student_id ORDER BY o.id;
DELETE FROM main.request_notes WHERE student_id IN (SELECT new FROM fresher);
INSERT OR REPLACE INTO main.request_notes (review_request_id, student_id, portfolio_id, note)
SELECT o.review_request_id, f.new, o.portfolio_id, o.note
FROM own.request_notes o JOIN fresher f ON f.old = o.student_id;
DELETE FROM main.review_comments WHERE student_id IN (SELECT new FROM fresher);
INSERT OR REPLACE INTO main.review_comments (review_id, student_id, portfolio_id,
    review_request_id, role, author, date, text)
SELECT o.review_id, f.new, o.portfolio_id, o.review_request_id, o.role, o.author, o.date, o.text
FROM own.review_comments o JOIN fresher f ON f.old = o.student_id;
DELETE FROM main.denied_requests WHERE student_id IN (SELECT new FROM fresher);
INSERT OR REPLACE INTO main.denied_requests (review_request_id, student_id, portfolio_id,
    denied_count, mine, created_at, skills)
SELECT o.review_request_id, f.new, o.portfolio_id, o.denied_count, o.mine, o.created_at, o.skills
FROM own.denied_requests o JOIN fresher f ON f.old = o.student_id;
UPDATE main.students SET fetched_at = f.fetched_at FROM fresher f WHERE f.new = students.id;

CREATE TEMP TABLE fresher_evidence AS SELECT s.old, s.new FROM student_of s
JOIN own.evidence_fetches o ON o.student_id = s.old
LEFT JOIN main.evidence_fetches m ON m.student_id = s.new
WHERE m.student_id IS NULL OR julianday(o.fetched_at) > julianday(m.fetched_at);
DELETE FROM main.evidence_items WHERE student_id IN (SELECT new FROM fresher_evidence);
INSERT INTO main.evidence_items (student_id, evidence_id, name, kind, created_at, updated_at,
    collections, skills)
SELECT f.new, o.evidence_id, o.name, o.kind, o.created_at, o.updated_at, o.collections, o.skills
FROM own.evidence_items o JOIN fresher_evidence f ON f.old = o.student_id;
DELETE FROM main.evidence_comments WHERE student_id IN (SELECT new FROM fresher_evidence);
INSERT OR REPLACE INTO main.evidence_comments (comment_id, student_id, evidence_id, parent_id,
    kind, text, created_at, author_id, author_name, author_role, version)
SELECT o.comment_id, f.new, o.evidence_id, o.parent_id, o.kind, o.text, o.created_at, o.author_id,
    o.author_name, o.author_role, o.version
FROM own.evidence_comments o JOIN fresher_evidence f ON f.old = o.student_id;
INSERT OR REPLACE INTO main.evidence_fetches (student_id, fetched_at, collections, error)
SELECT f.new, o.fetched_at, o.collections, o.error
FROM own.evidence_fetches o JOIN fresher_evidence f ON f.old = o.student_id;

CREATE TEMP TABLE fresher_lists AS
SELECT 1 FROM own.settings o WHERE o.key = 'requests_last_fetched' AND o.value IS NOT NULL
    AND NOT EXISTS (SELECT 1 FROM main.settings m WHERE m.key = o.key
                    AND julianday(m.value) >= julianday(o.value));
DELETE FROM main.received_requests WHERE EXISTS (SELECT 1 FROM fresher_lists);
INSERT INTO main.received_requests (review_request_id, title, student_name, student_portflow_id,
    portfolio_id, status, created_at, note, invitation_id)
SELECT review_request_id, title, student_name, student_portflow_id, portfolio_id, status,
    created_at, note, invitation_id
FROM own.received_requests WHERE EXISTS (SELECT 1 FROM fresher_lists);
DELETE FROM main.feedback_invitations WHERE EXISTS (SELECT 1 FROM fresher_lists);
INSERT INTO main.feedback_invitations SELECT * FROM own.feedback_invitations
WHERE EXISTS (SELECT 1 FROM fresher_lists);
DELETE FROM main.feedback_messages WHERE EXISTS (SELECT 1 FROM fresher_lists);
INSERT INTO main.feedback_messages SELECT * FROM own.feedback_messages
WHERE EXISTS (SELECT 1 FROM fresher_lists);

-- The search index: the number of a student is part of it.
INSERT OR IGNORE INTO main.index_evidence (student_id, evidence_id, version, text)
SELECT o.student_id, o.evidence_id, o.version, o.text FROM own.index_evidence o
JOIN student_of s ON s.old = o.student_id AND s.new = s.old;
INSERT OR IGNORE INTO main.index_pieces (student_id, item, source, part, context, text, model,
    vector)
SELECT o.student_id, o.item, o.source, o.part, o.context, o.text, o.model, o.vector
FROM own.index_pieces o JOIN student_of s ON s.old = o.student_id AND s.new = s.old;

-- Settings: not how far a fetch of other data came, and a choice with numbers of lists in it only
-- when those numbers are the same.
CREATE TEMP TABLE other_numbers AS
SELECT 1 FROM staff_of WHERE old != new UNION ALL SELECT 1 FROM guild_of WHERE old != new
UNION ALL SELECT 1 FROM squad_of WHERE old != new UNION ALL SELECT 1 FROM column_of WHERE old != new
UNION ALL SELECT 1 FROM item_of WHERE old != new;
INSERT OR REPLACE INTO main.settings (key, value)
SELECT key, value FROM own.settings
WHERE value IS NOT NULL
    AND (key NOT IN ('requests_last_fetched', 'fetch_last_finished', 'fetch_last_failed',
                     'fetch_last_changed', 'fetch_last_automatic')
         OR EXISTS (SELECT 1 FROM fresher_lists))
    AND (NOT (key LIKE 'filters%' OR key LIKE '%\_who' ESCAPE '\' OR key LIKE '%column%'
              OR key = 'detailed_table_order')
         OR NOT EXISTS (SELECT 1 FROM other_numbers));

DROP TABLE staff_of; DROP TABLE guild_of; DROP TABLE squad_key; DROP TABLE squad_of;
DROP TABLE column_of; DROP TABLE list_of; DROP TABLE item_of; DROP TABLE student_of;
DROP TABLE added; DROP TABLE theme_of; DROP TABLE talk_added; DROP TABLE talk_of; DROP TABLE fresher;
DROP TABLE fresher_evidence; DROP TABLE fresher_lists; DROP TABLE other_numbers;
