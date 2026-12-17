"""Tests for spec 068: the compact and the detailed progress table on Overzicht and Evaluaties, and
for spec 082: one list of columns (on/off and order) for both. All names are invented."""

import re
import sqlite3
import tempfile
import unittest
from pathlib import Path

from dashboard import create_app, db, evaluations_layout, reset, table_columns

USER = "Marieke Ploeg"


class Case(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.db_path = str(Path(self.tmp.name) / "test.sqlite3")
        self.app = create_app(self.db_path)
        db.set_setting(self.db_path, "portflow_user_name", USER)
        self.conn = sqlite3.connect(self.db_path)
        self.conn.row_factory = sqlite3.Row
        with self.conn:
            self.conn.execute("INSERT INTO staff (id, name, is_coach) VALUES (9, ?, 1)", (USER,))
            self.conn.executemany("INSERT INTO squads (id, number, name, full_name) VALUES (?, ?, ?, ?)",
                                  [(1, "02", "Condor", "02 Condor"), (2, "19", "Cuimed", "19 Cuimed")])
            self.conn.executemany("INSERT INTO students (id, name, semester, squad_id, coach_id, portflow_user_id) "
                                  "VALUES (?, ?, ?, ?, ?, ?)",
                                  [(1, "Lotte Bakker", 3, 1, 9, 11), (2, "Daan Vos", 4, 2, None, 12)])
            self.conn.execute("INSERT INTO custom_columns (id, code, name, type) VALUES (5, 'XQ', 'Verzonnen kolom', 'percentage')")
            self.conn.execute("INSERT INTO custom_values (student_id, column_id, value) VALUES (1, 5, '70')")
        self.client = self.app.test_client()

    def tearDown(self):
        self.conn.close()
        self.tmp.cleanup()

    def get(self, path):
        return self.client.get(path).get_data(as_text=True)

    def overview_blocks(self, *keys):
        self.client.post("/instellingen/overzicht", data={"blok": list(keys)})

    def evaluation_parts(self, *keys):
        self.client.post("/instellingen/evaluaties", data={"onderdeel": list(keys)})

    def save_columns(self, on, order=None, move=None, section="overzicht"):
        order = order or [c["key"] for c in table_columns.columns(self.conn)]
        data = {"kolom": on, "volgorde": order, "sectie": section}
        if move:
            data["verplaats"] = move
        return self.client.post("/instellingen/kolommen", data=data)

    @staticmethod
    def compact_headers(html):
        """The headers of the compact table, with the ten skills as one 'levels'."""
        table = html[html.index('class="student-table compact-table"'):]
        head = table[:table.index("</thead>")]
        cells = re.findall(r'<th scope="col"[^>]*>([^<]*)</th>', head)
        result = []
        for cell in cells:
            if cell in ("OC", "KO", "JKO", "KPM", "PL", "BD", "SW", "FO", "PH", "RE"):
                if "levels" not in result:
                    result.append("levels")
            else:
                result.append(cell)
        return result

    @staticmethod
    def detailed_headers(html):
        table = html[html.index('id="students"'):]
        head = table[:table.index("</thead>")]
        keys = re.findall(r'data-sort="([^"]+)"', head)
        result = []
        for key in keys:
            if key in ("OC", "KO", "JKO", "KPM", "PL", "BD", "SW", "FO", "PH", "RE"):
                key = "levels"
            if key not in result:
                result.append(key)
        return result


class TestChoosingTables(Case):
    def test_defaults(self):   # F1, F2
        self.assertEqual(evaluations_layout.overview_shown(self.conn), {"table", "week_chart"})
        html = self.get("/?wie=iedereen")
        self.assertIn('id="student-table"', html)
        self.assertNotIn('id="compact-title"', html)
        self.assertNotIn("progress_detailed", evaluations_layout.shown(self.conn))

    def test_old_choices_keep_their_meaning(self):   # F1, F2: "table" is the detailed table, "progress" the compact one
        db.set_setting(self.db_path, evaluations_layout.S_OVERVIEW, '["table"]')
        db.set_setting(self.db_path, evaluations_layout.S_SHOWN, '["progress"]')
        self.assertEqual(evaluations_layout.overview_shown(self.conn), {"table"})
        html = self.get("/evaluaties?wie=iedereen")
        self.assertIn("compact-table", html)
        self.assertNotIn('id="student-table"', html)

    def test_labels_in_settings(self):   # F1, F2
        html = self.get("/instellingen")
        self.assertEqual(html.count("> Voortgang (compacte tabel met voortgang per student)</label>"), 2)
        self.assertEqual(html.count("> Voortgang (gedetailleerde tabel met voortgang per student, filters en groepering)</label>"), 2)
        self.assertNotIn("Tabel met behaalde niveaus", html)

    def test_overview_compact_only(self):   # F4, F5
        self.overview_blocks("compact")
        html = self.get("/?f=1&wie=iedereen&project=1")
        self.assertIn('id="compact-title"', html)
        self.assertNotIn('id="student-table"', html)
        self.assertIn('id="table-filters"', html)                    # the filters at the top
        self.assertIn("Lotte Bakker", html)
        self.assertNotIn("Daan Vos", html)                           # the filters apply to the compact table
        self.assertIn("1 student</p>", html)

    def test_overview_both(self):   # F3, F5 acceptance
        self.overview_blocks("compact", "table", "week_chart")
        html = self.get("/?f=1&wie=iedereen&project=2")
        self.assertLess(html.index('id="table-filters"'), html.index('id="compact-title"'))
        self.assertLess(html.index('id="compact-title"'), html.index('id="student-table"'))
        self.assertEqual(html.count('id="table-filters"'), 1)
        self.assertEqual(html.count('id="table-search"'), 1)         # searching stays with the detailed table
        self.assertGreater(html.index('id="table-search"'), html.index('id="student-table"'))
        self.assertNotIn("Lotte Bakker", html)                       # both tables follow the filter
        self.assertEqual(html.count('data-student-id="2"'), 2)

    def test_evaluations_detailed_uses_who(self):   # F6 acceptance
        self.evaluation_parts("progress_detailed")
        html = self.get("/evaluaties?wie=coach")
        self.assertIn('id="student-table"', html)
        self.assertIn("Lotte Bakker", html)
        self.assertNotIn("Daan Vos", html)
        self.assertEqual(html.count('name="wie"'), 1)                # only the choice at the top
        self.assertIn('name="groep"', html)
        # The table's own filters are remembered on Evaluaties, apart from Overzicht.
        self.get("/evaluaties?f=1&groep=semester")
        self.assertIn('value="semester" selected', self.get("/evaluaties"))
        self.assertNotIn('value="semester" selected', self.get("/"))
        # Choosing "wie" at the top keeps the table's own filters.
        html = self.get("/evaluaties?wie=iedereen")
        self.assertIn('value="semester" selected', html)
        self.assertIn("Daan Vos", html)

    def test_evaluations_order(self):   # F2
        self.evaluation_parts("week_chart", "progress_detailed", "progress")
        html = self.get("/evaluaties?wie=iedereen")
        self.assertLess(html.index("compact-table"), html.index('id="student-table"'))
        self.assertLess(html.index('id="student-table"'), html.index('id="week-chart-title"'))

    def test_summaries(self):   # F15
        self.assertEqual(evaluations_layout.overview_summary({"compact", "table"}), "Compacte tabel, gedetailleerde tabel")
        self.assertEqual(evaluations_layout.summary({"progress_detailed"}), "Gedetailleerde tabel")


class TestColumns(Case):
    DEFAULT = ["levels", "custom:5", "squad", "semester"]   # spec 082, F13: no guilds or roles filled here

    def test_defaults(self):   # spec 082, F13
        self.assertEqual([c["key"] for c in table_columns.shown(self.conn)], self.DEFAULT)
        order = [c["key"] for c in table_columns.columns(self.conn)]
        self.assertEqual(order, ["levels", "custom:5", "guild", "squad", "semester", "role", "coach", "coach_full",
                                 "guild_master", "guild_master_full", "track", "tribe"])
        self.evaluation_parts("progress")
        self.assertEqual(self.compact_headers(self.get("/evaluaties?wie=iedereen")), ["Student", "levels", "XQ", "Project", "Sem"])

    def test_on_off_and_move(self):   # spec 068, F8; spec 082, F9
        response = self.save_columns(["squad", "track", "custom:5"])
        self.assertIn("kolommen=overzicht", response.headers["Location"])
        self.assertIn("#kolommen-overzicht", response.headers["Location"])
        self.save_columns(["squad", "track", "custom:5"], move="levels:1")   # one place back, behind XQ
        self.save_columns(["squad", "track", "custom:5"], move="levels:1")   # and behind Gilde (off)
        self.overview_blocks("compact", "table")
        html = self.get("/?wie=iedereen")
        self.assertEqual(self.compact_headers(html), ["Student", "XQ", "levels", "Project", "Invulling"])
        self.assertEqual(self.detailed_headers(html), ["name", "custom-5", "levels", "squad", "track"])
        compact = html[html.index("compact-table"):]
        compact = compact[:compact.index("</table>")]
        self.assertIn("70%", compact)                                 # custom column, read only in the compact table
        self.assertNotIn("<form", compact)

    def test_levels_always_on(self):   # spec 068, F9
        self.save_columns([])
        self.assertEqual([c["key"] for c in table_columns.shown(self.conn)], ["levels"])

    def test_one_setting_for_both_tables(self):   # spec 082, F8: the same columns everywhere
        self.save_columns(["coach"], section="evaluaties")
        self.overview_blocks("compact", "table")
        self.evaluation_parts("progress", "progress_detailed")
        for path in ("/?wie=iedereen", "/evaluaties?wie=iedereen"):
            html = self.get(path)
            self.assertEqual(self.compact_headers(html), ["Student", "levels", "Coach"])
            self.assertEqual(self.detailed_headers(html), ["name", "levels", "coach"])
        self.assertEqual(self.compact_headers(self.get("/studenten/1")), ["Student", "levels", "Coach"])   # spec 068, F14

    def test_project_semester_role_in_the_detailed_table(self):   # spec 082, F11
        self.save_columns(["squad", "semester", "role"])
        html = self.get("/?wie=iedereen")
        self.assertEqual(self.detailed_headers(html), ["name", "levels", "squad", "semester", "role"])
        self.assertIn('title="Semester"><button type="button">Sem</button>', html)
        self.assertIn('data-sort-semester="3"', html)
        row = html[html.index('data-student-id="1"'):]
        row = row[:row.index("</tr>")]
        self.assertEqual(len(re.findall(r'<td class="col-extra">', row)), 3)
        self.assertIn('<td class="col-extra">–</td>', row)            # no role in the project
        self.assertIn('name="kolom" value="role"', html)              # spec 082, F14: in the button Kolommen too

    def test_detailed_order(self):   # spec 068, F8
        self.save_columns(["custom:5", "coach", "guild"], move="coach:-1")
        self.save_columns(["custom:5", "coach", "guild"], move="coach:-1")
        headers = self.detailed_headers(self.get("/?wie=iedereen"))
        self.assertEqual(headers, ["name", "levels", "custom-5", "guild", "coach"])
        # The group header spans every column: student, ten skills, three columns, pencil and eye.
        html = self.get("/?f=1&wie=iedereen&groep=squad")
        self.assertIn('colspan="16"', html)

    def test_button_keeps_the_order(self):   # spec 068, F12; spec 082, F14
        self.save_columns(["custom:5", "coach"], move="coach:-1")
        before = [c["key"] for c in table_columns.columns(self.conn)]
        self.client.post("/studenten/kolommen", data={"kolom": ["coach", "track"], "next": "/"})
        self.assertEqual([c["key"] for c in table_columns.columns(self.conn)], before)
        self.assertEqual([c["key"] for c in table_columns.shown(self.conn)], ["levels", "coach", "track"])
        self.assertIn("Volgorde aanpassen", self.get("/?wie=iedereen"))

    def test_new_custom_column_comes_last_and_on(self):   # spec 082, F15
        self.save_columns(["custom:5"], move="custom:5:1")
        with self.conn:
            self.conn.execute("INSERT INTO custom_columns (id, code, name, type) VALUES (6, 'ZY', 'Nieuwe kolom', 'text')")
        last = table_columns.columns(self.conn)[-1]
        self.assertEqual((last["key"], last["on"]), ("custom:6", True))

    def test_one_list_in_both_sections(self):   # spec 082, F9
        html = self.get("/instellingen")
        for section in ("overzicht", "evaluaties"):
            self.assertIn(f'id="kolommen-{section}"', html)
        self.assertEqual(html.count("Kolommen van de voortgangstabellen"), 2)
        self.assertNotIn("Kolommen van de compacte tabel", html)
        self.assertIn("Behaalde niveaus (OC … RE)", html)
        self.assertIn("(altijd aan)", html)

    def test_self_assessment_row_lines_up(self):   # spec 068, F14
        self.save_columns(["squad", "coach"], order=["squad", "levels"])   # Project before the levels
        html = self.get("/studenten/1")
        row = html[html.index('class="assessment-row"'):]
        row = row[:row.index("</tr>")]
        self.assertEqual(re.findall(r'<td colspan="(\d+)"', row), ["1", "10", "1"])

    def test_reset(self):   # spec 082, F16
        self.save_columns(["coach"], move="coach:-1")
        self.assertNotIn(table_columns.S_ORDER, reset.KEPT_SETTINGS)
        reset.reset_all(self.app)
        self.conn.close()
        self.conn = sqlite3.connect(self.db_path)
        self.conn.row_factory = sqlite3.Row
        self.assertEqual([c["key"] for c in table_columns.columns(self.conn)][:3], ["levels", "guild", "squad"])
        self.assertEqual([c["key"] for c in table_columns.shown(self.conn)], ["levels"])   # nothing filled after the reset


class TestMerge(Case):
    """Spec 082, F12: the old setting of the compact table is taken in once, at the start."""

    def test_on_off_from_the_compact_table_and_after_guild(self):   # F12 acceptance
        db.set_setting(self.db_path, "compact_table_columns",
                       '{"on": ["levels", "squad", "coach"], "order": ["coach", "levels", "squad"]}')
        db.set_setting(self.db_path, "overview_visible_columns", '{"coach": false, "track": true}')
        db.set_setting(self.db_path, table_columns.S_ORDER,
                       '["levels", "track", "guild", "custom:5", "coach", "coach_full", "guild_master", "guild_master_full", "tribe"]')
        db.init_db(self.db_path)   # what happens at the start
        self.assertIsNone(db.get_setting(self.db_path, "compact_table_columns"))
        self.assertEqual([c["key"] for c in table_columns.columns(self.conn)][:6],
                         ["levels", "track", "guild", "squad", "semester", "role"])
        self.assertEqual([c["key"] for c in table_columns.shown(self.conn)], ["levels", "track", "squad", "custom:5"])
        db.init_db(self.db_path)   # a second start changes nothing
        self.assertEqual([c["key"] for c in table_columns.shown(self.conn)], ["levels", "track", "squad", "custom:5"])

    def test_without_a_saved_order(self):
        db.set_setting(self.db_path, "compact_table_columns", '{"on": ["levels", "role"], "order": ["levels", "role"]}')
        db.init_db(self.db_path)
        self.assertEqual([c["key"] for c in table_columns.shown(self.conn)], ["levels", "custom:5", "role"])


if __name__ == "__main__":
    unittest.main()
