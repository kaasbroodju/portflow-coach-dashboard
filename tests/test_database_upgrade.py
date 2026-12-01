"""Updating from an older release, also skipping versions (docs/architectuur.md, database changes).

Every file in tests/old_databases is the database of a released version, made with
tests/make_old_database.py (Open-ICT guilds and the demo set, invented names). Each one is opened
with the current code, twice, as a start after an update does. Afterwards it must have every
table, column, index and trigger of a new database, the pages must open and a fetch round must work.
"""

import sqlite3
import tempfile
import unittest
from pathlib import Path

from dashboard import create_app, db, guilds
from dashboard.portflow_fetch import Fetcher

OLD_DATABASES = sorted((Path(__file__).parent / "old_databases").glob("*.sql"))
PAGES = ("/", "/evaluaties?wie=iedereen", "/studenten", "/gildes", "/gildemeesters", "/coaches", "/projecten",
         "/semesters", "/kolommen", "/keuzelijsten", "/instellingen")


def structure(path: str) -> dict[str, set[str]]:
    """Per table its columns, plus the names of the indexes and triggers."""
    conn = sqlite3.connect(path)
    try:
        tables = [r[0] for r in conn.execute("SELECT name FROM sqlite_master WHERE type = 'table' "
                                             "AND name NOT LIKE 'sqlite_%'")]
        result = {table: {r[1] for r in conn.execute(f'PRAGMA table_info("{table}")')} for table in tables}
        for kind in ("index", "trigger"):
            result[f"({kind})"] = {r[0] for r in conn.execute(
                "SELECT name FROM sqlite_master WHERE type = ? AND name NOT LIKE 'sqlite_%'", (kind,))}
        return result
    finally:
        conn.close()


class FakeConnection:
    token = "token"

    def mark_unauthorized(self):
        raise AssertionError("401")


class FakeApi:
    """A Portflow with one goal and nothing changing (spec 047)."""

    def __init__(self):
        self.calls = []

    def goals(self, token, portfolio_id, **retry):
        self.calls.append("goals")
        return 200, [{"id": 1, "name": "Overzicht creëren"}]

    def feedback_items(self, token, portfolio_id, goal_id, **retry):
        return 200, []

    def portfolio_requests(self, token, portfolio_id, **retry):
        return 200, []

    def reviews(self, token, portfolio_id, **retry):
        self.calls.append("reviews")
        return 200, []

    def request_results(self, token, portfolio_id, request_id):
        return 404, None

    def received_invitations(self, token, own, **retry):
        return 200, []

    def shared_with_me(self, token):
        return 200, []


class TestUpgrade(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.new = str(Path(self.tmp.name) / "new.sqlite3")
        db.init_db(self.new)

    def tearDown(self):
        self.tmp.cleanup()

    def upgraded(self, dump: Path) -> str:
        path = str(Path(self.tmp.name) / f"{dump.stem}.sqlite3")
        conn = sqlite3.connect(path)
        try:
            conn.executescript(dump.read_text(encoding="utf-8"))
        finally:
            conn.close()
        db.init_db(path)
        db.init_db(path)   # the next start: nothing is done twice and nothing fails
        return path

    def test_there_are_old_databases(self):
        self.assertGreaterEqual(len(OLD_DATABASES), 1, "tests/old_databases is leeg")

    def test_everything_of_a_new_database_is_there(self):
        expected = structure(self.new)
        for dump in OLD_DATABASES:
            with self.subTest(version=dump.stem):
                found = structure(self.upgraded(dump))
                for name, parts in expected.items():
                    self.assertIn(name, found, f"{dump.stem}: tabel {name} ontbreekt")
                    self.assertEqual(parts - found[name], set(), f"{dump.stem}: ontbreekt in {name}")

    def test_open_ict_guilds_get_their_lef_colour(self):   # spec 048, F2
        for dump in OLD_DATABASES:
            with self.subTest(version=dump.stem):
                conn = sqlite3.connect(self.upgraded(dump))
                try:
                    colors = dict(conn.execute("SELECT code, color FROM guilds WHERE is_demo = 0"))
                finally:
                    conn.close()
                self.assertEqual(colors, guilds.preset_colors())

    def test_invulling_gets_duaal(self):   # spec 049, F2
        for dump in OLD_DATABASES:
            with self.subTest(version=dump.stem):
                conn = sqlite3.connect(self.upgraded(dump))
                try:
                    codes = [r[0] for r in conn.execute(
                        "SELECT i.code FROM choice_items i JOIN choice_lists l ON l.id = i.list_id "
                        "WHERE l.kind = 'track' ORDER BY i.position, i.id")]
                finally:
                    conn.close()
                self.assertEqual(codes.count("Duaal"), 1)
                self.assertEqual(codes[-1], "Duaal")

    def test_pages_open(self):
        for dump in OLD_DATABASES:
            client = create_app(self.upgraded(dump)).test_client()
            for page in PAGES:
                with self.subTest(version=dump.stem, page=page):
                    self.assertEqual(client.get(page).status_code, 200)

    def test_fetch_round_works(self):   # spec 005, spec 047
        for dump in OLD_DATABASES:
            with self.subTest(version=dump.stem):
                path = self.upgraded(dump)
                conn = sqlite3.connect(path)
                with conn:
                    student = conn.execute("INSERT INTO students (name, portflow_user_id) VALUES "
                                           "('Test Student', 999001) RETURNING id").fetchone()[0]
                    conn.execute("INSERT INTO student_portfolios (student_id, portfolio_id) VALUES (?, 777)", (student,))
                conn.close()
                api = FakeApi()
                fetcher = Fetcher(path, FakeConnection(), api=api, spawn=lambda work: work())
                fetcher.start()
                self.assertEqual(api.calls, ["reviews", "goals"])   # the first round after the update: in full
                api.calls.clear()
                fetcher.start()
                self.assertEqual(api.calls, ["reviews"])            # then only the check
                self.assertEqual(fetcher.status()["failed"], [])


if __name__ == "__main__":
    unittest.main()
