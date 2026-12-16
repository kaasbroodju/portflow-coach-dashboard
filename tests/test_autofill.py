"""Tests for spec 079: empty fields filled from what was fetched from Portflow. Made-up names only."""

import json
import tempfile
import unittest
from datetime import date, datetime, timedelta
from pathlib import Path

from dashboard import autofill, choices, db
from tests.test_faster_refresh import SkipCase

TODAY = date(2026, 12, 16)
NOW = datetime(2026, 12, 16, 10, 0)


class RulesTest(unittest.TestCase):
    def test_semester_of_template(self):   # F1
        self.assertEqual(autofill.semester_of_template("3. Semester 1 Open Projecten"), 3)
        self.assertEqual(autofill.semester_of_template("7. Semester 3 Open Innovatie (2e ronde)"), 7)
        self.assertEqual(autofill.semester_of_template("Afstuderen 25-26"), 8)
        self.assertEqual(autofill.semester_of_template("Afstuderen - 4e jaar IICT"), 8)
        for other in ("SD Semester 3 (2026)", "Open-ICT-Vaardigheden", "Feedback aanvragen (Openbaar)",
                      "Template TBK Portfolio Jaar 1 - Blok A", "", None):
            self.assertIsNone(autofill.semester_of_template(other), other)

    def test_only_templates_of_this_period(self):   # F1
        start, end = date(2026, 9, 1), date(2027, 1, 31)
        rule = autofill.semester_from_templates
        self.assertEqual(rule([("5. Semester 1 Open Innovatie", "2026-09-03T08:00:00Z")], start, end), 5)
        self.assertEqual(rule([("5. Semester 1 Open Innovatie", "2026-08-25T08:00:00Z")], start, end), 5)   # margin
        self.assertIsNone(rule([("2. Semester 2 Open Propedeuse", "2026-02-09T08:00:00Z")], start, end))
        self.assertIsNone(rule([("3. Semester 1 Open Projecten", "2026-09-02"),
                                ("4. Semester 2 Open Projecten", "2026-09-02")], start, end))   # differ
        self.assertEqual(rule([("1. Semester 1 Open Propedeuse", "2025-09-19"),
                               ("3. Semester 1 Open Projecten (2e ronde)", "2026-09-02"),
                               ("3. Semester 1 Open Projecten", "2026-09-10"),
                               ("Feedback aanvragen (Openbaar)", "2026-09-10")], start, end), 3)

    def test_choose_assessor(self):   # F3, F3a
        assessed = [("Anouk Smit", "2026-10-01")] * 4 + [("Bas de Wit", "2026-11-01")]
        self.assertEqual(autofill.choose_assessor(assessed, [], set()), "Anouk Smit")
        tie = [("Anouk Smit", "2026-10-01"), ("Bas de Wit", "2026-11-01")]
        self.assertEqual(autofill.choose_assessor(tie, [], set()), "Bas de Wit")   # the latest
        self.assertEqual(autofill.choose_assessor(assessed, [], {"anouk smit"}), "Bas de Wit")   # excluded
        self.assertEqual(autofill.choose_assessor([], [("Cor Bakker", "2026-10-01")], set()), "Cor Bakker")
        self.assertEqual(autofill.choose_assessor(tie, [("Cor Bakker", "2026-10-01")] * 5, set()), "Bas de Wit")
        self.assertIsNone(autofill.choose_assessor([], [], set()))


class FillTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.database = str(Path(self.tmp.name) / "test.sqlite3")
        db.init_db(self.database)
        self.conn = db.connect(self.database)
        with self.conn:
            db.set_setting(self.database, "semester_start", "2026-09-01")
            db.set_setting(self.database, "semester_end", "2027-01-31")
            self.coach = self.staff("Anouk Smit", coach=1)
            self.other = self.staff("Bas de Wit", coach=1)
            self.master = self.staff("Cor Bakker", master=1)
            self.be = self.conn.execute("INSERT INTO guilds (code, name) VALUES ('BE', 'Backend')").lastrowid
            self.fe = self.conn.execute("INSERT INTO guilds (code, name) VALUES ('FE', 'Frontend')").lastrowid
            self.conn.execute("INSERT INTO staff_guilds (staff_id, guild_id) VALUES (?, ?)", (self.master, self.be))
            self.student = self.conn.execute("INSERT INTO students (name) VALUES ('Sem Bakker')").lastrowid

    def tearDown(self):
        self.conn.close()
        self.tmp.cleanup()

    def staff(self, name, coach=0, master=0):
        return self.conn.execute("INSERT INTO staff (name, is_coach, is_guild_master) VALUES (?, ?, ?)",
                                 (name, coach, master)).lastrowid

    def template(self, name, imported="2026-09-03T08:00:00Z"):
        with self.conn:
            self.conn.execute("INSERT INTO student_templates (student_id, name, imported_at) VALUES (?, ?, ?)",
                              (self.student, name, imported))

    def evaluation(self, skill, assessor, day="2026-10-01", kind="assessed", level="2", asked=None):
        with self.conn:
            self.conn.execute(
                "INSERT INTO evaluations (student_id, skill, kind, level, date, assessor, open_reviewers) "
                "VALUES (?, ?, ?, ?, ?, ?, ?)",
                (self.student, skill, kind, level, day, assessor, json.dumps(asked) if asked else None))

    def fill(self):
        return autofill.fill(self.conn, [self.student], TODAY, NOW)

    def row(self):
        return self.conn.execute("SELECT * FROM students WHERE id = ?", (self.student,)).fetchone()

    def guilds(self):
        return [tuple(r) for r in self.conn.execute(
            "SELECT guild_id, guild_master_id FROM student_guilds WHERE student_id = ? ORDER BY guild_id", (self.student,))]

    def test_semester_and_track(self):   # F1, F2
        self.template("3. Semester 1 Open Projecten")
        self.fill()
        self.assertEqual(self.row()["semester"], 3)
        track = self.conn.execute("SELECT code FROM choice_items WHERE id = ?", (self.row()["track_id"],)).fetchone()
        self.assertEqual(track[0], choices.SEMESTER_TRACKS[3])
        self.assertEqual(self.conn.execute("SELECT number FROM semesters").fetchall()[0][0], 3)   # in Beheer › Semesters
        self.assertEqual(autofill.notes(self.conn, self.student), {"semester": "16-12-2026", "track": "16-12-2026"})

    def test_filled_semester_stays(self):   # F1
        self.conn.execute("UPDATE students SET semester = 3 WHERE id = ?", (self.student,))
        self.template("7. Semester 3 Open Innovatie")
        self.fill()
        self.assertEqual(self.row()["semester"], 3)

    def test_old_template_gives_nothing(self):   # F1
        self.template("2. Semester 2 Open Propedeuse", "2026-02-09T08:00:00Z")
        self.fill()
        self.assertIsNone(self.row()["semester"])

    def test_coach(self):   # F3
        for _ in range(4):
            self.evaluation("SW", "Anouk Smit")
        self.evaluation("RE", "Bas de Wit")
        self.evaluation("OC", "Bas de Wit")
        self.evaluation("PL", "Bas de Wit", day="2026-02-01")   # before this period
        self.fill()
        self.assertEqual(self.row()["coach_id"], self.coach)
        self.assertEqual(autofill.notes(self.conn, self.student), {"coach": "16-12-2026"})

    def test_coach_from_open_request(self):   # F3a
        self.evaluation("BD", None, kind="self", level=None, asked=["Bas de Wit"])
        self.fill()
        self.assertEqual(self.row()["coach_id"], self.other)

    def test_coach_not_in_the_list_is_not_filled(self):   # F3
        self.evaluation("SW", "Onbekende Persoon")
        self.fill()
        self.assertIsNone(self.row()["coach_id"])

    def test_filled_coach_stays(self):   # F3
        self.conn.execute("UPDATE students SET coach_id = ? WHERE id = ?", (self.other, self.student))
        self.evaluation("SW", "Anouk Smit")
        self.fill()
        self.assertEqual(self.row()["coach_id"], self.other)

    def test_emptied_field_stays_empty(self):   # F6
        self.evaluation("SW", "Anouk Smit")
        self.fill()
        with self.conn:
            self.conn.execute("UPDATE students SET coach_id = NULL WHERE id = ?", (self.student,))
        self.fill()
        self.assertIsNone(self.row()["coach_id"])
        self.assertEqual(autofill.notes(self.conn, self.student), {})

    def test_note_goes_when_the_user_changes_the_field(self):   # F7
        self.evaluation("SW", "Anouk Smit")
        self.fill()
        with self.conn:
            self.conn.execute("UPDATE students SET coach_id = ? WHERE id = ?", (self.other, self.student))
        self.assertEqual(autofill.notes(self.conn, self.student), {})

    def test_guild_master_without_guild_gets_his_one_guild(self):   # F4
        self.evaluation("OC", "Cor Bakker")
        self.evaluation("KPM", "Cor Bakker")
        self.fill()
        self.assertEqual(self.guilds(), [(self.be, self.master)])
        self.assertEqual(autofill.notes(self.conn, self.student), {f"guild:{self.be}": "16-12-2026"})

    def test_guild_master_with_more_guilds_and_student_without_guild(self):   # F4, V3
        with self.conn:
            self.conn.execute("INSERT INTO staff_guilds (staff_id, guild_id) VALUES (?, ?)", (self.master, self.fe))
        self.evaluation("OC", "Cor Bakker")
        self.fill()
        self.assertEqual(self.guilds(), [])

    def test_one_guild_without_guild_master(self):   # F4
        with self.conn:
            self.conn.execute("INSERT INTO student_guilds (student_id, guild_id) VALUES (?, ?)", (self.student, self.fe))
        self.evaluation("KO", "Anouk Smit")   # no guild of her own: she still fills the one guild
        self.fill()
        self.assertEqual(self.guilds(), [(self.fe, self.coach)])
        self.assertEqual(self.conn.execute("SELECT is_guild_master FROM staff WHERE id = ?", (self.coach,)).fetchone()[0], 1)

    def test_more_guilds_the_one_of_the_guild_master(self):   # F4
        with self.conn:
            self.conn.executemany("INSERT INTO student_guilds (student_id, guild_id) VALUES (?, ?)",
                                  [(self.student, self.be), (self.student, self.fe)])
        self.evaluation("JKO", "Cor Bakker")
        self.fill()
        self.assertEqual(self.guilds(), [(self.be, self.master), (self.fe, None)])

    def test_filled_guild_master_stays(self):   # F4
        with self.conn:
            self.conn.execute("INSERT INTO student_guilds (student_id, guild_id, guild_master_id) VALUES (?, ?, ?)",
                              (self.student, self.fe, self.coach))
        self.evaluation("OC", "Cor Bakker")
        self.fill()
        self.assertEqual(self.guilds(), [(self.fe, self.coach)])


class InRoundTest(SkipCase):
    def test_round_fills_an_unchanged_student(self):   # F5
        today = datetime.now().date()
        db.set_setting(self.database, "semester_start", (today - timedelta(days=10)).isoformat())
        db.set_setting(self.database, "semester_end", (today + timedelta(days=100)).isoformat())
        student = self.students[101]
        self.sql("UPDATE students SET semester = NULL WHERE id = ?", (student,))
        self.sql("DELETE FROM autofilled WHERE student_id = ?", (student,))
        self.sql("INSERT INTO student_templates (student_id, name, imported_at) VALUES (?, ?, ?)",
                 (student, "5. Semester 1 Open Innovatie", today.isoformat()))
        self.fetcher.start()
        self.assertEqual(self.fetcher.skipped, 3)   # unchanged: the stored templates count
        self.assertEqual(self.sql("SELECT semester FROM students WHERE id = ?", (student,)), [(5,)])


if __name__ == "__main__":
    unittest.main()
