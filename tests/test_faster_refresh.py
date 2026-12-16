"""Tests for spec 047: Verversen skips students whose reviews and requests did not change.
A fake Portflow that counts the calls; no real calls."""

import unittest
from unittest import mock

from dashboard import portflow_api
from dashboard.portflow_fetch import S_LAST_CHANGED, is_unchanged, portfolio_signature
from tests.test_fetch import NOW, FetchTestCase, item
from tests.test_submitted_to import request

EARLIER = "2026-11-08T10:00:00+00:00"


def review(rid, updated="2026-11-01T10:00:00Z"):
    return {"id": rid, "updated_at": updated}


class TestSignature(unittest.TestCase):   # F1-F3: the decision in one place
    def test_same_lists_in_another_order_give_the_same_fingerprint(self):
        a = portfolio_signature([review(1), review(2)], [request(7), request(8)])
        b = portfolio_signature([review(2), review(1)], [request(8), request(7)])
        self.assertEqual(a, b)

    def test_every_change_gives_another_fingerprint(self):
        base = portfolio_signature([review(1)], [request(7, not_started=1)])
        for reviews, requests in (
                ([review(1, "2026-11-02T10:00:00Z")], [request(7, not_started=1)]),   # level changed afterwards
                ([], [request(7, not_started=1)]),                                     # review removed
                ([review(1), review(2)], [request(7, not_started=1)]),                 # review added
                ([review(1)], [request(7, denied=1)]),                                 # F2: colleague denied
                ([review(1)], [request(7, in_progress=1)]),                            # F2: colleague started
                ([review(1)], [request(7, not_started=1), request(8)])):               # F2: new request
            self.assertNotEqual(portfolio_signature(reviews, requests), base)

    def test_unusable_list_gives_no_fingerprint(self):   # F3
        self.assertIsNone(portfolio_signature(None, []))
        self.assertIsNone(portfolio_signature([], None))
        self.assertIsNone(portfolio_signature([{"id": "x"}], []))
        self.assertIsNone(portfolio_signature([], ["not a request"]))

    def test_skip_only_when_fetched_and_every_portfolio_is_equal(self):
        student = {"fetched_at": EARLIER, "portfolios": [1, 2], "signatures": {1: "a", 2: "b"}}
        self.assertTrue(is_unchanged(student, {1: "a", 2: "b"}))
        self.assertFalse(is_unchanged(student, {1: "a", 2: "c"}))
        self.assertFalse(is_unchanged(student, {1: "a", 2: None}))
        self.assertFalse(is_unchanged(dict(student, fetched_at=None), {1: "a", 2: "b"}))
        self.assertFalse(is_unchanged(dict(student, signatures={1: None, 2: None}), {1: None, 2: None}))


class SkipCase(FetchTestCase):
    def setUp(self):
        super().setUp()
        self.students = {}
        for number, name in enumerate(("Anna de Boer", "Bram Visser", "Cas Jansen"), start=1):
            portfolio = 100 + number
            self.students[portfolio] = self.add_student(name, [portfolio], 10 + number)
            self.skill_goals(portfolio)
            self.api.items[(portfolio, 1)] = (200, [item("self", "b", "2026-11-20", rid=portfolio)])
            self.api.reviews_by_portfolio[portfolio] = (200, [review(portfolio)])
            self.api.requests_by_portfolio[portfolio] = (200, [request(portfolio, submitted=2)])
        self.fetcher.start()   # the first round: everyone fully, fingerprints stored
        self.api.calls.clear()

    def calls(self, kind):
        return sorted(c[1] for c in self.api.calls if c[0] == kind)


class TestSkipping(SkipCase):
    def test_acceptance_only_the_changed_student(self):   # F1
        self.api.reviews_by_portfolio[102] = (200, [review(102, "2026-11-30T09:00:00Z")])
        self.fetcher.start()
        self.assertEqual(self.calls("reviews"), [101, 102, 103])    # everyone checked
        self.assertEqual(self.calls("requests"), [101, 102, 103])   # once each, also for 102 (reused)
        self.assertEqual(self.calls("goals"), [102])                 # only the changed student fully
        self.assertEqual(self.fetcher.skipped, 2)

    def test_nothing_changed_costs_two_calls_per_portfolio(self):   # F1
        self.fetcher.start()
        self.assertEqual(len(self.api.calls), 6)
        self.assertEqual(self.sql("SELECT COUNT(*) FROM evaluations"), [(3,)])   # data stays

    def test_removed_review_fetches_the_student_and_the_evaluation_goes(self):   # F1
        self.api.reviews_by_portfolio[101] = (200, [])
        self.api.items[(101, 1)] = (200, [])
        self.fetcher.start()
        self.assertEqual(self.sql("SELECT COUNT(*) FROM evaluations WHERE student_id = ?", (self.students[101],)), [(0,)])

    def test_new_portfolio_fetches_the_student(self):   # F1
        self.sql("INSERT INTO student_portfolios (student_id, portfolio_id) VALUES (?, 201)", (self.students[101],))
        self.fetcher.start()
        self.assertEqual(self.calls("goals"), [101, 201])

    def test_never_fetched_student_is_fetched_fully(self):   # F1
        self.sql("UPDATE students SET fetched_at = NULL WHERE id = ?", (self.students[103],))
        self.fetcher.start()
        self.assertEqual(self.calls("goals"), [103])

    def test_student_fetched_by_an_older_version_is_fetched_fully(self):   # spec 076
        # Never fetched fully by this version (seen_at empty), or fetched by an older version since.
        self.sql("UPDATE students SET seen_at = NULL WHERE id = ?", (self.students[101],))
        self.sql("UPDATE students SET fetched_at = '2099-01-01T00:00:00+00:00' WHERE id = ?", (self.students[102],))
        self.fetcher.start()
        self.assertEqual(self.calls("goals"), [101, 102])
        self.api.calls.clear()
        self.fetcher.start()
        self.assertEqual(self.calls("goals"), [])   # now up to date

    def test_error_in_a_list_fetches_fully(self):   # F3
        self.api.reviews_by_portfolio[101] = (500, None)
        self.api.requests_by_portfolio[102] = (0, None)
        self.fetcher.start()
        self.assertEqual(self.calls("goals"), [101, 102])
        self.assertEqual(self.calls("requests"), [101, 102, 102, 103])   # 102 asked again after the failure

    def test_401_in_the_check_stops_the_round(self):   # F3
        self.api.reviews_by_portfolio[101] = (401, None)
        self.fetcher.start()
        self.assertTrue(self.connection.unauthorized)
        self.assertEqual(self.calls("goals"), [])
        self.assertEqual(self.sql("SELECT COUNT(*) FROM evaluations"), [(3,)])

    def test_failed_full_fetch_clears_the_fingerprint(self):   # F3
        self.api.reviews_by_portfolio[101] = (200, [review(101, "2026-11-30T09:00:00Z")])
        self.api.goals_by_portfolio[101] = (500, None)
        self.fetcher.start()
        self.assertEqual(self.sql("SELECT signature FROM student_portfolios WHERE portfolio_id = 101"), [(None,)])
        self.skill_goals(101)
        self.api.calls.clear()
        self.fetcher.start()   # nothing changed since, but the last full fetch failed
        self.assertEqual(self.calls("goals"), [101])

    def test_shift_click_fetches_everyone_fully(self):   # F4
        self.fetcher.start(full=True)
        self.assertEqual(self.calls("goals"), [101, 102, 103])
        self.fetcher.start([self.students[101]], screen=True, full=True)   # the same students as a normal round
        self.assertEqual(self.calls("goals"), [101, 101, 102, 103])

    def test_skipped_student_gets_a_new_fetch_moment(self):   # F5
        self.sql("UPDATE students SET fetched_at = ?", (EARLIER,))
        self.fetcher.start()
        self.assertEqual(self.sql("SELECT DISTINCT fetched_at FROM students"), [(NOW.isoformat(),)])


class TestColleague(SkipCase):   # F2, with spec 046
    def status(self):
        return self.sql("SELECT review_request_status FROM evaluations WHERE student_id = ?", (self.students[101],))[0][0]

    def test_acceptance_denied_by_a_colleague(self):
        self.api.requests_by_portfolio[101] = (200, [request(101, not_started=1)])
        self.fetcher.start()
        self.assertEqual(self.status(), "not_started")
        self.api.requests_by_portfolio[101] = (200, [request(101, denied=1)])   # no new review
        self.fetcher.start()
        self.assertEqual(self.status(), "denied")

    def test_acceptance_mine_done_colleague_open_stays_open(self):
        self.api.invitations = [{"review_request_id": 101, "status": "submitted"}]   # my part is done
        self.api.requests_by_portfolio[101] = (200, [request(101, not_started=1, submitted=2)])
        self.fetcher.start()
        self.api.calls.clear()
        self.fetcher.start()   # nothing changed: skipped, and the status is not overwritten
        self.assertEqual(self.calls("goals"), [])
        self.assertEqual(self.status(), "not_started")


class TestButton(SkipCase):   # F6
    def test_texts_during_and_after_a_round(self):
        self.fetcher.running, self.fetcher.total, self.fetcher.done = True, 30, 12
        self.assertEqual(self.fetcher.status()["text"], "Controleren… 12 van 30")
        self.fetcher.full = True
        self.assertEqual(self.fetcher.status()["text"], "Ophalen… 12 van 30 studenten")
        self.fetcher.running = False

        self.fetcher.start()
        self.assertTrue(self.fetcher.status()["text"].endswith(" · niets nieuw"))
        self.api.reviews_by_portfolio[101] = (200, [])
        self.fetcher.start()
        self.assertTrue(self.fetcher.status()["text"].endswith(" · 1 nieuw"))
        self.fetcher.start(full=True)
        self.assertEqual(self.fetcher.status()["text"].count("·"), 0)
        self.assertEqual(self.sql("SELECT value FROM settings WHERE key = ?", (S_LAST_CHANGED,)), [("",)])

    def test_failed_student_does_not_count_as_new(self):
        self.api.reviews_by_portfolio[101] = (200, [])
        self.api.goals_by_portfolio[101] = (500, None)
        self.fetcher.start()
        self.assertIn(" · niets nieuw", self.fetcher.status()["text"])


class TestPages(unittest.TestCase):   # technical requirement: stop at a short page
    def test_short_page_is_the_last_one(self):
        with mock.patch.object(portflow_api, "_get_json_with_retry", return_value=(200, [{"id": 1}, {"id": 2}])) as get:
            self.assertEqual(portflow_api.get_all_pages("/x", "token"), (200, [{"id": 1}, {"id": 2}]))
        self.assertEqual(get.call_count, 1)

    def test_full_page_asks_for_the_next(self):
        pages = [(200, [{"id": n} for n in range(50)]), (200, [{"id": 50}])]
        with mock.patch.object(portflow_api, "_get_json_with_retry", side_effect=pages) as get:
            status, items = portflow_api.get_all_pages("/x?a=1", "token")
        self.assertEqual((status, len(items), get.call_count), (200, 51, 2))
        self.assertIn("?a=1&page=2&per_page=50", get.call_args_list[1].args[0])

    def test_error_on_a_later_page(self):
        pages = [(200, [{"id": n} for n in range(50)]), (500, None)]
        with mock.patch.object(portflow_api, "_get_json_with_retry", side_effect=pages):
            self.assertEqual(portflow_api.get_all_pages("/x", "token"), (500, None))


if __name__ == "__main__":
    unittest.main()
