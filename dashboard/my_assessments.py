"""Mijn beoordelingen (spec 084): the levels students asked of the user and the levels the user gave,
as numbers and as a sankey: requests -> skill -> asked level -> outcome. Per skill the outcomes are
shared, so flows from different asked levels cross and join.

One unit is one skill in one review request that the user gave a level or denied; open ones and ones
without a level are left out. Self-assessments (all ten skills) never count.
Positions are worked out here; the template only draws them. Labels are Dutch: shown to the user.
"""

import json
import sqlite3
from datetime import date

from .progress import full_assessment_requests, in_period, normalize_name
from .skills import CATEGORY, SKILLS

S_PERIOD = "my_assessments_period"     # F5: "alles", otherwise the current semester
OPEN_STATUSES = ("not_started", "in_progress")
NONE, DENIED, OPEN = "none", "denied", "open"
OUTCOME_LABELS = {DENIED: "geweigerd"}
HIDDEN = (NONE, OPEN)             # F3: not shown
NOT_ASKED = "geen niveau gevraagd"


def period_choice(conn: sqlite3.Connection, chosen: str | None) -> str:
    """F5: 'huidig' or 'alles'; a choice in the address is kept."""
    if chosen in ("huidig", "alles"):
        with conn:
            conn.execute("INSERT INTO settings (key, value) VALUES (?, ?) "
                         "ON CONFLICT(key) DO UPDATE SET value = excluded.value", (S_PERIOD, chosen))
        return chosen
    row = conn.execute("SELECT value FROM settings WHERE key = ?", (S_PERIOD,)).fetchone()
    return "alles" if row and row[0] == "alles" else "huidig"


def _level_order(level: str | None) -> tuple:
    """0 ... 4 first, then other scales, then denied or no level asked."""
    if level in (DENIED, None):
        return (2, 0, "")
    return (0, int(level), "") if level.isdigit() else (1, 0, level)


def units(conn: sqlite3.Connection, user_name: str | None,
          period: tuple[date, date] | None) -> tuple[list[dict], int]:
    """F1-F5: ([{skill, asked, outcome}], number of requests to the user that cannot be shown).
    `period` None: everything. `asked` is None when the student chose no level."""
    me = normalize_name(user_name)
    if not me:
        return [], 0
    rows_of: dict[int, list[dict]] = {}
    for row in conn.execute("SELECT * FROM evaluations ORDER BY date, id"):
        rows_of.setdefault(row["student_id"], []).append(dict(row))
    starts = dict(conn.execute("SELECT id, start_date FROM students").fetchall())
    by_portflow = dict(conn.execute(
        "SELECT portflow_user_id, id FROM students WHERE portflow_user_id IS NOT NULL").fetchall())
    received = {r["review_request_id"]: dict(r) for r in conn.execute("SELECT * FROM received_requests")}
    denied = {r["review_request_id"]: dict(r) for r in conn.execute("SELECT * FROM denied_requests WHERE mine = 1")}

    found: dict[tuple, dict] = {}   # (student, request, skill) -> {outcome, date}
    asked: dict[tuple, dict] = {}   # (request, skill) -> the self-evaluation
    skipped_requests = set()
    for student_id, rows in rows_of.items():
        skipped_requests |= full_assessment_requests(rows)
        for row in rows:
            if row["kind"] == "self" and row["review_request_id"] is not None:
                asked[(row["review_request_id"], row["skill"])] = row
    for request_id, request in denied.items():
        request["skills"] = json.loads(request["skills"])
        if set(request["skills"]) >= set(SKILLS):
            skipped_requests.add(request_id)

    for student_id, rows in rows_of.items():   # what the user assessed
        for row in rows:
            if row["kind"] != "assessed" or row["skill"] not in SKILLS or normalize_name(row["assessor"]) != me:
                continue
            request_id = row["review_request_id"]
            key = (student_id, request_id if request_id is not None else -row["id"], row["skill"])
            level = row["level"] if row["level"] not in (None, "") else NONE
            if received.get(request_id, {}).get("status") in OPEN_STATUSES:
                level = OPEN   # a draft: not given yet
            found[key] = {"outcome": level, "date": row["date"]}

    unknown = 0   # submitted by the user, but the skills or the student are not known here
    for request_id, request in received.items():
        if request_id in skipped_requests or request["status"] in OPEN_STATUSES:
            continue
        student_id = by_portflow.get(request["student_portflow_id"])
        if any(key[1] == request_id for key in found) or (
                student_id is not None and any(row["student_id"] == student_id and rid == request_id
                                               for (rid, _), row in asked.items())):
            continue
        if period is None or in_period((request["created_at"] or "")[:10], *period):
            unknown += 1

    for request_id, request in denied.items():
        for skill in request["skills"]:
            found[(request["student_id"], request_id, skill)] = {"outcome": DENIED,
                                                                 "date": request["created_at"][:10]}

    result = []
    for (student_id, request_id, skill), unit in found.items():
        if request_id in skipped_requests or unit["outcome"] in HIDDEN:
            continue
        if period is not None:
            start, end = period
            if starts.get(student_id):
                try:
                    start = date.fromisoformat(starts[student_id][:10])
                except ValueError:
                    pass
            if not in_period(unit["date"] or "", start, end):
                continue
        self_row = asked.get((request_id, skill))
        level = self_row["level"] if self_row and self_row["level"] not in (None, "") else None
        result.append({"skill": skill, "asked": level, "outcome": unit["outcome"]})
    return result, unknown


# Statistics (F10) -------------------------------------------------------------------------

def _count(items: list[dict]) -> dict:
    result = {"total": len(items), "given": 0, "denied": 0,
              "same": 0, "lower": 0, "higher": 0}
    for item in items:
        outcome, asked = item["outcome"], item["asked"]
        if outcome == DENIED:
            result[DENIED] += 1
            continue
        result["given"] += 1
        if asked is None:
            continue
        if asked.isdigit() and outcome.isdigit():
            key = "same" if int(outcome) == int(asked) else "lower" if int(outcome) < int(asked) else "higher"
            result[key] += 1
        elif asked == outcome:
            result["same"] += 1
    result["compared"] = result["same"] + result["lower"] + result["higher"]
    for key in ("same", "lower", "higher"):
        result[f"{key}_percent"] = round(100 * result[key] / result["compared"]) if result["compared"] else 0
    return result


def statistics(items: list[dict]) -> dict:
    return {"all": _count(items),
            "skills": [dict(_count(found), skill=skill) for skill in SKILLS
                       if (found := [i for i in items if i["skill"] == skill])]}


# The sankey (F1, F6, F8) -------------------------------------------------------------

WIDTH = 1000
NODE = 12                          # width of a block
COLUMNS = [0, 190, 470, 760]       # x of the four steps
TARGET_HEIGHT = 640                # the height the flows aim for
LABEL_SLOT = 16                    # the least height of an outcome, so its label stays readable
GAP, SKILL_GAP = 3, 14


def sankey(items: list[dict]) -> dict | None:
    """Nodes and ribbons, per skill in the order OC ... RE: the asked levels, then the outcomes. Every
    outcome is one block per skill, whatever level was asked."""
    if not items:
        return None
    total = len(items)
    unit = max(1.0, min(24.0, TARGET_HEIGHT / total))
    nodes, links = [], []

    def thickness(count: int) -> float:
        return max(1.0, count * unit)

    def add(column: int, y: float, count: int, label: str, category: str, tip: str) -> dict:
        node = {"x": COLUMNS[column], "y": round(y, 1), "height": round(thickness(count), 1),
                "width": NODE, "label": label, "count": count, "category": category, "tip": f"{tip}: {count}"}
        nodes.append(node)
        return node

    def stack(column: int, top: float, band: float, entries: list[tuple], category: str) -> list[dict]:
        """Blocks below each other, (count, label, tip) each, in the middle of the band of the skill."""
        y = top + (band - stack_height(entries)) / 2
        result = []
        for count, label, tip in entries:
            slot = max(LABEL_SLOT, thickness(count))
            result.append(add(column, y + (slot - thickness(count)) / 2, count, label, category, tip))
            y += slot + GAP
        return result

    def stack_height(entries: list[tuple]) -> float:
        return sum(max(LABEL_SLOT, thickness(count)) for count, _, _ in entries) + GAP * (len(entries) - 1)

    def ribbon(x0: float, y0: float, x1: float, y1: float, count: int, category: str, tip: str) -> None:
        height, mid = thickness(count), (x0 + x1) / 2
        y0, y1 = round(y0, 1), round(y1, 1)
        links.append({"path": f"M{x0},{y0} C{mid},{y0} {mid},{y1} {x1},{y1} L{x1},{round(y1 + height, 1)} "
                              f"C{mid},{round(y1 + height, 1)} {mid},{round(y0 + height, 1)} "
                              f"{x0},{round(y0 + height, 1)} Z",
                      "category": category, "tip": tip})

    y = 0.0
    skill_nodes = []
    for skill in SKILLS:
        of_skill = [i for i in items if i["skill"] == skill]
        if not of_skill:
            continue
        category = CATEGORY[skill]
        asked_levels = sorted({i["asked"] for i in of_skill}, key=_level_order)
        outcomes = sorted({i["outcome"] for i in of_skill}, key=_level_order)
        asked_labels = [NOT_ASKED if a is None else f"gevraagd {a}" for a in asked_levels]
        outcome_labels = [OUTCOME_LABELS.get(o, f"gegeven {o}") for o in outcomes]
        asked_entries = [(sum(1 for i in of_skill if i["asked"] == a), label, f"{skill} · {label}")
                         for a, label in zip(asked_levels, asked_labels)]
        outcome_entries = [(sum(1 for i in of_skill if i["outcome"] == o), label, f"{skill} · {label}")
                           for o, label in zip(outcomes, outcome_labels)]
        band = max(stack_height(asked_entries), stack_height(outcome_entries), thickness(len(of_skill)))
        asked_nodes = stack(2, y, band, asked_entries, category)
        outcome_nodes = stack(3, y, band, outcome_entries, category)
        node = add(1, y + (band - thickness(len(of_skill))) / 2, len(of_skill), skill, category, skill)
        skill_nodes.append(node)

        left = node["y"]
        arrived = {o: end["y"] for o, end in zip(outcomes, outcome_nodes)}
        for asked, asked_label, middle in zip(asked_levels, asked_labels, asked_nodes):
            ribbon(node["x"] + NODE, left, middle["x"], middle["y"], middle["count"], category,
                   f"{skill} · {asked_label}: {middle['count']}")
            left += thickness(middle["count"])
            leaving = middle["y"]
            for outcome, label, end in zip(outcomes, outcome_labels, outcome_nodes):
                count = sum(1 for i in of_skill if i["asked"] == asked and i["outcome"] == outcome)
                if not count:
                    continue
                ribbon(middle["x"] + NODE, leaving, end["x"], arrived[outcome], count, category,
                       f"{skill} · {asked_label} · {label}: {count}")
                leaving += thickness(count)
                arrived[outcome] += thickness(count)
        y += band + SKILL_GAP

    first, last = skill_nodes[0], skill_nodes[-1]
    root = add(0, (first["y"] + last["y"] + last["height"] - total * unit) / 2, total, "aanvragen", "all",
               "Aanvragen aan jou")
    offset = root["y"]
    for node in skill_nodes:
        ribbon(root["x"] + NODE, offset, node["x"], node["y"], node["count"], node["category"], node["tip"])
        offset += thickness(node["count"])
    return {"width": WIDTH, "height": round(y), "nodes": nodes, "links": links, "root": root}
