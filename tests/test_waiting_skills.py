"""An open request whose self-evaluation has no level, or is not finished yet, still shows which skills
wait for an assessment (voortgangsregels.md#openstaand). Portflow then gives no self-evaluation per skill;
the skills come from the request itself (API §4.14, `criteria`). All names are invented."""

import unittest
from datetime import date

from dashboard import progress
from dashboard.portflow_fetch import missing_self_rows, request_skills
from tests.test_fetch import FetchTestCase, item
from tests.test_submitted_to import request

PERIOD = (date(2026, 9, 1), date(2027, 1, 31))


def results(*names, rid=7, student_status="submitted", excluded=()):
    """A request as GET …/progress-review/requests/{id}/results gives it (API §4.14)."""
    return {"id": rid, "title": "SW en OC evaluatie", "created_at": "2026-11-20T09:14:38.478Z",
            "requester": {"id": 11, "name": "Sem Bakker"},
            "reviewers": [{"reviewer": {"id": 11, "name": "Sem Bakker"}, "status": student_status},
                          {"reviewer": {"id": 30, "name": "Ruben de Haan"}, "status": "not_started"}],
            "criteria": [{"id": i, "name": name, "type": "goal", "excluded": name in excluded,
                          "aggregated_scores": [], "sub_criteria": []} for i, name in enumerate(names)]}


class TestRequestSkills(unittest.TestCase):
    def test_skills_of_the_request(self):
        self.assertEqual(request_skills(results("Samenwerken", "Overzicht creëren", "Semester roadmap")), ["SW", "OC"])
        self.assertEqual(request_skills(results("Samenwerken", "Plannen", excluded=("Plannen",))), ["SW"])
        self.assertEqual(request_skills(None), [])
        self.assertEqual(request_skills({"criteria": None}), [])

    def test_only_the_missing_skills(self):
        present = [{"skill": "OC", "kind": "self", "review_request_id": 7}]
        rows = missing_self_rows(present, 7, results("Samenwerken", "Overzicht creëren"), "not_started")
        self.assertEqual([(r["skill"], r["level"], r["date"], r["review_request_status"]) for r in rows],
                         [("SW", None, "2026-11-20", "not_started")])
        self.assertEqual(rows[0]["review_request_title"], "SW en OC evaluatie")


class TestFetch(FetchTestCase):
    def setUp(self):
        super().setUp()
        self.student = self.add_student("Sem Bakker", [101], 11)
        self.skill_goals(101)   # OC (goal 1) and KPM (goal 2)

    def cells(self):
        rows = [dict(zip(("skill", "kind", "level", "date", "review_request_id", "review_request_status"), r))
                for r in self.sql("SELECT skill, kind, level, date, review_request_id, review_request_status "
                                  "FROM evaluations WHERE student_id = ?", (self.student,))]
        return progress.student_progress(rows, semester=3, period=PERIOD, requests_to_me={7}).cells

    def test_bug_1_handed_in_without_a_level(self):
        # The student handed in, but chose no level: Portflow gives no self-evaluation on the goal.
        self.api.requests_by_portfolio[101] = (200, [request(7, not_started=1, submitted=1)])
        self.api.results[7] = (200, results("Overzicht creëren"))
        self.fetcher.start()
        cell = self.cells()["OC"]
        self.assertEqual(cell.text, "?")
        self.assertTrue(cell.pending.to_me)
        self.assertEqual(self.sql("SELECT open_reviewers FROM evaluations WHERE student_id = ?", (self.student,)),
                         [('["Ruben de Haan"]',)])

    def test_bug_2_self_evaluation_not_finished(self):
        # Sent to the coach while the student's own part is still in progress.
        self.api.requests_by_portfolio[101] = (200, [request(7, not_started=1, in_progress=1, submitted=0)])
        self.api.results[7] = (200, results("Overzicht creëren", "Kwalitatief Product Maken", student_status="in_progress"))
        self.fetcher.start()
        cells = self.cells()
        self.assertEqual((cells["OC"].text, cells["KPM"].text), ("?", "?"))

    def test_no_double_row_when_the_self_evaluation_is_there(self):
        self.api.items[(101, 1)] = (200, [item("self", "b", "2026-11-21", rid=7)])
        self.api.requests_by_portfolio[101] = (200, [request(7, not_started=1, submitted=1)])
        self.api.results[7] = (200, results("Overzicht creëren", "Kwalitatief Product Maken"))
        self.fetcher.start()
        self.assertEqual(self.sql("SELECT skill, level FROM evaluations WHERE student_id = ? ORDER BY skill", (self.student,)),
                         [("KPM", None), ("OC", "1")])

    def test_a_closed_request_adds_nothing(self):
        self.api.requests_by_portfolio[101] = (200, [request(7, submitted=2)])
        self.api.results[7] = (200, results("Overzicht creëren"))
        self.fetcher.start()
        self.assertEqual(self.sql("SELECT COUNT(*) FROM evaluations WHERE student_id = ?", (self.student,)), [(0,)])
        self.assertIsNone(self.cells()["OC"].pending)

    def test_failed_results_call_adds_nothing(self):
        self.api.requests_by_portfolio[101] = (200, [request(7, not_started=1, submitted=1)])
        self.api.results[7] = (500, None)
        self.fetcher.start()
        self.assertEqual(self.sql("SELECT COUNT(*) FROM evaluations WHERE student_id = ?", (self.student,)), [(0,)])


if __name__ == "__main__":
    unittest.main()
