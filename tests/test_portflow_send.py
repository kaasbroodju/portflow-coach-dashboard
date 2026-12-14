"""Tests for spec 073: sending the own assessment to Portflow as a draft. Invented names and data;
a fake Portflow API, so nothing goes to Portflow."""

import copy
import sqlite3
import tempfile
import unittest
from datetime import date, timedelta
from pathlib import Path
from unittest import mock

from dashboard import create_app, portflow_send, review_drafts
from dashboard.portflow_connection import PortflowConnection

LEVELS = [{"id": str(n), "label": str(n)} for n in range(1, 6)]   # as seen live on 2026-12-14
STARTED = [{"id": "s", "label": "Startniveau"}] + LEVELS[:4]


def review(**changes) -> dict:
    """A review as start-review returns it (API §4.16): PL and BD, nothing filled in yet."""
    data = {
        "id": 900, "comment": "", "role": "coach",
        "criteria": [{"id": 31, "name": "Plannen", "excluded": False, "level_set": LEVELS, "sub_criteria": []},
                     {"id": 32, "name": "Boodschap Delen", "excluded": False, "level_set": STARTED, "sub_criteria": []}],
        "criterion_evaluations": [{"id": 41, "criterion_id": 31, "level": None, "comment": ""},
                                  {"id": 42, "criterion_id": 32, "level": None, "comment": ""}],
        "sub_criterion_evaluations": [{"id": 51, "level": "2", "comment": "<p>Deeltaak</p>"}],
    }
    data.update(changes)
    return data


class FakeApi:
    """start_review, save_review and (spec 074, F6) submit_review; records every call."""

    def __init__(self, start=None, start_status=200, save_status=200, submit_status=200):
        self.review = start if start is not None else review()
        self.start_status, self.save_status, self.submit_status = start_status, save_status, submit_status
        self.calls = []

    def start_review(self, token, invitation_id):
        self.calls.append(("start", invitation_id))
        return self.start_status, copy.deepcopy(self.review) if self.start_status == 200 else None

    def save_review(self, token, portfolio_id, review_id, body):
        self.calls.append(("save", portfolio_id, review_id, body))
        return self.save_status, {}

    def submit_review(self, token, portfolio_id, review_id, body):
        self.calls.append(("submit", portfolio_id, review_id, body))
        return self.submit_status, {}


class TextCase(unittest.TestCase):
    def test_to_html_paragraphs_and_escaping(self):   # F3
        self.assertEqual(portflow_send.to_html("Goed <werk> & zo\nTweede regel"),
                         "<p>Goed &lt;werk&gt; &amp; zo</p><p>Tweede regel</p>")
        self.assertEqual(portflow_send.to_html("  "), "")

    def test_to_text(self):
        self.assertEqual(portflow_send.to_text("<p>Een &amp; twee</p><p>drie</p>"), "Een & twee\ndrie")
        self.assertEqual(portflow_send.to_text("<p></p>"), "")

    def test_level_id_by_label(self):
        self.assertEqual(portflow_send.level_id(LEVELS, 2), "2")
        self.assertEqual(portflow_send.level_id(STARTED, 0), "s")
        self.assertIsNone(portflow_send.level_id(LEVELS, 0))   # no "Startniveau" in this level set

    def test_moment(self):   # F7
        self.assertRegex(portflow_send.nl_moment("2026-12-14T14:42:00+00:00"), r"^14 december 2026, \d\d:42$")


class PlanCase(unittest.TestCase):
    def test_only_filled_fields_and_conflicts(self):   # F3, F6
        old = review(comment="<p>Al geschreven</p>")
        old["criterion_evaluations"][0]["comment"] = "<p>Oude tekst</p>"
        draft = {"PL": {"level": 2, "text": "Plant goed"}, "BD": {"level": None, "text": ""}}
        fields, remarks = portflow_send.plan(old, draft, "Algemeen")
        self.assertEqual([(f["key"], f["conflict"]) for f in fields], [("algemeen", True), ("PL", True)])
        self.assertEqual(fields[1]["old_text"], "Oude tekst")
        self.assertEqual(remarks, [])

    def test_skill_not_in_request_or_level_missing(self):
        fields, remarks = portflow_send.plan(review(), {"KO": {"level": 1, "text": "x"}, "PL": {"level": 0, "text": "y"}}, "")
        self.assertEqual(fields, [])
        self.assertEqual(len(remarks), 2)

    def test_body_keeps_everything_else(self):   # F4
        old = review(comment="<p>Blijft</p>")
        old["criterion_evaluations"][1].update(level="s", comment="<p>BD blijft</p>")
        fields, _ = portflow_send.plan(old, {"PL": {"level": 3, "text": "Nieuw"}}, "")
        body = portflow_send.body(old, fields)
        self.assertEqual(body["comment"], "<p>Blijft</p>")
        self.assertEqual(body["criterion_evaluations"], [{"id": 41, "level": "3", "comment": "<p>Nieuw</p>"},
                                                         {"id": 42, "level": "s", "comment": "<p>BD blijft</p>"}])
        self.assertEqual(body["sub_criterion_evaluations"], [{"id": 51, "level": "2", "comment": "<p>Deeltaak</p>"}])

    def test_level_only_keeps_text(self):
        old = review()
        old["criterion_evaluations"][0]["comment"] = "<p>Tekst</p>"
        fields, _ = portflow_send.plan(old, {"PL": {"level": 1, "text": ""}}, "")
        self.assertEqual(portflow_send.body(old, fields)["criterion_evaluations"][0], {"id": 41, "level": "1", "comment": "<p>Tekst</p>"})


class SendCase(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.db_path = str(Path(self.tmp.name) / "test.sqlite3")
        self.app = create_app(self.db_path)
        self.client = self.app.test_client()
        self.conn = sqlite3.connect(self.db_path)
        self.conn.row_factory = sqlite3.Row
        today = date.today()
        with self.conn:
            self.conn.execute("INSERT INTO settings (key, value) VALUES ('semester_start', ?), ('semester_end', ?)",
                              ((today - timedelta(days=60)).isoformat(), (today + timedelta(days=60)).isoformat()))
            self.conn.execute("INSERT INTO students (id, name, portflow_user_id) VALUES (1, 'Lotte Bakker', 11)")
            self.conn.execute("INSERT INTO evaluations (student_id, skill, kind, level, date, review_request_id, "
                              "review_request_title, review_request_status) VALUES (1, 'PL', 'self', '2', ?, 70, 'PL & BD', "
                              "'in_progress'), (1, 'BD', 'self', '1', ?, 70, 'PL & BD', 'in_progress')",
                              (today.isoformat(), today.isoformat()))
            self.conn.execute("INSERT INTO received_requests (review_request_id, title, student_name, student_portflow_id, "
                              "portfolio_id, status, created_at, invitation_id) VALUES (70, 'PL & BD', 'Lotte Bakker', 11, "
                              "101, 'in_progress', ?, 555)", (today.isoformat(),))

    def tearDown(self):
        self.conn.close()
        self.tmp.cleanup()

    def draft(self, general="", **skills):
        review_drafts.save(self.conn, 70, {code: {"level": lv, "text": tx} for code, (lv, tx) in skills.items()})
        review_drafts.save_general(self.conn, 70, general)

    def test_empty_fields_are_sent_without_asking(self):   # F2, F3, F5, F7
        self.draft("Mooi semester", PL=(2, "Plant goed"))
        api = FakeApi()
        result = portflow_send.send(self.conn, 70, "token", api=api)
        self.assertEqual(result["status"], "verstuurd")
        self.assertEqual([c[0] for c in api.calls], ["start", "save"])
        self.assertEqual(api.calls[0][1], 555)
        _, portfolio, review_id, body = api.calls[1]
        self.assertEqual((portfolio, review_id), (101, 900))
        self.assertEqual(body["comment"], "<p>Mooi semester</p>")
        self.assertEqual(body["criterion_evaluations"][0], {"id": 41, "level": "2", "comment": "<p>Plant goed</p>"})
        self.assertTrue(review_drafts.load_extras(self.conn, 70)["sent_at"])
        self.assertEqual(review_drafts.load(self.conn, 70)["PL"]["text"], "Plant goed")   # the draft stays

    def test_filled_fields_ask_first(self):   # F6
        self.draft(PL=(2, "Nieuw"), BD=(1, "Ook nieuw"))
        filled = review()
        filled["criterion_evaluations"][0]["comment"] = "<p>Oud</p>"
        api = FakeApi(filled)
        result = portflow_send.send(self.conn, 70, "token", api=api)
        self.assertEqual(result["status"], "vragen")
        self.assertEqual([f["key"] for f in result["fields"]], ["PL"])
        self.assertEqual([c[0] for c in api.calls], ["start"])   # nothing saved yet
        self.assertIsNone(review_drafts.load_extras(self.conn, 70)["sent_at"])
        # The user says no for PL: BD is sent, PL stays as it was.
        result = portflow_send.send(self.conn, 70, "token", overwrite=set(), api=api)
        self.assertEqual(result["kept"], ["PL Plannen"])
        body = api.calls[-1][3]
        self.assertEqual(body["criterion_evaluations"][0], {"id": 41, "level": None, "comment": "<p>Oud</p>"})
        self.assertEqual(body["criterion_evaluations"][1]["comment"], "<p>Ook nieuw</p>")
        # And yes for PL.
        portflow_send.send(self.conn, 70, "token", overwrite={"PL"}, api=api)
        self.assertEqual(api.calls[-1][3]["criterion_evaluations"][0]["comment"], "<p>Nieuw</p>")

    def test_errors(self):   # F8
        self.draft(PL=(2, "x"))
        with self.assertRaises(portflow_send.SendError) as caught:
            portflow_send.send(self.conn, 70, "token", api=FakeApi(start_status=401))
        self.assertTrue(caught.exception.unauthorized)
        with self.assertRaises(portflow_send.SendError):
            portflow_send.send(self.conn, 70, "token", api=FakeApi(start={"unexpected": True}))
        with self.assertRaises(portflow_send.SendError):
            portflow_send.send(self.conn, 70, None, api=FakeApi())
        api = FakeApi(save_status=422)
        with self.assertRaises(portflow_send.SendError):
            portflow_send.send(self.conn, 70, "token", api=api)
        self.assertIsNone(review_drafts.load_extras(self.conn, 70)["sent_at"])

    def test_nothing_filled_in(self):
        api = FakeApi()
        with self.assertRaises(portflow_send.SendError):
            portflow_send.send(self.conn, 70, "token", api=api)
        self.assertEqual(api.calls, [])   # not even started

    def test_concept_and_edit_never_submit(self):   # F5; spec 074, F5
        self.draft(PL=(2, "x"))
        for action in ("concept", "bewerken"):
            api = FakeApi()
            self.assertEqual(portflow_send.send(self.conn, 70, "token", api=api, action=action)["status"], "verstuurd")
            self.assertNotIn("submit", [c[0] for c in api.calls])

    def test_route_and_page(self):   # F0, F1, F7
        self.app.extensions["portflow"].set_keep_open(False)   # spec 074, F12 off: the Canvas link of F9
        page = self.client.get("/evaluaties/70").get_data(as_text=True)
        self.assertIn('name="tekst-algemeen"', page)
        self.assertLess(page.index("tekst-algemeen"), page.index("tekst-PL"))   # above the skills
        self.assertIn("Verstuur naar Portflow als concept", page)
        self.assertIn('href="https://canvas.hu.nl/accounts/1/external_tools/1134" target="_blank"', page)   # F9: via Canvas
        self.assertNotIn("Verstuurd naar Portflow op: <span data-sent-text>1", page)
        api = FakeApi()
        with mock.patch.object(PortflowConnection, "token", new_callable=mock.PropertyMock, return_value="token"), \
                mock.patch.object(portflow_send, "portflow_api", api), \
                mock.patch.object(self.app.extensions["fetcher"], "start") as fetch:
            answer = self.client.post("/evaluaties/70/naar-portflow",
                                      data={"niveau-PL": "3", "tekst-PL": "Plant", "tekst-algemeen": "Alles"},
                                      headers={"X-Requested-With": "fetch"}).get_json()
        self.assertEqual(answer["status"], "verstuurd")
        self.assertEqual(answer["link"], "https://canvas.hu.nl/accounts/1/external_tools/1134")
        fetch.assert_called_once_with([1], screen=True)
        self.assertEqual(review_drafts.load_extras(self.conn, 70)["general"], "Alles")   # kept from the screen
        page = self.client.get("/evaluaties/70").get_data(as_text=True)
        self.assertIn("Verstuurd naar Portflow op: <span data-sent-text>", page)
        self.assertIn(answer["sent_at"], page)

    def test_route_without_connection(self):   # F1, F8
        page = self.client.get("/evaluaties/70").get_data(as_text=True)
        self.assertRegex(page, r'data-action="concept"[^>]* disabled>')
        answer = self.client.post("/evaluaties/70/naar-portflow", data={"tekst-PL": "x"}).get_json()
        self.assertEqual(answer["status"], "fout")
        self.assertEqual(review_drafts.load(self.conn, 70)["PL"]["text"], "x")   # the draft is kept


if __name__ == "__main__":
    unittest.main()
