-- Spec 091: the open requests of which the student did not submit the self-evaluation, as Portflow
-- says it. For these `evaluations` has a row of kind 'self' per skill too, made from the request
-- itself (spec 046, F12), so those rows do not tell. Only for this app.
CREATE TABLE IF NOT EXISTS unfinished_requests (
    review_request_id INTEGER PRIMARY KEY,
    student_id        INTEGER NOT NULL REFERENCES students(id) ON DELETE CASCADE
);
