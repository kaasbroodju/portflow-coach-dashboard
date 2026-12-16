"""Feedbackverzoeken (spec 080): the feedback requests students sent to the user (API §4.17).

Fetched in every fetch round (portflow_fetch), kept in feedback_invitations and feedback_messages.
The user writes an answer here (a local draft, feedback_drafts) and sends it to Portflow after
confirming it (F7), or completes the request without an answer (F8).
"""

import html
import json
import re
import sqlite3
from datetime import date, datetime, timedelta, timezone

from . import lef, portflow_api
from .evidence import _local_day, plain_text, safe_html
from .feedback import ROLES, _staff, role_of
from .progress import normalize_name
from .requests_to_review import waiting_text
from .skills import NAMES as SKILL_NAMES, SKILLS, skill_for_goal_name

S_ENABLED = "feedback_requests_on"   # F1: "0" = off; on by default
RECENT_DAYS = 30                     # F9: completed requests asked in the last 30 days
GENERAL = "algemeen"                 # the part of a draft with the general answer
EVIDENCE, COLLECTION = "EvidenceVersion", "Collection"
KIND_LABEL = {EVIDENCE: "bewijsstuk", COLLECTION: "collectie"}
MONTHS = ["januari", "februari", "maart", "april", "mei", "juni", "juli", "augustus", "september",
          "oktober", "november", "december"]


class Unauthorized(Exception):
    """Portflow answered 401: the token is no longer accepted."""


# Setting (F1) ------------------------------------------------------------------------------------

def enabled(conn: sqlite3.Connection) -> bool:
    """F1: whether feedback requests are used; the one place that decides it. On by default."""
    row = conn.execute("SELECT value FROM settings WHERE key = ?", (S_ENABLED,)).fetchone()
    return not row or row[0] != "0"


def save_enabled(conn: sqlite3.Connection, on: bool) -> None:
    with conn:
        conn.execute("INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                     (S_ENABLED, "1" if on else "0"))


def settings_summary(conn: sqlite3.Connection) -> str:
    """The line in the closed section Feedbackverzoeken at Instellingen (spec 053, F4)."""
    if not enabled(conn):
        return "Uit"
    count = open_count(conn)
    return f"Aan · {count} open" if count else "Aan"


# Fetching (F2) -----------------------------------------------------------------------------------

def _int(value) -> int | None:
    return value if isinstance(value, int) and not isinstance(value, bool) else None


def _text(value) -> str:
    return value if isinstance(value, str) else ""


def parse_invitation(item: dict) -> dict | None:
    """One item of GET /feedback-request/invitations (API §4.17) as a row; None when it is unusable."""
    request = item.get("request") if isinstance(item.get("request"), dict) else {}
    invitation_id, request_id = _int(item.get("id")), _int(request.get("id"))
    portfolio_id = _int(item.get("portfolio_id")) or _int(request.get("portfolio_id"))
    if invitation_id is None or request_id is None or portfolio_id is None:
        return None
    return {
        "invitation_id": invitation_id, "request_id": request_id, "comment_id": _int(request.get("comment_id")),
        "portfolio_id": portfolio_id, "recipient_id": _int(item.get("recipient_id")),
        "student_portflow_id": _int(request.get("portfolio_owner_id")),
        "student_name": _text(request.get("portfolio_owner_name")).strip(),
        "resource_type": _text(request.get("resource_type")), "resource_id": _int(request.get("resource_id")),
        "resource_name": _text(request.get("resource_name")).strip(),
        "completed": 1 if item.get("completed") is True else 0,
        "created_at": _text(item.get("created_at")) or _text(request.get("created_at")),
        "due_date": _text(request.get("suggested_due_date")) or None,
    }


def _moment(value: str) -> datetime | None:
    try:
        moment = datetime.fromisoformat(value.replace("Z", "+00:00"))
    except (AttributeError, ValueError):
        return None
    return moment if moment.tzinfo else moment.replace(tzinfo=timezone.utc)


BASIC = ["request_id", "comment_id", "portfolio_id", "recipient_id", "student_portflow_id", "student_name",
         "resource_type", "resource_id", "resource_name", "completed", "created_at", "due_date"]


def fetch(conn: sqlite3.Connection, token: str, now: datetime, *, api=None, retry: dict | None = None,
          refresh: tuple[int, ...] = ()) -> bool:
    """F2, F9: the open requests to the user and the completed ones asked in the last 30 days, with the
    details of every open one, of a completed one that has none yet, and of the ones in `refresh`.
    A failed call keeps what was stored. Returns whether the list was fetched. Raises Unauthorized."""
    api, retry = api or portflow_api, retry or {}
    status, open_items = api.feedback_invitations(token, False, **retry)
    if status == 401:
        raise Unauthorized
    if status != 200 or open_items is None:
        return False
    done_status, done_items = api.feedback_invitations(token, True, first_page_only=True, **retry)
    if done_status == 401:
        raise Unauthorized
    cutoff = now - timedelta(days=RECENT_DAYS)
    rows = [r for r in (parse_invitation(i) for i in open_items) if r]
    for row in (r for r in (parse_invitation(i) for i in done_items or []) if r):
        moment = _moment(row["created_at"])
        if moment and moment >= cutoff:
            rows.append(row)
    keep_completed = done_status != 200   # the completed ones could not be fetched: keep the stored ones
    ids = {r["invitation_id"] for r in rows}
    with conn:
        stale = [r[0] for r in conn.execute("SELECT invitation_id, completed FROM feedback_invitations")
                 if r[0] not in ids and not (keep_completed and r[1])]
        for invitation_id in stale:
            for table in ("feedback_invitations", "feedback_messages", "feedback_drafts"):
                conn.execute(f"DELETE FROM {table} WHERE invitation_id = ?", (invitation_id,))
        for row in rows:
            conn.execute(
                f"INSERT INTO feedback_invitations (invitation_id, {', '.join(BASIC)}) "
                f"VALUES (:invitation_id, {', '.join(':' + c for c in BASIC)}) "
                f"ON CONFLICT(invitation_id) DO UPDATE SET {', '.join(f'{c} = excluded.{c}' for c in BASIC)}", row)
    for row in conn.execute("SELECT * FROM feedback_invitations").fetchall():
        if not row["completed"] or row["details_at"] is None or row["invitation_id"] in refresh:
            fetch_details(conn, token, dict(row), api=api, retry=retry)
    return True


def _goals(request: dict) -> list[dict]:
    """The skills the student asks about, in the order OC ... RE; goals that are not a skill after them."""
    goals = []
    for goal in request.get("goals") or []:
        if not isinstance(goal, dict) or _int(goal.get("id")) is None:
            continue
        name = _text(goal.get("name")).strip()
        goals.append({"requested_goal_id": goal["id"], "name": name, "code": skill_for_goal_name(name),
                      "sub_goals": [s["id"] for s in goal.get("sub_goals") or [] if isinstance(s, dict) and _int(s.get("id")) is not None]})
    return sorted(goals, key=lambda g: SKILLS.index(g["code"]) if g["code"] in SKILLS else len(SKILLS))


def _invitees(request: dict) -> list[dict]:
    """Everyone the student asked, with whether they completed it (API §4.17: invitees and invitations)."""
    completed = {_int(i.get("recipient_id")): i.get("completed") is True
                 for i in request.get("invitations") or [] if isinstance(i, dict)}
    people = []
    for person in request.get("invitees") or []:
        if isinstance(person, dict) and _int(person.get("id")) is not None:
            people.append({"id": person["id"], "name": _text(person.get("name")).strip(),
                           "role": _text(person.get("current_role")), "completed": completed.get(person["id"], False)})
    return people


def _message(invitation_id: int, comment: dict, kind: str) -> dict:
    author = comment.get("created_by") if isinstance(comment.get("created_by"), dict) else {}
    return {"invitation_id": invitation_id, "comment_id": comment["id"], "parent_id": _int(comment.get("parent_id")),
            "kind": kind, "text": _text(comment.get("text")), "created_at": _text(comment.get("created_at")),
            "author_id": _int(author.get("id")), "author_name": _text(author.get("name")).strip(),
            "author_role": _text(comment.get("created_by_role")) or _text(author.get("current_role"))}


NO_ACCESS = "Dit verzoek is niet meer te openen in het dashboard; misschien deelt de student het niet meer met je."


def fetch_details(conn: sqlite3.Connection, token: str, row: dict, *, api=None, retry: dict | None = None) -> None:
    """F2, F5: the question, the skills asked about, everyone asked, the replies under the question and
    (D1) the other remarks on the same evidence or collection after it. Raises Unauthorized."""
    api, retry = api or portflow_api, retry or {}
    invitation_id, portfolio_id = row["invitation_id"], row["portfolio_id"]

    def failed(message: str) -> None:
        with conn:
            conn.execute("UPDATE feedback_invitations SET details_at = ?, details_error = ? WHERE invitation_id = ?",
                         (datetime.now(timezone.utc).isoformat(), message, invitation_id))

    evidence_id = row.get("evidence_id")
    if row["resource_type"] == COLLECTION:
        status, comments = api.collection_comments(token, portfolio_id, row["resource_id"], **retry)
    else:
        if evidence_id is None and row["comment_id"] is not None:
            status, question = api.comment(token, portfolio_id, row["comment_id"])
            if status == 401:
                raise Unauthorized
            if status == 200 and question and question.get("commentable_type") == "Evidence":
                evidence_id = _int(question.get("commentable_id"))
        if evidence_id is None:
            failed(NO_ACCESS)
            return
        status, comments = api.evidence_comments(token, portfolio_id, evidence_id, **retry)
    if status == 401:
        raise Unauthorized
    if status != 200 or comments is None:
        failed(NO_ACCESS if status in (403, 404) else "De details konden niet worden opgehaald; probeer Verversen.")
        return
    question = next((c for c in comments if c.get("id") == row["comment_id"]), None)
    if question is None:
        failed("De vraag staat niet meer in Portflow; misschien heeft de student hem verwijderd.")
        return
    request = question.get("feedback_request") if isinstance(question.get("feedback_request"), dict) else {}
    version = question.get("evidence_version") if isinstance(question.get("evidence_version"), dict) else {}
    messages = []

    def replies_to(comment: dict, kind: str) -> None:
        if not comment.get("child_count"):
            return
        status, children = api.comment_children(token, portfolio_id, comment["id"], **retry)
        if status == 401:
            raise Unauthorized
        messages.extend(_message(invitation_id, c, kind) for c in children or [] if _int(c.get("id")) is not None)

    replies_to(question, "reply")
    asked = _text(question.get("created_at"))
    for remark in comments:
        if (_int(remark.get("id")) is not None and remark["id"] != question["id"] and remark.get("parent_id") is None
                and remark.get("comment_type") == "comment" and _text(remark.get("created_at")) >= asked):
            messages.append(_message(invitation_id, remark, "remark"))
            replies_to(remark, "remark")
    with conn:
        conn.execute(
            "UPDATE feedback_invitations SET details_at = ?, details_error = '', text = ?, evidence_id = ?, version = ?, "
            "goals = ?, invitees = ? WHERE invitation_id = ?",
            (datetime.now(timezone.utc).isoformat(), _text(question.get("text")), evidence_id,
             _int(version.get("version_number")), json.dumps(_goals(request)), json.dumps(_invitees(request)), invitation_id))
        conn.execute("DELETE FROM feedback_messages WHERE invitation_id = ?", (invitation_id,))
        conn.executemany(
            "INSERT OR REPLACE INTO feedback_messages (invitation_id, comment_id, parent_id, kind, text, created_at, "
            "author_id, author_name, author_role) VALUES (:invitation_id, :comment_id, :parent_id, :kind, :text, "
            ":created_at, :author_id, :author_name, :author_role)", messages)


# Showing (F3-F5, F9) -----------------------------------------------------------------------------

def open_count(conn: sqlite3.Connection) -> int:
    """F3: the number for the menu; 0 when the setting is off."""
    if not enabled(conn):
        return 0
    return conn.execute("SELECT COUNT(*) FROM feedback_invitations WHERE completed = 0").fetchone()[0]


def long_date(value: str | None) -> str:
    day = _local_day(value or "")
    return f"{day.day} {MONTHS[day.month - 1]} {day.year}" if day else ""


def _short_date(value: str | None) -> str:
    day = _local_day(value or "")
    return f"{day.day} {MONTHS[day.month - 1][:3]}" if day else ""


def _json_list(value: str | None) -> list:
    try:
        data = json.loads(value or "[]")
    except ValueError:
        return []
    return data if isinstance(data, list) else []


def _student_ids(conn: sqlite3.Connection) -> dict[int, int]:
    """Portflow user id -> id of the student in the dashboard."""
    return {r[0]: r[1] for r in conn.execute("SELECT portflow_user_id, id FROM students WHERE portflow_user_id IS NOT NULL")}


def _status_of(person: dict, answered: set[int]) -> str:
    if person["id"] in answered:
        return "beantwoord"
    return "afgerond" if person["completed"] else "open"


def _others_text(others: list[dict], answered: set[int]) -> str:
    """F4: 'alleen aan jou', 'ook aan J. Jansen (beantwoord)', 'ook aan 3 anderen (2 beantwoord)'."""
    if not others:
        return "alleen aan jou"
    done = sum(1 for p in others if _status_of(p, answered) != "open")
    if len(others) <= 2:
        return "ook aan " + " en ".join(f"{p['name'] or 'onbekend'} ({_status_of(p, answered)})" for p in others)
    return f"ook aan {len(others)} anderen ({done} beantwoord of afgerond)"


def items(conn: sqlite3.Connection, today: date, completed: bool) -> list[dict]:
    """F4, F9: the open requests, or the completed ones, newest first, for the list."""
    students = _student_ids(conn)
    result = []
    for row in conn.execute("SELECT * FROM feedback_invitations WHERE completed = ? ORDER BY created_at DESC, invitation_id DESC",
                            (1 if completed else 0,)):
        replies = conn.execute("SELECT author_id FROM feedback_messages WHERE invitation_id = ? AND kind = 'reply'",
                               (row["invitation_id"],)).fetchall()
        answered = {r[0] for r in replies if r[0] is not None}
        invitees = _json_list(row["invitees"])
        others = [p for p in invitees if p.get("id") != row["recipient_id"]]
        day = _local_day(row["created_at"])
        result.append({
            "id": row["invitation_id"], "name": row["resource_name"] or "(zonder naam)",
            "kind": KIND_LABEL.get(row["resource_type"], "onbekend"),
            "student": row["student_name"] or "Onbekend", "student_id": students.get(row["student_portflow_id"]),
            "skills": [g["code"] for g in _json_list(row["goals"]) if g.get("code") in SKILLS],
            "date": _short_date(row["created_at"]), "long_date": long_date(row["created_at"]),
            "waiting": waiting_text((today - day).days) if day else "",
            "due": long_date(row["due_date"]) if row["due_date"] else "",
            "others": _others_text(others, answered) if row["details_at"] and not row["details_error"] else "",
            "replies": len(replies),
        })
    return result


def _show(message: dict, own_id: int | None, staff: dict, user_id: int | None, mention=None) -> dict:
    role = "zelf" if message["author_id"] is not None and message["author_id"] == own_id else role_of(message, None, staff)
    return {"author": message["author_name"] or "Onbekend", "role": "jij" if message["author_id"] == user_id else ROLES[role],
            "date": long_date(message["created_at"]),
            "text": safe_html(message["text"], mention) if plain_text(message["text"]) else "",   # F11
            "is_me": user_id is not None and message["author_id"] == user_id}


def page(conn: sqlite3.Connection, invitation_id: int, mention=None) -> dict | None:
    """F5, F6, F9: everything the page of one request shows; None when it is not known (any more).
    mention: (evidence id, label) -> link address, for evidence named in the texts (F11)."""
    row = conn.execute("SELECT * FROM feedback_invitations WHERE invitation_id = ?", (invitation_id,)).fetchone()
    if row is None:
        return None
    row = dict(row)
    staff = _staff(conn)
    own_id, user_id = row["student_portflow_id"], row["recipient_id"]
    messages = [dict(m) for m in conn.execute(
        "SELECT * FROM feedback_messages WHERE invitation_id = ? ORDER BY created_at, comment_id", (invitation_id,))]
    replies = [_show(m, own_id, staff, user_id, mention) for m in messages if m["kind"] == "reply"]
    answered = {m["author_id"] for m in messages if m["kind"] == "reply" and m["author_id"] is not None}
    remarks = []
    for m in (m for m in messages if m["kind"] == "remark" and m["parent_id"] is None):
        remarks.append(dict(_show(m, own_id, staff, user_id, mention),
                            replies=[_show(r, own_id, staff, user_id, mention) for r in messages
                                     if r["kind"] == "remark" and r["parent_id"] == m["comment_id"]]))
    invitees = []
    for person in _json_list(row["invitees"]):
        me = person.get("id") == user_id
        status = _status_of(person, answered)
        invitees.append({"name": "jij" if me else (person.get("name") or "Onbekend"), "is_me": me, "status": status,
                         "role": {"student": "student"}.get(person.get("role"), "docent" if person.get("role") else "")})
    invitees.sort(key=lambda p: (not p["is_me"], p["name"].casefold()))
    goals = []
    for goal in _json_list(row["goals"]):
        code = goal.get("code") if goal.get("code") in SKILLS else None
        levels = [(n, lef.level_text(code, n)) for n in range(1, 5)] if code else []
        goals.append({"id": goal.get("requested_goal_id"), "code": code,
                      "name": SKILL_NAMES[code] if code else goal.get("name") or "Doel",
                      "levels": [(n, t) for n, t in levels if t], "field": f"tekst-doel-{goal.get('requested_goal_id')}"})
    student_id = _student_ids(conn).get(row["student_portflow_id"])
    return {
        "id": invitation_id, "request_id": row["request_id"], "portfolio_id": row["portfolio_id"],
        "name": row["resource_name"] or "(zonder naam)", "kind": KIND_LABEL.get(row["resource_type"], "onbekend"),
        "is_evidence": row["resource_type"] == EVIDENCE, "evidence_id": row["evidence_id"],
        "version": f"V{row['version']}" if row["version"] else "",
        "student": row["student_name"] or "Onbekend", "student_id": student_id,
        "student_portflow_id": row["student_portflow_id"],
        "date": long_date(row["created_at"]), "due": long_date(row["due_date"]) if row["due_date"] else "",
        "completed": bool(row["completed"]), "fetched": row["details_at"] is not None, "error": row["details_error"],
        "question": safe_html(row["text"] or "", mention) if row["text"] else "",
        "goals": goals, "invitees": invitees, "replies": replies, "remarks": remarks,
        "draft": load_draft(conn, invitation_id),
    }


def neighbours(conn: sqlite3.Connection, invitation_id: int) -> tuple[int | None, int | None]:
    """F5: the previous and next open request in the list (newest first)."""
    ids = [r[0] for r in conn.execute(
        "SELECT invitation_id FROM feedback_invitations WHERE completed = 0 ORDER BY created_at DESC, invitation_id DESC")]
    if invitation_id not in ids:
        return None, None
    i = ids.index(invitation_id)
    return (ids[i - 1] if i > 0 else None), (ids[i + 1] if i + 1 < len(ids) else None)


# The own answer (F6) ------------------------------------------------------------------------------

def load_draft(conn: sqlite3.Connection, invitation_id: int) -> dict[str, str]:
    """{part: text}: part 'algemeen' or a requested goal id (as text)."""
    return {r["part"]: r["text"] for r in conn.execute(
        "SELECT part, text FROM feedback_drafts WHERE invitation_id = ?", (invitation_id,))}


def parts(data: dict) -> list[tuple[str, str]]:
    """(part, form field) of every text box of this request."""
    return [(GENERAL, "tekst-algemeen")] + [(str(g["id"]), g["field"]) for g in data["goals"]]


def save_draft(conn: sqlite3.Connection, invitation_id: int, data: dict, form) -> None:
    """F6: keep what the form sends; an empty text leaves no row behind."""
    now = datetime.now(timezone.utc).isoformat()
    with conn:
        for part, field in parts(data):
            if field not in form:
                continue
            text = (form.get(field) or "").strip()
            conn.execute("DELETE FROM feedback_drafts WHERE invitation_id = ? AND part = ?", (invitation_id, part))
            if text:
                conn.execute("INSERT INTO feedback_drafts (invitation_id, part, text, updated_at) VALUES (?, ?, ?, ?)",
                             (invitation_id, part, text, now))


# Sending (F7, F8) ----------------------------------------------------------------------------------

def to_html(text: str) -> str:
    """Plain text from a text box as the HTML of Portflow's editor: paragraphs, a single newline a <br>."""
    paragraphs = [p.strip() for p in re.split(r"\n\s*\n", (text or "").strip()) if p.strip()]
    return "".join("<p>" + "<br>".join(html.escape(line) for line in p.splitlines()) + "</p>" for p in paragraphs)


def answer_role(conn: sqlite3.Connection, student_portflow_id: int | None, user_name: str | None) -> str:
    """F7 (F1): coach when the student is a coach student of the user, otherwise assessor (as spec 074, F6)."""
    me = normalize_name(user_name)
    row = conn.execute("SELECT c.name FROM students s JOIN staff c ON c.id = s.coach_id WHERE s.portflow_user_id = ?",
                       (student_portflow_id,)).fetchone() if student_portflow_id is not None else None
    return "coach" if me and row and normalize_name(row["name"]) == me else "assessor"


ROLE_NAMES = {"coach": "coach", "assessor": "beoordelaar"}


def answer_body(conn: sqlite3.Connection, invitation_id: int, data: dict, role: str) -> dict:
    """F7: what goes to Portflow (API §4.17), built from the stored draft."""
    draft = load_draft(conn, invitation_id)
    goals = {g["requested_goal_id"]: g for g in _json_list(conn.execute(
        "SELECT goals FROM feedback_invitations WHERE invitation_id = ?", (invitation_id,)).fetchone()[0])}
    return {
        "text": to_html(draft.get(GENERAL, "")), "attachments": [], "created_by_role": role,
        "goal_responses": [{"requested_goal_id": g["id"], "text": to_html(draft.get(str(g["id"]), "")),
                            "sub_goal_responses": [{"requested_sub_goal_id": s, "text": ""}
                                                   for s in (goals.get(g["id"]) or {}).get("sub_goals", [])]}
                           for g in data["goals"]],
    }


def has_answer(conn: sqlite3.Connection, invitation_id: int) -> bool:
    return any(text.strip() for text in load_draft(conn, invitation_id).values())


def _problem(status: int, what: str) -> dict:
    if status == 401:
        return {"status": "fout", "unauthorized": True,
                "message": "Portflow accepteert de verbinding niet meer. Log opnieuw in via Portflow verbinden; je antwoord blijft bewaard."}
    if status == 0:
        return {"status": "fout", "message": f"Portflow is niet bereikbaar; {what} is niet gelukt. Je antwoord blijft bewaard."}
    return {"status": "fout", "message": f"Portflow weigerde het (fout {status}); {what} is niet gelukt. Je antwoord blijft bewaard."}


def _after(conn: sqlite3.Connection, token: str, invitation_id: int, api) -> None:
    """After sending or completing: the request is completed, and its conversation is fetched again."""
    with conn:
        conn.execute("UPDATE feedback_invitations SET completed = 1 WHERE invitation_id = ?", (invitation_id,))
    row = conn.execute("SELECT * FROM feedback_invitations WHERE invitation_id = ?", (invitation_id,)).fetchone()
    try:
        fetch_details(conn, token, dict(row), api=api, retry={"retries": 1})
    except Unauthorized:
        pass   # it was sent; the next round shows the conversation


def send(conn: sqlite3.Connection, token: str | None, invitation_id: int, data: dict, role: str, *,
         api=None) -> dict:
    """F7: answer the request in Portflow. Only called after the user confirmed it."""
    api = api or portflow_api
    if not token:
        return {"status": "fout", "message": "Er is geen verbinding met Portflow; log eerst in via Portflow verbinden."}
    if data["completed"]:
        return {"status": "fout", "message": "Dit verzoek is al afgerond."}
    if not has_answer(conn, invitation_id):
        return {"status": "fout", "message": "Je antwoord is nog leeg."}
    status, _ = api.answer_feedback_request(token, data["portfolio_id"], data["request_id"],
                                            answer_body(conn, invitation_id, data, role))
    if not 200 <= status < 300:
        return _problem(status, "versturen")
    with conn:
        conn.execute("DELETE FROM feedback_drafts WHERE invitation_id = ?", (invitation_id,))
    _after(conn, token, invitation_id, api)
    return {"status": "verstuurd", "message": "Je antwoord staat in Portflow."}


def complete(conn: sqlite3.Connection, token: str | None, invitation_id: int, data: dict, *, api=None) -> dict:
    """F8: tick "afgerond" in Portflow without an answer. Only called after the user confirmed it."""
    api = api or portflow_api
    if not token:
        return {"status": "fout", "message": "Er is geen verbinding met Portflow; log eerst in via Portflow verbinden."}
    if data["completed"]:
        return {"status": "fout", "message": "Dit verzoek is al afgerond."}
    status, _ = api.complete_feedback_invitation(token, invitation_id)
    if not 200 <= status < 300:
        return _problem(status, "afronden")
    _after(conn, token, invitation_id, api)
    return {"status": "afgerond", "message": "Het verzoek is afgerond."}
