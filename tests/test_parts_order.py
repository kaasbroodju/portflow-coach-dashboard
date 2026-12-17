"""Tests for spec 082, F1-F7 and F16: choosing the order of the parts of Overzicht and Evaluaties.
All names are invented."""

import re
import sqlite3
import tempfile
import unittest
from pathlib import Path

from dashboard import create_app, db, evaluations_layout, reset

USER = "Marieke Ploeg"


class Case(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.db_path = str(Path(self.tmp.name) / "test.sqlite3")
        self.app = create_app(self.db_path)
        db.set_setting(self.db_path, "portflow_user_name", USER)
        self.conn = sqlite3.connect(self.db_path)
        with self.conn:
            self.conn.execute("INSERT INTO students (id, name, semester, portflow_user_id) VALUES (1, 'Lotte Bakker', 3, 11)")
        self.client = self.app.test_client()

    def tearDown(self):
        self.conn.close()
        self.tmp.cleanup()

    def get(self, path):
        return self.client.get(path).get_data(as_text=True)

    def post(self, path, field, on, order, move=None):
        data = {field: on, "volgorde": order, "lijst": "onderdelen-" + path.rsplit("/", 1)[1]}
        if move:
            data["verplaats"] = move
        return self.client.post(path, data=data)

    @staticmethod
    def titles(html):
        return re.findall(r'<h2 id="(?:compact|progress|week-chart|workload|to-review|colleague)-title">([^<]+?)(?: <span|</h2>)', html)


class TestDefaults(Case):
    def test_order_of_before(self):   # F3
        self.assertEqual(evaluations_layout.order(self.conn), evaluations_layout.KEYS)
        self.assertEqual(evaluations_layout.overview_order(self.conn), evaluations_layout.OVERVIEW_KEYS)

    def test_filters_stay_in_the_table(self):   # F6: the detailed table first, the compact one off
        html = self.get("/?wie=iedereen")
        self.assertNotIn("overview-filters", html)
        self.assertLess(html.index('id="table-filters"'), html.index('id="week-chart-title"'))


class TestEvaluations(Case):
    def test_arrow_moves_and_keeps_the_ticks(self):   # F2, F4 acceptance
        order = evaluations_layout.order(self.conn)
        response = self.post("/instellingen/evaluaties", "onderdeel", ["week_chart", "workload", "to_review"], order,
                             move="workload:-1")
        self.assertIn("evaluaties=ok", response.headers["Location"])
        self.assertTrue(response.headers["Location"].endswith("#onderdelen-evaluaties"))
        self.assertEqual(self.titles(self.get("/evaluaties")), ["Mijn werkvoorraad", "Evaluaties per week", "Te beoordelen door mij"])
        self.assertEqual(evaluations_layout.shown(self.conn), {"week_chart", "workload", "to_review"})

    def test_save_keeps_the_order(self):   # F2
        self.post("/instellingen/evaluaties", "onderdeel", ["to_review", "progress"],
                  ["to_review", "colleague", "progress"])
        self.assertEqual(evaluations_layout.order(self.conn)[:3], ["to_review", "colleague", "progress"])
        self.assertEqual(self.titles(self.get("/evaluaties")), ["Te beoordelen door mij", "Voortgang"])
        # A form without an order (as before spec 082) leaves the order alone.
        self.client.post("/instellingen/evaluaties", data={"onderdeel": ["progress", "to_review"]})
        self.assertEqual(self.titles(self.get("/evaluaties")), ["Te beoordelen door mij", "Voortgang"])

    def test_who_stays_at_the_top(self):   # F5
        self.post("/instellingen/evaluaties", "onderdeel", ["workload", "week_chart"],
                  ["workload", "week_chart"])
        html = self.get("/evaluaties")
        self.assertLess(html.index('name="wie"'), html.index('id="workload-title"'))

    def test_settings_list_and_summary(self):   # F2, F7
        self.post("/instellingen/evaluaties", "onderdeel", ["week_chart", "to_review", "swarm"], ["to_review", "week_chart"])
        html = self.get("/instellingen?evaluaties=ok")
        section = html[html.index('id="onderdelen-evaluaties"'):]
        section = section[:section.index("</form>")]
        self.assertEqual(re.findall(r'name="volgorde" value="([^"]+)"', section)[:2], ["to_review", "week_chart"])
        self.assertEqual(section.count('name="verplaats"'), 12)       # two arrows for each of the six parts
        self.assertIn('value="swarm" checked', section)               # the beeswarm stays a tick of its own
        self.assertIn("Te beoordelen door mij, evaluaties per week · beeswarm op Overzicht", html)


class TestOverview(Case):
    def test_chart_above_the_table_puts_the_filters_on_top(self):   # F1, F4, F6 acceptance
        self.post("/instellingen/overzicht", "blok", ["table", "week_chart"], ["week_chart", "compact", "table", "swarm"])
        html = self.get("/?wie=iedereen")
        self.assertIn("overview-filters", html)
        self.assertLess(html.index('id="table-filters"'), html.index('id="week-chart-title"'))
        self.assertLess(html.index('id="week-chart-title"'), html.index('id="student-table"'))
        self.assertEqual(html.count('id="table-filters"'), 1)
        self.assertGreater(html.index('id="table-search"'), html.index('id="student-table"'))   # searching stays with the table

    def test_arrow_and_summary(self):   # F1, F7
        response = self.post("/instellingen/overzicht", "blok", ["table", "swarm", "week_chart"],
                             evaluations_layout.overview_order(self.conn), move="week_chart:-1")
        self.assertTrue(response.headers["Location"].endswith("#onderdelen-overzicht"))
        self.assertEqual(evaluations_layout.overview_order(self.conn), ["compact", "table", "week_chart", "swarm"])
        html = self.get("/instellingen")
        self.assertIn("Gedetailleerde tabel, evaluaties per week, evaluaties per dag", html)
        page = self.get("/?wie=iedereen")
        self.assertLess(page.index('id="week-chart-title"'), page.index('id="swarm-title"'))

    def test_save_without_arrow_goes_to_the_section(self):
        response = self.post("/instellingen/overzicht", "blok", ["table"], evaluations_layout.overview_order(self.conn))
        self.assertTrue(response.headers["Location"].endswith("#overzicht"))


class TestReset(Case):
    def test_reset_brings_back_the_order(self):   # F16
        self.post("/instellingen/overzicht", "blok", ["table"], ["swarm", "table"])
        self.post("/instellingen/evaluaties", "onderdeel", ["workload"], ["workload"])
        self.assertNotIn(evaluations_layout.S_ORDER, reset.KEPT_SETTINGS)
        self.assertNotIn(evaluations_layout.S_OVERVIEW_ORDER, reset.KEPT_SETTINGS)
        reset.reset_all(self.app)
        self.conn.close()
        self.conn = sqlite3.connect(self.db_path)
        self.assertEqual(evaluations_layout.order(self.conn), evaluations_layout.KEYS)
        self.assertEqual(evaluations_layout.overview_order(self.conn), evaluations_layout.OVERVIEW_KEYS)


if __name__ == "__main__":
    unittest.main()
