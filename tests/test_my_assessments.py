"""Tests for spec 084: Mijn beoordelingen. All names are invented."""

import json
import sqlite3
import tempfile
import unittest
from datetime import date
from pathlib import Path

from dashboard import create_app, db, my_assessments
from dashboard.portflow_fetch import denied_by
from dashboard.skills import SKILLS

USER = "Marieke Ploeg"
PERIOD = (date(2026, 9, 1), date(2027, 1, 31))


class Case(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.db_path = str(Path(self.tmp.name) / "test.sqlite3")
        self.app = create_app(self.db_path)
        db.set_setting(self.db_path, "portflow_user_name", USER)
        self.conn = db.connect(self.db_path)
        with self.conn:
            self.conn.execute("INSERT INTO students (id, name, portflow_user_id) VALUES (1, 'Lotte Bakker', 11)")

    def tearDown(self):
        self.conn.close()
        self.tmp.cleanup()

    def row(self, request_id, skill, kind, level, day="2026-10-05", assessor=USER, status="scored"):
        with self.conn:
            self.conn.execute(
                "INSERT INTO evaluations (student_id, skill, kind, level, date, assessor, review_request_id, "
                "review_request_status) VALUES (1, ?, ?, ?, ?, ?, ?, ?)",
                (skill, kind, level, day, None if kind == "self" else assessor, request_id, status))

    def received(self, request_id, status, portflow_id=11):
        with self.conn:
            self.conn.execute("INSERT INTO received_requests (review_request_id, status, student_portflow_id, "
                              "created_at) VALUES (?, ?, ?, '2026-10-01T10:00:00Z')", (request_id, status, portflow_id))

    def denied(self, request_id, skills, mine=1):
        with self.conn:
            self.conn.execute("INSERT INTO denied_requests (review_request_id, student_id, portfolio_id, denied_count, "
                              "mine, created_at, skills) VALUES (?, 1, 5, 1, ?, '2026-10-02', ?)",
                              (request_id, mine, json.dumps(skills)))

    def units(self, period=PERIOD):
        items, unknown = my_assessments.units(self.conn, USER, period)
        return sorted((i["skill"], i["asked"], i["outcome"]) for i in items), unknown


class TestUnits(Case):
    def test_asked_and_given(self):   # F1 acceptance, F3: level 0 counts, no level is left out
        self.row(1, "PL", "self", "1")
        self.row(1, "FO", "self", "2")
        self.row(1, "RE", "self", None)
        self.row(1, "PL", "assessed", "1")
        self.row(1, "FO", "assessed", "0")
        self.row(1, "RE", "assessed", None)
        self.assertEqual(self.units()[0], [("FO", "2", "0"), ("PL", "1", "1")])

    def test_only_my_own_assessment(self):   # F4
        self.row(1, "PL", "self", "1")
        self.row(1, "PL", "assessed", "2", assessor="Ander Persoon")
        self.assertEqual(self.units()[0], [])
        self.received(1, "submitted")   # asked of me, submitted without a level of my own
        self.assertEqual(self.units(), ([], 0))

    def test_open_and_unknown(self):
        self.row(1, "PL", "self", "1", status="in_progress")
        self.received(1, "in_progress")
        self.received(2, "submitted", portflow_id=99)
        self.assertEqual(self.units(), ([], 1))

    def test_denied(self):
        self.row(1, "PL", "self", "2", status="denied")
        self.denied(1, ["PL", "FO"])
        self.denied(2, ["BD"], mine=0)
        self.assertEqual(self.units()[0], [("FO", None, "denied"), ("PL", "2", "denied")])

    def test_period(self):   # F5 acceptance
        self.row(1, "PL", "assessed", "1", day="2026-03-01")
        self.assertEqual(self.units()[0], [])
        self.assertEqual(self.units(None)[0], [("PL", None, "1")])

    def test_self_assessment_never_counts(self):
        for skill in SKILLS:
            self.row(1, skill, "self", "2")
            self.row(1, skill, "assessed", "2")
        self.received(1, "submitted")
        self.assertEqual(self.units(None), ([], 0))


class TestStatisticsAndTree(unittest.TestCase):
    ITEMS = [{"skill": "PL", "asked": "2", "outcome": "1"}, {"skill": "PL", "asked": "1", "outcome": "1"},
             {"skill": "OC", "asked": "1", "outcome": "1"}, {"skill": "OC", "asked": None, "outcome": "denied"}]

    def test_statistics(self):   # F10 acceptance
        stats = my_assessments.statistics(self.ITEMS)
        self.assertEqual({k: stats["all"][k] for k in ("total", "given", "denied", "same", "lower", "higher")},
                         {"total": 4, "given": 3, "denied": 1, "same": 2, "lower": 1, "higher": 0})
        self.assertEqual([r["skill"] for r in stats["skills"]], ["OC", "PL"])

    def test_outcomes_are_shared_per_skill(self):   # F1: flows of different asked levels join
        chart = my_assessments.sankey([{"skill": "PL", "asked": "2", "outcome": "1"},
                                       {"skill": "PL", "asked": "1", "outcome": "1"},
                                       {"skill": "OC", "asked": "1", "outcome": "1"}])
        given = [n for n in chart["nodes"] if n["label"] == "gegeven 1"]
        self.assertEqual([(n["tip"], n["count"]) for n in given], [("OC · gegeven 1: 1", 1), ("PL · gegeven 1: 2", 2)])
        self.assertIn("PL · gevraagd 2 · gegeven 1: 1", [l["tip"] for l in chart["links"]])

    def test_blocks(self):
        chart = my_assessments.sankey(self.ITEMS)
        self.assertEqual(chart["root"]["count"], 4)
        self.assertTrue(all(0 <= n["y"] <= chart["height"] for n in chart["nodes"]))
        self.assertIsNone(my_assessments.sankey([]))


class TestPage(Case):
    def test_empty_then_filled_and_the_choice_is_kept(self):
        client = self.app.test_client()
        self.assertIn("Nog niets te tonen", client.get("/mijn-beoordelingen").get_data(as_text=True))
        self.row(1, "PL", "assessed", "1", day="2020-03-01")
        html = client.get("/mijn-beoordelingen?periode=alles").get_data(as_text=True)
        self.assertIn('class="sankey"', html)
        self.assertIn('class="sankey"', client.get("/mijn-beoordelingen").get_data(as_text=True))


class TestDeniedBy(unittest.TestCase):
    def test_only_my_own_denial(self):
        results = {"reviewers": [{"reviewer": {"name": "Ander Persoon"}, "status": "denied"},
                                 {"reviewer": {"name": "marieke  ploeg"}, "status": "submitted"}]}
        self.assertFalse(denied_by(results, USER))
        results["reviewers"][1]["status"] = "denied"
        self.assertTrue(denied_by(results, USER))


if __name__ == "__main__":
    unittest.main()
