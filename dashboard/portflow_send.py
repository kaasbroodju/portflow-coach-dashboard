"""Spec 073, 074: send the own assessment of a review request to Portflow.

The dashboard starts (or opens) the user's review, fills in the general comment and per skill the
level and comment, and saves it as a draft. Only with the action "indienen", after the user confirmed
"Definitief indienen" in the summary, does it also submit the review (spec 074, F6).
A field that already has something in Portflow is only overwritten after the user agrees (F6);
everything the dashboard does not fill in goes back unchanged (F4). API §4.16.
Labels are Dutch: they are shown to the user.
"""

import html
import re
import sqlite3
from datetime import datetime

from . import portflow_api, review_drafts
from .progress import normalize_name
from . import skill_sets

GENERAL = "algemeen"   # the key of the general comment among the fields
ACTIONS = ("concept", "bewerken", "indienen")   # spec 074, F1
ROLE_LABELS = {"coach": "coach", "assessor": "beoordelaar"}   # Portflow's role values (API §4.16), Dutch label
SUBMITTED = {200, 201, 204}
MONTHS = ["januari", "februari", "maart", "april", "mei", "juni", "juli", "augustus", "september", "oktober",
          "november", "december"]

_TAG = re.compile(r"<[^>]+>")
_BLOCK_END = re.compile(r"</p>|<br\s*/?>|</li>|</h\d>", re.IGNORECASE)


class SendError(Exception):
    """Sending did not work; the message is shown to the user (F8)."""

    def __init__(self, message: str, unauthorized: bool = False):
        super().__init__(message)
        self.unauthorized = unauthorized


def to_html(text: str) -> str:
    """F3: plain text to the HTML of the Portflow editor: every line a paragraph, `<` and `&` stay text."""
    lines = (text or "").strip().replace("\r\n", "\n").split("\n")
    return "".join(f"<p>{html.escape(line.strip(), quote=False)}</p>" for line in lines) if (text or "").strip() else ""


def to_text(value: str | None) -> str:
    """The visible text of a Portflow comment (HTML), for the question whether to overwrite it (F6)."""
    text = _BLOCK_END.sub("\n", value or "")
    text = html.unescape(_TAG.sub("", text)).replace("\xa0", " ")
    return "\n".join(line.strip() for line in text.split("\n") if line.strip())


def level_id(level_set: list | None, level: int, skill_set=None) -> str | None:
    """The id in Portflow's level set of a chosen level: matched on the label; at LEF "Startniveau" is 0
    (as portflow_fetch.resolve_level reads it), at a set with named levels the name (spec 076)."""
    wanted = (skill_set or skill_sets.lef_set()).portflow_label(level)
    for option in level_set or []:
        if not isinstance(option, dict) or option.get("id") is None:
            continue
        label = str(option.get("label", "")).strip()
        if wanted is not None and label.casefold() == wanted.casefold():
            return str(option["id"])
    return None


def level_label(level_set: list | None, value) -> str | None:
    """The label of a level id, to show what Portflow has now ("Startniveau" as 0)."""
    for option in level_set or []:
        if isinstance(option, dict) and value is not None and str(option.get("id")) == str(value):
            label = str(option.get("label", "")).strip()
            return "0" if label.casefold() == "startniveau" else label
    return None if value is None else str(value)


def nl_moment(stamp: str | None) -> str:
    """F7: "14 december 2026, 15:42" in local time."""
    try:
        moment = datetime.fromisoformat(stamp or "").astimezone()
    except ValueError:
        return ""
    return f"{moment.day} {MONTHS[moment.month - 1]} {moment.year}, {moment:%H:%M}"


def has_content(draft: dict[str, dict], general: str) -> bool:
    return bool((general or "").strip()) or any(p["level"] is not None or p["text"] for p in draft.values())


def plan(review: dict, draft: dict[str, dict], general: str, skill_set=None) -> tuple[list[dict], list[str]]:
    """The fields to fill in, with what Portflow has now, and the remarks for what cannot be sent.

    A field: {key, label, conflict, old_level, old_text, new_level, new_text, evaluation_id, level_id}.
    conflict: Portflow already has a level or a text there (F6). skill_set: the student's set (spec 076)."""
    skill_set = skill_set or skill_sets.lef_set()
    fields, remarks = [], []
    if (general or "").strip():
        old = to_text(review.get("comment"))
        fields.append({"key": GENERAL, "label": "Algemene toelichting", "conflict": bool(old),
                       "old_level": None, "old_text": old, "new_level": None, "new_text": general.strip()})
    by_skill = _by_skill(review, skill_set)
    for code in skill_set.codes:
        part = draft.get(code)
        if not part or (part["level"] is None and not part["text"]):
            continue
        if code not in by_skill:
            remarks.append(f"{code} staat niet in dit verzoek in Portflow; niet verstuurd.")
            continue
        criterion, evaluation = by_skill[code]
        new_level_id = None
        if part["level"] is not None:
            new_level_id = level_id(criterion.get("level_set"), part["level"], skill_set)
            if new_level_id is None:
                remarks.append(f"Niveau {skill_set.level_name(part['level'])} bestaat in Portflow niet bij {code}; "
                               f"{code} is niet verstuurd.")
                continue
        old_text = to_text(evaluation.get("comment"))
        old_level = level_label(criterion.get("level_set"), evaluation.get("level"))
        fields.append({"key": code, "label": f"{code} {skill_set.names.get(code, code)}",
                       "conflict": evaluation.get("level") is not None or bool(old_text),
                       "old_level": old_level, "old_text": old_text, "new_level": skill_set.level_name(part["level"]),
                       "new_text": part["text"],
                       "evaluation_id": evaluation.get("id"), "level_id": new_level_id})
    return fields, remarks


def _by_skill(review: dict, skill_set=None) -> dict[str, tuple[dict, dict]]:
    """Per skill code (of the student's set): the criterion in Portflow and the user's evaluation of it."""
    match = (skill_set or skill_sets.lef_set()).match
    evaluations = {e.get("criterion_id"): e for e in review.get("criterion_evaluations") or [] if isinstance(e, dict)}
    by_skill = {}
    for criterion in review.get("criteria") or []:
        code = match(criterion.get("name")) if isinstance(criterion, dict) else None
        if code and not criterion.get("excluded") and criterion.get("id") in evaluations:
            by_skill.setdefault(code, (criterion, evaluations[criterion["id"]]))
    return by_skill


def _count(n: int, what: str) -> str:
    return f"Bij {n} {'vaardigheid' if n == 1 else 'vaardigheden'} ontbreekt {what}."


def submit_role(conn: sqlite3.Connection, student_id: int | None, user_name: str | None) -> str:
    """Spec 074, F6: the role to submit with: coach when the student is a coach student of the user
    (docs/gegevensmodel.md, "Mijn coachstudenten"), otherwise assessor ("beoordelaar")."""
    me = normalize_name(user_name)
    row = conn.execute("SELECT c.name FROM students s JOIN staff c ON c.id = s.coach_id WHERE s.id = ?",
                       (student_id,)).fetchone() if student_id else None
    return "coach" if me and row and normalize_name(row["name"]) == me else "assessor"


def summary(conn: sqlite3.Connection, request_id: int, token: str | None, skills: list[dict], api=None,
            role: str | None = None, skill_set=None) -> dict:
    """Spec 074, F2-F4: per skill of the request (in the order OC ... RE) what the student asks, the own
    level, whether there is a comment and what Portflow has now; with warnings for a missing level or
    comment (F3) and which fields already have something in Portflow (F4). skills: [{code, name, claimed}].
    Raises SendError."""
    api = api or portflow_api
    skill_set = skill_set or skill_sets.lef_set()
    received = _request(conn, request_id, token)
    draft = review_drafts.load(conn, request_id)
    general = review_drafts.load_extras(conn, request_id)["general"]
    review = _check(*api.start_review(token, received["invitation_id"]))
    fields, remarks = plan(review, draft, general, skill_set)
    conflicts = {f["key"] for f in fields if f["conflict"]}
    by_skill = _by_skill(review, skill_set)
    rows = []
    order = {code: i for i, code in enumerate(skill_set.codes)}
    for skill in sorted(skills, key=lambda s: order.get(s["code"], len(order))):
        code = skill["code"]
        part = draft.get(code) or {"level": None, "text": ""}
        criterion, evaluation = by_skill.get(code, (None, None))
        warnings = (["Geen niveau gekozen"] if part["level"] is None else []) + ([] if part["text"] else ["Geen toelichting"])
        rows.append({"code": code, "name": skill.get("name") or skill_set.names.get(code, code),
                     "category": skill_set.categories.get(code, ""),
                     "claimed": skill.get("claimed"), "level": skill_set.level_name(part["level"]), "has_text": bool(part["text"]),
                     "in_portflow": evaluation is not None,
                     "portflow_level": level_label(criterion.get("level_set"), evaluation.get("level")) if evaluation else None,
                     "portflow_text": bool(to_text(evaluation.get("comment"))) if evaluation else False,
                     "conflict": code in conflicts, "warnings": warnings})
    notes = []
    missing_level = sum(1 for row in rows if row["level"] is None)
    missing_text = sum(1 for row in rows if not row["has_text"])
    if missing_level:
        notes.append(_count(missing_level, "een niveau"))
    if missing_text:
        notes.append(_count(missing_text, "een toelichting"))
    return {"status": "samenvatting", "rows": rows, "notes": notes or ["Alles is ingevuld."], "complete": not notes,
            "general": {"has_text": bool((general or "").strip()), "portflow_text": bool(to_text(review.get("comment"))),
                        "conflict": GENERAL in conflicts},
            "remarks": remarks, "can_send": has_content(draft, general),
            "role": {"value": role, "label": ROLE_LABELS.get(role, role)} if role else None}


def body(review: dict, fields: list[dict]) -> dict:
    """F3, F4: the whole review as Portflow has it, with only the given fields replaced. A field
    without a new level keeps its level; without a new text it keeps its text."""
    comment = review.get("comment") or ""
    replace = {f["evaluation_id"]: f for f in fields if f["key"] != GENERAL}
    for f in fields:
        if f["key"] == GENERAL:
            comment = to_html(f["new_text"])
    criterion_evaluations = []
    for e in review.get("criterion_evaluations") or []:
        if not isinstance(e, dict):
            continue
        level, text = e.get("level"), e.get("comment") or ""
        f = replace.get(e.get("id"))
        if f:
            level = f["level_id"] if f["level_id"] is not None else level
            text = to_html(f["new_text"]) if f["new_text"] else text
        criterion_evaluations.append({"id": e.get("id"), "level": level, "comment": text})
    sub = [{"id": e.get("id"), "level": e.get("level"), "comment": e.get("comment") or ""}
           for e in review.get("sub_criterion_evaluations") or [] if isinstance(e, dict)]
    return {"comment": comment, "criterion_evaluations": criterion_evaluations, "sub_criterion_evaluations": sub}


def _check_status(status: int) -> None:
    if status == 401:
        raise SendError("Verbinding met Portflow verlopen, log opnieuw in.", unauthorized=True)
    if status == 0:
        raise SendError("Portflow is niet bereikbaar. Controleer je internetverbinding en probeer het opnieuw.")
    if status != 200:
        raise SendError(f"Portflow gaf een fout (status {status}). Je concept staat er nog; kopieer je tekst als het "
                        "blijft mislukken.")


def _check(status: int, review: dict | None) -> dict:
    _check_status(status)
    if not review or not isinstance(review.get("id"), int) or not isinstance(review.get("criterion_evaluations"), list):
        raise SendError("Portflow gaf een onverwacht antwoord; misschien is Portflow veranderd. Je concept staat er nog; "
                        "kopieer je tekst naar Portflow.")
    return review


def _request(conn: sqlite3.Connection, request_id: int, token: str | None) -> sqlite3.Row:
    if not token:
        raise SendError("Er is geen verbinding met Portflow. Log eerst in via Portflow verbinden.")
    received = portflow_ids(conn, request_id)
    if received is None:
        raise SendError("Het dashboard kent dit verzoek in Portflow nog niet. Klik op Verversen en probeer het daarna opnieuw.")
    return received


def portflow_ids(conn: sqlite3.Connection, request_id: int) -> sqlite3.Row | None:
    """The stored request with its invitation and portfolio in Portflow, or None when they are not known yet."""
    received = conn.execute("SELECT * FROM received_requests WHERE review_request_id = ?", (request_id,)).fetchone()
    if received is None or received["invitation_id"] is None or received["portfolio_id"] is None:
        return None
    return received


# Spec 074, experiment E1: a direct link to the review, opened in the user's own browser instead of the
# login browser. Only shown to the developer while it is being tried out; remove after the experiment.
DIRECT_LINK_TESTER = "Peter Snoek"
REVIEW_PAGE = "https://portfolio.drieam.app/portfolio/progress-review/start-review/{invitation_id}/portfolio/{portfolio_id}"


def direct_review_link(conn: sqlite3.Connection, request_id: int, user_name: str | None) -> str | None:
    """Spec 074, E1: the review's own page in Portflow, for the tester only; None otherwise or when unknown."""
    if normalize_name(user_name) != normalize_name(DIRECT_LINK_TESTER):
        return None
    received = portflow_ids(conn, request_id)
    if received is None:
        return None
    return REVIEW_PAGE.format(invitation_id=received["invitation_id"], portfolio_id=received["portfolio_id"])


def send(conn: sqlite3.Connection, request_id: int, token: str | None, overwrite: set[str] | None = None,
         api=None, action: str = "concept", role: str | None = None, skill_set=None) -> dict:
    """Spec 073 F2-F7, spec 074 F5-F6. overwrite None: ask first when a field in Portflow already has
    something ({'status': 'vragen', 'fields': [...]}); otherwise the keys that may be overwritten.
    Sent: {'status': 'verstuurd', 'sent_at', 'remarks', 'sent', 'kept'}. With action "indienen" (and a
    role) the review is then submitted: {'status': 'ingediend', 'submitted_at', ...}; when Portflow
    refuses that, {'status': 'niet_ingediend', 'message', ...} (the draft is in Portflow). Raises SendError."""
    api = api or portflow_api
    submit = action == "indienen"
    if submit and role not in ROLE_LABELS:
        raise SendError("Het dashboard weet niet met welke rol het moet indienen.")
    received = _request(conn, request_id, token)
    draft = review_drafts.load(conn, request_id)
    general = review_drafts.load_extras(conn, request_id)["general"]
    if not has_content(draft, general):
        raise SendError("Er is nog niets ingevuld om te versturen.")

    review = _check(*api.start_review(token, received["invitation_id"]))
    fields, remarks = plan(review, draft, general, skill_set)
    if not fields and not submit:
        raise SendError(" ".join(remarks) or "Er is niets om te versturen.")
    conflicts = [f for f in fields if f["conflict"]]
    if overwrite is None and conflicts:
        return {"status": "vragen", "remarks": remarks,
                "fields": [{k: f[k] for k in ("key", "label", "old_level", "old_text", "new_level", "new_text")}
                           for f in conflicts]}
    chosen = [f for f in fields if not f["conflict"] or f["key"] in (overwrite or set())]
    kept = [f["label"] for f in fields if f not in chosen]
    if not chosen and not submit:
        return {"status": "niets", "remarks": remarks, "kept": kept}
    result = {"remarks": remarks, "kept": kept, "sent": [f["label"] for f in chosen]}
    if chosen:
        status, _ = api.save_review(token, received["portfolio_id"], review["id"], body(review, chosen))
        _check_status(status)
        result["sent_at"] = nl_moment(review_drafts.mark_sent(conn, request_id))
    if not submit:
        return {"status": "verstuurd", **result}

    status, _ = api.submit_review(token, received["portfolio_id"], review["id"], {**body(review, chosen), "role": role})
    if status not in SUBMITTED:   # F6: the draft is in Portflow; the user can finish it there
        if status == 401:
            message = "Verbinding met Portflow verlopen, log opnieuw in."
        elif status == 0:
            message = "Portflow is niet bereikbaar. Controleer je internetverbinding en probeer het opnieuw."
        else:
            message = f"Portflow wilde de beoordeling niet indienen (status {status})."
        return {"status": "niet_ingediend", "message": message, "unauthorized": status == 401, **result}
    return {"status": "ingediend", "submitted_at": nl_moment(review_drafts.mark_submitted(conn, request_id)),
            "role": ROLE_LABELS[role], **result}
