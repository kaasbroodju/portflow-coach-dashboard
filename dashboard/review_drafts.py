"""Spec 055, F8: the user's own draft assessment of a review request, kept on the laptop.

Per requested skill a level (0-4) and a comment, and (spec 073, F0) a general comment. The user
copies the texts (F9) or sends them to Portflow as a draft (spec 073, portflow_send). Separate from the own judgment of the AI advice
(spec 040, ai_judgment), as chosen on 2026-12-08 (F4a).
"""

import sqlite3
from datetime import datetime, timezone



def load(conn: sqlite3.Connection, request_id: int) -> dict[str, dict]:
    """{skill: {'level': int | None, 'text': str}} of what was kept for this request."""
    return {r["skill"]: {"level": r["level"], "text": r["text"]}
            for r in conn.execute("SELECT skill, level, text FROM review_drafts WHERE review_request_id = ?", (request_id,))}


def _level(value, count: int = 5) -> int | None:
    value = (value or "").strip() if isinstance(value, str) else value
    try:
        number = int(value)
    except (TypeError, ValueError):
        return None
    return number if 0 <= number < count else None   # LEF 0-4; a set's own levels by their place (spec 076)


def from_form(codes: list[str], form, count: int = 5) -> dict[str, dict]:
    """The draft as sent by the form: fields niveau-<code> and tekst-<code>.
    Only the requested skills (`codes`, the skills of the request in the student's set); anything else is
    ignored. `count`: the number of levels of the set (LEF: 0-4)."""
    return {code: {"level": _level(form.get(f"niveau-{code}"), count), "text": (form.get(f"tekst-{code}") or "").strip()}
            for code in codes}


def save(conn: sqlite3.Connection, request_id: int, draft: dict[str, dict]) -> None:
    """Replaces the draft of this request. An empty draft leaves no rows behind."""
    now = datetime.now(timezone.utc).isoformat()
    with conn:
        conn.execute("DELETE FROM review_drafts WHERE review_request_id = ?", (request_id,))
        conn.executemany(
            "INSERT INTO review_drafts (review_request_id, skill, level, text, updated_at) VALUES (?, ?, ?, ?, ?)",
            [(request_id, skill, part["level"], part["text"], now) for skill, part in draft.items()
             if part["level"] is not None or part["text"]])


GENERAL_FIELD = "tekst-algemeen"   # spec 073, F0


def load_extras(conn: sqlite3.Connection, request_id: int) -> dict:
    """Spec 073, 074: {'general': str, 'sent_at', 'submitted_at': ISO timestamp or None} of this request."""
    row = conn.execute("SELECT general, sent_at, submitted_at FROM review_draft_extras WHERE review_request_id = ?",
                       (request_id,)).fetchone()
    return {"general": row["general"] if row else "", "sent_at": row["sent_at"] if row else None,
            "submitted_at": row["submitted_at"] if row else None}


def save_general(conn: sqlite3.Connection, request_id: int, text: str) -> None:
    """Spec 073, F0: keep the general comment; the time it was sent stays."""
    with conn:
        conn.execute("INSERT INTO review_draft_extras (review_request_id, general) VALUES (?, ?) "
                     "ON CONFLICT (review_request_id) DO UPDATE SET general = excluded.general",
                     (request_id, (text or "").strip()))


def mark_sent(conn: sqlite3.Connection, request_id: int, moment: datetime | None = None) -> str:
    """Spec 073, F7: remember when the draft was sent to Portflow. Returns the stored timestamp."""
    stamp = (moment or datetime.now(timezone.utc)).isoformat()
    with conn:
        conn.execute("INSERT INTO review_draft_extras (review_request_id, sent_at) VALUES (?, ?) "
                     "ON CONFLICT (review_request_id) DO UPDATE SET sent_at = excluded.sent_at", (request_id, stamp))
    return stamp


def mark_submitted(conn: sqlite3.Connection, request_id: int, moment: datetime | None = None) -> str:
    """Spec 074, F6: remember when the dashboard submitted the review in Portflow. Returns the timestamp."""
    stamp = (moment or datetime.now(timezone.utc)).isoformat()
    with conn:
        conn.execute("INSERT INTO review_draft_extras (review_request_id, submitted_at) VALUES (?, ?) "
                     "ON CONFLICT (review_request_id) DO UPDATE SET submitted_at = excluded.submitted_at",
                     (request_id, stamp))
    return stamp
