"""Tests for spec 080: feedback requests to the user. A fake Portflow; nothing goes to Portflow.
Invented names."""

import json
import sqlite3
import tempfile
import unittest
from datetime import date, datetime, timezone
from pathlib import Path
from unittest import mock

from dashboard import create_app, feedback_requests as fr, hide_names
from dashboard.portflow_connection import PortflowConnection
from dashboard.portflow_fetch import Fetcher

NOW = datetime(2026, 12, 16, 12, 0, tzinfo=timezone.utc)
ME = 500


def invitation(iid, rid, day, completed=False, kind="EvidenceVersion", resource=900, name="Pitch opdrachtgever",
               student="Sanne de Vries", student_id=11, portfolio=101):
    return {"id": iid, "portfolio_id": portfolio, "recipient_id": ME, "completed": completed, "created_at": f"{day}T10:00:00Z",
            "request": {"id": rid, "comment_id": rid * 10, "portfolio_owner_id": student_id, "portfolio_owner_name": student,
                        "portfolio_id": portfolio, "resource_id": resource, "resource_name": name,
                        "resource_type": kind, "suggested_due_date": None}}


def comment(cid, day, author, author_id, role="student", kind="comment", children=0, text="<p>Mooi</p>", request=None,
            parent=None):
    c = {"id": cid, "parent_id": parent, "comment_type": kind, "text": text, "created_at": f"{day}T11:00:00Z",
         "created_by_role": role, "created_by": {"id": author_id, "name": author}, "child_count": children,
         "commentable_type": "Evidence", "commentable_id": 77, "evidence_version": {"evidence_id": 77, "version_number": 2}}
    if request is not None:
        c["feedback_request"] = request
    return c


class FakeApi:
    """Two open requests (one on evidence with a colleague who answered, one on a collection) and two
    completed ones: 10 days old and 40 days old."""

    def __init__(self):
        self.calls = []
        self.answer_status = 201
        self.open = [invitation(1, 71, "2026-12-10"),
                     invitation(2, 72, "2026-12-01", kind="Collection", resource=300, name="Afstuderen", student="Tim Bakker",
                                student_id=12, portfolio=102)]
        self.done = [invitation(3, 73, "2026-12-06", completed=True, student="Noor Smit", student_id=13, portfolio=103),
                     invitation(4, 74, "2026-11-06", completed=True)]

    def feedback_invitations(self, token, completed, first_page_only=False, **retry):
        self.calls.append(("list", completed))
        return 200, [dict(i) for i in (self.done if completed else self.open)]

    def comment(self, token, portfolio_id, comment_id):
        self.calls.append(("comment", comment_id))
        return 200, {"id": comment_id, "commentable_type": "Evidence", "commentable_id": 77}

    def _question(self, rid, goals, invitees, children):
        request = {"id": rid, "goals": goals, "invitees": [{"id": p, "name": n, "current_role": r} for p, n, r, _ in invitees],
                   "invitations": [{"id": p, "recipient_id": p, "completed": c} for p, _, _, c in invitees]}
        return comment(rid * 10, "2026-12-10", "Sanne de Vries", 11, kind="feedback_request", children=children,
                       text="<p>Hoe vind je mijn pitch?</p>", request=request)

    def evidence_comments(self, token, portfolio_id, evidence_id, **retry):
        self.calls.append(("evidence_comments", portfolio_id, evidence_id))
        if portfolio_id == 101:
            goals = [{"id": 5, "goal_id": 50, "name": "Boodschap Delen", "nickname": "2.2-BD", "sub_goals": []},
                     {"id": 4, "goal_id": 40, "name": "Overzicht creëren", "sub_goals": [{"id": 41}]}]
            return 200, [self._question(71, goals, [(ME, "Pim Docent", "coach", False), (600, "Ruud Collega", "assessor", True)], 1),
                         comment(800, "2026-12-11", "Ruud Collega", 600, role="assessor", children=1),
                         comment(801, "2026-12-01", "Iemand Eerder", 601)]   # before the question: not shown
        return 200, [self._question(73, [], [(ME, "Pim Docent", "coach", True)], 0)]

    def collection_comments(self, token, portfolio_id, collection_id, **retry):
        self.calls.append(("collection_comments", collection_id))
        return 403, None

    def comment_children(self, token, portfolio_id, comment_id, **retry):
        self.calls.append(("children", comment_id))
        if comment_id == 710:
            return 200, [comment(900, "2026-12-12", "Ruud Collega", 600, role="assessor", text="<p>Sterk begin</p>", parent=710)]
        return 200, [comment(901, "2026-12-12", "Sanne de Vries", 11, text="<p>Dank</p>", parent=800)]

    def answer_feedback_request(self, token, portfolio_id, request_id, body):
        self.calls.append(("answer", portfolio_id, request_id, body))
        return self.answer_status, {}

    def complete_feedback_invitation(self, token, invitation_id):
        self.calls.append(("complete", invitation_id))
        return 200, {}


class Case(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.db_path = str(Path(self.tmp.name) / "test.sqlite3")
        self.app = create_app(self.db_path)
        self.client = self.app.test_client()
        self.conn = sqlite3.connect(self.db_path)
        self.conn.row_factory = sqlite3.Row
        with self.conn:
            self.conn.execute("INSERT INTO staff (id, name, is_coach) VALUES (1, 'Pim Docent', 1)")
            self.conn.execute("INSERT INTO students (id, name, semester, portflow_user_id, coach_id) VALUES (1, 'Sanne de Vries', 3, 11, 1)")
            self.conn.execute("INSERT INTO settings (key, value) VALUES ('portflow_user_name', 'Pim Docent')")
        self.api = FakeApi()

    def fetch(self):
        return fr.fetch(self.conn, "token", NOW, api=self.api)

    def tearDown(self):
        self.conn.close()
        self.tmp.cleanup()


class TestSetting(Case):   # F1
    def test_on_by_default_and_off_hides_the_menu_and_stops_fetching(self):
        self.assertTrue(fr.enabled(self.conn))
        self.assertIn(b'href="/feedback"', self.client.get("/").data)
        self.client.post("/instellingen/feedback", data={})
        self.assertFalse(fr.enabled(self.conn))
        self.assertNotIn(b'href="/feedback"', self.client.get("/").data)
        self.assertIn("staan uit", self.client.get("/feedback").get_data(as_text=True))
        fetcher = Fetcher(self.db_path, self.app.extensions["portflow"], api=self.api, now=lambda: NOW)
        fetcher._feedback_requests("token")
        self.assertEqual(self.api.calls, [])
        self.client.post("/instellingen/feedback", data={"aan": "1"})
        fetcher._feedback_requests("token")
        self.assertIn(("list", False), self.api.calls)

    def test_section_at_instellingen(self):
        page = self.client.get("/instellingen").get_data(as_text=True)
        self.assertIn("Feedbackverzoeken gebruiken", page)


class TestFetch(Case):   # F2, F9
    def test_open_and_recent_completed_ones_with_details(self):
        self.assertTrue(self.fetch())
        ids = [r[0] for r in self.conn.execute("SELECT invitation_id FROM feedback_invitations ORDER BY invitation_id")]
        self.assertEqual(ids, [1, 2, 3])   # 4 was asked 40 days ago
        row = self.conn.execute("SELECT * FROM feedback_invitations WHERE invitation_id = 1").fetchone()
        self.assertEqual((row["evidence_id"], row["version"]), (77, 2))
        self.assertIn("pitch", row["text"])
        self.assertEqual([g["code"] for g in json.loads(row["goals"])], ["OC", "BD"])   # in the order OC ... RE
        self.assertEqual([p["completed"] for p in json.loads(row["invitees"])], [False, True])
        kinds = [(m["comment_id"], m["kind"]) for m in self.conn.execute(
            "SELECT * FROM feedback_messages WHERE invitation_id = 1 ORDER BY comment_id")]
        self.assertEqual(kinds, [(800, "remark"), (900, "reply"), (901, "remark")])   # 801 was before the question

    def test_no_access_keeps_the_request_with_a_message(self):
        self.fetch()
        row = self.conn.execute("SELECT * FROM feedback_invitations WHERE invitation_id = 2").fetchone()
        self.assertIn("niet meer te openen", row["details_error"])

    def test_completed_details_only_once(self):
        self.fetch()
        self.api.calls.clear()
        self.fetch()
        self.assertNotIn(("evidence_comments", 103, 77), self.api.calls)   # completed and fetched before
        self.assertIn(("evidence_comments", 101, 77), self.api.calls)      # open: fetched every round

    def test_a_failed_list_keeps_what_was_stored(self):
        self.fetch()
        self.api.feedback_invitations = lambda *a, **k: (500, None)
        self.assertFalse(self.fetch())
        self.assertEqual(self.conn.execute("SELECT COUNT(*) FROM feedback_invitations").fetchone()[0], 3)

    def test_unauthorized(self):
        self.api.feedback_invitations = lambda *a, **k: (401, None)
        with self.assertRaises(fr.Unauthorized):
            self.fetch()

    def test_a_request_that_is_gone_takes_its_draft_along(self):
        self.fetch()
        with self.conn:
            self.conn.execute("INSERT INTO feedback_drafts VALUES (1, 'algemeen', 'tekst', '2026-12-16')")
        self.api.open = self.api.open[1:]
        self.fetch()
        self.assertEqual(self.conn.execute("SELECT COUNT(*) FROM feedback_drafts").fetchone()[0], 0)


class TestPages(Case):   # F3, F4, F5, F9, F10
    def setUp(self):
        super().setUp()
        self.fetch()

    def test_badge(self):
        self.assertEqual(fr.open_count(self.conn), 2)
        self.assertIn('title="2 feedbackverzoeken wachten op jouw antwoord">2<', self.client.get("/").get_data(as_text=True))

    def test_list(self):
        page = self.client.get("/feedback").get_data(as_text=True)
        self.assertIn("ook aan Ruud Collega (beantwoord)", page)
        self.assertIn("· collectie", page)
        self.assertIn("Afgerond", page)
        self.assertLess(page.index("Pitch opdrachtgever"), page.index("Afstuderen"))   # newest first
        self.assertIn("/feedback/3", page)   # completed, 10 days ago

    def test_one_request(self):
        page = self.client.get("/feedback/1").get_data(as_text=True)
        self.assertIn("Hoe vind je mijn pitch?", page)
        self.assertIn("Sterk begin", page)                      # the colleague's reply
        self.assertIn("Andere opmerkingen bij dit bewijsstuk", page)
        self.assertIn('name="tekst-doel-5"', page)               # a text box for BD
        self.assertIn("Versturen naar Portflow", page)
        self.assertIn("Volgende", page)
        self.assertNotIn("Iemand Eerder", page)

    def test_completed_request_is_read_only(self):
        page = self.client.get("/feedback/3").get_data(as_text=True)
        self.assertNotIn("Versturen naar Portflow", page)
        self.assertIn("Dit verzoek is afgerond", page)

    def test_unknown_request(self):
        self.assertEqual(self.client.get("/feedback/999").status_code, 404)

    def test_names_hidden(self):
        hide_names.set_on(self.app, True)
        page = self.client.get("/feedback/1").get_data(as_text=True)
        self.assertNotIn("Ruud Collega", page)   # not on the staff list: hidden too (as spec 035, F5)
        self.assertNotIn("Sanne de Vries", page)
        self.assertNotIn("Tim Bakker", self.client.get("/feedback").get_data(as_text=True))


MENTION = ('<p>Zie <span data-type="mention" data-id="42" data-label="Pitchdeck" data-mention-type="evidence" '
           'data-portfolio-id="101">@Pitchdeck</span></p>')


class TestMentions(Case):   # F11
    def setUp(self):
        super().setUp()
        self.fetch()
        with self.conn:
            self.conn.execute("UPDATE feedback_invitations SET text = ? WHERE invitation_id IN (1, 2)", (MENTION,))
            self.conn.execute("UPDATE feedback_messages SET text = ? WHERE comment_id = 900", (MENTION,))

    def test_named_evidence_is_a_link_in_question_and_answers(self):
        page = self.client.get("/feedback/1").get_data(as_text=True)
        self.assertEqual(page.count('href="/feedback/1/bewijsstuk/42" data-feedback'), 2)   # question and reply
        self.assertNotIn("[Pitchdeck]", page)

    def test_panel_for_a_student_in_the_dashboard(self):
        details = {"name": "Pitchdeck", "kind": "tekst", "updated": "9-12-2026", "description": "", "images": 0,
                   "text": "<p>De slides</p>", "url": "", "files": [], "portfolio_id": 101}
        with mock.patch.object(PortflowConnection, "token", new_callable=mock.PropertyMock, return_value="token"), \
                mock.patch("dashboard.feedback_routes.evidence.detail", return_value=(details, None)) as detail:
            response = self.client.get("/feedback/1/bewijsstuk/42", headers={"X-Requested-With": "fetch"})
        page = response.get_data(as_text=True)
        self.assertIn("De slides", page)
        self.assertNotIn("<html", page)   # a fragment for the side panel
        self.assertEqual(detail.call_args.args[1:3], (1, 42))

    def test_panel_for_a_student_not_in_the_dashboard(self):
        api = mock.Mock()
        api.evidence_detail.return_value = (200, {"name": "Pitchdeck", "latest_version": {"files": [
            {"free_text": {"free_text": "<p>Uit het portfolio</p>"}}]}})
        with mock.patch.object(PortflowConnection, "token", new_callable=mock.PropertyMock, return_value="token"), \
                mock.patch("dashboard.feedback_routes.portflow_api", api):
            page = self.client.get("/feedback/2/bewijsstuk/42", headers={"X-Requested-With": "fetch"}).get_data(as_text=True)
        self.assertIn("Uit het portfolio", page)
        api.evidence_detail.assert_called_once_with("token", 102, 42)   # the portfolio of the request

    def test_without_javascript_a_page(self):
        api = mock.Mock()
        api.evidence_detail.return_value = (404, None)
        with mock.patch.object(PortflowConnection, "token", new_callable=mock.PropertyMock, return_value="token"), \
                mock.patch("dashboard.feedback_routes.portflow_api", api):
            page = self.client.get("/feedback/2/bewijsstuk/42").get_data(as_text=True)
        self.assertIn("<html", page)
        self.assertIn("niet (meer) te openen", page)


class TestAnswer(Case):   # F6, F7, F8
    def setUp(self):
        super().setUp()
        self.fetch()

    def post(self, path, **form):
        with mock.patch.object(PortflowConnection, "token", new_callable=mock.PropertyMock, return_value="token"), \
                mock.patch.object(fr, "portflow_api", self.api):
            return self.client.post(path, data=form, headers={"X-Requested-With": "fetch"})

    def test_draft_is_kept(self):
        self.assertEqual(self.post("/feedback/1/concept", **{"tekst-algemeen": "Goed verhaal", "tekst-doel-5": "Helder"}).status_code, 204)
        self.assertEqual(fr.load_draft(self.conn, 1), {"algemeen": "Goed verhaal", "5": "Helder"})
        self.assertIn("Goed verhaal", self.client.get("/feedback/1").get_data(as_text=True))

    def test_send(self):
        answer = self.post("/feedback/1/versturen", **{"tekst-algemeen": "Goed verhaal\n\nNog een alinea", "tekst-doel-5": "Helder"}).get_json()
        self.assertEqual(answer["status"], "verstuurd")
        sent = [c for c in self.api.calls if c[0] == "answer"]
        self.assertEqual(len(sent), 1)
        _, portfolio, request, body = sent[0]
        self.assertEqual((portfolio, request), (101, 71))
        self.assertEqual(body["text"], "<p>Goed verhaal</p><p>Nog een alinea</p>")
        self.assertEqual(body["created_by_role"], "coach")   # a coach student of the user
        self.assertEqual([(g["requested_goal_id"], g["text"]) for g in body["goal_responses"]], [(4, ""), (5, "<p>Helder</p>")])
        self.assertEqual(body["goal_responses"][0]["sub_goal_responses"], [{"requested_sub_goal_id": 41, "text": ""}])
        self.assertEqual(fr.load_draft(self.conn, 1), {})
        self.assertEqual(fr.open_count(self.conn), 1)

    def test_role_assessor_for_another_student(self):
        with self.conn:
            self.conn.execute("UPDATE students SET coach_id = NULL")
        self.post("/feedback/1/versturen", **{"tekst-algemeen": "Prima"})
        self.assertEqual([c for c in self.api.calls if c[0] == "answer"][0][3]["created_by_role"], "assessor")

    def test_empty_answer_is_not_sent(self):
        answer = self.post("/feedback/1/versturen", **{"tekst-algemeen": "  "}).get_json()
        self.assertEqual(answer["status"], "fout")
        self.assertFalse([c for c in self.api.calls if c[0] == "answer"])

    def test_failure_keeps_the_draft(self):
        self.api.answer_status = 500
        answer = self.post("/feedback/1/versturen", **{"tekst-algemeen": "Prima"}).get_json()
        self.assertEqual(answer["status"], "fout")
        self.assertIn("link", answer)
        self.assertEqual(fr.load_draft(self.conn, 1), {"algemeen": "Prima"})
        self.assertEqual(fr.open_count(self.conn), 2)

    def test_complete_without_answer(self):
        answer = self.post("/feedback/1/afronden", **{"tekst-algemeen": "Half af"}).get_json()
        self.assertEqual(answer["status"], "afgerond")
        self.assertIn(("complete", 1), self.api.calls)
        self.assertFalse([c for c in self.api.calls if c[0] == "answer"])
        self.assertEqual(fr.open_count(self.conn), 1)
        self.assertEqual(fr.load_draft(self.conn, 1), {"algemeen": "Half af"})   # the draft stays

    def test_completed_request_cannot_be_sent(self):
        self.assertEqual(self.post("/feedback/3/concept", **{"tekst-algemeen": "x"}).status_code, 409)


class TestHtml(unittest.TestCase):
    def test_to_html(self):
        self.assertEqual(fr.to_html("a <b>\nregel 2\n\n\nb"), "<p>a &lt;b&gt;<br>regel 2</p><p>b</p>")
        self.assertEqual(fr.to_html("   "), "")


if __name__ == "__main__":
    unittest.main()
