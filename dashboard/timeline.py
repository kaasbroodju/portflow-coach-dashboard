"""The timeline of evaluations on the page Evaluaties (spec 029): per week of the semester
period the achieved and the handed-in, not yet assessed evaluations; spec 056 adds the same
evaluations as a beeswarm (swarm) on Overzicht, one dot per evaluation.

Which evaluations count is decided by progress.py (via overview.student_rows); this module
only puts them in weeks. Labels are Dutch: they are shown to the user.
"""

import bisect
import json
import math
import sqlite3
from datetime import date, timedelta

from .overview import WHO_DEFAULT, who_options
from .progress import panel_args
from .requests_to_review import OPEN_STATUSES, waiting_text
from .skills import CATEGORY, NAMES


def _name(cells: dict, code: str) -> str:
    """Spec 076: the name of a skill in the student's set (the LEF name without a set)."""
    return getattr(cells.get(code), "name", "") or NAMES.get(code, code)


def _category(row: dict, code: str) -> str:
    """Spec 076: the category of a skill in the student's set; a skill without one is "other" (neutral)."""
    skill_set = row.get("skill_set")
    category = skill_set.categories.get(code) if skill_set is not None else CATEGORY.get(code)
    return category or CATEGORY.get(code) or "other"

S_WHO = "evaluations_who"   # F2: the choice of Evaluaties, apart from Overzicht
# Spec 051: the kinds in the week charts that can be switched off, one choice for every chart.
S_HIDDEN_KINDS = "week_chart_hidden"
WEEK_KINDS = [("achieved", "behaald"), ("pending_other", "ingediend bij collega (?)"), ("pending", "ingediend bij mij (?)")]
MONTHS = ["januari", "februari", "maart", "april", "mei", "juni", "juli",
          "augustus", "september", "oktober", "november", "december"]


def long_date(day: date) -> str:
    """'1 september 2026'."""
    return f"{day.day} {MONTHS[day.month - 1]} {day.year}"


def _day(value: str) -> date | None:
    try:
        return date.fromisoformat((value or "")[:10])
    except ValueError:
        return None


def week_counts(rows: list[dict], start: date, end: date, hidden: list[str] | tuple = ()) -> list[dict]:
    """F1, F3, F3a: one entry per week (Monday to Sunday) from the week of `start` to the week of
    `end`. An evaluation counts in the week it was handed in; one without a date is left out.
    Spec 046, F6: 'pending' counts the open evaluations sent to the user, 'pending_other' those
    sent to a colleague (purple again since 2026-12-02).
    Spec 051, F2: a hidden kind counts 0 and is left out of the total; 'all' counts everything, so
    the page can tell "nothing at all" from "everything switched off" (F3)."""
    first = start - timedelta(days=start.weekday())
    weeks = [{"number": i + 1, "monday": first + timedelta(weeks=i), "achieved": 0, "pending": 0, "pending_other": 0}
             for i in range((end - first).days // 7 + 1)]

    def add(value: str, kind: str) -> None:
        day = _day(value)
        if day is not None and start <= day <= end:
            weeks[(day - first).days // 7][kind] += 1

    for row in rows:
        for cell in row["progress"].cells.values():
            for evaluation in cell.evaluations:
                add(evaluation.submitted or evaluation.date, "achieved")
            # a full assessment has no pending cells (voortgangsregels.md#openstaand)
            if cell.pending:
                add(cell.pending.date, "pending" if cell.pending.to_me else "pending_other")
    for week in weeks:
        week["sunday"] = week["monday"] + timedelta(days=6)
        week["all"] = week["achieved"] + week["pending"] + week["pending_other"]
        for kind in hidden:
            week[kind] = 0
        week["total"] = week["achieved"] + week["pending"] + week["pending_other"]
    return weeks


def scale(weeks: list[dict]) -> dict:
    """The vertical axis: a round top and at most about five steps; heights in percent."""
    highest = max((w["total"] for w in weeks), default=0)
    if highest == 0:
        return {"top": 0, "ticks": []}
    raw = highest / 5
    magnitude = 10 ** math.floor(math.log10(raw)) if raw >= 1 else 1
    step = next(m * magnitude for m in (1, 2, 5, 10) if m * magnitude >= raw)
    top = math.ceil(highest / step) * step
    for week in weeks:
        week["achieved_pct"] = round(100 * week["achieved"] / top, 2)
        week["pending_pct"] = round(100 * week["pending"] / top, 2)
        week["pending_other_pct"] = round(100 * week.get("pending_other", 0) / top, 2)
    return {"top": top, "ticks": [{"value": v, "pct": round(100 * v / top, 2)} for v in range(0, top + 1, step)]}


# Spec 056: the evaluations as a beeswarm (one dot per evaluation, on the day it was handed in) ---

SWARM_WIDTH = 1000      # the width of the SVG viewBox; the SVG scales to the card
SWARM_RADIUS = 5
SWARM_GAP = 1           # room between two dots
SWARM_LABELS = 34       # room below the swarm for the week labels
_CATEGORY_ORDER = {"product": 0, "social": 1, "personal": 2, "other": 3}


def _place(dots: list[dict]) -> None:
    """Gives every dot (with 'x', sorted on x) a 'y' as close to the middle line as possible
    without touching an earlier dot: the classic beeswarm, deterministic."""
    distance = 2 * SWARM_RADIUS + SWARM_GAP
    placed: list[dict] = []
    for dot in dots:
        placed = [p for p in placed if dot["x"] - p["x"] < distance]   # only the neighbours matter
        placed.sort(key=lambda p: p["y"])
        ys = [p["y"] for p in placed]
        candidates = {0.0}
        for p in placed:
            dy = math.sqrt(max(distance ** 2 - (dot["x"] - p["x"]) ** 2, 0.0))
            candidates.update((p["y"] + dy, p["y"] - dy))
        for y in sorted(candidates, key=lambda c: (abs(c), c)):
            # only the neighbours less than `distance` above or below can touch
            low, high = bisect.bisect_left(ys, y - distance), bisect.bisect_right(ys, y + distance)
            if all((dot["x"] - p["x"]) ** 2 + (y - p["y"]) ** 2 >= distance ** 2 - 1e-6 for p in placed[low:high]):
                dot["y"] = y
                break
        placed.append(dot)


def swarm(rows: list[dict], start: date, end: date, hidden: list[str] | tuple = (), href=None) -> dict:
    """F1-F4: the dots of the chosen students, with the same evaluations and the same day of
    handing in as before (spec 029, F3, F3a; progress.py decides what counts). `href`: request id -> address of its page.
    Returns the weeks (for the grid and labels), the dots with x and y in viewBox units, the
    height of the viewBox and 'all' (every dot, also of hidden kinds; spec 051, F3)."""
    first = start - timedelta(days=start.weekday())
    weeks = (end - first).days // 7 + 1
    days = weeks * 7
    day_width = SWARM_WIDTH / days
    found: list[dict] = []

    def add(value: str, code: str, kind: str, tip: str, request_id, student_id: int, category: str) -> None:
        day = _day(value)
        if day is None or not start <= day <= end:
            return
        found.append({"kind": kind, "category": category, "tip": tip, "day": day, "student": student_id,   # F6
                      "x": round(((day - first).days + 0.5) * day_width, 2),
                      "href": href(request_id) if href and request_id is not None else None})

    for row in rows:
        cells = row["progress"].cells
        for code in cells:   # spec 076: the skills of the student's set
            category = _category(row, code)
            for evaluation in cells[code].evaluations:
                handed_in, assessed = _day(evaluation.submitted), _day(evaluation.date)
                tip = f"{row['name']} · {code} {_name(cells, code)} · niveau {evaluation.level} · ingediend {_nl_date(handed_in or assessed)}"
                if assessed and assessed != handed_in:
                    tip += f", beoordeeld {_nl_date(assessed)}"
                if evaluation.assessor:
                    tip += f" door {evaluation.assessor}"
                add(evaluation.submitted or evaluation.date, code, "achieved", tip, evaluation.request_id, row["id"], category)
            pending = cells[code].pending   # a full assessment has none (voortgangsregels.md#openstaand)
            if pending:
                tip = (f"{row['name']} · {code} {_name(cells, code)} · ? · {pending.submitted_to} "
                       f"{_nl_date(_day(pending.date))}, nog niet beoordeeld" + (f" ({pending.title})" if pending.title else ""))
                add(pending.date, code, "pending" if pending.to_me else "pending_other", tip, pending.request_id, row["id"],
                    category)

    dots = [d for d in found if d["kind"] not in hidden]
    dots.sort(key=lambda d: (d["day"], _CATEGORY_ORDER[d["category"]], d["tip"]))   # F2: the groups together
    _place(dots)
    half = max((abs(d["y"]) for d in dots), default=0) + SWARM_RADIUS + 4
    for d in dots:
        d["y"] = round(half + d["y"], 2)
    return {"weeks": [{"number": i + 1, "monday": first + timedelta(weeks=i), "x": round(i * 7 * day_width, 2)}
                      for i in range(weeks)],
            "dots": dots, "all": len(found), "plot_height": round(2 * half, 2),
            "height": round(2 * half + SWARM_LABELS, 2), "width": SWARM_WIDTH, "radius": SWARM_RADIUS}


# Spec 051: which kinds the week charts show ----------------------------------------------------

def hidden_kinds(conn: sqlite3.Connection) -> list[str]:
    """F4: the kinds switched off, the same for every week chart."""
    row = conn.execute("SELECT value FROM settings WHERE key = ?", (S_HIDDEN_KINDS,)).fetchone()
    try:
        saved = json.loads(row["value"]) if row and row["value"] else []
    except ValueError:
        saved = []
    return [kind for kind, _ in WEEK_KINDS if isinstance(saved, list) and kind in saved]


def save_shown_kinds(conn: sqlite3.Connection, shown: list[str]) -> None:
    """F4, F5: keep the kinds that are not ticked."""
    with conn:
        conn.execute("INSERT INTO settings (key, value) VALUES (?, ?) "
                     "ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                     (S_HIDDEN_KINDS, json.dumps([kind for kind, _ in WEEK_KINDS if kind not in shown])))


# The choice "wie" (F2), remembered apart from Overzicht -----------------------------------------

def saved_who(conn: sqlite3.Connection, user_name: str | None = None) -> str:
    row = conn.execute("SELECT value FROM settings WHERE key = ?", (S_WHO,)).fetchone()
    return row[0] if row and row[0] in dict(who_options(conn, user_name)) else WHO_DEFAULT


def save_who(conn: sqlite3.Connection, who: str, user_name: str | None = None) -> str:
    who = who if who in dict(who_options(conn, user_name)) else WHO_DEFAULT
    with conn:
        conn.execute("INSERT INTO settings (key, value) VALUES (?, ?) "
                     "ON CONFLICT(key) DO UPDATE SET value = excluded.value", (S_WHO, who))
    return who


# The compact progress table (spec 029, F7-F11) ----------------------------------------------------

def project_blocks(rows: list[dict]) -> list[list[dict]]:
    """F10: the students per project, in the order of the projects on Overzicht, without a project
    last; by name within a block. The template draws a thin line between blocks."""
    blocks: dict[tuple, list[dict]] = {}
    for row in rows:
        key = (0, row["squad_sort"].casefold(), row["squad_id"]) if row["squad_id"] else (1, "", 0)
        blocks.setdefault(key, []).append(row)
    return [sorted(blocks[key], key=lambda r: r["name"].casefold()) for key in sorted(blocks)]


# One student (spec 032) ------------------------------------------------------------------------------

def _nl_date(day: date | None) -> str:
    return f"{day.day}-{day.month}-{day.year}" if day else "datum onbekend"


def student_weeks(row: dict, start: date, end: date, hidden: list[str] | tuple = ()) -> list[dict]:
    """F3: the weeks of the period with a block per evaluation: achieved first (in skill order),
    then handed in and not yet assessed, sent to a colleague (purple) below those sent to me.
    The same rules as week_counts (week of handing in). Spec 051: hidden kinds have no blocks;
    'all' counts every block."""
    first = start - timedelta(days=start.weekday())
    weeks = [{"number": i + 1, "monday": first + timedelta(weeks=i), "achieved": [], "pending_other": [], "pending": []}
             for i in range((end - first).days // 7 + 1)]

    def week_of(value: str):
        day = _day(value)
        return weeks[(day - first).days // 7] if day is not None and start <= day <= end else None

    cells = row["progress"].cells
    for code in cells:   # spec 076: the skills of the student's set
        for evaluation in cells[code].evaluations:
            week = week_of(evaluation.submitted or evaluation.date)
            if week is not None:
                handed_in, assessed = _day(evaluation.submitted), _day(evaluation.date)
                tip = f"{_name(cells, code)}: niveau {evaluation.level}, ingediend {_nl_date(handed_in)}"
                if assessed and assessed != handed_in:
                    tip += f", beoordeeld {_nl_date(assessed)}"
                if evaluation.assessor:
                    tip += f" door {evaluation.assessor}"
                week["achieved"].append({"code": code, "label": f"{code} {cells[code].short(evaluation.level)}",
                                         "category": _category(row, code), "tip": tip,
                                         "panel": panel_args([evaluation])})   # spec 037, F3
        pending = cells[code].pending
        if pending:   # spec 046, F7: sent to a colleague is purple again (2026-12-02)
            week = week_of(pending.date)
            if week is not None:
                kind = "pending" if pending.to_me else "pending_other"
                week[kind].append({"code": code, "label": f"{code} ?", "category": kind,   # spec 046, F11
                                        "tip": f"{_name(cells, code)}: {pending.submitted_to} {_nl_date(_day(pending.date))}, nog niet beoordeeld"
                                               + (f" ({pending.title})" if pending.title else ""),
                                        "panel": panel_args([], pending)})
    for week in weeks:
        week["sunday"] = week["monday"] + timedelta(days=6)
        week["all"] = len(week["achieved"]) + len(week["pending_other"]) + len(week["pending"])
        for kind in hidden:
            week[kind] = []
        week["blocks"] = week["achieved"] + week["pending_other"] + week["pending"]   # bottom to top
    return weeks


def student_open_requests(conn: sqlite3.Connection, row: dict, today: date) -> list[dict]:
    """F4: the open requests of the student, one per request, oldest first; "aan jou" for the ones
    sent to the user (spec 030)."""
    to_me = {r[0] for r in conn.execute(
        "SELECT review_request_id FROM received_requests WHERE status IN (?, ?)", OPEN_STATUSES)}
    grouped: dict = {}
    progress = row["progress"]
    for code in progress.cells:   # spec 076: the skills of the student's set
        pending = progress.cells[code].pending
        if pending:
            key = pending.request_id if pending.request_id is not None else (pending.title, pending.date)
            item = grouped.setdefault(key, {"request_id": pending.request_id, "title": pending.title,
                                            "date": pending.date, "skills": [], "full_assessment": False})
            item["skills"].append(code)
    for full in progress.full_requests:
        grouped[full.request_id] = {"request_id": full.request_id, "title": full.title, "date": full.date,
                                    "skills": [], "full_assessment": True}
    result = []
    for item in grouped.values():
        day = _day(item["date"])
        result.append(dict(item, title=item["title"] or "Evaluatieverzoek", submitted=day,
                           submitted_text=_nl_date(day) if day else "",
                           waiting=waiting_text((today - day).days) if day else "",
                           to_me=item["request_id"] in to_me))
    return sorted(result, key=lambda r: (r["date"] or "~", r["title"]))


def student_assessed_requests(conn: sqlite3.Connection, student_id: int, start: date, end: date,
                              skill_set=None) -> list[dict]:
    """Spec 032, F7: the review requests of the student assessed in the period, newest assessment
    first; per skill the level, who and when. Assessments of an excluded assessor stay hidden
    (voortgangsregels.md#welke-evaluaties-tellen); one that does not count otherwise (no level, or
    the request not scored as a whole) is shown with "telt niet mee". Spec 076, F9: the skills of the
    student's set; a self-assessment only at a set that shows the levels one after another."""
    from . import skill_sets
    from .portflow_connection import S_USER_NAME
    from .progress import full_assessment_requests, normalize_name, not_counted_reason
    skill_set = skill_set or skill_sets.of_student(conn, student_id)
    codes = skill_set.codes
    excluded = {r[0] for r in conn.execute("SELECT name_key FROM excluded_assessors")}
    me = normalize_name(next((r[0] for r in conn.execute("SELECT value FROM settings WHERE key = ?", (S_USER_NAME,))), ""))
    rows = [dict(r) for r in conn.execute(
        "SELECT * FROM evaluations WHERE student_id = ? AND review_request_id IS NOT NULL ORDER BY date, id", (student_id,))]
    self_assessments = full_assessment_requests(rows, codes) if not skill_set.per_moment else set()
    submitted = {}
    for r in rows:
        if r["kind"] == "self" and r["date"]:
            submitted.setdefault(r["review_request_id"], r["date"])
    grouped: dict[int, dict] = {}
    for r in rows:
        if r["kind"] != "assessed" or r["skill"] not in codes or normalize_name(r["assessor"]) in excluded:
            continue
        day = _day(r["date"] or "")
        if day is None or not start <= day <= end:
            continue
        item = grouped.setdefault(r["review_request_id"], {
            "request_id": r["review_request_id"], "title": r["review_request_title"] or "Evaluatieverzoek",
            "skills": {}, "assessed": day})
        item["assessed"] = max(item["assessed"], day)
        item["skills"][r["skill"]] = {
            "code": r["skill"], "name": skill_set.names.get(r["skill"], r["skill"]),
            "category": skill_set.categories.get(r["skill"], ""),
            "level": r["level"] if r["level"] not in (None, "") else None,
            "short": skill_set.abbreviations.get((r["level"] or "").casefold(), r["level"]) if r["level"] else None,
            "assessor": r["assessor"] or "Onbekend", "by_me": bool(me) and normalize_name(r["assessor"]) == me,
            # spec 059, F2: a self-assessment is one line "Assessment", without "telt niet mee"
            "counts": not_counted_reason(r, excluded, start, end, self_assessments, codes) in (None, "zelfassessment")}
    result = []
    for item in grouped.values():
        skills = [item["skills"][c] for c in codes if c in item["skills"]]
        sent = _day(submitted.get(item["request_id"]) or "")
        result.append({
            "request_id": item["request_id"], "title": item["title"], "skills": skills,
            "full_assessment": item["request_id"] in self_assessments,
            "assessors": list(dict.fromkeys(s["assessor"] for s in skills)),
            "by_me": any(s["by_me"] for s in skills),
            "assessed": item["assessed"], "assessed_text": _nl_date(item["assessed"]),
            "submitted_text": _nl_date(sent) if sent else ""})
    return sorted(result, key=lambda r: (r["assessed"], r["request_id"]), reverse=True)


def student_self_assessment(conn: sqlite3.Connection, student_id: int, start: date, end: date,
                            skill_set=None) -> dict | None:
    """Spec 059, F3-F5: the newest self-assessment the student handed in in the period, with per
    skill the level the student chose and the level the assessor gave (the newest one, not of an
    excluded assessor). None when there is none, and at a set with a place per peilmoment (spec 076, F8)."""
    from . import skill_sets
    from .progress import full_assessment_requests, normalize_name
    skill_set = skill_set or skill_sets.of_student(conn, student_id)
    if skill_set.per_moment:
        return None
    codes = skill_set.codes
    excluded = {r[0] for r in conn.execute("SELECT name_key FROM excluded_assessors")}
    rows = [dict(r) for r in conn.execute(
        "SELECT * FROM evaluations WHERE student_id = ? AND review_request_id IS NOT NULL ORDER BY date, id", (student_id,))]
    found = full_assessment_requests(rows, codes)
    candidates = []
    for rid in found:
        own = [r for r in rows if r["review_request_id"] == rid]
        days = [d for d in (_day(r["date"] or "") for r in own if r["kind"] == "self") if d] \
            or [d for d in (_day(r["date"] or "") for r in own) if d]
        handed_in = min(days) if days else None
        if handed_in is not None and start <= handed_in <= end:
            candidates.append((handed_in, rid, own))
    if not candidates:
        return None
    handed_in, rid, own = max(candidates, key=lambda c: (c[0], c[1]))
    skills = {}
    for code in codes:
        chosen = [r for r in own if r["kind"] == "self" and r["skill"] == code]
        given = [r for r in own if r["kind"] == "assessed" and r["skill"] == code
                 and normalize_name(r["assessor"]) not in excluded and r["level"] not in (None, "")]
        mine = chosen[-1]["level"] if chosen and chosen[-1]["level"] not in (None, "") else None
        theirs = given[-1] if given else None
        level = theirs["level"] if theirs else None
        tip = f"{skill_set.names.get(code, code)}: student koos {'niveau ' + mine if mine is not None else 'geen niveau'}"
        if theirs:
            tip += f", {theirs['assessor'] or 'de beoordelaar'} gaf niveau {level}"
        skills[code] = {"code": code, "self": mine, "assessed": level, "tip": tip,
                        "differs": theirs is not None and mine is not None and level != mine}
    title = next((r["review_request_title"] for r in own if r["review_request_title"]), None)
    return {"request_id": rid, "title": title or "Zelfassessment", "submitted_text": _nl_date(handed_in),
            "assessed": any(s["assessed"] is not None for s in skills.values()), "skills": skills}
