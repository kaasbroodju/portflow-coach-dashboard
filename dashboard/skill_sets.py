"""Sets of skills (spec 076): which skills a student is followed on, how Portflow names them, and
which set a student has. The supplied sets come from docs/sets-van-vaardigheden.md; after that every
set is the user's own and can be changed on Beheer › Sets.

A student's set: the one set at the student (Student bewerken), otherwise the set whose template
matches his newest collection with a known template, otherwise the default set (F5, F5a).
Evaluations are stored with the goal name from Portflow; `assign_skills` turns that name into the
code of the student's set, so a change of a set needs no new fetch.
"""

import json
import re
import sqlite3
import unicodedata
from dataclasses import dataclass, field, replace
from functools import cached_property, lru_cache
from pathlib import Path

from .skills import CATEGORY as LEF_CATEGORY, NAMES as LEF_NAMES, SKILLS as LEF_CODES, make_matcher, skill_for_goal_name

DOCS = Path(__file__).resolve().parent.parent / "docs"
PRESET_FILE = DOCS / "sets-van-vaardigheden.md"
GRADUATION_FILE = DOCS / "leeruitkomsten-afstuderen.md"

LEVELS, MOMENTS = "levels", "moments"   # display in the cell (F2)
DISPLAYS = [(LEVELS, "Niveaus achter elkaar", "zoals 1/2"), (MOMENTS, "Een plek per peilmoment", "zoals IO of IO·ON")]
CATEGORIES = [("", "Geen"), ("product", "Productvaardigheid"), ("social", "Sociale vaardigheid"),
              ("personal", "Persoonsvormende vaardigheid")]
CATEGORY_KEYS = {key for key, _ in CATEGORIES}
CATEGORY_BY_LABEL = {"product": "product", "sociaal": "social", "persoonsvormend": "personal"}
MANUAL, TEMPLATE, DEFAULT = "manual", "template", "default"   # where a student's set comes from


@dataclass
class SkillSet:
    id: int | None
    name: str
    codes: list[str]
    names: dict[str, str]
    categories: dict[str, str] = field(default_factory=dict)
    goal_names: dict[str, list[str]] = field(default_factory=dict)   # extra names in Portflow per code
    display: str = LEVELS
    levels: list[tuple[str, str]] = field(default_factory=list)       # (name in Portflow, abbreviation), low to high
    program: bool = False                                              # toetsprogramma of Open-ICT (F8)
    templates: list[str] = field(default_factory=list)
    is_default: bool = False
    position: int = 0
    # F12: the levels of one review request in Portflow (casefolded); empty = all levels of the set.
    offered: frozenset = frozenset()
    top: int = 4   # F13: the highest number of a LEF-like scale (Portflow also has 1-5)

    @property
    def product_codes(self) -> list[str]:
        return [c for c in self.codes if self.categories.get(c) == "product"]

    @property
    def coach_codes(self) -> list[str]:
        return [c for c in self.codes if self.categories.get(c) in ("social", "personal")]

    @property
    def per_moment(self) -> bool:
        return self.display == MOMENTS

    @property
    def level_order(self) -> dict[str, int]:
        """Name in Portflow (case-insensitive key) -> rank; empty for the LEF levels 0-4."""
        return {label.casefold(): i for i, (label, _) in enumerate(self.levels)}

    @property
    def abbreviations(self) -> dict[str, str]:
        return {label.casefold(): abbr for label, abbr in self.levels if abbr}   # F13: none -> short_level

    def short(self, level: str | None) -> str:
        """F12: a level as shown in a cell ('Op niveau' -> 'ON', '2' -> '2', unknown 'Voldoende' -> 'V…')."""
        return short_level(self.abbreviations, level)

    def for_request(self, labels: list[str] | None) -> "SkillSet":
        """F12, F13: this set for one review request whose scale in Portflow has these labels. A scale
        within the set's own levels: only those levels can be chosen (stored choices keep their number).
        Another scale (the student chose it in Portflow): the request's own levels, low to high, with the
        abbreviations the dashboard knows; then a stored choice is the place in that scale."""
        if not labels:
            return self
        wanted = frozenset(label.casefold() for label in labels)
        own = {label.casefold() for label, _ in self.levels} if self.levels else LEF_LABELS
        if wanted <= own:
            return replace(self, offered=wanted)
        if not self.levels and all(w.isdigit() or w == "startniveau" for w in wanted):
            # A numbered scale such as 1-5: the number stays the level, as at LEF.
            return replace(self, offered=wanted, top=max(int(w) for w in wanted if w.isdigit()))
        known = {**known_abbreviations(), **self.abbreviations}
        levels = [(label, known.get(label.casefold(), "")) for label in order_levels(labels, self.level_order)]
        return replace(self, levels=levels, offered=wanted)

    @property
    def level_count(self) -> int:
        """The number of levels a stored choice can have (LEF: 0-4)."""
        return len(self.levels) or self.top + 1

    @cached_property
    def match(self):
        """Goal name -> code of this set, or None (F3)."""
        return make_matcher({c: [self.names.get(c, "")] + self.goal_names.get(c, []) for c in self.codes})

    def has_template(self, name: str | None) -> bool:
        return template_key(name) in {template_key(t) for t in self.templates}

    # Assessing (spec 076, F9): a level is chosen as a number; LEF 0-4, named levels by their place.

    @property
    def choices(self) -> list[tuple[int, str]]:
        """The levels to choose from when assessing, low to high: (number, title)."""
        options = [(i, label) for i, (label, _) in enumerate(self.levels)] if self.levels else \
            [(0, "Startniveau")] + [(i, str(i)) for i in range(1, self.top + 1)]
        if self.offered:   # F12: only the levels of this request in Portflow
            picked = [(n, t) for n, t in options if (self.portflow_label(n) or "").casefold() in self.offered]
            return picked or options
        return options

    def portflow_label(self, number: int) -> str | None:
        """The label of a chosen level in Portflow's level set ("Startniveau", "1" or "Op niveau")."""
        if self.levels:
            return self.levels[number][0] if 0 <= number < len(self.levels) else None
        return "Startniveau" if number == 0 else str(number) if 1 <= number <= self.top else None

    def number_of(self, level: str | None) -> int | None:
        """The number of a stored level ('2' -> 2, 'Op niveau' -> 2 at Afstuderen), or None."""
        if level in (None, ""):
            return None
        if self.levels:
            rank = self.level_order.get(level.casefold())
            if rank is None and level == "0":   # stored for "Startniveau" (portflow_fetch.resolve_level)
                rank = self.level_order.get("startniveau")
            return rank if rank is not None and rank >= 0 else None
        return int(level) if level.isdigit() else None

    def level_name(self, number: int | None) -> int | str | None:
        """A chosen level as shown: the number at LEF (2), the name at named levels ('Op niveau')."""
        if number is None:
            return None
        return self.portflow_label(number) if self.levels else number

    @property
    def lef_levels(self) -> bool:
        """True for the LEF levels (startniveau and 1-4), where the LEF texts are the measure."""
        return not self.levels

    def assessor(self, code: str) -> str:
        """Who assesses a skill: the guild master a product skill, the coach a social or personal one,
        otherwise the examiner (afstuderen, a place per peilmoment) or "beoordelaar"."""
        category = self.categories.get(code)
        if category == "product":
            return "gildemeester"
        if category in ("social", "personal"):
            return "coach"
        return "examinator" if self.per_moment else "beoordelaar"


LEF_LABELS = frozenset({"startniveau", "0", "1", "2", "3", "4"})   # the LEF scale, as Portflow labels it


@lru_cache(maxsize=1)
def _supplied_levels() -> tuple[tuple[str, str], ...]:
    """F13: the named levels of the supplied sets, low to high, each once: the order and abbreviations
    the dashboard knows for any student ('Op niveau' is 'ON' also at an Open-ICT student)."""
    seen: dict[str, tuple[str, str]] = {}
    for s in supplied_sets():
        for label, abbr in s.levels:
            seen.setdefault(label.casefold(), (label, abbr))
    return tuple(seen.values())


def known_abbreviations() -> dict[str, str]:
    return {label.casefold(): abbr for label, abbr in _supplied_levels() if abbr}


def order_levels(labels: list[str], order: dict[str, int] | None = None) -> list[str]:
    """F13: the labels of a scale low to high. Portflow gives some scales high to low ("Boven niveau,
    Op niveau, Nog niet op niveau"). Known names follow the set's order (`order`) or the supplied one;
    numbers by value with Startniveau first; otherwise Portflow's order, turned round when the names it
    knows run downwards."""
    rank = dict(order or {}) or {label.casefold(): i for i, (label, _) in enumerate(_supplied_levels())}
    folded = [label.casefold() for label in labels]
    if all(f in rank for f in folded):
        return sorted(labels, key=lambda label: rank[label.casefold()])
    if all(f.isdigit() or f == "startniveau" for f in folded):
        return sorted(labels, key=lambda label: -1 if label.casefold() == "startniveau" else int(label))
    if not order:
        order = rank
    places = [order[f] for f in folded if f in order]
    return list(reversed(labels)) if len(places) >= 2 and places[0] > places[-1] else list(labels)


def short_level(abbreviations: dict[str, str], level: str | None) -> str:
    """F12: the abbreviation of a level (the set's, else one the dashboard knows, F13); a number or a
    short label as it is; a name nobody abbreviated as its first letter with an ellipsis
    ('Op weg' -> 'O…'), so a cell stays narrow."""
    text = (level or "").strip()
    if not text:
        return ""
    known = abbreviations.get(text.casefold()) or known_abbreviations().get(text.casefold())
    if known:
        return known
    if text.isdigit() or len(text) <= 3:
        return text
    return text[0].upper() + "…"


def lef_set() -> SkillSet:
    """The ten LEF skills of Open-ICT, as before spec 076: the fallback without sets in the database."""
    return SkillSet(None, "Open-ICT", list(LEF_CODES), dict(LEF_NAMES), dict(LEF_CATEGORY), program=True,
                    is_default=True)


def of_student(conn: sqlite3.Connection, student_id: int | None) -> SkillSet:
    """F5: the set of one student; the default set for an unknown student."""
    sets = load_sets(conn)
    entry = student_sets(conn, sets).get(student_id) if student_id is not None else None
    return entry[0] if entry else default_set(sets)


@lru_cache(maxsize=1)
def _graduation_texts() -> dict[str, dict[str, str]]:
    """Per vermogen (LU1 ...) the text and the indicators, literally from docs/leeruitkomsten-afstuderen.md."""
    try:
        lines = GRADUATION_FILE.read_text(encoding="utf-8").splitlines()
    except OSError:
        return {}
    result: dict[str, dict[str, list[str]]] = {}
    part, code = None, None
    for line in lines:
        heading = re.match(r"^(#{2,3}) (LU\d) – ", line)
        if line.startswith("## ") and not heading:
            part, code = ("indicators" if line.startswith("## Indicatoren") else None), None
            continue
        if heading:
            code = heading.group(2)
            part = "text" if heading.group(1) == "##" else ("indicators" if part == "indicators" else None)
            continue
        if line.startswith("### "):
            code = None
            continue
        if code and part and not line.startswith("<a id="):
            result.setdefault(code, {}).setdefault(part, []).append(line)
    return {c: {k: "\n".join(v).strip() for k, v in parts.items()} for c, parts in result.items()}


def description(code: str, skill_set: "SkillSet | None" = None) -> str:
    """F9: what a skill is about: the LEF intro (OC ... RE) or the text of a vermogen (LU1 ... LU5).
    The texts of the vermogens belong to a set with a place per peilmoment (afstuderen); Software
    Development also uses the codes LU1 ... for other goals (V16)."""
    if code in LEF_NAMES:
        from . import lef
        return lef.intro(code)
    if skill_set is not None and not skill_set.per_moment:
        return ""
    return _graduation_texts().get(code, {}).get("text", "")


def indicators(code: str, skill_set: "SkillSet | None" = None) -> str:
    """F9: the possible evidence of a vermogen (docs/leeruitkomsten-afstuderen.md, Indicatoren)."""
    if skill_set is not None and not skill_set.per_moment:
        return ""
    return _graduation_texts().get(code, {}).get("indicators", "")


# V16 (2026-12-16): the codes of Software Development, first proposed by the dashboard, then the
# nicknames of the goals in Portflow.
SD_RENAMED = {"OND": "LU1", "ORG": "LU2", "INT": "LU3", "ZLV": "LU4", "AOA": "LU5", "REA": "LU6", "MC": "LU7"}


def rename_old_sd_codes(conn: sqlite3.Connection) -> bool:
    """A set with exactly the old Software Development codes gets the new ones, once (V16).
    The evaluations get their code again from their goal name; drafts follow the new code."""
    if not _has_tables(conn):
        return False
    done = False
    for row in conn.execute("SELECT id FROM skill_sets").fetchall():
        codes = [r[0] for r in conn.execute("SELECT code FROM skill_set_skills WHERE set_id = ? ORDER BY position, id",
                                            (row[0],))]
        if codes != list(SD_RENAMED):
            continue
        with conn:
            for old, new in SD_RENAMED.items():
                conn.execute("UPDATE skill_set_skills SET code = ? WHERE set_id = ? AND code = ?", (new, row[0], old))
                conn.execute("UPDATE review_drafts SET skill = ? WHERE skill = ? AND review_request_id IN "
                             "(SELECT DISTINCT e.review_request_id FROM evaluations e JOIN students s ON s.id = e.student_id "
                             "WHERE s.skill_set_id = ? AND e.review_request_id IS NOT NULL)", (new, old, row[0]))
        done = True
    if done:
        assign_skills(conn)
    return done


S_NOT_YET_LEVEL = "skill_set_level_not_yet_added"   # F12: done once, so a removed level stays away
NOT_YET = ("Nog niet op niveau", "NON")


def add_not_yet_level(conn: sqlite3.Connection) -> bool:
    """F12, V21: a set with the levels Gestart, In ontwikkeling, Op niveau, Boven niveau gets
    "Nog niet op niveau = NON" between In ontwikkeling and Op niveau, once. Drafts of its students
    keep their meaning: a stored place from Op niveau up moves one up."""
    if not _has_tables(conn) or conn.execute("SELECT 1 FROM settings WHERE key = ?", (S_NOT_YET_LEVEL,)).fetchone():
        return False
    sets = load_sets(conn)
    changed = False
    with conn:
        for s in sets:
            names = [label.casefold() for label, _ in s.levels]
            if names != ["gestart", "in ontwikkeling", "op niveau", "boven niveau"]:
                continue
            levels = s.levels[:2] + [NOT_YET] + s.levels[2:]
            conn.execute("UPDATE skill_sets SET levels = ? WHERE id = ?", (levels_text(levels), s.id))
            students = [sid for sid, entry in student_sets(conn, sets).items() if entry[0].id == s.id]
            if students:
                marks = ",".join("?" * len(students))
                conn.execute(f"UPDATE review_drafts SET level = level + 1 WHERE level >= 2 AND review_request_id IN "
                             f"(SELECT DISTINCT review_request_id FROM evaluations WHERE review_request_id IS NOT NULL "
                             f"AND student_id IN ({marks}))", students)
            changed = True
        conn.execute("INSERT INTO settings (key, value) VALUES (?, '1') ON CONFLICT(key) DO NOTHING", (S_NOT_YET_LEVEL,))
    return changed


def template_key(name: str | None) -> str:
    return " ".join(unicodedata.normalize("NFC", name or "").split()).casefold()


# The supplied sets (docs/sets-van-vaardigheden.md) --------------------------------------------

_TICKS = re.compile(r"`([^`]+)`")


def _cells(line: str) -> list[str]:
    return [c.strip() for c in line.strip().strip("|").split("|")]


def _table(text: str, heading: str) -> list[list[str]]:
    """The body rows of the first table after `## heading`."""
    part = text.split(f"## {heading}", 1)[1] if f"## {heading}" in text else ""
    rows, started = [], False
    for line in part.splitlines():
        if line.startswith("## "):
            break
        if line.startswith("|"):
            if not started:
                started = True   # the header
                continue
            if set(line.replace("|", "").strip()) <= {"-", " "}:
                continue
            rows.append(_cells(line))
        elif started:
            break
    return rows


def _graduation_skills() -> tuple[list[str], dict[str, str]]:
    """The five vermogens from docs/leeruitkomsten-afstuderen.md#overzicht: '| 1 | **LU1** | Onderzoekend vermogen | … |'."""
    codes, names = [], {}
    try:
        text = GRADUATION_FILE.read_text(encoding="utf-8")
    except OSError:
        return codes, names
    for cells in _table(text, "De vijf vermogens (overzicht)"):
        if len(cells) >= 3:
            code = cells[1].strip("* ")
            if code:
                codes.append(code)
                names[code] = cells[2]
    return codes, names


def supplied_sets() -> list[SkillSet]:
    """The sets of docs/sets-van-vaardigheden.md, in order; the first is the default."""
    try:
        text = PRESET_FILE.read_text(encoding="utf-8")
    except OSError:
        return [lef_set()]
    extra: dict[str, dict[str, list[str]]] = {}
    for cells in _table(text, "Doelnamen"):
        if len(cells) >= 3:
            extra.setdefault(cells[0], {})[cells[1]] = _TICKS.findall(cells[2])
    result = []
    for cells in _table(text, "Sets"):
        if len(cells) < 6:
            continue
        name = cells[0].strip("* ")
        if cells[1].casefold() == "afstuderen":
            codes, names = _graduation_skills()
            categories = {}
        elif cells[1].casefold() == "eigen":   # the table "Eigen vaardigheden"
            own = [row for row in _table(text, "Eigen vaardigheden") if len(row) >= 3 and row[0] == name]
            codes = [row[1] for row in own]
            names = {row[1]: row[2] for row in own}
            categories = {row[1]: CATEGORY_BY_LABEL.get(row[3].casefold(), "") for row in own if len(row) > 3}
        else:
            codes, names, categories = list(LEF_CODES), dict(LEF_NAMES), dict(LEF_CATEGORY)
        levels = []
        for level in _TICKS.findall(cells[3]):
            label, _, abbr = level.partition("=")
            levels.append((label.strip(), abbr.strip()))
        result.append(SkillSet(None, name, codes, names, categories, extra.get(name, {}),
                               MOMENTS if cells[2].casefold().startswith("peil") else LEVELS, levels,
                               cells[4].casefold() == "ja", _TICKS.findall(cells[5]), is_default=not result))
    return result or [lef_set()]


def _insert(conn: sqlite3.Connection, s: SkillSet, position: int, is_default: bool) -> int:
    cur = conn.execute(
        "INSERT INTO skill_sets (name, position, is_default, display, levels, program, templates) "
        "VALUES (?, ?, ?, ?, ?, ?, ?)",
        (s.name, position, int(is_default), s.display, levels_text(s.levels), int(s.program), "\n".join(s.templates)))
    set_id = cur.lastrowid
    conn.executemany(
        "INSERT INTO skill_set_skills (set_id, code, name, category, position, goal_names) VALUES (?, ?, ?, ?, ?, ?)",
        [(set_id, c, s.names.get(c, ""), s.categories.get(c, ""), i, "\n".join(s.goal_names.get(c, [])))
         for i, c in enumerate(s.codes)])
    return set_id


def seed(conn: sqlite3.Connection) -> None:
    """F1: a dashboard without sets gets the supplied ones; the first is the default (F5a)."""
    if conn.execute("SELECT 1 FROM skill_sets").fetchone():
        return
    for i, s in enumerate(supplied_sets()):
        _insert(conn, s, i, s.is_default)


def add_missing_supplied(conn: sqlite3.Connection) -> int:
    """F2: 'Meegeleverde sets toevoegen' puts back the supplied sets whose name is not there."""
    have = {template_key(r[0]) for r in conn.execute("SELECT name FROM skill_sets")}
    position = conn.execute("SELECT COALESCE(MAX(position), -1) + 1 FROM skill_sets").fetchone()[0]
    added = 0
    with conn:
        for s in supplied_sets():
            if template_key(s.name) not in have:
                _insert(conn, s, position + added, False)
                added += 1
        _ensure_default(conn)
    if added:
        assign_skills(conn)
    return added


# Reading --------------------------------------------------------------------------------------

def levels_text(levels: list[tuple[str, str]]) -> str:
    return "\n".join(f"{label} = {abbr}" if abbr else label for label, abbr in levels)


def parse_levels(text: str) -> list[tuple[str, str]]:
    result = []
    for line in (text or "").splitlines():
        label, _, abbr = line.partition("=")
        if label.strip():
            result.append((label.strip(), abbr.strip()))
    return result


def _lines(text: str | None) -> list[str]:
    return [line.strip() for line in (text or "").splitlines() if line.strip()]


def load_sets(conn: sqlite3.Connection) -> list[SkillSet]:
    """Every set, in the order of Beheer › Sets; without any (an old test database) the LEF set."""
    if not _has_tables(conn):
        return [lef_set()]
    skills: dict[int, list[sqlite3.Row]] = {}
    for row in conn.execute("SELECT * FROM skill_set_skills ORDER BY set_id, position, id"):
        skills.setdefault(row["set_id"], []).append(row)
    result = []
    for r in conn.execute("SELECT * FROM skill_sets ORDER BY position, id"):
        rows = skills.get(r["id"], [])
        result.append(SkillSet(
            r["id"], r["name"], [s["code"] for s in rows], {s["code"]: s["name"] for s in rows},
            {s["code"]: s["category"] for s in rows}, {s["code"]: _lines(s["goal_names"]) for s in rows},
            r["display"], parse_levels(r["levels"]), bool(r["program"]), _lines(r["templates"]),
            bool(r["is_default"]), r["position"]))
    return result or [lef_set()]


def _has_tables(conn: sqlite3.Connection) -> bool:
    return conn.execute("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'skill_sets'").fetchone() is not None


def default_set(sets: list[SkillSet]) -> SkillSet:
    return next((s for s in sets if s.is_default), sets[0])


def get_set(sets: list[SkillSet], set_id: int | None) -> SkillSet | None:
    return next((s for s in sets if s.id == set_id), None) if set_id is not None else None


def student_sets(conn: sqlite3.Connection, sets: list[SkillSet] | None = None,
                 automatic: bool = False) -> dict[int, tuple[SkillSet, str, str | None]]:
    """F5: per student (set, source, template): source 'manual', 'template' (with the template name)
    or 'default'. `automatic`: as if no set was chosen at the student (for Student bewerken)."""
    sets = sets or load_sets(conn)
    fallback = default_set(sets)
    if not _has_tables(conn):
        return {r[0]: (fallback, DEFAULT, None) for r in conn.execute("SELECT id FROM students")}
    templates: dict[int, list[str]] = {}
    for r in conn.execute("SELECT student_id, name FROM student_templates ORDER BY imported_at DESC, name"):
        templates.setdefault(r["student_id"], []).append(r["name"])
    result = {}
    for r in conn.execute("SELECT id, skill_set_id FROM students"):
        chosen = None if automatic else get_set(sets, r["skill_set_id"])
        if chosen:
            result[r["id"]] = (chosen, MANUAL, None)
            continue
        found = None
        for name in templates.get(r["id"], []):   # newest first
            found = next((s for s in sets if s.has_template(name)), None)
            if found:
                result[r["id"]] = (found, TEMPLATE, name)
                break
        if not found:
            result[r["id"]] = (fallback, DEFAULT, None)
    return result


def source_text(entry: tuple[SkillSet, str, str | None]) -> str:
    """F5: where the set comes from, e.g. "Afstuderen Open-ICT, volgens de template ‘Afstuderen 25-26’"."""
    s, source, template = entry
    if source == TEMPLATE:
        return f"{s.name}, volgens de template ‘{template}’"
    if source == DEFAULT:
        return f"{s.name} (Standaard)"
    return f"{s.name}, ingesteld"


def assign_skills(conn: sqlite3.Connection, student_ids: list[int] | None = None) -> None:
    """Give every evaluation with a goal name the code of the student's set (or '' when the goal is
    not in that set). Rows without a goal name (before spec 076, demo data) keep their code."""
    if not _has_tables(conn):
        return
    sets = load_sets(conn)
    of = student_sets(conn, sets)
    wanted = set(student_ids) if student_ids is not None else None
    updates = []
    for r in conn.execute("SELECT id, student_id, goal_name, skill FROM evaluations WHERE goal_name IS NOT NULL"):
        if wanted is not None and r["student_id"] not in wanted:
            continue
        entry = of.get(r["student_id"])
        code = (entry[0].match(r["goal_name"]) if entry else None) or ""
        if code != r["skill"]:
            updates.append((code, r["id"]))
    if updates:
        with conn:
            conn.executemany("UPDATE evaluations SET skill = ? WHERE id = ?", updates)


def recognised_anywhere(sets: list[SkillSet]):
    """A function goal name -> True when some set knows it (the fetch asks the evaluations of those)."""
    def known(name: str | None) -> bool:
        return any(s.match(name) for s in sets)
    return known


S_RECOGNISED = "recognised_goal_terms"   # the names the sets recognised goals by at the previous fetch


def _terms(sets: list[SkillSet]) -> list[str]:
    """The names (skill names and extra goal names) by which the sets recognise a goal."""
    return sorted({n for s in sets for c in s.codes for n in [s.names.get(c, "")] + s.goal_names.get(c, []) if n})


def refetch_newly_recognised(conn: sqlite3.Connection) -> int:
    """Spec 076, F3: the evaluations on a goal no set knew were not fetched (spec 047 then skips an
    unchanged portfolio). A goal name of a student that the sets recognise now but did not at the
    previous fetch (a changed or added set, an update of the supplied sets) makes that student be
    fetched fully this round. Returns the number of those students. Without a previous fetch of
    this kind the LEF names count as what was recognised (as before spec 076)."""
    if not _has_tables(conn):
        return 0
    sets = load_sets(conn)
    known_now = recognised_anywhere(sets)
    row = conn.execute("SELECT value FROM settings WHERE key = ?", (S_RECOGNISED,)).fetchone()
    try:
        terms = json.loads(row[0]) if row else None
    except ValueError:
        terms = None
    known_then = make_matcher({"known": terms}) if terms is not None else skill_for_goal_name
    new = sorted({r[0] for r in conn.execute("SELECT DISTINCT name FROM student_goal_names")
                  if known_now(r[0]) and not known_then(r[0])})
    students = sorted({r[0] for r in conn.execute(
        f"SELECT DISTINCT student_id FROM student_goal_names WHERE name IN ({','.join('?' * len(new))})", new)}) \
        if new else []
    with conn:
        if students:
            conn.execute(f"UPDATE student_portfolios SET signature = NULL WHERE student_id IN "
                         f"({','.join('?' * len(students))})", students)
        conn.execute("INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                     (S_RECOGNISED, json.dumps(_terms(sets), ensure_ascii=False)))
    return len(students)


def unrecognised(conn: sqlite3.Connection, sets: list[SkillSet] | None = None) -> list[dict]:
    """F4: the templates and goal names seen in Portflow that no set knows and that were not ignored,
    with the number of students; templates first, then by number of students."""
    if not _has_tables(conn):
        return []
    sets = sets or load_sets(conn)
    ignored = {(r["kind"], template_key(r["name"])) for r in conn.execute("SELECT kind, name FROM ignored_portflow_names")}
    found: dict[tuple[str, str], dict] = {}
    for kind, sql in (("template", "SELECT student_id, name FROM student_templates"),
                      ("goal", "SELECT student_id, name FROM student_goal_names")):
        for r in conn.execute(sql):
            key = template_key(r["name"])
            if not key or (kind, key) in ignored:
                continue
            if kind == "template" and any(s.has_template(r["name"]) for s in sets):
                continue
            if kind == "goal" and any(s.match(r["name"]) for s in sets):
                continue
            entry = found.setdefault((kind, key), {"kind": kind, "name": r["name"], "students": set()})
            entry["students"].add(r["student_id"])
    result = [dict(e, students=len(e["students"])) for e in found.values()]
    return sorted(result, key=lambda e: (e["kind"] != "template", -e["students"], e["name"].casefold()))


def save_seen(conn: sqlite3.Connection, student_id: int, goal_names: list[str] | None,
              templates: list[tuple[str, str]] | None) -> None:
    """After a full fetch: the goal names and (template, imported_at) of the student's collections.
    None keeps what was stored (the call failed)."""
    if not _has_tables(conn):
        return
    with conn:
        if goal_names is not None:
            conn.execute("DELETE FROM student_goal_names WHERE student_id = ?", (student_id,))
            conn.executemany("INSERT OR IGNORE INTO student_goal_names (student_id, name) VALUES (?, ?)",
                             [(student_id, n) for n in dict.fromkeys(goal_names) if n])
        if templates is not None:
            conn.execute("DELETE FROM student_templates WHERE student_id = ?", (student_id,))
            conn.executemany("INSERT OR IGNORE INTO student_templates (student_id, name, imported_at) VALUES (?, ?, ?)",
                             [(student_id, name, imported or "") for name, imported in templates if name])


# Changing (Beheer › Sets) -----------------------------------------------------------------------

def _ensure_default(conn: sqlite3.Connection) -> None:
    if not conn.execute("SELECT 1 FROM skill_sets WHERE is_default = 1").fetchone():
        conn.execute("UPDATE skill_sets SET is_default = 1 WHERE id = (SELECT id FROM skill_sets ORDER BY position, id LIMIT 1)")


def set_counts(conn: sqlite3.Connection, sets: list[SkillSet] | None = None) -> dict[int | None, dict[str, int]]:
    """Per set: the number of students, and how many have it by template or as default."""
    counts: dict[int | None, dict[str, int]] = {}
    for s, source, _ in student_sets(conn, sets).values():
        c = counts.setdefault(s.id, {"students": 0, MANUAL: 0, TEMPLATE: 0, DEFAULT: 0})
        c["students"] += 1
        c[source] += 1
    return counts


def form_of(s: SkillSet | None) -> dict:
    """The fields of the form Set bewerken (F2)."""
    if s is None:
        return {"naam": "", "templates": "", "weergave": LEVELS, "niveaus": "", "toetsprogramma": False,
                "skills": [{"code": "", "name": "", "category": "", "goal_names": ""}]}
    return {"naam": s.name, "templates": "\n".join(s.templates), "weergave": s.display,
            "niveaus": levels_text(s.levels), "toetsprogramma": s.program,
            "skills": [{"code": c, "name": s.names.get(c, ""), "category": s.categories.get(c, ""),
                        "goal_names": "\n".join(s.goal_names.get(c, []))} for c in s.codes]}


def read_form(form) -> dict:
    """The posted form (a MultiDict) as `form_of` gives it; empty skill rows are dropped."""
    skills = []
    for code, name, category, goal_names in zip(form.getlist("code"), form.getlist("vaardigheid"),
                                                form.getlist("categorie"), form.getlist("doelnamen")):
        if code.strip() or name.strip() or goal_names.strip():
            skills.append({"code": code.strip(), "name": " ".join(name.split()),
                           "category": category if category in CATEGORY_KEYS else "", "goal_names": goal_names})
    return {"naam": " ".join(form.get("naam", "").split()), "templates": form.get("templates", ""),
            "weergave": form.get("weergave") if form.get("weergave") in (LEVELS, MOMENTS) else LEVELS,
            "niveaus": form.get("niveaus", ""), "toetsprogramma": form.get("toetsprogramma") == "1",
            "skills": skills}


def check_form(conn: sqlite3.Connection, data: dict, set_id: int | None) -> str | None:
    if not data["naam"]:
        return "Geef de set een naam."
    other = conn.execute("SELECT 1 FROM skill_sets WHERE name = ? COLLATE NOCASE AND id IS NOT ?", (data["naam"], set_id)).fetchone()
    if other:
        return f"Er is al een set met de naam {data['naam']}."
    if not data["skills"]:
        return "Een set heeft minstens één vaardigheid."
    codes = [s["code"] for s in data["skills"]]
    if any(not c for c in codes):
        return "Geef elke vaardigheid een code."
    if any(not s["name"] for s in data["skills"]):
        return "Geef elke vaardigheid een naam."
    if len({c.casefold() for c in codes}) != len(codes):
        return "Elke code komt in een set maar één keer voor."
    if any(len(c) > 8 for c in codes):
        return "Een code is hooguit 8 tekens."
    return None


def save_set(conn: sqlite3.Connection, set_id: int | None, data: dict) -> int:
    """Create (set_id None) or change a set; then every evaluation gets its code again."""
    with conn:
        values = (data["naam"], data["weergave"], levels_text(parse_levels(data["niveaus"])),
                  int(data["toetsprogramma"]), "\n".join(_lines(data["templates"])))
        if set_id is None:
            position = conn.execute("SELECT COALESCE(MAX(position), -1) + 1 FROM skill_sets").fetchone()[0]
            set_id = conn.execute("INSERT INTO skill_sets (name, display, levels, program, templates, position, is_default) "
                                  "VALUES (?, ?, ?, ?, ?, ?, 0)", values + (position,)).lastrowid
        else:
            conn.execute("UPDATE skill_sets SET name = ?, display = ?, levels = ?, program = ?, templates = ? WHERE id = ?",
                         values + (set_id,))
            conn.execute("DELETE FROM skill_set_skills WHERE set_id = ?", (set_id,))
        conn.executemany(
            "INSERT INTO skill_set_skills (set_id, code, name, category, position, goal_names) VALUES (?, ?, ?, ?, ?, ?)",
            [(set_id, s["code"], s["name"], s["category"], i, "\n".join(_lines(s["goal_names"])))
             for i, s in enumerate(data["skills"])])
        _ensure_default(conn)
    assign_skills(conn)
    return set_id


def copy_set(conn: sqlite3.Connection, set_id: int) -> int | None:
    s = get_set(load_sets(conn), set_id)
    if not s:
        return None
    names = {template_key(r[0]) for r in conn.execute("SELECT name FROM skill_sets")}
    name, n = f"{s.name} (kopie)", 2
    while template_key(name) in names:
        name, n = f"{s.name} (kopie {n})", n + 1
    data = form_of(s)
    data["naam"] = name
    data["templates"] = ""   # a template belongs to one set; the copy starts without
    return save_set(conn, None, data)


def delete_set(conn: sqlite3.Connection, set_id: int) -> bool:
    """F5a: the default set cannot be removed. Students who had it chosen get the automatic choice."""
    row = conn.execute("SELECT is_default FROM skill_sets WHERE id = ?", (set_id,)).fetchone()
    if not row or row["is_default"]:
        return False
    with conn:
        conn.execute("UPDATE students SET skill_set_id = NULL WHERE skill_set_id = ?", (set_id,))
        conn.execute("DELETE FROM skill_sets WHERE id = ?", (set_id,))
    assign_skills(conn)
    return True


def make_default(conn: sqlite3.Connection, set_id: int) -> None:
    if not conn.execute("SELECT 1 FROM skill_sets WHERE id = ?", (set_id,)).fetchone():
        return
    with conn:
        conn.execute("UPDATE skill_sets SET is_default = (id = ?)", (set_id,))
    assign_skills(conn)


def move_set(conn: sqlite3.Connection, set_id: int, step: int) -> None:
    ids = [r[0] for r in conn.execute("SELECT id FROM skill_sets ORDER BY position, id")]
    if set_id not in ids:
        return
    i = ids.index(set_id)
    j = i + step
    if 0 <= j < len(ids):
        ids[i], ids[j] = ids[j], ids[i]
        with conn:
            conn.executemany("UPDATE skill_sets SET position = ? WHERE id = ?", [(p, sid) for p, sid in enumerate(ids)])


def link_template(conn: sqlite3.Connection, set_id: int, name: str) -> None:
    """F4: a template seen in Portflow joins this set."""
    row = conn.execute("SELECT templates FROM skill_sets WHERE id = ?", (set_id,)).fetchone()
    if not row or not name.strip():
        return
    templates = _lines(row["templates"])
    if template_key(name) not in {template_key(t) for t in templates}:
        templates.append(name.strip())
    with conn:
        conn.execute("UPDATE skill_sets SET templates = ? WHERE id = ?", ("\n".join(templates), set_id))
    assign_skills(conn)


def link_goal(conn: sqlite3.Connection, set_id: int, code: str, name: str) -> bool:
    """F4: a goal name seen in Portflow becomes an extra name of a skill of this set. The students
    with that goal are fetched fully at the next round, because its evaluations were not fetched."""
    row = conn.execute("SELECT id, goal_names FROM skill_set_skills WHERE set_id = ? AND code = ?", (set_id, code)).fetchone()
    if not row or not name.strip():
        return False
    names = _lines(row["goal_names"])
    if name.strip() not in names:
        names.append(name.strip())
    with conn:
        conn.execute("UPDATE skill_set_skills SET goal_names = ? WHERE id = ?", ("\n".join(names), row["id"]))
        conn.execute("UPDATE student_portfolios SET signature = NULL WHERE student_id IN "
                     "(SELECT student_id FROM student_goal_names WHERE name = ?)", (name,))   # spec 047: fetch fully
    assign_skills(conn)
    return True


def ignore_name(conn: sqlite3.Connection, kind: str, name: str) -> None:
    if kind in ("template", "goal") and name.strip():
        with conn:
            conn.execute("INSERT OR IGNORE INTO ignored_portflow_names (kind, name) VALUES (?, ?)", (kind, name.strip()))


def set_student_set(conn: sqlite3.Connection, student_id: int, set_id: int | None) -> None:
    """F5: the set chosen at the student; None is the automatic choice."""
    with conn:
        conn.execute("UPDATE students SET skill_set_id = ? WHERE id = ?", (set_id, student_id))
    assign_skills(conn, [student_id])
