"""Tests for spec 074: "Naar Portflow" with a summary, and the login browser that stays open.

A fake browser session and a fake Portflow API: no real browser starts (tests/__init__.py also
refuses that), nothing goes to Portflow. Invented names."""

import concurrent.futures
import sqlite3
import tempfile
import threading
import time
import unittest
from datetime import date, datetime, timedelta, timezone
from pathlib import Path
from unittest import mock

from dashboard import create_app, db, portflow_send, review_drafts
from dashboard.login_window import LoginWindow, OpenError, review_path
from dashboard.portflow_connection import PortflowConnection, State
from dashboard.portflow_login import CaptureResult, LoginError
from dashboard.portflow_token import TokenStore
from tests.test_portflow import FakeApi as FakeConnectionApi, make_token
from tests.test_portflow_send import FakeApi, review


class FakeSession:
    """Stands in for ChromiumSession / FirefoxSession; `arrive` holds tokens that come in on a pump."""

    def __init__(self, browser, profile_dir, show):
        self.browser, self.profile_dir, self.show = browser, profile_dir, show
        self.tokens, self.arrive = [], []
        self.api_seen = False
        self.submitted = False
        self.loaded_at = None
        self.is_alive = True
        self.is_visible = show
        self.calls = []
        self.goto_error = None

    def alive(self):
        return self.is_alive

    def take_tokens(self):
        tokens, self.tokens = self.tokens, []
        return tokens

    def ready(self):
        return self.api_seen

    def pump(self, seconds):
        if self.arrive:
            self.tokens.append(self.arrive.pop(0))
            self.api_seen = True
        time.sleep(0.005)

    def load_portflow(self, url):
        self.calls.append(("load", url))
        self.api_seen, self.loaded_at = False, time.monotonic()

    def open_tab(self, url):
        self.calls.append(("tab", url))
        return "tab-1"

    def close_tab(self, tab):
        self.calls.append(("close_tab", tab))

    def portfolio_id(self, tab=None):
        return "23"

    def goto_review(self, path, portfolio_id, settle_s=0):
        self.calls.append(("goto", path))
        if self.goto_error:
            raise OpenError(self.goto_error)

    def visible(self):
        return self.is_visible

    def minimize(self):
        self.calls.append(("minimize",))
        self.is_visible = False

    def restore(self):
        self.calls.append(("restore",))
        self.is_visible = True

    def close(self):
        self.calls.append(("close",))
        self.is_alive = False


class Factory:
    def __init__(self):
        self.made = []
        self.prepare = lambda session: None

    def __call__(self, browser, profile_dir, show):
        session = FakeSession(browser, profile_dir, show)
        self.prepare(session)
        self.made.append(session)
        return session


QUIET_S = 0.05   # tests about showing the window after a quiet wait; the others wait long enough for a slow machine


def window(factory, **kwargs) -> LoginWindow:
    return LoginWindow(factory, quiet_login_s=kwargs.pop("quiet", 5.0), idle_s=0.02, register_exit=False, **kwargs)


def capture(win, show=True, may_show=True, browser="chrome", exclude=None, valid=lambda t: t.startswith("ok"),
            on_show=None, timeout_s=2):
    return win.capture("https://canvas.example/tool", Path("/tmp/profiel"), browser, show=show, may_show=may_show,
                       timeout_s=timeout_s, validate=valid, cancel=threading.Event(), exclude=exclude, on_show=on_show)


class LoginWindowTest(unittest.TestCase):
    def setUp(self):
        self.factory = Factory()
        self.win = window(self.factory)

    def quick_to_show(self):
        """Use a window that shows itself after QUIET_S without a token (F10)."""
        self.win.close().result(timeout=2)
        self.win = window(self.factory, quiet=QUIET_S)

    def tearDown(self):
        self.win.close().result(timeout=2)

    def test_first_login_in_the_main_tab_then_out_of_sight(self):   # F9
        self.factory.prepare = lambda s: s.arrive.extend(["ok-1"])
        result = capture(self.win, show=True)
        self.assertEqual((result.token, result.portfolio_id), ("ok-1", "23"))
        session = self.factory.made[0]
        self.assertTrue(session.show)
        self.assertEqual(session.calls, [("load", "https://canvas.example/tool"), ("minimize",)])
        self.assertTrue(self.win.is_open)

    def test_refresh_in_a_temporary_tab_with_a_new_token(self):   # F10
        self.factory.prepare = lambda s: s.arrive.extend(["ok-1"])
        capture(self.win)
        session = self.factory.made[0]
        session.calls.clear()
        session.arrive.extend(["ok-1", "bad", "ok-2"])   # the old token again, an invalid one, then a new one
        result = capture(self.win, show=False, exclude="ok-1")
        self.assertEqual(result.token, "ok-2")
        self.assertEqual(len(self.factory.made), 1)            # the same browser, no second window
        self.assertEqual(session.calls, [("tab", "https://canvas.example/tool"), ("close_tab", "tab-1"), ("minimize",)])

    def test_refresh_leaves_a_window_in_use_alone(self):   # F10
        self.factory.prepare = lambda s: s.arrive.append("ok-1")
        capture(self.win)
        session = self.factory.made[0]
        session.is_visible = True        # the user brought it back and works in it
        session.calls.clear()
        session.arrive.append("ok-2")
        capture(self.win, show=False, exclude="ok-1")
        self.assertNotIn(("minimize",), session.calls)
        self.assertNotIn(("restore",), session.calls)

    def test_refresh_shows_the_window_for_a_login(self):   # F10
        self.quick_to_show()
        self.factory.prepare = lambda s: s.arrive.append("ok-1")
        capture(self.win)
        session = self.factory.made[0]
        session.calls.clear()
        shown = []

        def later():
            time.sleep(QUIET_S + 0.5)
            session.arrive.append("ok-2")

        threading.Thread(target=later).start()
        result = capture(self.win, show=False, exclude="ok-1", on_show=lambda: shown.append(True))
        self.assertEqual(result.token, "ok-2")
        self.assertEqual(shown, [True])
        self.assertIn(("restore",), session.calls)
        self.assertEqual(session.calls[-1], ("minimize",))   # out of sight again after the login

    def test_quiet_retry_never_shows_the_window(self):   # F10 with spec 003, F9
        self.quick_to_show()
        self.factory.prepare = lambda s: s.arrive.append("ok-1")
        capture(self.win)
        session = self.factory.made[0]
        session.calls.clear()
        with self.assertRaises(LoginError) as caught:
            capture(self.win, show=False, may_show=False, exclude="ok-1")
        self.assertEqual(caught.exception.kind, "headless_failed")
        self.assertNotIn(("restore",), session.calls)
        self.assertIn(("close_tab", "tab-1"), session.calls)

    def test_closed_window(self):   # F11
        self.factory.prepare = lambda s: s.arrive.append("ok-1")
        capture(self.win)
        self.factory.made[0].is_alive = False
        self.factory.prepare = lambda s: s.arrive.append("ok-3")
        self.assertEqual(capture(self.win, show=False).token, "ok-3")   # starts again
        self.assertEqual(len(self.factory.made), 2)

    def test_closed_while_logging_in(self):
        session_box = []
        self.factory.prepare = session_box.append

        def close_soon():
            time.sleep(0.05)
            session_box[0].is_alive = False

        threading.Thread(target=close_soon).start()
        with self.assertRaises(LoginError) as caught:
            capture(self.win)
        self.assertEqual(caught.exception.kind, "closed")
        self.assertFalse(self.win.is_open)

    def test_another_browser_closes_the_old_one(self):   # spec 045 choice changed
        self.factory.prepare = lambda s: s.arrive.append("ok-1")
        capture(self.win)
        capture(self.win, browser="firefox")
        self.assertIn(("close",), self.factory.made[0].calls)
        self.assertEqual(self.factory.made[1].browser, "firefox")

    def test_open_review_in_a_ready_window(self):   # F8
        self.factory.prepare = lambda s: s.arrive.append("ok-1")
        capture(self.win)
        session = self.factory.made[0]
        session.calls.clear()
        future = self.win.open_review("https://canvas.example/tool", Path("/tmp/profiel"), "chrome", 555, 101, timeout_s=2)
        self.assertEqual(future.result(timeout=2), "geopend")
        self.assertEqual(session.calls, [("restore",), ("goto", review_path(555, 101))])
        self.assertEqual(review_path(555, 101), "/portfolio/progress-review/start-review/555/portfolio/101")

    def test_open_review_loads_portflow_when_needed(self):   # F8, F11
        self.factory.prepare = lambda s: s.arrive.append("ok-1")   # Portflow loads in the new window
        future = self.win.open_review("https://canvas.example/tool", Path("/tmp/profiel"), "chrome", 555, 101, timeout_s=2)
        self.assertEqual(future.result(timeout=2), "geopend")
        session = self.factory.made[0]
        self.assertTrue(session.show)   # a new window comes forward at once
        self.assertEqual(session.calls[0], ("load", "https://canvas.example/tool"))
        self.assertEqual(session.calls[-1], ("goto", review_path(555, 101)))

    def test_open_review_errors(self):   # F11
        self.factory.prepare = lambda s: s.arrive.append("ok-1")
        capture(self.win)
        self.factory.made[0].goto_error = "Portflow opende de evaluatie niet; misschien is Portflow veranderd."
        future = self.win.open_review("https://canvas.example/tool", Path("/tmp/profiel"), "chrome", 1, 2, timeout_s=2)
        with self.assertRaises(OpenError):
            future.result(timeout=2)
        self.factory.made[0].goto_error = None
        self.factory.made[0].api_seen = False   # Portflow never loads
        self.factory.made[0].loaded_at = None
        future = self.win.open_review("https://canvas.example/tool", Path("/tmp/profiel"), "chrome", 1, 2, timeout_s=0.1)
        with self.assertRaises(OpenError) as caught:
            future.result(timeout=2)
        self.assertIn("niet op tijd", caught.exception.message)

    def test_submitted_goes_out_of_sight(self):   # F9
        self.factory.prepare = lambda s: s.arrive.append("ok-1")
        capture(self.win)
        session = self.factory.made[0]
        session.restore()
        session.submitted = True
        deadline = time.monotonic() + 4
        while session.is_visible and time.monotonic() < deadline:
            time.sleep(0.05)
        self.assertFalse(session.is_visible)
        self.assertFalse(session.submitted)

    def test_close(self):   # F12
        self.factory.prepare = lambda s: s.arrive.append("ok-1")
        capture(self.win)
        self.win.close().result(timeout=2)
        self.assertFalse(self.win.is_open)
        self.assertIn(("close",), self.factory.made[0].calls)

    def test_tests_never_start_a_real_browser(self):
        with self.assertRaises(LoginError):
            capture(LoginWindow(register_exit=False))


NOW = datetime(2026, 12, 14, 12, 0, tzinfo=timezone.utc)


class FakeWindow:
    """Stands in for LoginWindow in the connection."""

    def __init__(self):
        self.is_open = False
        self.captures, self.opens, self.closed = [], [], 0
        self.result = None
        self.open_result = "geopend"

    def capture(self, canvas_url, profile_dir, browser, **kwargs):
        self.captures.append((browser, kwargs))
        self.is_open = True
        if isinstance(self.result, Exception):
            raise self.result
        return self.result

    def open_review(self, canvas_url, profile_dir, browser, invitation_id, portfolio_id, *, timeout_s):
        self.opens.append((browser, invitation_id, portfolio_id))
        future = concurrent.futures.Future()
        if isinstance(self.open_result, Exception):
            future.set_exception(self.open_result)
        elif self.open_result is not None:
            future.set_result(self.open_result)
        return future

    def close(self):
        self.closed += 1
        self.is_open = False


class ConnectionTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.database = str(Path(self.tmp.name) / "test.sqlite3")
        db.init_db(self.database)
        self.api = FakeConnectionApi()
        self.window = FakeWindow()
        self.old_capture = mock.Mock(side_effect=AssertionError("the old login window is not used"))
        self.conn = PortflowConnection(self.database, TokenStore(self.database), Path(self.tmp.name) / "browser-profile",
                                       capture=self.old_capture, api=self.api, now=lambda: NOW, spawn=lambda w: w(),
                                       login_browsers=lambda: ["chrome", "firefox"], window=self.window)

    def tearDown(self):
        self.tmp.cleanup()

    def token(self, hours=8):
        token = make_token(NOW + timedelta(hours=hours))
        self.api.valid.add(token)
        return token

    def test_keep_open_is_on_by_default(self):   # F12
        self.assertTrue(self.conn.keep_open)

    def test_connect_and_refresh_through_the_open_browser(self):   # F9, F10
        first = self.token()
        self.window.result = CaptureResult(token=first, portfolio_id="23")
        self.conn.connect()
        self.assertEqual(self.conn.state, State.CONNECTED)
        browser, kwargs = self.window.captures[0]
        self.assertEqual((browser, kwargs["show"], kwargs["may_show"]), ("chrome", True, True))
        second = self.token(hours=9)
        self.window.result = CaptureResult(token=second, portfolio_id="23")
        self.conn.refresh()
        _, kwargs = self.window.captures[1]
        self.assertEqual((kwargs["show"], kwargs["may_show"], kwargs["exclude"]), (False, True, first))
        self.assertEqual(self.conn.token, second)
        self.conn.refresh(visible_fallback=False)
        self.assertFalse(self.window.captures[2][1]["may_show"])
        self.old_capture.assert_not_called()

    def test_setting_off_uses_the_old_way_and_closes_the_window(self):   # F12
        self.window.is_open = True
        self.conn.set_keep_open(False)
        self.assertEqual(self.window.closed, 1)
        self.assertFalse(self.conn.keep_open)
        self.old_capture.side_effect = None
        self.old_capture.return_value = CaptureResult(token=self.token(), portfolio_id="23")
        self.conn.connect()
        self.old_capture.assert_called_once()
        self.assertEqual(self.window.captures, [])
        self.assertEqual(self.conn.open_review(555, 101), {"status": "uit"})

    def test_open_review(self):   # F7, F8, F11
        answer = self.conn.open_review(555, 101)
        self.assertEqual(answer, {"status": "geopend", "message": "Portflow is geopend in het Chrome-venster."})
        self.assertEqual(self.window.opens, [("chrome", 555, 101)])
        self.window.open_result = OpenError("Portflow toonde een foutpagina bij het openen van de evaluatie.")
        self.assertEqual(self.conn.open_review(1, 2)["status"], "fout")
        self.window.open_result = None   # still busy: the user logs in
        answer = self.conn.open_review(1, 2, wait_s=0.05)
        self.assertEqual(answer["status"], "bezig")
        self.assertIn("Chrome-venster", answer["message"])

    def test_disconnect_closes_the_window(self):
        self.window.is_open = True
        self.conn.disconnect()
        self.assertEqual(self.window.closed, 1)


class SummaryTest(unittest.TestCase):
    """F2-F5 on the page; reuses the request of spec 073's tests (PL and BD)."""

    def setUp(self):
        from tests.test_portflow_send import SendCase

        case = SendCase()
        case.setUp()
        self.addCleanup(case.tearDown)
        self.app, self.client, self.conn = case.app, case.client, case.conn
        self.draft = case.draft
        self.connection = self.app.extensions["portflow"]

    def summary(self, api, **form):
        with mock.patch.object(PortflowConnection, "token", new_callable=mock.PropertyMock, return_value="token"), \
                mock.patch.object(portflow_send, "portflow_api", api):
            return self.client.post("/evaluaties/70/naar-portflow/samenvatting", data=form).get_json()

    def test_rows_warnings_and_what_portflow_has(self):   # F2, F3, F4
        old = review()
        old["criterion_evaluations"][1].update(level="s", comment="<p>Al iets</p>")   # BD: startniveau with text
        api = FakeApi(start=old)
        answer = self.summary(api, **{"niveau-BD": "1", "tekst-BD": "Deelt goed"})
        self.assertEqual(answer["status"], "samenvatting")
        self.assertEqual([r["code"] for r in answer["rows"]], ["PL", "BD"])   # the order OC ... RE
        pl, bd = answer["rows"]
        self.assertEqual((pl["claimed"], pl["level"], pl["has_text"], pl["warnings"]),
                         (2, None, False, ["Geen niveau gekozen", "Geen toelichting"]))
        self.assertEqual((bd["claimed"], bd["level"], bd["has_text"], bd["warnings"]), (1, 1, True, []))
        self.assertEqual((bd["portflow_level"], bd["portflow_text"], bd["conflict"]), ("0", True, True))
        self.assertFalse(pl["conflict"])
        self.assertEqual(answer["notes"], ["Bij 1 vaardigheid ontbreekt een niveau.",
                                           "Bij 1 vaardigheid ontbreekt een toelichting."])
        self.assertFalse(answer["complete"])
        self.assertTrue(answer["can_send"])
        self.assertEqual([c[0] for c in api.calls], ["start"])   # nothing saved (F2)

    def test_all_filled_in_without_general_comment(self):   # F3: no warning for the general comment
        answer = self.summary(FakeApi(), **{"niveau-PL": "2", "tekst-PL": "a", "niveau-BD": "1", "tekst-BD": "b"})
        self.assertEqual(answer["notes"], ["Alles is ingevuld."])
        self.assertTrue(answer["complete"])
        self.assertFalse(answer["general"]["has_text"])

    def test_plural_and_nothing_to_send(self):
        answer = self.summary(FakeApi())
        self.assertEqual(answer["notes"][0], "Bij 2 vaardigheden ontbreekt een niveau.")
        self.assertFalse(answer["can_send"])

    def test_without_connection(self):
        answer = self.client.post("/evaluaties/70/naar-portflow/samenvatting", data={}).get_json()
        self.assertEqual(answer["status"], "fout")

    def post(self, api, **form):
        with mock.patch.object(PortflowConnection, "token", new_callable=mock.PropertyMock, return_value="token"), \
                mock.patch.object(portflow_send, "portflow_api", api), \
                mock.patch.object(self.app.extensions["fetcher"], "start") as fetch, \
                mock.patch.object(PortflowConnection, "open_review",
                                  return_value={"status": "geopend", "message": "Portflow is geopend."}) as opened:
            answer = self.client.post("/evaluaties/70/naar-portflow", data={"bevestigd": "1", **form}).get_json()
        return answer, opened, fetch

    def test_edit_sends_and_opens(self):   # F5, F8
        answer, opened, _ = self.post(FakeApi(), **{"niveau-PL": "2", "tekst-PL": "Plant", "actie": "bewerken"})
        self.assertEqual(answer["status"], "verstuurd")
        self.assertEqual(answer["open"]["status"], "geopend")
        opened.assert_called_once_with(555, 101)

    def test_concept_does_not_open(self):   # F1, F5
        api = FakeApi()
        answer, opened, _ = self.post(api, **{"niveau-PL": "2", "tekst-PL": "Plant", "actie": "concept"})
        self.assertEqual(answer["status"], "verstuurd")
        self.assertNotIn("open", answer)
        opened.assert_not_called()
        self.assertEqual([c[0] for c in api.calls], ["start", "save"])

    def test_unknown_action(self):
        with mock.patch.object(PortflowConnection, "token", new_callable=mock.PropertyMock, return_value="token"):
            response = self.client.post("/evaluaties/70/naar-portflow", data={"bevestigd": "1", "actie": "weg"})
        self.assertEqual(response.status_code, 400)

    def coach_student(self, name):
        with self.conn:
            self.conn.execute("INSERT INTO staff (id, name) VALUES (5, 'Sam de Vries')")
            self.conn.execute("UPDATE students SET coach_id = 5 WHERE id = 1")
        with self.conn:
            self.conn.execute("INSERT INTO settings (key, value) VALUES ('portflow_user_name', ?)", (name,))

    def test_role(self):   # F6: coach for a coach student of the user, otherwise assessor
        self.assertEqual(portflow_send.submit_role(self.conn, 1, "Sam de Vries"), "assessor")   # no coach yet
        self.coach_student("Sam de Vries")
        self.assertEqual(portflow_send.submit_role(self.conn, 1, " sam  de vries "), "coach")
        self.assertEqual(portflow_send.submit_role(self.conn, 1, "Iemand Anders"), "assessor")
        self.assertEqual(portflow_send.submit_role(self.conn, 1, None), "assessor")
        self.assertEqual(portflow_send.submit_role(self.conn, None, "Sam de Vries"), "assessor")
        answer = self.summary(FakeApi(), **{"niveau-PL": "2"})
        self.assertEqual(answer["role"], {"value": "coach", "label": "coach"})

    def test_submit(self):   # F6: saved first, then submitted with the role; also without a level
        self.coach_student("Sam de Vries")
        api = FakeApi()
        answer, opened, fetch = self.post(api, **{"tekst-PL": "Plant", "actie": "indienen"})
        self.assertEqual(answer["status"], "ingediend")
        self.assertEqual(answer["role"], "coach")
        self.assertEqual([c[0] for c in api.calls], ["start", "save", "submit"])
        submitted = api.calls[2][3]
        self.assertEqual(submitted["role"], "coach")
        self.assertEqual(submitted["criterion_evaluations"][0], {"id": 41, "level": None, "comment": "<p>Plant</p>"})
        self.assertEqual(api.calls[2][1:3], (101, 900))
        opened.assert_not_called()
        fetch.assert_called_once_with([1], screen=True)   # the request shows as assessed after fetching
        page = self.client.get("/evaluaties/70").get_data(as_text=True)
        self.assertIn("Ingediend in Portflow op: <span data-submitted-text>" + answer["submitted_at"], page)
        self.assertRegex(page, r'data-action="indienen"[^>]* disabled>')   # the actions stay off

    def test_submit_as_assessor_without_overwriting(self):   # F4, F6
        filled = review()
        filled["criterion_evaluations"][0].update(level="1", comment="<p>Oud</p>")
        api = FakeApi(start=filled)
        answer, _, _ = self.post(api, **{"niveau-PL": "2", "tekst-PL": "Nieuw", "actie": "indienen"})
        self.assertEqual(answer["status"], "ingediend")
        self.assertEqual([c[0] for c in api.calls], ["start", "submit"])   # nothing to save; still submitted
        self.assertEqual(api.calls[1][3]["role"], "assessor")
        self.assertEqual(api.calls[1][3]["criterion_evaluations"][0]["comment"], "<p>Oud</p>")

    def test_submit_refused(self):   # F6: the draft is in Portflow, the user finishes it there
        answer, _, fetch = self.post(FakeApi(submit_status=422), **{"niveau-PL": "2", "actie": "indienen"})
        self.assertEqual(answer["status"], "niet_ingediend")
        self.assertIn("status 422", answer["message"])
        self.assertTrue(answer["sent_at"])
        self.assertNotIn("unauthorized", answer)
        self.assertIsNone(review_drafts.load_extras(self.conn, 70)["submitted_at"])
        with mock.patch.object(PortflowConnection, "mark_unauthorized") as marked:
            answer, _, _ = self.post(FakeApi(submit_status=401), **{"niveau-PL": "2", "actie": "indienen"})
        self.assertEqual(answer["status"], "niet_ingediend")
        marked.assert_called_once()

    def test_submit_needs_a_role(self):
        self.draft(PL=(2, "x"))
        with self.assertRaises(portflow_send.SendError):
            portflow_send.send(self.conn, 70, "token", api=FakeApi(), action="indienen")

    def test_open_route(self):   # F7
        with mock.patch.object(PortflowConnection, "open_review", return_value={"status": "geopend", "message": "x"}) as opened:
            answer = self.client.post("/evaluaties/70/openen-in-portflow").get_json()
        opened.assert_called_once_with(555, 101)
        self.assertEqual(answer["link"], "https://canvas.hu.nl/accounts/1/external_tools/1134")
        self.conn.execute("UPDATE received_requests SET invitation_id = NULL")
        self.conn.commit()
        self.assertEqual(self.client.post("/evaluaties/70/openen-in-portflow").get_json()["status"], "fout")

    def test_page(self):   # F1, F7, F12
        page = self.client.get("/evaluaties/70").get_data(as_text=True)
        order = [page.index(f'data-action="{a}"') for a in ("bewerken", "concept", "indienen")]
        self.assertEqual(order, sorted(order))
        self.assertIn('class="button button-primary" type="button" data-action="bewerken"', page)
        self.assertIn('class="button button-caution" type="button" data-action="indienen"', page)
        self.assertEqual(page.count("data-info-tip"), 3)
        self.assertIn('role="tooltip" id="send-about-indienen">Niveaus en toelichtingen gaan naar Portflow, '
                      'en de evaluatie wordt ingediend. Portflow opent niet.', page)
        self.assertIn('data-open-review="/evaluaties/70/openen-in-portflow"', page)
        self.assertIn("data-open-button disabled>Open in Portflow</button>", page)   # no connection in this test
        self.assertIn("data-send-summary", page)
        self.connection.set_keep_open(False)
        page = self.client.get("/evaluaties/70").get_data(as_text=True)
        self.assertNotIn("data-open-review", page)
        self.assertIn("Open in Portflow (via Canvas)</a>", page)

    def test_direct_link_for_the_tester_only(self):   # experiment E1
        page = self.client.get("/evaluaties/70").get_data(as_text=True)
        self.assertNotIn("data-direct-link", page)   # no user name yet
        with self.conn:
            self.conn.execute("INSERT INTO settings (key, value) VALUES ('portflow_user_name', 'Iemand Anders')")
        self.assertNotIn("data-direct-link", self.client.get("/evaluaties/70").get_data(as_text=True))
        with self.conn:
            self.conn.execute("UPDATE settings SET value = ' peter  snoek ' WHERE key = 'portflow_user_name'")
        page = self.client.get("/evaluaties/70").get_data(as_text=True)
        received = portflow_send.portflow_ids(self.conn, 70)
        link = ("https://portfolio.drieam.app/portfolio/progress-review/start-review/"
                f'{received["invitation_id"]}/portfolio/{received["portfolio_id"]}')
        self.assertIn(f'<a href="{link}" target="_blank" rel="noopener" data-new-tab data-direct-link>', page)
        self.conn.execute("UPDATE received_requests SET invitation_id = NULL")
        self.conn.commit()
        self.assertNotIn("data-direct-link", self.client.get("/evaluaties/70").get_data(as_text=True))

    def test_setting_in_browsers(self):   # F12
        html = self.client.get("/instellingen").get_data(as_text=True)
        self.assertIn('name="keep_login_browser" value="1" checked', html)
        with mock.patch.object(self.connection.window, "close") as close:
            self.connection.window._session = object()   # an open browser
            self.client.post("/instellingen/browsers", data={"login_browser": "auto", "dashboard_browser": "os-default"})
            self.connection.window._session = None
        close.assert_called_once()
        self.assertFalse(self.connection.keep_open)
        self.client.post("/instellingen/browsers", data={"login_browser": "auto", "dashboard_browser": "os-default",
                                                         "keep_login_browser": "1"})
        self.assertTrue(self.connection.keep_open)


if __name__ == "__main__":
    unittest.main()
