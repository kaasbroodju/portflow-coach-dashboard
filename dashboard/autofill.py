"""Spec 079: fill empty fields of a student from what was fetched from Portflow.

Only an empty field is filled, and each field of a student at most once (F6): what the user
empties stays empty. The rules are in docs/gegevensmodel.md#aanvullen-uit-portflow.
"""

import json
import re
import sqlite3
from collections import Counter
from datetime import date, datetime, timedelta

from . import choices
from .progress import normalize_name
from .skills import COACH_SKILLS, PRODUCT_SKILLS
from .staff import excluded_assessors

SEMESTER, TRACK, COACH, GUILD, GUILD_MASTER = "semester", "track", "coach", "guild", "guild_master"
MARGIN = timedelta(days=14)   # F1: a template imported up to two weeks before the period counts

_OPEN_ICT = re.compile(r"^\s*([1-8])\.\s*semester\s+\d+\s+open\b", re.I)
_GRADUATION = re.compile(r"^\s*afstuderen\b", re.I)


def semester_of_template(name: str | None) -> int | None:
    """F1: "3. Semester 1 Open Projecten" -> 3 (the number in front), "Afstuderen 25-26" -> 8,
    any other template -> None."""
    if not name:
        return None
    match = _OPEN_ICT.match(name)
    if match:
        return int(match.group(1))
    return 8 if _GRADUATION.match(name) else None


def _day(text: str | None) -> date | None:
    try:
        return date.fromisoformat((text or "")[:10])
    except ValueError:
        return None


def semester_from_templates(templates: list[tuple[str, str]], start: date, end: date) -> int | None:
    """F1: the one semester of the templates imported in the period (from two weeks before the
    start); None when there is none or they differ."""
    found = set()
    for name, imported_at in templates:
        day, semester = _day(imported_at), semester_of_template(name)
        if semester and day and start - MARGIN <= day <= end:
            found.add(semester)
    return found.pop() if len(found) == 1 else None


def choose_assessor(assessed: list[tuple[str, str]], asked: list[tuple[str, str]],
                    excluded: set[str]) -> str | None:
    """F3, F3a, F4: the name with the most assessed evaluations, the latest one on a tie; without
    any, the same over the people asked in open requests. `assessed` and `asked` are (name, date)."""
    for pairs in (assessed, asked):
        counts: Counter = Counter()
        latest: dict[str, str] = {}
        names: dict[str, str] = {}
        for name, day in pairs:
            name = " ".join((name or "").split())
            key = normalize_name(name)
            if not name or key in excluded:
                continue
            counts[key] += 1
            latest[key] = max(latest.get(key, ""), day or "")
            names.setdefault(key, name)
        if counts:
            key = max(counts, key=lambda k: (counts[k], latest[k]))
            return names[key]
    return None


def _done(conn: sqlite3.Connection, student_id: int) -> set[str]:
    return {r[0] for r in conn.execute("SELECT field FROM autofilled WHERE student_id = ?", (student_id,))}


def _mark(conn: sqlite3.Connection, student_id: int, field: str, value, moment: str) -> None:
    conn.execute("INSERT INTO autofilled (student_id, field, value, filled_at) VALUES (?, ?, ?, ?) "
                 "ON CONFLICT(student_id, field) DO NOTHING", (student_id, field, str(value), moment))


def _assessors(conn: sqlite3.Connection, student_id: int, skills: list[str], start: date, end: date):
    """(assessed, asked) of this student in the period, on these skills, as (name, date)."""
    marks = ",".join("?" * len(skills))
    span = (start.isoformat(), end.isoformat())
    assessed = [(r[0], r[1]) for r in conn.execute(
        f"SELECT assessor, date FROM evaluations WHERE student_id = ? AND kind = 'assessed' "
        f"AND assessor IS NOT NULL AND level IS NOT NULL AND is_demo = 0 AND skill IN ({marks}) "
        f"AND date >= ? AND date <= ?", (student_id, *skills, *span))]
    asked = []
    for raw, day in conn.execute(
            f"SELECT open_reviewers, date FROM evaluations WHERE student_id = ? AND kind = 'self' "
            f"AND open_reviewers IS NOT NULL AND is_demo = 0 AND skill IN ({marks}) "
            f"AND date >= ? AND date <= ?", (student_id, *skills, *span)):
        try:
            asked += [(name, day) for name in json.loads(raw) if isinstance(name, str)]
        except ValueError:
            pass
    return assessed, asked


def _staff_id(conn: sqlite3.Connection, name: str | None) -> int | None:
    if not name:
        return None
    key = normalize_name(name)
    for row in conn.execute("SELECT id, name FROM staff"):
        if normalize_name(row["name"]) == key:
            return row["id"]
    return None


def _fill_semester(conn, student, done, start, end, moment) -> int:
    if student["semester"] is not None or SEMESTER in done:
        return 0
    templates = [(r[0], r[1]) for r in conn.execute(
        "SELECT name, imported_at FROM student_templates WHERE student_id = ?", (student["id"],))]
    semester = semester_from_templates(templates, start, end)
    if semester is None:
        return 0
    conn.execute("INSERT OR IGNORE INTO semesters (number) VALUES (?)", (semester,))   # as the Excel import
    conn.execute("UPDATE students SET semester = ? WHERE id = ?", (semester, student["id"]))
    _mark(conn, student["id"], SEMESTER, semester, moment)
    filled = 1
    if TRACK not in done and choices.fill_track(conn, student["id"]):   # F2: spec 025, F1
        track = conn.execute("SELECT track_id FROM students WHERE id = ?", (student["id"],)).fetchone()[0]
        _mark(conn, student["id"], TRACK, track, moment)
        filled += 1
    return filled


def _fill_coach(conn, student, done, start, end, excluded, moment) -> int:
    if student["coach_id"] is not None or COACH in done:
        return 0
    person = _staff_id(conn, choose_assessor(*_assessors(conn, student["id"], COACH_SKILLS, start, end), excluded))
    if person is None:
        return 0
    conn.execute("UPDATE staff SET is_coach = 1 WHERE id = ?", (person,))
    conn.execute("UPDATE students SET coach_id = ? WHERE id = ?", (person, student["id"]))
    _mark(conn, student["id"], COACH, person, moment)
    return 1


def _fill_guild_master(conn, student, done, start, end, excluded, moment) -> int:
    """F4: the guild master at the guild of the student that fits; a student without a guild gets
    the guild of a guild master with exactly one guild."""
    if GUILD_MASTER in done:
        return 0
    rows = conn.execute("SELECT guild_id, guild_master_id FROM student_guilds WHERE student_id = ?",
                        (student["id"],)).fetchall()
    if rows and all(r["guild_master_id"] is not None for r in rows):
        return 0
    person = _staff_id(conn, choose_assessor(*_assessors(conn, student["id"], PRODUCT_SKILLS, start, end), excluded))
    if person is None:
        return 0
    own = [r[0] for r in conn.execute("SELECT guild_id FROM staff_guilds WHERE staff_id = ?", (person,))]
    empty = [r["guild_id"] for r in rows if r["guild_master_id"] is None]
    if len(rows) == 1:
        guild = empty[0]
    elif rows:
        fitting = [g for g in empty if g in own]
        guild = fitting[0] if len(fitting) == 1 else None
    else:
        guild = own[0] if len(own) == 1 and GUILD not in done else None
    if guild is None:
        return 0
    filled = 0
    if not rows:
        conn.execute("INSERT INTO student_guilds (student_id, guild_id, guild_master_id) VALUES (?, ?, ?)",
                     (student["id"], guild, person))
        _mark(conn, student["id"], GUILD, guild, moment)
        filled += 1
    else:
        conn.execute("UPDATE student_guilds SET guild_master_id = ? WHERE student_id = ? AND guild_id = ?",
                     (person, student["id"], guild))
    conn.execute("UPDATE staff SET is_guild_master = 1 WHERE id = ?", (person,))
    _mark(conn, student["id"], GUILD_MASTER, f"{guild}:{person}", moment)
    return filled + 1


def fill(conn: sqlite3.Connection, student_ids: list[int], today: date,
         now: datetime | None = None) -> int:
    """F1-F6 for these students; returns the number of filled fields."""
    from .overview import semester_period   # overview imports a lot; only needed here

    if not student_ids:
        return 0
    start, end, _ = semester_period(conn, today)
    moment = (now or datetime.now()).isoformat(timespec="seconds")
    excluded = excluded_assessors(conn)
    filled = 0
    with conn:
        for student_id in student_ids:
            student = conn.execute("SELECT id, semester, coach_id FROM students WHERE id = ? AND is_demo = 0",
                                   (student_id,)).fetchone()
            if student is None:
                continue
            done = _done(conn, student_id)
            filled += _fill_semester(conn, student, done, start, end, moment)
            filled += _fill_coach(conn, student, done, start, end, excluded, moment)
            filled += _fill_guild_master(conn, student, done, start, end, excluded, moment)
    return filled


def notes(conn: sqlite3.Connection, student_id: int) -> dict[str, str]:
    """F7: per field the date ("16-12-2026") on which it was filled from Portflow, only while the
    field still has that value. Keys: semester, track, coach, and "guild:<id>" for a guild row."""
    current = conn.execute("SELECT semester, track_id, coach_id FROM students WHERE id = ?", (student_id,)).fetchone()
    if current is None:
        return {}
    guilds = {r[0]: r[1] for r in conn.execute(
        "SELECT guild_id, guild_master_id FROM student_guilds WHERE student_id = ?", (student_id,))}
    result: dict[str, str] = {}
    for field, value, moment in conn.execute(
            "SELECT field, value, filled_at FROM autofilled WHERE student_id = ?", (student_id,)):
        day = f"{moment[8:10]}-{moment[5:7]}-{moment[:4]}"
        if field == SEMESTER and str(current["semester"]) == value:
            result[SEMESTER] = day
        elif field == TRACK and str(current["track_id"]) == value:
            result[TRACK] = day
        elif field == COACH and str(current["coach_id"]) == value:
            result[COACH] = day
        elif field == GUILD_MASTER:
            guild, _, person = value.partition(":")
            if guild.isdigit() and str(guilds.get(int(guild))) == person:
                result[f"guild:{guild}"] = day
        elif field == GUILD and value.isdigit() and int(value) in guilds and f"guild:{value}" not in result:
            result[f"guild:{value}"] = day
    return result
