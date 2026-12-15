"""Tests for spec 075: earlier evaluations to the AI, with evidence used before. Invented names and data."""

from dashboard import ai_advice, db
from tests.test_ai_advice import AdviceCase, fake_detail
from tests.test_evaluation_page import MENTION, day, iso


def mention(eid, label):
    return MENTION.format(id=eid, label=label)


class EarlierCase(AdviceCase):
    def setUp(self):
        super().setUp()
        q = self.conn.execute
        with self.conn:
            # Request 60 (30 days ago, scored): the PL self-evaluation mentions Sprintplanning (501) and
            # Planning oud (503); the note mentions Retro (502). The assessment of 60 is in the fixture.
            q("INSERT INTO evaluations (student_id, skill, kind, level, date, review_request_id, review_request_title, "
              "review_request_status, text) VALUES (1, 'PL', 'self', '1', ?, 60, 'PL 1e evaluatie', 'scored', ?)",
              (day(30), "<p>Eerste sprint gepland met " + mention(501, "Sprintplanning") + " en "
               + mention(503, "Planning oud") + "</p>"))
            q("INSERT INTO request_notes (review_request_id, student_id, portfolio_id, note) VALUES (60, 1, 101, ?)",
              ("<p>Zie ook " + mention(502, "Retro") + "</p>",))
            # Request 65 (20 days ago, denied): PL, no evidence.
            q("INSERT INTO evaluations (student_id, skill, kind, level, date, review_request_id, review_request_title, "
              "review_request_status, text) VALUES (1, 'PL', 'self', '2', ?, 65, 'PL tussendoor', 'denied', "
              "'<p>Te vroeg ingediend</p>')", (day(20),))
            # Request 50 (120 days ago, before the semester) and request 75 (2 days ago, after the current one).
            q("INSERT INTO evaluations (student_id, skill, kind, level, date, review_request_id, review_request_title, "
              "review_request_status, text) VALUES (1, 'PL', 'self', '1', ?, 50, 'PL vorig semester', 'scored', ?), "
              "(1, 'PL', 'self', '3', ?, 75, 'PL later', 'not_started', ?)",
              (day(120), "<p>" + mention(501, "Sprintplanning") + " vorig semester</p>",
               day(2), "<p>" + mention(501, "Sprintplanning") + " later</p>"))
            # Request 62 (25 days ago): KO only, mentions Sprintplanning: not a mark at PL.
            q("INSERT INTO evaluations (student_id, skill, kind, level, date, review_request_id, review_request_title, "
              "review_request_status, text) VALUES (1, 'KO', 'self', '1', ?, 62, 'KO 1e evaluatie', 'scored', ?)",
              (day(25), "<p>" + mention(501, "Sprintplanning") + " bij KO</p>"))

    def skill(self, code):
        return next(s for s in self.build()["skills"] if s["code"] == code)

    def text(self, material=None):
        return "\n".join((material or self.material())["sections"])


class TestEarlierEvaluations(EarlierCase):   # F1
    def test_whole_earlier_evaluations_of_this_skill_and_semester(self):
        pl = self.skill("PL")
        self.assertEqual([(e["title"], e["status"], e["claimed"]) for e in pl["earlier_evaluations"]],
                         [("PL tussendoor", "geweigerd", 2), ("PL 1e evaluatie", "beoordeeld", 1)])
        first = pl["earlier_evaluations"][1]
        self.assertEqual([e["name"] for e in first["evidence"]], ["Sprintplanning", "Planning oud", "Retro"])   # self, then note
        self.assertEqual([(a["author"], a["level"]) for a in first["assessments"]], [("Noor Smit", "1")])
        self.assertEqual(self.skill("BD")["earlier_evaluations"], [])

    def test_as_text_for_the_ai(self):
        text = self.text()
        self.assertIn("Eerdere evaluaties van deze vaardigheid dit semester (nieuwste eerst):", text)
        self.assertIn('- Evaluatie "PL 1e evaluatie" van', text)
        self.assertIn("(beoordeeld):", text)
        self.assertIn("Zelfevaluatie (de student vroeg niveau 1): Eerste sprint gepland met @Sprintplanning", text)
        self.assertIn("Bewijsstukken die de student toen noemde: Sprintplanning, Planning oud, Retro.", text)
        self.assertIn("door Noor Smit (coach): Goed begin", text)
        self.assertIn('"PL tussendoor"', text)
        self.assertIn("(geweigerd):", text)
        self.assertIn("Beoordeling: nog geen.", text)
        self.assertLess(text.index("PL tussendoor"), text.index("PL 1e evaluatie"))   # newest first
        self.assertNotIn("vorig semester", text)                 # before the semester
        self.assertNotIn("PL later", text)                       # after the current request
        self.assertNotIn("bij KO", text)                         # another skill
        self.assertIn("Eerdere evaluaties van deze vaardigheid dit semester: geen.", text)   # BD
        self.assertEqual(self.material()["counts"]["earlier"], 2)


class TestUsedBefore(EarlierCase):   # F2
    def test_mark_behind_evidence_mentioned_before(self):
        pl = {e["name"]: e for e in self.skill("PL")["tagged_evidence"]}
        self.assertEqual([u["title"] for u in pl["Sprintplanning"]["used_before"]], ["PL 1e evaluatie"])
        self.assertTrue(pl["Sprintplanning"]["changed_after"])   # changed 10 days ago, after 30 days ago
        self.assertEqual([u["title"] for u in pl["Retro"]["used_before"]], ["PL 1e evaluatie"])   # via the note
        self.assertNotIn("used_before", pl["Oud verslag"])
        text = self.text()
        self.assertRegex(text, r"- Sprintplanning \(bestand, toegevoegd [\d-]+\); ook genoemd bij evaluatie "
                               r"'PL 1e evaluatie' van [\d-]+; gewijzigd na die evaluatie, op [\d-]+")

    def test_not_changed_after(self):
        with self.conn:
            self.conn.execute("UPDATE evidence_items SET created_at = ?, updated_at = ? WHERE evidence_id = 501",
                              (iso(40), iso(40)))
        pl = {e["name"]: e for e in self.skill("PL")["tagged_evidence"]}
        self.assertEqual(pl["Sprintplanning"]["changed_after"], "")
        line = next(x for x in self.text().splitlines() if x.startswith("- Sprintplanning ("))
        self.assertNotIn("gewijzigd na die evaluatie", line)

    def test_only_the_same_skill(self):
        with self.conn:   # Sprintplanning is no longer mentioned at the earlier PL evaluation, only at KO
            self.conn.execute("UPDATE evaluations SET text = '<p>Zonder vermelding</p>' WHERE review_request_id = 60 "
                              "AND kind = 'self'")
        pl = {e["name"]: e for e in self.skill("PL")["tagged_evidence"]}
        self.assertNotIn("used_before", pl["Sprintplanning"])


class TestOnlyNames(EarlierCase):   # F3
    def test_evidence_mentioned_only_before_goes_by_name(self):
        asked = []

        def detail(conn, student_id, evidence_id, token, **_):
            asked.append(evidence_id)
            return fake_detail(conn, student_id, evidence_id, token)
        m = ai_advice.collect(self.conn, self.db_path, "token", 70, ai_advice.date.today(), detail=detail, files=self.files)
        self.assertNotIn(503, asked)
        self.assertNotIn("Planning oud", {c["name"] for c in m["contents"]})
        self.assertIn("Planning oud", self.text(m))


class TestShortening(EarlierCase):   # F4
    def test_texts_go_first_names_and_marks_stay(self):
        with self.conn:
            self.conn.execute("UPDATE evaluations SET text = ? WHERE review_request_id = 60 AND kind = 'self'",
                              ("<p>" + "Lang verhaal. " * 3000 + mention(501, "Sprintplanning") + "</p>",))
        m = self.material()
        text, _, counts = ai_advice.prompt(m, {}, max_tokens=16384, system_chars=len(ai_advice.SYSTEM))
        self.assertGreater(counts["shortened"], 0)
        self.assertNotIn("Lang verhaal. " * 10, text)
        self.assertIn("Zelfevaluatie (de student vroeg niveau 1): (tekst weggelaten)", text)
        self.assertIn("Bewijsstukken die de student toen noemde: Sprintplanning, Retro.", text)
        self.assertIn("ook genoemd bij evaluatie 'PL 1e evaluatie'", text)


class TestInstruction(EarlierCase):   # F5, F6
    def test_fifth_chapter(self):
        order = [ai_advice.SYSTEM.index(f"{n}. ") for n in (1, 2, 3, 4, 5)]
        self.assertEqual(order, sorted(order))
        self.assertIn("5. Eerder gebruikt bewijs:", ai_advice.SYSTEM)
        for part in ("mogelijk dezelfde situatie", "Hergebruik is op zich geen probleem", "Geef geen niveau-indicatie",
                     "Geen eerder gebruikt bewijs gevonden.", "hoe de student redeneert, niet in niveaus. Is er geen eerder"):
            self.assertIn(part, ai_advice.SYSTEM)
        self.assertTrue(ai_advice.SYSTEM.startswith(ai_advice.SYSTEM_067.split("5.")[0][:200]))

    def test_explanation(self):
        from tests.test_ai_advice import FakeOllama
        with FakeOllama():
            card = self.card().get_data(as_text=True)
        self.assertIn("2 eerdere evaluaties van dezelfde vaardigheden in dit semester", card)
        self.assertIn("de bewijsstukken die de student toen noemde", card)


class TestExtendOwnInstruction(AdviceCase):   # F7
    def after_update(self, text):
        with db.connect(self.db_path) as conn:
            conn.execute("DELETE FROM settings WHERE key IN (?, ?)", (ai_advice.S_PROMPT_EXTENDED, ai_advice.S_PREVIOUS_PROMPT))
        conn.close()
        db.set_setting(self.db_path, ai_advice.S_PROMPT, text)
        db.init_db(self.db_path)
        return ai_advice.system_prompt(self.db_path), db.get_setting(self.db_path, ai_advice.S_PREVIOUS_PROMPT)

    def test_standard_067_with_own_rules_gets_chapter_5(self):
        own = ai_advice.SYSTEM_067.replace("\n", "\r\n") + "\r\n\r\nStijlregels:\r\n- Schrijf kort."
        now, previous = self.after_update(own)
        self.assertEqual(now, ai_advice.SYSTEM + "\n\nStijlregels:\n- Schrijf kort.")
        self.assertEqual(previous, own.replace("\r\n", "\n"))
        self.assertIn("Je vorige opdracht", self.client.get("/instellingen/ai-advies").get_data(as_text=True))
        # Once: a second start changes nothing.
        db.set_setting(self.db_path, ai_advice.S_PROMPT, own)
        db.init_db(self.db_path)
        self.assertEqual(ai_advice.system_prompt(self.db_path), own)

    def test_only_the_standard_067_becomes_the_standard(self):
        now, _ = self.after_update(ai_advice.SYSTEM_067)
        self.assertEqual(now, ai_advice.SYSTEM)
        self.assertFalse(db.get_setting(self.db_path, ai_advice.S_PROMPT))

    def test_an_own_instruction_stays(self):
        self.assertEqual(self.after_update("Mijn eigen opdracht."), ("Mijn eigen opdracht.", None))
