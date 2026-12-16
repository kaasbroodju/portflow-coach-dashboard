"""Tests for the movable divider on the evaluation page (spec 078). Invented names and data."""

from dashboard import db, reset
from tests.test_evaluation_page import PageCase


class TestEvaluationSplit(PageCase):
    def html(self):
        return self.page().get_data(as_text=True)

    def test_default_is_70_30(self):   # F1, F3: spec 055 F1 as the default
        html = self.html()
        self.assertIn('style="--eval-left: 70.0" data-eval-split', html)
        self.assertIn('role="separator"', html)
        self.assertIn('data-action="/evaluaties/verdeling"', html)
        self.assertIn('aria-valuenow="70"', html)

    def test_saved_and_shown_on_every_evaluation(self):   # F3: in the HTML, so no jump when loading
        response = self.client.post("/evaluaties/verdeling", data={"links": "52.34"}, headers={"X-Fetch": "1"})
        self.assertEqual(response.status_code, 204)
        self.assertEqual(db.get_setting(self.db_path, db.S_EVALUATION_SPLIT), "52.3")
        self.assertIn('style="--eval-left: 52.3" data-eval-split', self.html())
        self.assertIn('style="--eval-left: 52.3" data-eval-split', self.page(80).get_data(as_text=True))

    def test_invalid_value_is_refused(self):
        for value in ("", "abc", "5", "99", "nan"):
            self.assertEqual(self.client.post("/evaluaties/verdeling", data={"links": value}).status_code, 400, value)
        self.assertIsNone(db.get_setting(self.db_path, db.S_EVALUATION_SPLIT))

    def test_invalid_stored_value_becomes_default(self):
        for value in ("abc", "200", "nan"):
            db.set_setting(self.db_path, db.S_EVALUATION_SPLIT, value)
            self.assertEqual(db.evaluation_split(self.db_path), 70.0, value)

    def test_kept_by_delete_everything(self):   # F3
        self.assertIn(db.S_EVALUATION_SPLIT, reset.KEPT_SETTINGS)
