"""Fetching evaluations from Portflow and keeping a local copy (spec 005).

A fetch round runs in a background thread, started with the "Verversen" button (F5, F6),
or by itself once after the very first connection (spec 019, F2). A student whose reviews and
requests did not change since his last full fetch is skipped; Shift+click fetches fully (spec 047). Every round adds the
students who shared their portfolio and are not in the dashboard yet (spec 019, F1, F3).
Pages read `status()`; the token never leaves the connection object.
"""

import hashlib
import json
import re
import uuid
import threading
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timedelta, timezone
from typing import Callable

from . import autofill, db, portflow_api, portflow_link, staff, student_intake
from .progress import name_key
from . import skill_sets
from .skills import skill_for_goal_name

MAX_WORKERS = 8  # architectuur.md#verversen

S_LAST_FETCH = "fetch_last_finished"
S_REQUESTS_FETCHED = "requests_last_fetched"   # spec 030, F5
S_LAST_FETCH_FAILED = "fetch_last_failed"   # JSON list of student names
S_LAST_FETCH_AUTOMATIC = "fetch_last_automatic"   # spec 063, F11: "1" when the last round started by itself
S_AUTO_REFRESH = "auto_refresh"                  # spec 063, F7: "0" = off; on by default
S_AUTO_REFRESH_MINUTES = "auto_refresh_minutes"  # spec 063, F7: the interval
AUTO_REFRESH_CHOICES = [(30, "elke 30 minuten"), (60, "elk uur"), (120, "elke 2 uur"), (240, "elke 4 uur")]
AUTO_REFRESH_DEFAULT = 60
WAKE_GAP = timedelta(minutes=2)   # spec 063, F9: a longer pause between two checks means the laptop slept
S_FETCHED_VERSION = "fetch_full_version"   # spec 077, F3: the version of the last complete full round
S_LAST_CHANGED = "fetch_last_changed"      # spec 047, F6: students fetched fully ('' after Shift+click)

MONTHS = ["januari", "februari", "maart", "april", "mei", "juni", "juli",
          "augustus", "september", "oktober", "november", "december"]

# Fallbacks from the console app (API document §4.5 and §8); real responses use
# item.date and evaluation.reviewer.name (seen 2026-11-09).
DATE_KEYS = ["date", "submitted_at", "evaluated_at", "evaluation_date", "graded_at",
             "reviewed_at", "assessed_at", "created_at", "updated_at"]
ASSESSOR_KEYS = ["reviewer", "user", "author", "creator", "evaluator", "created_by"]


class Unauthorized(Exception):
    """Portflow answered 401: stop the round (F11)."""


# Reading one feedback item ------------------------------------------------------

def resolve_level(evaluation: dict) -> str | None:
    """`evaluation.level` points to `level_set[].id`; "Startniveau" becomes '0'."""
    level_id = evaluation.get("level")
    if level_id in (None, ""):
        return None
    for option in evaluation.get("level_set") or []:
        if str(option.get("id")) == str(level_id):
            label = str(option.get("label", "")).strip()
            return "0" if label.casefold() == "startniveau" else (label or None)
    return None


def resolve_date(item: dict) -> str:
    """ISO date (YYYY-MM-DD) of a feedback item, or '' if none is recognisable."""
    evaluation = item.get("evaluation") or {}
    for source in (item, evaluation):
        for key in DATE_KEYS:
            value = source.get(key)
            if isinstance(value, str) and len(value) >= 10 and value[4] == "-":
                return value[:10]
    return ""


def resolve_assessor(item: dict) -> str | None:
    evaluation = item.get("evaluation") or {}
    for source in (evaluation, item):
        for key in ASSESSOR_KEYS:
            person = source.get(key)
            if isinstance(person, dict) and isinstance(person.get("name"), str) and person["name"].strip():
                return " ".join(person["name"].split())
        for key in ("reviewer_name", "user_name", "author_name", "evaluator_name"):
            if isinstance(source.get(key), str) and source[key].strip():
                return " ".join(source[key].split())
    return None


def request_status(request: dict) -> str | None:
    """Spec 046, F10: the status of a whole review request from its invitation counts (API §4.12):
    open ('not_started' or 'in_progress') while an invitation is not started or in progress, then
    'denied' when a reviewer denied it, otherwise 'scored' (done). None when the counts are missing."""
    counts = {key: request.get(f"{key}_invitations_count") for key in ("not_started", "in_progress", "submitted", "denied")}
    if not all(isinstance(value, int) for value in counts.values()):
        return None
    if counts["in_progress"]:
        return "in_progress"
    if counts["not_started"]:
        return "not_started"
    return "denied" if counts["denied"] else "scored"


OPEN_REQUEST_STATUSES = ("not_started", "in_progress")


def open_reviewers(results: object) -> list[str]:
    """Spec 046, F11: the names of the reviewers of a request who have not started or are busy,
    without the student who sent it (API §4.14)."""
    if not isinstance(results, dict):
        return []
    requester = results.get("requester") if isinstance(results.get("requester"), dict) else {}
    names = []
    for entry in results.get("reviewers") or []:
        reviewer = entry.get("reviewer") if isinstance(entry, dict) and isinstance(entry.get("reviewer"), dict) else {}
        name = reviewer.get("name")
        if (entry.get("status") in OPEN_REQUEST_STATUSES and isinstance(name, str) and name.strip()
                and reviewer.get("id") != requester.get("id")):
            names.append(" ".join(name.split()))
    return list(dict.fromkeys(names))


def request_skills(results: object) -> list[str]:
    """The skills an open request asks about, from its `criteria` (API §4.14). Also known when the
    student chose no level or has not finished the self-evaluation; then Portflow gives no
    self-evaluation per skill (voortgangsregels.md#openstaand)."""
    if not isinstance(results, dict):
        return []
    skills = []
    for criterion in results.get("criteria") or []:
        if not isinstance(criterion, dict) or criterion.get("excluded") is True:
            continue
        if criterion.get("type") not in (None, "goal"):
            continue
        skill = skill_for_goal_name(criterion.get("name"))
        if skill:
            skills.append(skill)
    return list(dict.fromkeys(skills))


def request_levels(results: object) -> list[str]:
    """Spec 076, F12: the level labels of an open request (API §4.14), from the first goal that has a
    level set, in Portflow's order; within one request every goal has the same set."""
    if not isinstance(results, dict):
        return []
    for criterion in results.get("criteria") or []:
        if not isinstance(criterion, dict) or criterion.get("excluded") is True:
            continue
        labels = [str(o.get("label", "")).strip() for o in criterion.get("level_set") or [] if isinstance(o, dict)]
        labels = [label for label in labels if label]
        if labels:
            return labels
    return []


def request_goal_names(results: object) -> list[str]:
    """Spec 076: the goal names an open request asks about, from its `criteria` (API §4.14)."""
    if not isinstance(results, dict):
        return []
    names = []
    for criterion in results.get("criteria") or []:
        if not isinstance(criterion, dict) or criterion.get("excluded") is True:
            continue
        if criterion.get("type") not in (None, "goal") or not isinstance(criterion.get("name"), str):
            continue
        names.append(criterion["name"])
    return list(dict.fromkeys(names))


def collection_templates(collections: list[dict] | None) -> list[tuple[str, str]]:
    """Spec 076, F5: (template name, imported_at) of every collection made from a template (API §4.8)."""
    result = []
    for c in collections or []:
        last = c.get("last_import") if isinstance(c, dict) else None
        if isinstance(last, dict) and isinstance(last.get("template_name"), str) and last["template_name"].strip():
            imported = last.get("imported_at") if isinstance(last.get("imported_at"), str) else ""
            result.append((last["template_name"].strip(), imported))
    return result


def missing_self_rows(rows: list[dict], request_id: int, results: dict, status: str | None,
                      known=None) -> list[dict]:
    """Open self-evaluations without a level for the skills of an open request that have no
    self-evaluation in the feedback items (voortgangsregels.md#openstaand). `known` (spec 076): the
    goal names some set knows; then the rows carry their goal name, otherwise only LEF skills count."""
    mine = [row for row in rows if row["kind"] == "self" and row["review_request_id"] == request_id]
    present = {row["skill"] for row in mine if row["skill"]}
    present_goals = {row.get("goal_name") for row in mine if row.get("goal_name")}
    created = results.get("created_at")
    day = created[:10] if isinstance(created, str) and len(created) >= 10 else ""
    title = results.get("title") if isinstance(results.get("title"), str) else None
    base = {"kind": "self", "level": None, "date": day, "assessor": None, "review_request_id": request_id,
            "review_request_title": title, "review_request_status": status, "text": None}
    if known is None:
        return [dict(base, skill=skill) for skill in request_skills(results) if skill not in present]
    result = []
    for name in request_goal_names(results):
        skill = skill_for_goal_name(name) or ""
        if not known(name) or name in present_goals or (skill and skill in present):
            continue
        result.append(dict(base, skill=skill, goal_name=name))
    return result


def parse_feedback_item(item: dict, skill: str, request_statuses: dict[int, str]) -> dict | None:
    """One feedback item -> one row for the evaluations table (F2), or None if not relevant.

    Only evaluations on the skill itself count (`criterion_evaluation`); sub-criteria
    (professional tasks) are skipped. The comment is kept since spec 037 (F1); evidence is not.
    """
    if item.get("type") != "criterion_evaluation":
        return None
    evaluation = item.get("evaluation")
    if not isinstance(evaluation, dict):
        return None
    request_id = evaluation.get("review_request_id")
    scored = evaluation.get("review_request_scored")
    status = request_statuses.get(request_id) if request_id is not None else None
    if status is None:
        # The last resort: `review_request_scored` is true for open requests too (spec 046, F10), so
        # without a status from Portflow an open request to a colleague is not recognised.
        status = "scored" if scored is True else "not_scored"
    return {
        "skill": skill,
        "kind": "self" if item.get("role") == "self" else "assessed",
        "level": resolve_level(evaluation),
        "date": resolve_date(item),
        "assessor": None if item.get("role") == "self" else resolve_assessor(item),
        "review_request_id": request_id if isinstance(request_id, int) else None,
        "review_request_title": evaluation.get("review_request_title"),
        "review_request_status": status,
        "text": evaluation.get("comment") if isinstance(evaluation.get("comment"), str) else None,
    }


# General texts of a request (spec 037, F7) -------------------------------------------

def has_text(html: str | None) -> bool:
    """True when HTML shows any text (an empty '<p></p>' or only spaces does not)."""
    return bool(re.sub(r"<[^>]+>|&nbsp;|\s", "", html or ""))


def parse_request_notes(requests: list[dict]) -> list[dict]:
    """The note of every request (API §4.12) that has text."""
    return [{"review_request_id": r["id"], "note": r["note"]} for r in requests
            if isinstance(r, dict) and isinstance(r.get("id"), int) and isinstance(r.get("note"), str)
            and has_text(r["note"])]


def parse_review_comments(reviews: list[dict]) -> list[dict]:
    """The general comment of every submitted review (API §4.15) that has text: by the student
    (role self) or an assessor, with the request it belongs to."""
    rows = []
    for review in reviews:
        if not isinstance(review, dict) or not isinstance(review.get("id"), int):
            continue
        invitation = review.get("invitation") if isinstance(review.get("invitation"), dict) else {}
        reviewer = review.get("reviewer") if isinstance(review.get("reviewer"), dict) else {}
        comment = review.get("comment")
        if not isinstance(invitation.get("review_request_id"), int) or not isinstance(comment, str) \
                or not has_text(comment):
            continue
        rows.append({
            "review_id": review["id"],
            "review_request_id": invitation["review_request_id"],
            "role": str(review.get("role") or ""),
            "author": str(reviewer.get("name") or ""),
            "date": str(invitation.get("submitted_at") or review.get("created_at") or ""),
            "text": comment,
        })
    return rows


# Skipping unchanged students (spec 047) -----------------------------------------------

REQUEST_COUNTS = ("not_started", "in_progress", "submitted", "denied")


def portfolio_signature(reviews: list[dict] | None, requests: list[dict] | None) -> str | None:
    """F1, F2: fingerprint of a portfolio: every review with its `updated_at`, and every request with
    its `updated_at` and invitation counts. Anything added, changed or removed changes it. None when
    a list is missing or has an unexpected shape (F3)."""
    if reviews is None or requests is None:
        return None
    review_part, request_part = [], []
    for review in reviews:
        if not isinstance(review, dict) or not isinstance(review.get("id"), int):
            return None
        review_part.append([review["id"], str(review.get("updated_at") or "")])
    for request in requests:
        if not isinstance(request, dict) or not isinstance(request.get("id"), int):
            return None
        request_part.append([request["id"], str(request.get("updated_at") or "")]
                            + [request.get(f"{key}_invitations_count") for key in REQUEST_COUNTS])
    data = json.dumps([sorted(review_part), sorted(request_part, key=lambda r: r[0])])
    return hashlib.sha256(data.encode()).hexdigest()


def is_unchanged(student: dict, signatures: dict[int, str | None]) -> bool:
    """F1, F3: skip a student only if he was fetched before and every portfolio's fingerprint is
    known and equal to the one of his last full fetch."""
    if not student.get("fetched_at"):
        return False
    stored = student.get("signatures") or {}
    return all(signatures.get(pid) is not None and signatures.get(pid) == stored.get(pid)
               for pid in student["portfolios"])


# Formatting -----------------------------------------------------------------------

def updated_text(finished: datetime | None, now: datetime) -> str:
    """F8: 'Bijgewerkt om 14:32' today, 'Bijgewerkt op 8 november, 14:32' earlier (spec 041, F8:
    without the number of students)."""
    if finished is None:
        return "Nog niet opgehaald"
    local, today = finished.astimezone(), now.astimezone()
    time = local.strftime("%H:%M")
    if local.date() == today.date():
        return f"Bijgewerkt om {time}"
    return f"Bijgewerkt op {local.day} {MONTHS[local.month - 1]}, {time}"


# The fetch round ----------------------------------------------------------------------

def _spawn(target: Callable[[], None]) -> None:
    threading.Thread(target=target, daemon=True).start()


def auto_refresh_setting(database: str) -> tuple[bool, int]:
    """Spec 063, F7: (on, minutes); on and every hour unless the user chose otherwise."""
    minutes = db.get_setting(database, S_AUTO_REFRESH_MINUTES)
    choices = [m for m, _ in AUTO_REFRESH_CHOICES]
    minutes = int(minutes) if minutes and minutes.isdigit() and int(minutes) in choices else AUTO_REFRESH_DEFAULT
    return db.get_setting(database, S_AUTO_REFRESH) != "0", minutes


def save_auto_refresh(database: str, enabled: bool, minutes: str | None) -> None:
    """Spec 063, F7: an unknown interval keeps the one that was saved."""
    db.set_setting(database, S_AUTO_REFRESH, "1" if enabled else "0")
    if minutes and minutes.isdigit() and int(minutes) in [m for m, _ in AUTO_REFRESH_CHOICES]:
        db.set_setting(database, S_AUTO_REFRESH_MINUTES, minutes)


class Fetcher:
    def __init__(self, database: str, connection, *, api=portflow_api, spawn=_spawn,
                 now: Callable[[], datetime] = lambda: datetime.now(timezone.utc), retry: dict | None = None):
        self.database = database
        self.connection = connection
        self.api = api
        self.spawn = spawn
        self.now = now
        self.retry = retry or {}
        self.running = False
        self.done = 0
        self.total = 0
        self.round = ""                  # spec 039: which round, so a page reloads once per round
        self.fetched: set[int] = set()   # spec 039: the students done in this round
        self.skipped = 0                 # spec 047: students left alone in this round (unchanged)
        self.full = False                # spec 047, F4: Shift+click round
        self.started_at: datetime | None = None   # spec 063, F9: when the last round started
        self.booted_at = now()                    # spec 063, F9: no automatic round right after start-up
        self.woke_at: datetime | None = None      # spec 063, F9: nor right after waking from sleep
        self._last_check: datetime | None = None
        self._update_tried: str | None = None   # spec 077, F3: one try per start of the app
        self._lock = threading.Lock()

    # Starting -------------------------------------------------------------

    def start(self, student_ids: list[int] | None = None, *, screen: bool = False, full: bool = False,
              automatic: bool = False, hidden: bool = False) -> bool:
        """F6: start a round; False if one is running or not connected.
        Spec 041: with `screen` (a page that shows students) only `student_ids`, the students on
        the screen, are fetched (plus students added in this round). Without it (a page without
        students) every student that is not hidden, `student_ids` first (spec 019, F14).
        Spec 047: unchanged students are skipped unless `full` (Shift+click, F4).
        Spec 077: `hidden` takes the hidden students along (the round after a new version)."""
        token = self.connection.token
        if not token:
            return False
        with self._lock:
            if self.running:
                return False
            self.started_at = self.now()     # spec 063, F9: the interval counts from the last round
            self.running, self.done, self.total = True, 0, 0
            self.round, self.fetched, self.skipped, self.full = uuid.uuid4().hex, set(), 0, full
        db.set_setting(self.database, S_LAST_FETCH_AUTOMATIC, "1" if automatic else "0")   # spec 063, F11
        self.spawn(lambda: self._run(token, student_ids, screen, full, hidden))
        return True

    def note_check(self) -> None:
        """Spec 063, F9: called by the 30-second loop before auto_refresh_due. A much longer pause
        since the previous call means the laptop slept: the interval then starts again."""
        now = self.now()
        if self._last_check is not None and now - self._last_check > WAKE_GAP:
            self.woke_at = now
        self._last_check = now

    def auto_refresh_due(self) -> bool:
        """Spec 063, F7-F10: one interval after the last round (by hand or by itself, also one that
        failed), after start-up and after waking from sleep; only when the setting is on, while
        connected with a token that is still valid and nothing runs. Never before the first round
        (spec 019 starts that one). Called about every 30 s."""
        now = self.now()
        enabled, minutes = auto_refresh_setting(self.database)
        if not enabled:
            return False
        connection = self.connection
        if self.running or not connection.token or getattr(connection, "busy", False):
            return False
        expires = getattr(connection, "expires", None)
        if expires is not None and expires <= now:
            return False   # F10: never a login window
        last = db.get_setting(self.database, S_LAST_FETCH)
        if not last:
            return False
        moments = [datetime.fromisoformat(last), self.booted_at] + [m for m in (self.started_at, self.woke_at) if m]
        return now - max(moments) >= timedelta(minutes=minutes)

    def start_first(self) -> bool:
        """Spec 019, F2: after the very first connection the first round starts by itself.
        Spec 077: otherwise, with a new version, a full round of everyone."""
        if db.get_setting(self.database, S_LAST_FETCH):
            return self.start_after_update()
        return self.start()

    def start_after_update(self) -> bool:
        """Spec 077, F1-F3: the first time a new version runs, a full round of every student, the
        hidden ones too, as Shift+click; once per start of the app (the version is saved when it is done)."""
        from .version import VERSION
        if not db.get_setting(self.database, S_LAST_FETCH):
            return False   # the very first round comes first (spec 019, F2; F4)
        if db.get_setting(self.database, S_FETCHED_VERSION) == VERSION or self._update_tried == VERSION:
            return False
        if not self.connection.token or self.running:
            return False   # F1, F2: wait for a connection, or for the round that is running
        started = self.start(full=True, automatic=True, hidden=True)   # also the hidden students
        if started:
            self._update_tried = VERSION
        return started

    # Status for the top bar -------------------------------------------------

    def status(self) -> dict:
        last = db.get_setting(self.database, S_LAST_FETCH)
        failed = json.loads(db.get_setting(self.database, S_LAST_FETCH_FAILED) or "[]")
        if self.running:
            students = f"student{'' if self.total == 1 else 'en'}"
            text = ((f"Ophalen… {self.done} van {self.total} {students}" if self.full
                     else f"Controleren… {self.done} van {self.total}")   # spec 047, F6
                    if self.total else "Ophalen…")
        else:
            text = updated_text(datetime.fromisoformat(last) if last else None, self.now())
            changed = db.get_setting(self.database, S_LAST_CHANGED)
            if last and changed:
                text += " · niets nieuw" if changed == "0" else f" · {changed} nieuw"   # spec 047, F6
            if last and db.get_setting(self.database, S_LAST_FETCH_AUTOMATIC) == "1":
                text += " · automatisch"   # spec 063, F11
        return {
            "running": self.running,
            "text": text,
            "failed": failed,
            "can_start": bool(self.connection.token) and not self.running,
            "last": last,
            "round": self.round,
            "fetched": sorted(self.fetched),
        }

    # Work ---------------------------------------------------------------------

    def _refetch_newly_recognised(self) -> None:
        conn = db.connect(self.database)
        try:
            skill_sets.refetch_newly_recognised(conn)
        finally:
            conn.close()

    def _students(self, student_ids: list[int] | None = None, hidden: bool = False) -> list[dict]:
        conn = db.connect(self.database)
        try:
            rows = conn.execute(
                "SELECT s.id, s.name, s.is_hidden, s.fetched_at, s.seen_at, sp.portfolio_id, sp.signature FROM students s "
                "JOIN student_portfolios sp ON sp.student_id = s.id "
                "WHERE s.is_demo = 0 AND s.portflow_user_id IS NOT NULL ORDER BY s.name, sp.portfolio_id"
            ).fetchall()
        finally:
            conn.close()
        wanted = set(student_ids) if student_ids is not None else None
        students: dict[int, dict] = {}
        for row in rows:
            if (row["id"] not in wanted) if wanted is not None else (row["is_hidden"] and not hidden):
                continue   # spec 019, F14
            students.setdefault(row["id"], {"id": row["id"], "name": row["name"], "fetched_at": row["fetched_at"],
                                            "portfolios": [], "signatures": {}})
            students[row["id"]]["portfolios"].append(row["portfolio_id"])
            # Spec 076: a student this version has not fetched fully since his last fetch (never, or an
            # older version on the same database fetched him since) is fetched fully: an older version
            # keeps no templates, goal names or evaluations of other sets.
            behind = not row["seen_at"] or (row["fetched_at"] or "") > row["seen_at"]
            students[row["id"]]["signatures"][row["portfolio_id"]] = None if behind else row["signature"]
        return list(students.values())

    def _students_behind(self) -> list[int]:
        """Spec 041, F9: students with an open request to the user sent in after their last fetch."""
        from .requests_to_review import students_behind
        conn = db.connect(self.database)
        try:
            return students_behind(conn)
        finally:
            conn.close()

    def _student_ids(self) -> set[int]:
        conn = db.connect(self.database)
        try:
            return {row[0] for row in conn.execute("SELECT id FROM students")}
        finally:
            conn.close()

    def _link(self, token: str) -> None:
        try:
            candidates = portflow_link.shared_students(self.api, token, use_cache=False)
        except portflow_link.Unauthorized:
            raise Unauthorized from None
        if candidates is None:
            return  # keep the existing links (F2)
        conn = db.connect(self.database)
        try:
            _, unresolved = portflow_link.auto_link(conn, candidates)
            # Spec 019, F1, F3: every shared student who is not in the dashboard yet is added
            # (a student with the same name and no link is linked instead, spec 004, F10).
            # A name that is still unresolved (spec 015, F4: more than one shared student with
            # that name) is not added; the user links it at Student bewerken.
            tracked = student_intake.tracked_portflow_ids(conn)
            waiting = {name_key(n) for n in unresolved}
            new = [c for c in candidates if c["portflow_user_id"] not in tracked and name_key(c["name"]) not in waiting]
            if new:
                student_intake.add_or_link_students_from_portflow(conn, new)
        finally:
            conn.close()

    def _request_statuses(self, token: str) -> dict[int, str]:
        own = db.get_setting(self.database, "portflow_portfolio_id")
        if not own:
            return {}
        status, items = self.api.received_invitations(token, own, **self.retry)
        if status == 401:
            raise Unauthorized
        statuses = {}
        for item in items or []:
            if isinstance(item.get("review_request_id"), int) and isinstance(item.get("status"), str):
                statuses[item["review_request_id"]] = item["status"]
        if status == 200 and items is not None:
            self._save_requests(items)   # spec 030: a failed call keeps the previous list
        return statuses

    def _save_requests(self, items: list[dict]) -> None:
        """Spec 030: the review requests to the user, without the due date; since spec 039 with the
        student's note (HTML, shown safely on the evaluation page)."""
        rows = []
        for item in items:
            rid, status = item.get("review_request_id"), item.get("status")
            if not isinstance(rid, int) or not isinstance(status, str):
                continue
            requester = item.get("requester") if isinstance(item.get("requester"), dict) else {}
            rows.append({
                "review_request_id": rid,
                "title": str(item.get("review_request_title") or ""),
                "student_name": str(requester.get("name") or ""),
                "student_portflow_id": requester.get("id") if isinstance(requester.get("id"), int) else None,
                "portfolio_id": item.get("portfolio_id") if isinstance(item.get("portfolio_id"), int) else None,
                "status": status,
                "created_at": str(item.get("created_at") or ""),
                # "" when Portflow has no note (null): fetched, but nothing written; NULL = not fetched yet
                "note": item.get("review_request_note") if isinstance(item.get("review_request_note"), str) else "",
                "invitation_id": item.get("id") if isinstance(item.get("id"), int) else None,   # spec 073
            })
        conn = db.connect(self.database)
        try:
            with conn:
                conn.execute("DELETE FROM received_requests")
                conn.executemany(
                    "INSERT OR REPLACE INTO received_requests (review_request_id, title, student_name, "
                    "student_portflow_id, portfolio_id, status, created_at, note, invitation_id) VALUES (:review_request_id, :title, "
                    ":student_name, :student_portflow_id, :portfolio_id, :status, :created_at, :note, :invitation_id)", rows)
        finally:
            conn.close()
        db.set_setting(self.database, S_REQUESTS_FETCHED, self.now().isoformat())

    def _check(self, token: str, students: list[dict], pool) -> tuple[dict, dict]:
        """Spec 047: the reviews and requests of every portfolio, for all students at once and in
        parallel, so unchanged students can be skipped right away. Returns the fingerprints per
        student and portfolio (None after an error, F3) and the requests per portfolio (None after an
        error), which a full fetch uses again instead of asking for them twice."""
        def one(pair):
            student_id, portfolio_id = pair
            review_status, reviews = self.api.reviews(token, portfolio_id, **self.retry)
            request_status_code, requests = self.api.portfolio_requests(token, portfolio_id, **self.retry)
            if 401 in (review_status, request_status_code):
                raise Unauthorized
            reviews = reviews if review_status == 200 else None
            requests = requests if request_status_code == 200 else None
            return student_id, portfolio_id, portfolio_signature(reviews, requests), requests, reviews
        pairs = [(s["id"], pid) for s in students for pid in s["portfolios"]]
        signatures: dict[int, dict[int, str | None]] = {s["id"]: {} for s in students}
        requests_of: dict[int, list[dict] | None] = {}
        for student_id, portfolio_id, signature, requests, reviews in pool.map(one, pairs):
            signatures[student_id][portfolio_id] = signature
            requests_of[portfolio_id] = requests
            self._save_general_texts(student_id, portfolio_id, requests, reviews)
        return signatures, requests_of

    def _save_request_levels(self, results_of: dict[int, dict]) -> None:
        """Spec 076, F12: the level set of every open request, for the evaluation page."""
        rows = [(rid, json.dumps(labels)) for rid, labels in
                ((rid, request_levels(results)) for rid, results in results_of.items()) if labels]
        if not rows:
            return
        conn = db.connect(self.database)
        try:
            with conn:
                conn.executemany("INSERT INTO request_levels (review_request_id, labels) VALUES (?, ?) "
                                 "ON CONFLICT(review_request_id) DO UPDATE SET labels = excluded.labels", rows)
        finally:
            conn.close()

    def _save_general_texts(self, student_id: int, portfolio_id: int, requests: list[dict] | None,
                            reviews: list[dict] | None) -> None:
        """Spec 037, F7: the notes of the requests and the general comments of the reviews, for
        every student in every round (also an unchanged one). A list that failed keeps its old texts."""
        conn = db.connect(self.database)
        try:
            with conn:
                if isinstance(requests, list):
                    conn.execute("DELETE FROM request_notes WHERE student_id = ? AND portfolio_id = ?",
                                 (student_id, portfolio_id))
                    conn.executemany(
                        "INSERT OR REPLACE INTO request_notes (review_request_id, student_id, portfolio_id, note) "
                        "VALUES (:review_request_id, :student_id, :portfolio_id, :note)",
                        [dict(row, student_id=student_id, portfolio_id=portfolio_id)
                         for row in parse_request_notes(requests)])
                if isinstance(reviews, list):
                    conn.execute("DELETE FROM review_comments WHERE student_id = ? AND portfolio_id = ?",
                                 (student_id, portfolio_id))
                    conn.executemany(
                        "INSERT OR REPLACE INTO review_comments (review_id, student_id, portfolio_id, "
                        "review_request_id, role, author, date, text) VALUES (:review_id, :student_id, "
                        ":portfolio_id, :review_request_id, :role, :author, :date, :text)",
                        [dict(row, student_id=student_id, portfolio_id=portfolio_id)
                         for row in parse_review_comments(reviews)])
        finally:
            conn.close()

    def _fetch_student(self, token: str, student: dict, statuses: dict[int, str], pool,
                       requests_of: dict[int, list[dict] | None] | None = None) -> tuple[str, list]:
        """Returns ('ok', rows), ('no_access', []) or ('failed', []).
        `requests_of`: the requests per portfolio from the check (spec 047), not asked again."""
        rows, not_found, failed = [], 0, False
        conn = db.connect(self.database)
        try:
            known = skill_sets.recognised_anywhere(skill_sets.load_sets(conn))   # spec 076, F3
        finally:
            conn.close()
        goal_names: list[str] | None = []   # spec 076, F4: every goal name, also of goals no set knows
        templates: list[tuple[str, str]] | None = []   # spec 076, F5: the templates of the collections
        for portfolio_id in student["portfolios"]:
            status, goal_list = self.api.goals(token, portfolio_id, **self.retry)
            if status == 401:
                raise Unauthorized
            if status == 404:
                not_found += 1
                continue
            if status != 200:
                failed = True
                continue
            goal_names += [g["name"] for g in goal_list or [] if isinstance(g, dict) and isinstance(g.get("name"), str)]
            if templates is not None and hasattr(self.api, "collections"):
                collection_status, collection_list = self.api.collections(token, portfolio_id, **self.retry)
                if collection_status == 401:
                    raise Unauthorized
                if collection_status == 200:
                    templates += collection_templates(collection_list)
                else:
                    templates = None   # keep the stored templates
            # Spec 046, F10: the status of every request of this portfolio wins over the one from the
            # requests to the user; a failed call (not 401) falls back to those.
            if (requests_of or {}).get(portfolio_id) is not None:
                requests = requests_of[portfolio_id]   # spec 047: already fetched by the check
            else:
                request_status_code, requests = self.api.portfolio_requests(token, portfolio_id, **self.retry)
                if request_status_code == 401:
                    raise Unauthorized
            portfolio_statuses = dict(statuses)
            for request in requests or []:
                status_of_request = request_status(request)
                if isinstance(request.get("id"), int) and status_of_request:
                    portfolio_statuses[request["id"]] = status_of_request
            # F11: who an open request still waits for; a failed call just leaves the names out.
            open_ids = [r["id"] for r in requests or [] if isinstance(r.get("id"), int)
                        and portfolio_statuses.get(r["id"]) in OPEN_REQUEST_STATUSES]
            reviewers_of: dict[int, list[str]] = {}
            results_of: dict[int, dict] = {}
            for request_id, (results_status, results) in zip(open_ids, pool.map(
                    lambda rid: self.api.request_results(token, portfolio_id, rid), open_ids)):
                if results_status == 401:
                    raise Unauthorized
                if results_status == 200:
                    reviewers_of[request_id] = open_reviewers(results)
                    if isinstance(results, dict):
                        results_of[request_id] = results
            self._save_request_levels(results_of)   # spec 076, F12
            # Spec 076: the goals some set knows; the code of the student's set follows at saving.
            skill_goals = [(g["id"], g.get("name")) for g in goal_list or [] if known(g.get("name"))]
            results = pool.map(
                lambda pair: (pair[1], self.api.feedback_items(token, portfolio_id, pair[0], **self.retry)),
                skill_goals,
            )
            for goal_name, (item_status, items) in results:
                if item_status == 401:
                    raise Unauthorized
                if item_status == 404:
                    continue  # this goal has no feedback items for the user
                if item_status != 200:
                    failed = True
                    continue
                for item in items or []:
                    row = parse_feedback_item(item, skill_for_goal_name(goal_name) or "", portfolio_statuses)
                    if row:
                        row["goal_name"] = goal_name
                        if row["kind"] == "self" and reviewers_of.get(row["review_request_id"]):
                            row["open_reviewers"] = json.dumps(reviewers_of[row["review_request_id"]])
                        rows.append(row)
            # A skill of an open request without a self-evaluation (no level chosen, or the
            # self-evaluation not finished) still waits for an assessment (voortgangsregels.md#openstaand).
            for request_id, results in results_of.items():
                for row in missing_self_rows(rows, request_id, results, portfolio_statuses.get(request_id), known):
                    if reviewers_of.get(request_id):
                        row["open_reviewers"] = json.dumps(reviewers_of[request_id])
                    rows.append(row)
        if failed:
            return "failed", []
        if not_found == len(student["portfolios"]):
            return "no_access", []
        student["seen"] = (goal_names, templates)
        return "ok", rows

    def _save(self, student_id: int, outcome: str, rows: list,
              signatures: dict[int, str | None] | None = None, seen: tuple | None = None) -> None:
        conn = db.connect(self.database)
        try:
            with conn:
                # Spec 047, F3: the fingerprint belongs to this fetch; without a successful full
                # fetch it is cleared, so the next round fetches the student fully again.
                conn.executemany(
                    "UPDATE student_portfolios SET signature = ? WHERE student_id = ? AND portfolio_id = ?",
                    [(signature if outcome == "ok" else None, student_id, portfolio_id)
                     for portfolio_id, signature in (signatures or {}).items()])
                if outcome == "no_access":
                    conn.execute("UPDATE students SET has_access = 0 WHERE id = ?", (student_id,))
                elif outcome == "ok":
                    conn.execute("DELETE FROM evaluations WHERE student_id = ? AND is_demo = 0", (student_id,))
                    conn.executemany(
                        """INSERT INTO evaluations (student_id, skill, kind, level, date, assessor,
                               review_request_id, review_request_title, review_request_status, text, open_reviewers,
                               goal_name)
                           VALUES (:student_id, :skill, :kind, :level, :date, :assessor,
                                   :review_request_id, :review_request_title, :review_request_status, :text,
                                   :open_reviewers, :goal_name)""",
                        [dict({"text": None, "open_reviewers": None, "goal_name": None}, **row, student_id=student_id)
                         for row in rows],
                    )
                    moment = self.now().isoformat()
                    conn.execute("UPDATE students SET has_access = 1, fetched_at = ?, seen_at = ? WHERE id = ?",
                                 (moment, moment, student_id))
            if outcome == "ok":
                if seen:
                    skill_sets.save_seen(conn, student_id, *seen)   # spec 076, F4, F5
                skill_sets.assign_skills(conn, [student_id])
        finally:
            conn.close()

    def _mark_checked(self, student_ids: list[int]) -> None:
        """Spec 047, F5: a skipped student was checked and is up to date, so he gets this moment as
        his fetch moment (spec 041, F9-F10 compare requests with it)."""
        if not student_ids:
            return
        conn = db.connect(self.database)
        try:
            with conn:
                moment = self.now().isoformat()   # spec 076: seen_at too, it was fetched fully before
                conn.executemany("UPDATE students SET fetched_at = ?, seen_at = ? WHERE id = ?",
                                 [(moment, moment, student_id) for student_id in student_ids])
        finally:
            conn.close()

    def _add_assessors(self) -> None:
        """Spec 019, F11: assessors found in the evaluations join the list of coaches and guild masters."""
        conn = db.connect(self.database)
        try:
            staff.add_found_assessors(conn, getattr(self.connection, "user_name", None))
        finally:
            conn.close()

    def _autofill(self, student_ids: list[int]) -> None:
        """Spec 079, F5: fill the empty semester, coach and guild master of the students of this round."""
        conn = db.connect(self.database)
        try:
            moment = self.now().astimezone()   # local time, for the date in Student bewerken (F7)
            autofill.fill(conn, student_ids, moment.date(), moment.replace(tzinfo=None))
        finally:
            conn.close()

    def _run(self, token: str, student_ids: list[int] | None = None, screen: bool = False,
             full: bool = False, hidden: bool = False) -> None:
        failed_names: list[str] = []
        completed = False
        first = not db.get_setting(self.database, S_LAST_FETCH)
        try:
            self._refetch_newly_recognised()   # spec 076: goals no set knew at the previous fetch
            before = self._student_ids()
            self._link(token)  # spec 015, F2: link on name first, so new links are fetched too
            added = sorted(self._student_ids() - before)
            if screen and not first:
                # Spec 041, F1-F3, F5: only the students on the screen, then the ones added in this round.
                order = list(dict.fromkeys(list(student_ids or []) + added))
            else:
                # Spec 019, F2, F14, spec 041, F4, F6: every student that is not hidden (the first
                # round: everyone), the students sent along first, then the ones added in this round.
                rest = [s["id"] for s in self._students(None, hidden)]
                first_ids = [] if first else list(student_ids or [])
                order = list(dict.fromkeys(first_ids + added + rest))
            # Spec 030; spec 041, F9: the requests first, so the students with a new request to the
            # user (also one that arrives in this round) are fetched too, after the others.
            statuses = self._request_statuses(token)
            order = list(dict.fromkeys(order + self._students_behind()))
            by_id = {s["id"]: s for s in self._students(order)}
            students = [by_id[i] for i in order if i in by_id]
            self.total = len(students)
            with ThreadPoolExecutor(max_workers=MAX_WORKERS) as pool:
                # Spec 047: first the reviews and requests of everyone (in parallel); only a changed
                # student is fetched fully, everyone with Shift+click (F4).
                all_signatures, requests_of = self._check(token, students, pool)
                for student in students:
                    signatures = all_signatures[student["id"]]
                    if not full and is_unchanged(student, signatures):
                        self._mark_checked([student["id"]])
                        self.skipped += 1
                    else:
                        outcome, rows = self._fetch_student(token, student, statuses, pool, requests_of)
                        if outcome == "failed":
                            failed_names.append(student["name"])  # keeps its old data (F4, F12)
                        self._save(student["id"], outcome, rows, signatures, student.get("seen"))
                    self.fetched.add(student["id"])
                    self.done += 1
            self._add_assessors()
            self._autofill([s["id"] for s in students])   # spec 079: after the assessors are listed
            completed = True
        except Unauthorized:
            self.connection.mark_unauthorized()  # F11: stop, keep everything
        except Exception:
            failed_names.append("(onverwachte fout)")
        finally:
            if completed:
                if not screen and ((full and hidden) or first):   # spec 077, F3, F4: everyone fetched fully
                    from .version import VERSION
                    db.set_setting(self.database, S_FETCHED_VERSION, VERSION)
                db.set_setting(self.database, S_LAST_FETCH, self.now().isoformat())
                changed = self.done - self.skipped - len(failed_names)
                db.set_setting(self.database, S_LAST_CHANGED, "" if full else str(changed))
                db.set_setting(self.database, S_LAST_FETCH_FAILED, json.dumps(failed_names))
            with self._lock:
                self.running = False
