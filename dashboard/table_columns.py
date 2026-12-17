"""The columns of the progress tables: which are on and in which order (spec 068, spec 082).

Since spec 082 the compact table (spec 029, F7-F11; Overzicht, Evaluaties and the page of one
student) and the detailed table (spec 001; Overzicht and Evaluaties) share one setting (F8): the
same columns in the same order. "Student" is always first and is not a column here; "levels"
stands for the ten skill columns and is always on (spec 068, F9). Labels are Dutch: they are shown
to the user.

The on/off choice stays where it was (overview.visible_columns, spec 001 F3 and spec 019 F9), the
order in `detailed_table_order`. The old setting of the compact table is taken in once (spec 082,
F12; `merge_compact`).
"""

import json
import sqlite3

from . import overview

LEVELS = "levels"
LEVELS_LABEL = "Behaalde niveaus (OC … RE)"

S_ORDER = "detailed_table_order"       # [...]; absent = the default order (spec 082, F13)
S_COMPACT = "compact_table_columns"    # before spec 082: {"on": [...], "order": [...]} of the compact table
NEW_COLUMNS = ("squad", "semester", "role")   # spec 082, F11: before, only in the compact table
HEADERS = {"semester": "Sem"}          # a shorter column header than the label


def _all(conn: sqlite3.Connection) -> list[dict]:
    """Every column in its default order (spec 082, F13): the ten skills, the custom columns (in the
    order of Beheer › Kolommen, spec 024 K4), then the extra columns (spec 001, F3)."""
    custom = [{"key": f"custom:{c['id']}", "label": f"{c['code']} · {c['name']}", "header": c["code"], "custom": c}
              for c in overview.custom_columns(conn)]
    extra = [{"key": key, "label": label, "header": HEADERS.get(key, label), "custom": None}
             for key, label in overview.EXTRA_COLUMNS]
    return [{"key": LEVELS, "label": LEVELS_LABEL, "header": "", "custom": None}] + custom + extra


def _read(conn: sqlite3.Connection, key: str):
    row = conn.execute("SELECT value FROM settings WHERE key = ?", (key,)).fetchone()
    try:
        return json.loads(row[0]) if row and row[0] else None
    except ValueError:
        return None


def _write(conn: sqlite3.Connection, key: str, value) -> None:
    with conn:
        conn.execute("INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                     (key, json.dumps(value)))


def _saved_order(conn: sqlite3.Connection) -> list[str]:
    order = _read(conn, S_ORDER)
    return [k for k in order if isinstance(k, str)] if isinstance(order, list) else []


def columns(conn: sqlite3.Connection) -> list[dict]:
    """Spec 068, F8: every column, in the user's order, each with `on`. A column the user has not
    placed yet (a new custom column, spec 082 F15) comes last, in the default order."""
    every = {c["key"]: c for c in _all(conn)}
    keys = [k for k in dict.fromkeys(_saved_order(conn)) if k in every]
    keys += [k for k in every if k not in keys]
    on = set(overview.visible_columns(conn)) | {LEVELS}
    return [dict(every[k], on=k in on, fixed=k == LEVELS) for k in keys]


def shown(conn: sqlite3.Connection) -> list[dict]:
    """The columns both tables show, in order (always with the levels, spec 068 F9)."""
    return [c for c in columns(conn) if c["on"]]


def move(keys: list[str], key: str, step: int) -> list[str]:
    """One place to the front (-1) or back (+1); also for the parts of a page (spec 082, F1, F2)."""
    keys = list(keys)
    if key in keys:
        index = keys.index(key)
        other = index + step
        if 0 <= other < len(keys):
            keys[index], keys[other] = keys[other], keys[index]
    return keys


def save(conn: sqlite3.Connection, on: list[str], order: list[str]) -> None:
    """Spec 068, F8: the ticked columns and the order (unknown keys are left out; the levels stay on)."""
    known = [c["key"] for c in columns(conn)]
    order = [k for k in dict.fromkeys(order) if k in known] + [k for k in known if k not in order]
    overview.save_visible_columns(conn, [k for k in on if k != LEVELS])
    _write(conn, S_ORDER, order)


def save_on(conn: sqlite3.Connection, on: list[str]) -> None:
    """Spec 068, F12: the button Kolommen above the detailed table switches columns on or off; the order stays."""
    save(conn, on, [c["key"] for c in columns(conn)])


def merge_compact(conn: sqlite3.Connection) -> None:
    """Spec 082, F12, once at the start: Project, Semester and Rol take their on/off from the old
    setting of the compact table, which then goes; in a saved order they come right after Gilde."""
    old = _read(conn, S_COMPACT)
    if conn.execute("SELECT 1 FROM settings WHERE key = ?", (S_COMPACT,)).fetchone():
        on = old.get("on") if isinstance(old, dict) else None
        if isinstance(on, list):
            choices = overview._column_choices(conn)
            for key in NEW_COLUMNS:
                choices.setdefault(key, key in on)
            allowed = [k for k, _ in overview.EXTRA_COLUMNS] + [f"custom:{c['id']}" for c in overview.custom_columns(conn)]
            _write(conn, overview.S_VISIBLE_COLUMNS, {k: v for k, v in choices.items() if k in allowed})
        with conn:
            conn.execute("DELETE FROM settings WHERE key = ?", (S_COMPACT,))
    order = _saved_order(conn)
    if order and not any(key in order for key in NEW_COLUMNS):
        at = order.index("guild") + 1 if "guild" in order else len(order)
        _write(conn, S_ORDER, order[:at] + list(NEW_COLUMNS) + order[at:])
