"""Tests for spec 052: Te beoordelen door mij and door collega on the page Evaluaties. Invented names."""

import re
from datetime import date

from dashboard import requests_to_review
from tests.test_submitted_to import PageCase


class TestColleagueRequests(PageCase):
    def setUp(self):
        super().setUp()
        # Request 8 (PL, to a colleague) also asks for KO; request 9 lies with a colleague too, longer.
        self.add("KO", "self", "2026-10-06", rid=8, status="submitted")
        self.add("BD", "self", "2026-09-28", rid=9, status="submitted", title="BD eerste keer")
        conn = self.conn()
        with conn:
            conn.execute("UPDATE evaluations SET open_reviewers = ? WHERE review_request_id = 8", ('["Ruben de Haan"]',))
        conn.close()

    def card(self, html, title):
        return html.split(f">{title}")[1].split("</section>")[0]

    def test_titles(self):   # F1, F2
        html = self.html("/evaluaties?wie=iedereen")
        self.assertIn('id="to-review-title">Te beoordelen door mij', html)
        self.assertIn('id="colleague-title">Te beoordelen door collega <span class="muted">· 2</span>', html)
        self.assertLess(html.index("Te beoordelen door mij"), html.index("Te beoordelen door collega"))

    def test_one_line_per_request_oldest_first(self):   # F2, F4, F5
        items = requests_to_review.colleague_requests([self.row()], date(2026, 10, 11))
        self.assertEqual([(i["id"], i["skills"]) for i in items], [(9, ["BD"]), (8, ["KO", "PL"])])
        self.assertEqual(items[1]["with"], "bij Ruben de Haan")
        self.assertEqual(items[0]["with"], "bij een collega")
        self.assertEqual(items[1]["waiting"], "5 dagen")
        self.assertEqual(items[1]["title"], "Verzoek")

    def test_not_the_ones_to_me(self):   # buiten scope: blue stays in "door mij"
        items = requests_to_review.colleague_requests([self.row()], date(2026, 10, 11))
        self.assertNotIn(7, [i["id"] for i in items])

    def test_clickable_and_with_names(self):   # F4, F6
        card = self.card(self.html("/evaluaties?wie=iedereen"), "Te beoordelen door collega")
        self.assertIn('href="/evaluaties/8"', card)
        self.assertIn('href="/evaluaties/9"', card)
        self.assertIn('<span class="to-review-with">bij Ruben de Haan</span>', card)
        self.assertEqual(re.findall(r'class="skill-code"[^>]*>([A-Z]+)<', card), ["BD", "KO", "PL"])

    def test_follows_who(self):   # F3
        conn = self.conn()
        with conn:
            conn.execute("UPDATE students SET is_hidden = 1 WHERE id = 1")
            conn.execute("INSERT INTO settings (key, value) VALUES ('requests_last_fetched', '2026-10-11T08:00:00+00:00')")
        conn.close()
        card = self.card(self.html("/evaluaties?wie=zichtbaar"), "Te beoordelen door collega")
        self.assertIn("Er liggen geen evaluatieverzoeken van deze studenten bij een collega.", card)
        self.assertIn('href="/evaluaties/8"', self.card(self.html("/evaluaties?wie=iedereen"), "Te beoordelen door collega"))


class TestEmpty(PageCase):   # F7
    def card(self):
        html = self.html("/evaluaties?wie=iedereen")
        return html.split(">Te beoordelen door collega")[1].split("</section>")[0]

    def test_never_fetched_and_none(self):
        conn = self.conn()
        with conn:
            conn.execute("DELETE FROM evaluations WHERE review_request_id = 8")
        conn.close()
        self.assertIn('verschijnen hier na "Verversen"', self.card())
        conn = self.conn()
        with conn:
            conn.execute("INSERT INTO settings (key, value) VALUES ('requests_last_fetched', '2026-10-11T08:00:00+00:00')")
        conn.close()
        self.assertIn("Er liggen geen evaluatieverzoeken van deze studenten bij een collega.", self.card())
