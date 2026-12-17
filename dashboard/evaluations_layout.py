"""Which parts the pages Evaluaties (spec 065) and Overzicht (spec 066) show.

Spec 068 splits the progress table in two on both pages: compact and detailed. The keys of before
stay ("progress" is the compact table on Evaluaties, "table" the detailed one on Overzicht), so a
saved choice keeps its meaning (spec 068, F1, F2).

One place that knows the parts, their default and their order; the routes, the templates, the
sections in Instellingen and their summaries all use it. Since spec 082 the user chooses the order
(F1-F3): saved apart from the ticks, so a saved choice of before keeps its meaning. The beeswarm belongs to Overzicht, but its
choice is also in the section Evaluaties: one setting (spec 066, F6). Labels are Dutch: they are
shown to the user.
"""

import json
import sqlite3

S_SHOWN = "evaluations_parts"   # spec 065: a JSON list of the parts of Evaluaties that are on
S_OVERVIEW = "overview_parts"   # spec 066: a JSON list of the blocks of Overzicht that are on
S_ORDER = "evaluations_parts_order"        # spec 082, F2: a JSON list of every part of Evaluaties, in order
S_OVERVIEW_ORDER = "overview_parts_order"  # spec 082, F1: the same for Overzicht
# absent = the defaults (spec 065, F2, F8; spec 066, F2, F9; spec 082, F3, F16)

# (key, label in Instellingen, short label for the summary, on by default), in the order of the page
PARTS = [   # Evaluaties (spec 065, F2, F3)
    ("progress", "Voortgang (compacte tabel met voortgang per student)", "compacte tabel", False),
    ("progress_detailed", "Voortgang (gedetailleerde tabel met voortgang per student, filters en groepering)",
     "gedetailleerde tabel", False),   # spec 068, F2
    ("week_chart", "Evaluaties per week", "evaluaties per week", True),
    ("workload", "Werkvoorraad", "werkvoorraad", True),
    ("to_review", "Te beoordelen door mij", "te beoordelen door mij", True),
    ("colleague", "Te beoordelen door collega", "te beoordelen door collega", False),
]
OVERVIEW_PARTS = [   # Overzicht (spec 066, F2, F3)
    ("compact", "Voortgang (compacte tabel met voortgang per student)", "compacte tabel", False),   # spec 068, F1
    ("table", "Voortgang (gedetailleerde tabel met voortgang per student, filters en groepering)",
     "gedetailleerde tabel", True),
    ("swarm", "Evaluaties per dag (beeswarm)", "evaluaties per dag", False),
    ("week_chart", "Evaluaties per week", "evaluaties per week", True),
]
SWARM = ("swarm", "Beeswarm onder de tabel", "beeswarm op Overzicht", False)   # in the section Evaluaties (spec 066, F6)
KEYS = [key for key, *_ in PARTS]
OVERVIEW_KEYS = [key for key, *_ in OVERVIEW_PARTS]
USES_WHO = ("progress", "progress_detailed", "week_chart", "colleague")   # spec 065, F4: the parts that follow the choice "wie"


def _load(conn: sqlite3.Connection, setting: str, parts: list) -> set[str]:
    """The keys that are on; the defaults when nothing was saved (or it cannot be read)."""
    row = conn.execute("SELECT value FROM settings WHERE key = ?", (setting,)).fetchone()
    try:
        saved = json.loads(row[0]) if row else None
    except ValueError:
        saved = None
    if not isinstance(saved, list):
        return {key for key, _, _, on in parts if on}
    return {key for key in saved if key in [k for k, *_ in parts]}


def _store(conn: sqlite3.Connection, setting: str, parts: list, keys) -> None:
    with conn:
        conn.execute("INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                     (setting, json.dumps([key for key, *_ in parts if key in keys])))


def _order(conn: sqlite3.Connection, setting: str, parts: list) -> list[str]:
    """Spec 082, F3: every key in the user's order; one not placed yet comes last, in the default order."""
    row = conn.execute("SELECT value FROM settings WHERE key = ?", (setting,)).fetchone()
    try:
        saved = json.loads(row[0]) if row else None
    except ValueError:
        saved = None
    keys = [key for key, *_ in parts]
    order = [key for key in dict.fromkeys(saved) if key in keys] if isinstance(saved, list) else []
    return order + [key for key in keys if key not in order]


def _store_order(conn: sqlite3.Connection, setting: str, parts: list, order: list[str] | None) -> None:
    if order is None:
        return
    keys = [key for key, *_ in parts]
    order = [key for key in dict.fromkeys(order) if key in keys]
    with conn:
        conn.execute("INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                     (setting, json.dumps(order + [key for key in keys if key not in order])))


def overview_shown(conn: sqlite3.Connection) -> set[str]:
    """Spec 066: the blocks of Overzicht that are on."""
    return _load(conn, S_OVERVIEW, OVERVIEW_PARTS)


def shown(conn: sqlite3.Connection) -> set[str]:
    """Spec 065: the parts of Evaluaties that are on, plus 'swarm' when the beeswarm is on (spec 066, F6)."""
    parts = _load(conn, S_SHOWN, PARTS)
    return parts | ({SWARM[0]} if SWARM[0] in overview_shown(conn) else set())


def order(conn: sqlite3.Connection) -> list[str]:
    """Spec 082, F2: every part of Evaluaties, in the user's order."""
    return _order(conn, S_ORDER, PARTS)


def overview_order(conn: sqlite3.Connection) -> list[str]:
    """Spec 082, F1: every block of Overzicht, in the user's order."""
    return _order(conn, S_OVERVIEW_ORDER, OVERVIEW_PARTS)


def save(conn: sqlite3.Connection, keys: list[str], order: list[str] | None = None) -> None:
    """The section Evaluaties: its parts and their order, and the beeswarm (one setting with the section Overzicht)."""
    _store(conn, S_SHOWN, PARTS, keys)
    _store_order(conn, S_ORDER, PARTS, order)
    overview = overview_shown(conn)
    overview = overview | {SWARM[0]} if SWARM[0] in keys else overview - {SWARM[0]}
    _store(conn, S_OVERVIEW, OVERVIEW_PARTS, overview)


def save_overview(conn: sqlite3.Connection, keys: list[str], order: list[str] | None = None) -> None:
    """Spec 066 and spec 082, F1: the section Overzicht."""
    _store(conn, S_OVERVIEW, OVERVIEW_PARTS, keys)
    _store_order(conn, S_OVERVIEW_ORDER, OVERVIEW_PARTS, order)


def choices(parts: list, on: set[str], order: list[str]) -> list[dict]:
    """Spec 082, F1, F2: the list in Instellingen, in the user's order, each with `on`."""
    labels = {key: label for key, label, *_ in parts}
    return [{"key": key, "label": labels[key], "on": key in on, "fixed": False} for key in order]


def uses_who(parts: set[str]) -> bool:
    """Spec 065, F4: the choice "wie" is on the page while one of its parts is on."""
    return any(key in parts for key in USES_WHO)


def page_parts(parts: set[str], order: list[str] = KEYS) -> list[str]:
    """Spec 065, F3 and spec 082, F4: the parts that are on, in the user's order."""
    return [key for key in order if key in parts]


def _sentence(parts: set[str], choices: list, order: list[str]) -> str:
    shorts = {key: short for key, _, short, _ in choices}
    text = ", ".join(shorts[key] for key in order if key in parts and key in shorts)
    return text[:1].upper() + text[1:]


def summary(parts: set[str], order: list[str] = KEYS) -> str:
    """Spec 065, F1 and spec 082, F7: the one-line summary of the closed section Evaluaties."""
    text = _sentence(parts, PARTS, order) or "Niets op Evaluaties"
    return text + (" · " + SWARM[2] if SWARM[0] in parts else "")


def overview_summary(parts: set[str], order: list[str] = OVERVIEW_KEYS) -> str:
    """Spec 066, F1 and spec 082, F7: the one-line summary of the closed section Overzicht."""
    return _sentence(parts, OVERVIEW_PARTS, order) or "Niets op Overzicht"
