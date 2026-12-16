"""Tests for sets of skills (spec 076). Invented students; no real Portflow calls."""

import sqlite3
import tempfile
import unittest
from datetime import date
from pathlib import Path

from dashboard import create_app, db, progress, skill_sets
from dashboard.portflow_fetch import collection_templates, missing_self_rows


class SetsTestCase(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.db_path = Path(self.tmp.name) / "data" / "test.sqlite3"
        self.app = create_app(self.db_path)
        self.client = self.app.test_client()
        self.conn = db.connect(str(self.db_path))

    def tearDown(self):
        self.conn.close()
        self.tmp.cleanup()

    def add_student(self, name="Fenna de Wit", semester=8):
        with self.conn:
            cur = self.conn.execute(
                "INSERT INTO students (name, semester, has_access) VALUES (?, ?, 1)", (name, semester))
        return cur.lastrowid

    def sets(self):
        return {s.name: s for s in skill_sets.load_sets(self.conn)}

    def add_evaluation(self, student_id, goal_name, level, day, assessor="Examinator A", request_id=1, kind="assessed"):
        with self.conn:
            self.conn.execute(
                "INSERT INTO evaluations (student_id, skill, kind, level, date, assessor, review_request_id, goal_name) "
                "VALUES (?, '', ?, ?, ?, ?, ?, ?)", (student_id, kind, level, day, assessor, request_id, goal_name))


class SuppliedSetsTest(SetsTestCase):
    def test_new_dashboard_has_the_supplied_sets_with_open_ict_as_default(self):
        sets = skill_sets.load_sets(self.conn)
        self.assertEqual([s.name for s in sets],
                         ["Open-ICT", "HU Duaal", "Master HCAI", "Software Development", "Afstuderen Open-ICT"])
        self.assertTrue(sets[0].is_default)
        self.assertEqual(sum(s.is_default for s in sets), 1)
        self.assertEqual(sets[0].codes, ["OC", "KO", "JKO", "KPM", "PL", "BD", "SW", "FO", "PH", "RE"])
        self.assertTrue(sets[0].program)
        self.assertFalse(sets[1].program)

    def test_graduation_set_has_five_vermogens_four_levels_and_places_per_moment(self):
        s = self.sets()["Afstuderen Open-ICT"]
        self.assertEqual(s.codes, ["LU1", "LU2", "LU3", "LU4", "LU5"])
        self.assertEqual([abbr for _, abbr in s.levels], ["G", "IO", "NON", "ON", "BN"])   # F12: NON
        self.assertTrue(s.per_moment)
        self.assertTrue(s.has_template("Afstuderen 25-26"))
        self.assertEqual(s.match("LU4 - (Zelf)lerend vermogen"), "LU4")
        self.assertIsNone(s.match("Plannen"))

    def test_lef_names_are_recognised_as_before(self):
        s = self.sets()["Open-ICT"]
        self.assertEqual(s.match("Boodschap delen (HCAI) - semester 1"), "BD")
        self.assertIsNone(s.match("LU1 - Onderzoekend vermogen"))

    def test_supplied_sets_come_back_by_name(self):
        hu = self.sets()["HU Duaal"]
        self.assertTrue(skill_sets.delete_set(self.conn, hu.id))
        self.assertEqual(skill_sets.add_missing_supplied(self.conn), 1)
        self.assertIn("HU Duaal", self.sets())
        self.assertEqual(skill_sets.add_missing_supplied(self.conn), 0)

    def test_default_set_cannot_be_deleted_and_can_be_changed(self):
        sets = self.sets()
        self.assertFalse(skill_sets.delete_set(self.conn, sets["Open-ICT"].id))
        skill_sets.make_default(self.conn, sets["HU Duaal"].id)
        self.assertTrue(self.sets()["HU Duaal"].is_default)
        self.assertFalse(self.sets()["Open-ICT"].is_default)


class StudentSetTest(SetsTestCase):
    def test_manual_then_newest_template_then_default(self):
        sid = self.add_student()
        sets = self.sets()
        self.assertEqual(skill_sets.student_sets(self.conn)[sid][:2], (sets["Open-ICT"], skill_sets.DEFAULT))
        skill_sets.save_seen(self.conn, sid, None, [("7. Semester 7 Open Afstudeerfase", "2026-02-01T10:00:00Z"),
                                                     ("Afstuderen 25-26", "2026-09-01T10:00:00Z")])
        entry = skill_sets.student_sets(self.conn)[sid]
        self.assertEqual(entry[0].name, "Afstuderen Open-ICT")
        self.assertEqual(entry[1], skill_sets.TEMPLATE)
        self.assertIn("Afstuderen 25-26", skill_sets.source_text(entry))
        skill_sets.set_student_set(self.conn, sid, sets["HU Duaal"].id)
        self.assertEqual(skill_sets.student_sets(self.conn)[sid][:2], (sets["HU Duaal"], skill_sets.MANUAL))

    def test_codes_follow_the_set_of_the_student(self):
        sid = self.add_student()
        self.add_evaluation(sid, "LU2 - Organiserend vermogen", "Op niveau", "2026-10-01")
        self.add_evaluation(sid, "Plannen", "2", "2026-10-01")
        skill_sets.assign_skills(self.conn)
        codes = lambda: sorted(r[0] for r in self.conn.execute("SELECT skill FROM evaluations"))
        self.assertEqual(codes(), ["", "PL"])   # default set Open-ICT
        skill_sets.set_student_set(self.conn, sid, self.sets()["Afstuderen Open-ICT"].id)
        self.assertEqual(codes(), ["", "LU2"])

    def test_unrecognised_names_and_linking(self):
        sid = self.add_student()
        skill_sets.save_seen(self.conn, sid, ["Plannen", "LU 3 Interactief", "Roadmap"],
                             [("Afstuderen 26-27", "2026-09-01")])
        names = [(u["kind"], u["name"]) for u in skill_sets.unrecognised(self.conn)]
        self.assertEqual(names[0], ("template", "Afstuderen 26-27"))
        self.assertIn(("goal", "LU 3 Interactief"), names)
        self.assertNotIn(("goal", "Plannen"), names)
        graduation = self.sets()["Afstuderen Open-ICT"]
        skill_sets.link_goal(self.conn, graduation.id, "LU3", "LU 3 Interactief")
        skill_sets.link_template(self.conn, graduation.id, "Afstuderen 26-27")
        skill_sets.ignore_name(self.conn, "goal", "Roadmap")
        self.assertEqual(skill_sets.unrecognised(self.conn), [])
        self.assertEqual(self.sets()["Afstuderen Open-ICT"].match("LU 3 Interactief"), "LU3")


class GraduationProgressTest(SetsTestCase):
    def progress_of(self, rows):
        s = self.sets()["Afstuderen Open-ICT"]
        return progress.student_progress(rows, semester=8, period=(date(2026, 9, 1), date(2027, 1, 31)), skill_set=s)

    def row(self, level, day, request_id, assessor="Examinator A", kind="assessed", skill="LU1", rid=None):
        return {"id": rid or hash((level, day, assessor)) % 10000, "skill": skill, "kind": kind, "level": level,
                "date": day, "assessor": assessor, "review_request_id": request_id, "review_request_status": "completed"}

    def test_a_place_per_moment_with_both_examiners_when_they_differ(self):
        p = self.progress_of([
            self.row("In ontwikkeling", "2026-10-01", 1, "Examinator A"),
            self.row("In ontwikkeling", "2026-10-02", 1, "Examinator B"),
            self.row("In ontwikkeling", "2026-12-01", 2, "Examinator A"),
            self.row("Op niveau", "2026-12-02", 2, "Examinator B"),
            self.row("Boven niveau", "2026-12-01", 2, "Student", kind="self"),   # self-evaluation does not count
        ])
        cell = p.cells["LU1"]
        self.assertEqual([s["text"] for s in cell.slots[:2]], ["IO", "IO·ON"])
        self.assertEqual(cell.highest, 3)   # Op niveau (after Nog niet op niveau, F12)
        self.assertEqual(set(p.cells), {"LU1", "LU2", "LU3", "LU4", "LU5"})
        self.assertEqual(p.signals, [])   # no toetsprogramma

    def test_all_vermogens_in_one_request_is_an_ordinary_moment(self):
        rows = [self.row("Op niveau", "2026-10-01", 7, skill=code, rid=i) for i, code in enumerate(["LU1", "LU2", "LU3", "LU4", "LU5"], 1)]
        p = self.progress_of(rows)
        self.assertFalse(p.full_assessment)
        self.assertEqual(p.cells["LU3"].slots[0]["text"], "ON")

    def test_without_a_set_the_lef_rules_stay(self):
        p = progress.student_progress([], semester=4, period=(date(2026, 9, 1), date(2027, 1, 31)))
        self.assertEqual(list(p.cells), ["OC", "KO", "JKO", "KPM", "PL", "BD", "SW", "FO", "PH", "RE"])


class FetchHelpersTest(unittest.TestCase):
    def test_collection_templates(self):
        self.assertEqual(collection_templates([
            {"last_import": {"template_name": "Afstuderen 25-26", "imported_at": "2026-09-01T10:00:00Z"}},
            {"last_import": None}, {"name": "Eigen collectie"}]),
            [("Afstuderen 25-26", "2026-09-01T10:00:00Z")])

    def test_missing_self_rows_by_goal_name(self):
        results = {"created_at": "2026-10-01T10:00:00Z", "title": "Peilmoment 1",
                   "criteria": [{"type": "goal", "name": "LU1 - Onderzoekend vermogen"}, {"type": "goal", "name": "Roadmap"}]}
        known = lambda name: name.startswith("LU")
        rows = missing_self_rows([], 5, results, "open", known)
        self.assertEqual([(r["goal_name"], r["skill"]) for r in rows], [("LU1 - Onderzoekend vermogen", "")])


class PagesTest(SetsTestCase):
    def test_sets_page_and_edit_form(self):
        html = self.client.get("/sets").get_data(as_text=True)
        self.assertIn("Afstuderen Open-ICT", html)
        self.assertIn("Standaard", html)
        graduation = self.sets()["Afstuderen Open-ICT"]
        html = self.client.get(f"/sets/{graduation.id}/bewerken").get_data(as_text=True)
        self.assertIn("Gestart = G", html)
        self.assertIn("Niet herkend in Portflow", html)

    def test_new_set_and_validation(self):
        response = self.client.post("/sets/nieuw", data={"naam": "Open-ICT", "code": ["A"], "vaardigheid": ["Alpha"],
                                                          "categorie": [""], "doelnamen": [""], "weergave": "levels"})
        self.assertIn("Er is al een set", response.get_data(as_text=True))
        response = self.client.post("/sets/nieuw", data={"naam": "Minor X", "code": ["A", "B"], "vaardigheid": ["Alpha", "Beta"],
                                                          "categorie": ["", "product"], "doelnamen": ["Alfa", ""],
                                                          "weergave": "levels", "niveaus": "Laag = L\nHoog = H"})
        self.assertEqual(response.status_code, 302)
        s = self.sets()["Minor X"]
        self.assertEqual(s.codes, ["A", "B"])
        self.assertEqual(s.match("Alfa - week 3"), "A")
        self.assertEqual(s.levels, [("Laag", "L"), ("Hoog", "H")])

    def test_overview_shows_a_block_per_set_and_filters_on_set(self):
        a = self.add_student("Fenna de Wit")
        b = self.add_student("Joris Baan", semester=4)
        skill_sets.save_seen(self.conn, a, None, [("Afstuderen 25-26", "2026-09-01")])
        html = self.client.get("/?f=1").get_data(as_text=True)
        self.assertEqual(html.count('class="set-block"'), 2)
        self.assertLess(html.index("<h2>Open-ICT</h2>"), html.index("<h2>Afstuderen Open-ICT</h2>"))
        self.assertIn(">LU1</button>", html)
        graduation = self.sets()["Afstuderen Open-ICT"]
        self.add_evaluation(a, "LU1 - Onderzoekend vermogen", "In ontwikkeling", date.today().isoformat(), "Examinator A", 1)
        self.add_evaluation(a, "LU1 - Onderzoekend vermogen", "Op niveau", date.today().isoformat(), "Examinator B", 1)
        skill_sets.assign_skills(self.conn)
        response = self.client.get("/?f=1")
        self.assertEqual(response.status_code, 200)
        self.assertIn("Peilmoment 1 · Op niveau", response.get_data(as_text=True))
        self.assertEqual(self.client.get(f"/studenten/{a}").status_code, 200)
        self.assertIn("volgens de template", self.client.get(f"/studenten/{a}/bewerken").get_data(as_text=True))
        html = self.client.get(f"/?f=1&set={graduation.id}").get_data(as_text=True)
        self.assertEqual(html.count('class="set-block"'), 1)
        self.assertNotIn("Joris Baan", html)


if __name__ == "__main__":
    unittest.main()


class SoftwareDevelopmentTest(SetsTestCase):
    """V2 (2026-12-16): seven own goals, in semester 3 and 4 under different names."""

    def test_seven_own_skills_recognised_in_both_semesters(self):
        s = self.sets()["Software Development"]
        self.assertEqual(s.codes, ["LU1", "LU2", "LU3", "LU4", "LU5", "LU6", "LU7"])
        self.assertTrue(s.lef_levels)
        self.assertFalse(s.program)
        for name, code in (("SD S3 - Onderzoekend Vermogen", "LU1"), ("SD S4 - 1. Onderzoekend vermogen", "LU1"),
                           ("SD S3 - Analyseren, Ontwerpen en Adviseren", "LU5"),
                           ("SD S4 - 5. Analyseren, Ontwerpen & Adviseren", "LU5"),
                           ("SD S4 - 6. Realiseren", "LU6"), ("SD S3 - Manage & Control", "LU7")):
            self.assertEqual(s.match(name), code, name)
        self.assertIsNone(s.match("Plannen"))
        self.assertEqual(s.assessor("LU6"), "beoordelaar")
        self.assertEqual(skill_sets.description("LU1", s), "")   # not the text of afstuderen
        self.assertTrue(skill_sets.description("LU1", self.sets()["Afstuderen Open-ICT"]))

    def test_goal_lands_in_its_column(self):   # F3, acceptance
        sid = self.add_student("Mila Koster", semester=4)
        self.add_evaluation(sid, "SD S4 - 6. Realiseren", "2", "2026-10-01")
        skill_sets.set_student_set(self.conn, sid, self.sets()["Software Development"].id)
        self.assertEqual(self.conn.execute("SELECT skill FROM evaluations").fetchone()[0], "LU6")

    def test_old_codes_are_renamed_once(self):   # V16
        sid = self.add_student("Mila Koster", semester=4)
        s = self.sets()["Software Development"]
        with self.conn:
            for old, new in skill_sets.SD_RENAMED.items():
                self.conn.execute("UPDATE skill_set_skills SET code = ? WHERE set_id = ? AND code = ?", (old, s.id, new))
        self.add_evaluation(sid, "SD S4 - 6. Realiseren", "2", "2026-10-01")
        skill_sets.set_student_set(self.conn, sid, s.id)
        self.assertEqual(self.conn.execute("SELECT skill FROM evaluations").fetchone()[0], "REA")
        self.assertTrue(skill_sets.rename_old_sd_codes(self.conn))
        self.assertEqual(self.sets()["Software Development"].codes, [f"LU{i}" for i in range(1, 8)])
        self.assertEqual(self.conn.execute("SELECT skill FROM evaluations").fetchone()[0], "LU6")
        self.assertFalse(skill_sets.rename_old_sd_codes(self.conn))


class GraduationEvaluationTest(SetsTestCase):
    """F9: assessing, sending, the AI overview and the student page follow the set of the student."""

    def setUp(self):
        super().setUp()
        from dashboard import overview
        self.sid = self.add_student()
        skill_sets.set_student_set(self.conn, self.sid, self.sets()["Afstuderen Open-ICT"].id)
        with self.conn:
            self.conn.execute("INSERT INTO settings (key, value) VALUES ('semester_start', '2026-09-01'), "
                              "('semester_end', '2027-01-31')")
            self.conn.execute(
                "INSERT INTO received_requests (review_request_id, title, student_name, student_portflow_id, "
                "portfolio_id, status, created_at) VALUES (70, 'Peilmoment 1', 'Fenna de Wit', 11, 101, "
                "'not_started', '2026-10-01T10:00:00+00:00')")
        self.conn.execute("UPDATE students SET portflow_user_id = 11 WHERE id = ?", (self.sid,))
        self.conn.commit()
        for goal, level in (("LU1 - Onderzoekend vermogen", "Op niveau"), ("LU2 - Organiserend vermogen", "Gestart")):
            self.add_evaluation(self.sid, goal, level, "2026-10-01", assessor=None, request_id=70, kind="self")
        with self.conn:
            self.conn.execute("UPDATE evaluations SET review_request_title = 'Peilmoment 1', "
                              "review_request_status = 'not_started'")
        skill_sets.assign_skills(self.conn)
        self.overview = overview

    def build(self):
        from dashboard import evaluation_page
        return evaluation_page.build(self.conn, 70, date(2026, 10, 5), date(2026, 9, 1), date(2027, 1, 31))

    def test_evaluation_page_uses_the_vermogens_and_named_levels(self):
        data = self.build()
        self.assertEqual(data["codes"], ["LU1", "LU2"])
        lu1 = data["skills"][0]
        self.assertEqual((lu1["name"], lu1["claimed_text"], lu1["lef"], lu1["assessor"]),
                         ("Onderzoekend vermogen", "Op niveau", False, "examinator"))
        self.assertEqual([label for _, label in lu1["choices"]],
                         ["Gestart", "In ontwikkeling", "Nog niet op niveau", "Op niveau", "Boven niveau"])
        self.assertTrue(lu1["description"])
        self.assertTrue(lu1["indicators"])
        self.assertFalse(data["full_assessment"])
        html = self.client.get("/evaluaties/70").get_data(as_text=True)
        self.assertIn("Boven niveau", html)
        self.assertIn('name="niveau-LU1"', html)
        self.assertIn("outcome-text", html)

    def test_draft_keeps_a_named_level_by_its_place(self):
        response = self.client.post("/evaluaties/70/concept", data={"niveau-LU1": "3", "niveau-LU2": "5"},
                                    headers={"X-Requested-With": "fetch"})
        self.assertEqual(response.status_code, 204)
        rows = {r["skill"]: r["level"] for r in self.conn.execute("SELECT * FROM review_drafts")}
        self.assertEqual(rows, {"LU1": 3})   # LU2: 5 is not a level of this set

    def test_sending_maps_the_level_on_the_portflow_label(self):
        from dashboard import portflow_send
        labels = ["Gestart", "In ontwikkeling", "Op niveau", "Boven niveau"]
        review = {"criteria": [{"id": 1, "name": "LU1 - Onderzoekend vermogen",
                                "level_set": [{"id": f"l{i}", "label": label} for i, label in enumerate(labels)]}],
                  "criterion_evaluations": [{"id": 41, "criterion_id": 1, "level": None, "comment": None}]}
        s = self.sets()["Afstuderen Open-ICT"]
        fields, remarks = portflow_send.plan(review, {"LU1": {"level": 3, "text": "Onderzoekt goed"}}, "", s)
        self.assertEqual((fields[0]["label"], fields[0]["level_id"], fields[0]["new_level"]),
                         ("LU1 Onderzoekend vermogen", "l2", "Op niveau"))
        self.assertEqual(remarks, [])

    def test_only_the_levels_of_the_request(self):   # F12
        self.conn.execute("INSERT INTO request_levels (review_request_id, labels) VALUES (70, ?)",
                          ('["Boven niveau", "Op niveau", "Nog niet op niveau"]',))
        self.conn.commit()
        data = self.build()
        self.assertEqual(data["skills"][0]["choices"], [(2, "Nog niet op niveau"), (3, "Op niveau"), (4, "Boven niveau")])
        from dashboard import portflow_send
        review = {"criteria": [{"id": 1, "name": "LU1 - Onderzoekend vermogen",
                                "level_set": [{"id": "a", "label": "Boven niveau"}, {"id": "b", "label": "Op niveau"},
                                              {"id": "c", "label": "Nog niet op niveau"}]}],
                  "criterion_evaluations": [{"id": 41, "criterion_id": 1, "level": None, "comment": None}]}
        fields, _ = portflow_send.plan(review, {"LU1": {"level": 2, "text": "Nog niet"}}, "", data["skill_set"])
        self.assertEqual(fields[0]["level_id"], "c")

    def test_lef_levels_of_a_request_at_a_named_set(self):   # F12: LEF levels on a graduation goal
        self.conn.execute("INSERT INTO request_levels (review_request_id, labels) VALUES (70, ?)",
                          ('["Startniveau", "1", "2", "3", "4"]',))
        self.conn.commit()
        data = self.build()
        choices = data["skills"][0]["choices"]
        self.assertEqual([label for _, label in choices], ["Startniveau", "1", "2", "3", "4"])
        s = data["skill_set"]
        self.assertEqual(s.portflow_label(choices[3][0]), "3")
        self.assertEqual(s.number_of("3"), choices[3][0])
        self.assertEqual(s.number_of("0"), choices[0][0])   # stored for Startniveau

    def test_ai_overview_uses_the_learning_outcome_as_measure(self):
        from dashboard import ai_advice
        lu1 = self.build()["skills"][0]
        measure = ai_advice._measure(lu1)
        self.assertIn("Omschrijving (de maatstaf)", measure)
        self.assertIn("Indicatoren:", measure)
        self.assertIn("Gestart, In ontwikkeling, Nog niet op niveau, Op niveau, Boven niveau", measure)
        self.assertNotIn("LEF", measure)
        answer = {"vaardigheden": [{"code": "LU2", "tekst": "## Samenvatting\nPlant"},
                                   {"code": "LU1", "tekst": "Onderzoekend vermogen"}]}   # LU1: only the name
        self.assertEqual(ai_advice.check(answer, ["LU1", "LU2"], {"LU1": "Onderzoekend vermogen",
                                                                   "LU2": "Organiserend vermogen"}),
                         [{"code": "LU2", "name": "Organiserend vermogen", "text": "## Samenvatting\nPlant"}])

    def test_student_page_shows_assessed_vermogens_abbreviated(self):
        from dashboard import timeline
        self.add_evaluation(self.sid, "LU1 - Onderzoekend vermogen", "Op niveau", "2026-10-03", request_id=70)
        skill_sets.assign_skills(self.conn)
        assessed = timeline.student_assessed_requests(self.conn, self.sid, date(2026, 9, 1), date(2027, 1, 31))
        self.assertEqual([(s["code"], s["short"], s["name"]) for s in assessed[0]["skills"]],
                         [("LU1", "ON", "Onderzoekend vermogen")])
        self.assertFalse(assessed[0]["full_assessment"])
        self.assertIsNone(timeline.student_self_assessment(self.conn, self.sid, date(2026, 9, 1), date(2027, 1, 31)))
        self.assertEqual(self.client.get(f"/studenten/{self.sid}").status_code, 200)


class RefetchTest(SetsTestCase):
    """F3: a goal name recognised now but not at the previous fetch makes its students be fetched fully."""

    def setUp(self):
        super().setUp()
        self.sid = self.add_student("Mila Koster", semester=4)
        self.other = self.add_student("Ruben Dekker", semester=4)
        with self.conn:
            self.conn.executemany("INSERT INTO student_portfolios (student_id, portfolio_id, signature) VALUES (?, ?, 'x')",
                                  [(self.sid, 1), (self.other, 2)])
            self.conn.executemany("INSERT INTO student_goal_names (student_id, name) VALUES (?, ?)",
                                  [(self.sid, "SD S4 - 6. Realiseren"), (self.sid, "Plannen"), (self.other, "Plannen")])
        self.add_evaluation(self.other, "Plannen", "2", "2026-10-01")

    def signatures(self):
        return dict(self.conn.execute("SELECT student_id, signature FROM student_portfolios").fetchall())

    def test_newly_recognised_goal_clears_the_signature_once(self):
        # The first time: the LEF names count as recognised before; the SD goal was not.
        self.assertEqual(skill_sets.refetch_newly_recognised(self.conn), 1)
        self.assertEqual(self.signatures(), {self.sid: None, self.other: "x"})
        with self.conn:
            self.conn.execute("UPDATE student_portfolios SET signature = 'y'")
        self.assertEqual(skill_sets.refetch_newly_recognised(self.conn), 0)   # nothing new
        self.assertEqual(self.signatures(), {self.sid: "y", self.other: "y"})

    def test_a_goal_that_a_set_learns_later(self):
        with self.conn:
            self.conn.execute("INSERT INTO student_goal_names (student_id, name) VALUES (?, 'Roadmap')", (self.other,))
        skill_sets.refetch_newly_recognised(self.conn)
        with self.conn:
            self.conn.execute("UPDATE student_portfolios SET signature = 'y'")
        s = self.sets()["Open-ICT"]
        with self.conn:   # as F4 would, but without its own clearing
            self.conn.execute("UPDATE skill_set_skills SET goal_names = 'Roadmap' WHERE set_id = ? AND code = 'PL'", (s.id,))
        self.assertEqual(skill_sets.refetch_newly_recognised(self.conn), 1)
        self.assertEqual(self.signatures(), {self.sid: "y", self.other: None})


class LevelAbbreviationTest(unittest.TestCase):   # spec 076, F12
    def test_short_level(self):
        short = skill_sets.short_level
        known = {"op niveau": "ON", "nog niet op niveau": "NON"}
        self.assertEqual(short(known, "Op niveau"), "ON")
        self.assertEqual(short(known, "nog niet op niveau"), "NON")
        self.assertEqual(short(known, "Voldoende"), "V…")
        self.assertEqual(short(known, "3"), "3")
        self.assertEqual(short({}, "2"), "2")
        self.assertEqual(short({}, "Nog niet op niveau"), "NON")   # F13: known from the supplied sets
        self.assertEqual(short({}, "Niet voldaan"), "N…")
        self.assertEqual(short(known, None), "")

    def test_request_levels_from_the_criteria(self):
        from dashboard.portflow_fetch import request_levels
        results = {"criteria": [{"excluded": True, "level_set": [{"id": 1, "label": "X"}]},
                                {"type": "goal", "level_set": [{"id": 1, "label": "Boven niveau"},
                                                               {"id": 2, "label": " Op niveau "}]}]}
        self.assertEqual(request_levels(results), ["Boven niveau", "Op niveau"])
        self.assertEqual(request_levels(None), [])


class NotYetLevelTest(unittest.TestCase):   # spec 076, F12, V21
    def setUp(self):
        import tempfile
        from pathlib import Path
        from dashboard import db
        self.tmp = tempfile.TemporaryDirectory()
        path = str(Path(self.tmp.name) / "t.sqlite3")
        db.init_db(path)
        self.conn = db.connect(path)
        # A dashboard from before F12: the graduation set with four levels and a draft at "Op niveau" (2).
        set_id = self.conn.execute("SELECT id FROM skill_sets WHERE name = 'Afstuderen Open-ICT'").fetchone()[0]
        self.conn.execute("UPDATE skill_sets SET levels = ? WHERE id = ?",
                          ("Gestart = G\nIn ontwikkeling = IO\nOp niveau = ON\nBoven niveau = BN", set_id))
        student = self.conn.execute("INSERT INTO students (name, skill_set_id) VALUES ('Sem Bakker', ?)", (set_id,)).lastrowid
        self.conn.execute("INSERT INTO evaluations (student_id, skill, kind, level, date, review_request_id) "
                          "VALUES (?, 'LU1', 'self', 'Op niveau', '2026-10-01', 70)", (student,))
        self.conn.execute("INSERT INTO review_drafts (review_request_id, skill, level, updated_at) VALUES (70, 'LU1', 2, 'x')")
        self.conn.execute("INSERT INTO review_drafts (review_request_id, skill, level, updated_at) VALUES (70, 'LU2', 1, 'x')")
        self.conn.execute("DELETE FROM settings WHERE key = ?", (skill_sets.S_NOT_YET_LEVEL,))
        self.conn.commit()

    def tearDown(self):
        self.conn.close()
        self.tmp.cleanup()

    def test_added_once_and_drafts_keep_their_meaning(self):
        self.assertTrue(skill_sets.add_not_yet_level(self.conn))
        s = next(x for x in skill_sets.load_sets(self.conn) if x.name == "Afstuderen Open-ICT")
        self.assertEqual([abbr for _, abbr in s.levels], ["G", "IO", "NON", "ON", "BN"])
        drafts = dict(self.conn.execute("SELECT skill, level FROM review_drafts").fetchall())
        self.assertEqual(drafts, {"LU1": 3, "LU2": 1})   # still Op niveau and In ontwikkeling
        self.assertFalse(skill_sets.add_not_yet_level(self.conn))   # once


# Spec 076, F13: the scales seen in Portflow on 2026-12-16; a student chooses one per evaluation.
SCALES = [
    ["Startniveau", "1", "2", "3", "4"],
    ["1", "2", "3", "4"],
    ["Boven niveau", "Op niveau", "Nog niet op niveau"],   # Portflow gives this one high to low
    ["1", "2", "3", "4", "5"],
    ["N/A", "In ontwikkeling", "Op niveau", "Boven niveau"],
    ["Gestart", "In ontwikkeling", "Op niveau", "Boven niveau"],
    ["🔵🔵", "🔵🟢", "🟢🟢", "🟢🟡", "🟡🟡"],
    ["Gestart", "Op weg", "Op niveau", "Boven niveau"],
    ["Niet voldaan", "Voldaan"],
]
LOW_TO_HIGH = {2: ["Nog niet op niveau", "Op niveau", "Boven niveau"]}


class ScaleTest(unittest.TestCase):
    def sets(self):
        return {s.name: s for s in skill_sets.supplied_sets()}

    def test_every_scale_at_every_kind_of_set(self):
        from dashboard.portflow_fetch import resolve_level
        from dashboard.portflow_send import level_id
        for name in ("Open-ICT", "Afstuderen Open-ICT"):
            for i, labels in enumerate(SCALES):
                with self.subTest(set=name, scale=labels):
                    s = self.sets()[name].for_request(labels)
                    level_set = [{"id": f"id{j}", "label": label} for j, label in enumerate(labels)]
                    offered = [title for _, title in s.choices]
                    self.assertEqual(offered, LOW_TO_HIGH.get(i, labels))   # the scale, low to high
                    for number, title in s.choices:
                        self.assertEqual(level_id(level_set, number, s), f"id{labels.index(title)}")   # sending
                        self.assertLess(number, s.level_count)                                      # a draft keeps it
                    for j, label in enumerate(labels):
                        stored = resolve_level({"level": f"id{j}", "level_set": level_set})
                        self.assertIsNotNone(s.number_of(stored), stored)                            # read back
                        self.assertLessEqual(len(s.short(stored)), 4, stored)                       # a narrow cell

    def test_a_numbered_scale_keeps_its_numbers_at_lef(self):
        s = self.sets()["Open-ICT"].for_request(["1", "2", "3", "4", "5"])
        self.assertTrue(s.lef_levels)
        self.assertEqual(s.choices, [(1, "1"), (2, "2"), (3, "3"), (4, "4"), (5, "5")])
        self.assertEqual(s.number_of("3"), 3)

    def test_known_abbreviations_also_at_an_open_ict_student(self):
        s = self.sets()["Open-ICT"]
        self.assertEqual([s.short(x) for x in ("Op niveau", "Nog niet op niveau", "Op weg", "N/A", "🟢🟢", "3")],
                         ["ON", "NON", "O…", "N/A", "🟢🟢", "3"])

    def test_order_levels(self):
        order = skill_sets.order_levels
        self.assertEqual(order(["Boven niveau", "Op niveau", "Nog niet op niveau"]),
                         ["Nog niet op niveau", "Op niveau", "Boven niveau"])
        self.assertEqual(order(["4", "Startniveau", "2"]), ["Startniveau", "2", "4"])
        self.assertEqual(order(["Boven niveau", "Op weg", "Gestart"]), ["Gestart", "Op weg", "Boven niveau"])
        self.assertEqual(order(["Niet voldaan", "Voldaan"]), ["Niet voldaan", "Voldaan"])


class ScalePagesTest(SetsTestCase):   # F13: every page with evaluations in every scale
    def test_pages_show_every_scale(self):
        for set_name in ("Open-ICT", "Afstuderen Open-ICT"):
            with self.subTest(set=set_name):
                sid = self.add_student(name=f"Proef {set_name}")
                skill_sets.set_student_set(self.conn, sid, self.sets()[set_name].id)
                goal = "Kwalitatief Product Maken" if set_name == "Open-ICT" else "LU1 - Onderzoekend vermogen"
                for i, labels in enumerate(SCALES):
                    for j, label in enumerate(labels):
                        self.add_evaluation(sid, goal, label, f"2026-10-{1 + i:02d}", request_id=100 * i + j + sid * 1000)
                skill_sets.assign_skills(self.conn)
                for url in ("/", f"/studenten/{sid}", "/studenten", "/evaluaties"):
                    response = self.client.get(url)
                    self.assertEqual(response.status_code, 200, url)
                html = self.client.get(f"/studenten/{sid}").get_data(as_text=True)
                self.assertIn("Niet voldaan", html)   # the full name stays readable
