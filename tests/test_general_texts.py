"""Tests for spec 037, F7-F10: the general texts of an evaluation request (the note of the request
and the general comment of every review). Invented names and texts; a fake Portflow."""

import unittest

from dashboard import evaluation_page, evaluation_panel, hide_names
from dashboard.portflow_fetch import has_text, parse_request_notes, parse_review_comments
from tests.test_ai_advice import AdviceCase
from tests.test_evaluation_page import END, START, TODAY, MENTION, PageCase
from tests.test_evaluation_panel import PanelCase
from tests.test_faster_refresh import SkipCase
from tests.test_submitted_to import request


def review(rid, request_id, role="self", comment="<p>Algemeen</p>", name="Anna de Boer",
           submitted="2026-11-25T10:00:00Z", updated="2026-11-01T10:00:00Z"):
    """A review as GET /portfolios/{id}/progress-review/reviews gives it (API §4.15)."""
    return {"id": rid, "role": role, "scored": True, "comment": comment, "updated_at": updated,
            "created_at": submitted, "reviewer": {"id": 5, "name": name},
            "invitation": {"review_request_id": request_id, "submitted_at": submitted, "status": "submitted"}}


class TestParsing(unittest.TestCase):   # F7
    def test_has_text(self):
        self.assertFalse(has_text(None))
        self.assertFalse(has_text("<p></p>"))
        self.assertFalse(has_text("<p>&nbsp; </p>"))
        self.assertTrue(has_text("<p>x</p>"))

    def test_notes_only_with_text(self):
        rows = parse_request_notes([dict(request(7), note="<p>Zie mijn retro</p>"), dict(request(8), note="<p></p>"),
                                    dict(request(9), note=None), "geen verzoek"])
        self.assertEqual(rows, [{"review_request_id": 7, "note": "<p>Zie mijn retro</p>"}])

    def test_comments_with_request_role_author_and_date(self):
        rows = parse_review_comments([review(1, 7), review(2, 7, "coach", "<p>Goed</p>", "Joost Visser"),
                                      review(3, 7, comment="<p></p>"), {"id": 4, "comment": "<p>x</p>"}, "x"])
        self.assertEqual([(r["review_id"], r["review_request_id"], r["role"], r["author"]) for r in rows],
                         [(1, 7, "self", "Anna de Boer"), (2, 7, "coach", "Joost Visser")])
        self.assertEqual(rows[0]["date"], "2026-11-25T10:00:00Z")


class TestFetchRound(SkipCase):   # F7
    def texts(self):
        return (self.sql("SELECT review_request_id, note FROM request_notes ORDER BY review_request_id"),
                self.sql("SELECT review_id, review_request_id, role, text FROM review_comments ORDER BY review_id"))

    def test_stored_also_for_an_unchanged_student(self):
        self.api.requests_by_portfolio[101] = (200, [dict(request(101, submitted=2), note="<p>Lees eerst dit</p>")])
        self.api.reviews_by_portfolio[101] = (200, [review(101, 101, comment="<p>Mijn reflectie</p>")])
        self.fetcher.start()
        self.assertEqual(self.texts(), ([(101, "<p>Lees eerst dit</p>")], [(101, 101, "self", "<p>Mijn reflectie</p>")]))

    def test_replaced_per_portfolio_and_kept_after_a_failure(self):
        self.api.reviews_by_portfolio[101] = (200, [review(101, 101, comment="<p>Eerste</p>")])
        self.api.reviews_by_portfolio[102] = (200, [review(102, 102, comment="<p>Tweede</p>")])
        self.fetcher.start()
        self.api.reviews_by_portfolio[101] = (200, [review(101, 101, comment="<p>Aangepast</p>")])
        self.api.reviews_by_portfolio[102] = (500, None)
        self.fetcher.start()
        self.assertEqual([r[3] for r in self.texts()[1]], ["<p>Aangepast</p>", "<p>Tweede</p>"])

    def test_no_extra_calls(self):
        self.fetcher.start()
        self.assertEqual(len(self.api.calls), 6)   # reviews and requests per portfolio, as before


class TestPanel(PanelCase):   # F8
    def setUp(self):
        super().setUp()
        with self.conn:
            self.conn.execute("INSERT INTO request_notes (review_request_id, student_id, portfolio_id, note) "
                              "VALUES (7, 1, 101, '<p>Zie mijn <b>retro</b></p>')")
            self.conn.executemany(
                "INSERT INTO review_comments (review_id, student_id, portfolio_id, review_request_id, role, author, "
                "date, text) VALUES (?, 1, 101, 7, ?, ?, ?, ?)",
                [(2, "coach", "Joost Visser", "2026-10-01T09:00:00Z", "<p>Algemeen goed</p>"),
                 (1, "self", "Lotte Bakker", "2026-09-22T09:00:00Z", "<p>Ik reflecteer<script>x()</script></p>")])

    def test_acceptance_general_texts_above_the_skills(self):
        html = self.panel("verzoeken=7")
        self.assertIn("Algemene toelichting", html)
        self.assertIn("Lotte Bakker</strong> · toelichting bij het verzoek", html)
        self.assertIn("Zie mijn <strong>retro</strong>", html)
        self.assertIn("Lotte Bakker</strong> · zelfevaluatie · 22-9-2026", html)
        self.assertIn("Joost Visser</strong> · gildemeester · 1-10-2026", html)   # both; OC and KO are product skills
        self.assertNotIn("<script", html)
        order = [html.index(t) for t in ("Zie mijn", "Ik reflecteer", "Algemeen goed", "Overzicht creëren")]
        self.assertEqual(order, sorted(order))   # note, student, assessor, then the skills

    def test_nothing_extra_without_texts(self):
        html = self.panel("verzoeken=9")
        self.assertNotIn("Algemene toelichting", html)

    def test_note_of_a_request_to_the_user_before_the_next_refresh(self):
        with self.conn:
            self.conn.execute("INSERT INTO received_requests (review_request_id, title, status, note) "
                              "VALUES (9, 'Plannen', 'scored', '<p>Mijn planning</p>')")
        self.assertIn("Mijn planning", self.panel("verzoeken=9"))

    def test_role_follows_the_skills_of_the_request(self):
        general = evaluation_panel.general_texts(self.conn, 1, 7, ["PL"], "Lotte Bakker")["general"]
        self.assertEqual([g["role"] for g in general], ["zelfevaluatie", "coach"])
        general = evaluation_panel.general_texts(self.conn, 1, 7, ["OC", "PL"], "Lotte Bakker")["general"]
        self.assertEqual(general[1]["role"], "gildemeester en coach")

    def test_hide_names(self):   # F5
        with self.conn:
            self.conn.execute("INSERT INTO review_comments (review_id, student_id, portfolio_id, review_request_id, "
                              "role, author, date, text) VALUES (3, 1, 101, 7, 'teacher', 'Pim Medestudent', '', '<p>x</p>')")
        self.assertIn("Pim Medestudent", hide_names.numbers(self.conn))


class TestEvaluationPage(PageCase):   # F9
    def setUp(self):
        super().setUp()
        with self.conn:
            self.conn.execute("INSERT INTO review_comments (review_id, student_id, portfolio_id, review_request_id, "
                              "role, author, date, text) VALUES (1, 1, 101, 70, 'self', 'Lotte Bakker', ?, ?)",
                              ("2026-11-25T10:00:00Z", "<p>Zie ook " + MENTION.format(id=503, label="Planning oud") + "</p>"))

    def test_general_comment_under_the_note_with_mention_as_link(self):
        html = self.page().get_data(as_text=True)
        self.assertIn("Algemene toelichting bij de evaluatie", html)
        self.assertLess(html.index("Toelichting van de student"), html.index("Algemene toelichting bij de evaluatie"))
        self.assertIn("Lotte Bakker</strong> · zelfevaluatie · 25-11-2026", html)
        data = evaluation_page.build(self.conn, 70, TODAY, START, END, mention=lambda eid, label: f"/bewijs/{eid}")
        self.assertIn('href="/bewijs/503"', data["request"]["general"][0]["text"])

    def test_note_of_a_request_to_someone_else(self):
        with self.conn:
            self.conn.execute("INSERT INTO evaluations (student_id, skill, kind, level, date, review_request_id, "
                              "review_request_title, review_request_status) VALUES (2, 'OC', 'self', '1', ?, 85, "
                              "'OC 1', 'not_started')", (TODAY.isoformat(),))
            self.conn.execute("INSERT INTO request_notes (review_request_id, student_id, portfolio_id, note) "
                              "VALUES (85, 2, 202, '<p>Voor de coach</p>')")
        request = evaluation_page.build(self.conn, 85, TODAY, START, END)["request"]
        self.assertTrue(request["note_known"])
        self.assertIn("Voor de coach", request["note"])


class TestAdvice(AdviceCase):   # F10
    def test_general_comment_goes_to_the_ai_with_names_replaced(self):
        with self.conn:
            self.conn.execute("INSERT INTO review_comments (review_id, student_id, portfolio_id, review_request_id, "
                              "role, author, date, text) VALUES (1, 1, 101, 70, 'self', 'Lotte Bakker', '', "
                              "'<p>Mijn reflectie op plannen</p>')")
        head = self.material()["head"]
        self.assertIn("Algemene toelichting bij de evaluatie, door Lotte Bakker (zelfevaluatie):\nMijn reflectie op plannen", head)


if __name__ == "__main__":
    unittest.main()
