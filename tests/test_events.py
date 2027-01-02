"""Tests for spec 063 (live bijwerken zonder polling): the messages of /events, waking the streams
and the automatic rounds (spec 063). All names are invented."""

import json
import sqlite3
import tempfile
import threading
import unittest
from datetime import datetime, timedelta, timezone
from pathlib import Path
from unittest import mock

from dashboard import create_app, db, events, auto_refresh
from dashboard.overview import auto_refresh_students
from dashboard.portflow_fetch import S_LAST_FETCH, Fetcher, auto_refresh_setting, save_auto_refresh

NOW = datetime(2026, 12, 7, 12, 0, tzinfo=timezone.utc)


class AppTestCase(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.db_path = Path(self.tmp.name) / "test.sqlite3"
        self.app = create_app(self.db_path)
        self.client = self.app.test_client()

    def tearDown(self):
        self.tmp.cleanup()

    def sql(self, query, args=()):
        conn = sqlite3.connect(self.db_path)
        try:
            with conn:
                return conn.execute(query, args).fetchall()
        finally:
            conn.close()

    def add_student(self, name, semester=None, hidden=False):
        return self.sql("INSERT INTO students (name, semester, is_hidden) VALUES (?, ?, ?) RETURNING id",
                        (name, semester, int(hidden)))[0][0]

    def changes(self, sent):
        with self.app.test_request_context("/events"):
            return dict(events.changes(sent))


class TestMessages(AppTestCase):
    def test_snapshot_has_every_kind(self):   # F2, F3, F6
        found = self.changes({})
        self.assertEqual(set(found), {"portflow", "update", "release", "pull", "export", "index", "themes", "ahead"})
        portflow = found["portflow"]
        self.assertIn('id="portflow-status"', portflow["status_html"])
        self.assertIn("refresh_html", portflow)
        self.assertEqual(portflow["fetch_students"], [])
        self.assertIn("version", found["update"])
        self.assertFalse(found["pull"]["running"])
        self.assertEqual(found["export"], {"state": "idle", "running": False})

    def test_only_what_changed_after_the_snapshot(self):   # F2
        sent = {}
        self.changes(sent)
        self.assertEqual(self.changes(sent), {})
        self.app.extensions["ollama_pull"].state["status"] = "Downloaden"
        self.assertEqual(list(self.changes(sent)), ["pull"])
        self.assertEqual(self.changes(sent), {})

    def test_a_new_connection_gets_everything_again(self):   # F6
        self.changes({})
        self.assertEqual(len(self.changes({})), 8)

    def test_advice_card_of_a_job(self):   # F3
        jobs = self.app.extensions["ai_jobs"]
        jobs.jobs[42] = {"state": "error", "kind": "advice", "step": "", "error": "Ollama is niet bereikbaar."}
        found = self.changes({})
        advice = found["advice:42"]
        self.assertEqual(advice["url"], "/evaluaties/42/advies")
        self.assertFalse(advice["busy"])
        self.assertIn('id="ai-advies"', advice["html"])

    def test_export_sends_the_panel_of_its_student(self):   # F3
        student = self.add_student("Fenna Fictief")
        exports = self.app.extensions["exports"]
        exports.job = {"state": "running", "run": "abc", "student_id": student, "student_name": "Fenna Fictief",
                       "file_name": "x.zip", "step": 1, "done": 0, "total": 0, "message": "", "summary": "",
                       "missing": [], "counts": {}, "path": None}
        export = self.changes({})["export"]
        self.assertTrue(export["running"])
        self.assertEqual(export["student_id"], student)
        self.assertIn("data-export-panel", export["panel_html"])


class TestStream(AppTestCase):
    def test_stream_starts_with_retry_and_the_snapshot(self):   # F1, F6
        response = self.client.get("/events", buffered=False)
        try:
            self.assertEqual(response.mimetype, "text/event-stream")
            chunks = iter(response.response)
            self.assertEqual(next(chunks), b"retry: 2000\n\n")
            keys = set()
            for _ in range(8):
                chunk = next(chunks).decode()
                self.assertTrue(chunk.startswith("data: ") and chunk.endswith("\n\n"))
                keys.add(json.loads(chunk[6:])["key"])
            self.assertEqual(keys, {"portflow", "update", "release", "pull", "export", "index", "themes", "ahead"})
        finally:
            response.close()

    def test_a_post_wakes_the_streams(self):   # F2
        bus = self.app.extensions["events"]
        before = bus.version
        self.client.post("/portflow/annuleren", data={"next": "/"})
        self.assertGreater(bus.version, before)
        before = bus.version
        self.client.get("/")
        self.assertEqual(bus.version, before)   # a page view changes nothing

    def test_a_task_that_ends_while_looking_is_seen_soon(self):   # F2
        running, waits = [True], []

        def look(sent):
            running[0] = False   # ends just after its state was read
            return []

        def wait(seen, timeout):
            waits.append(timeout)
            return seen
        with mock.patch.object(events, "_active", lambda: running[0]), mock.patch.object(events, "changes", look), \
                mock.patch.object(self.app.extensions["events"], "wait", wait):
            response = self.client.get("/events", buffered=False)
            for _ in range(3):   # retry and two heartbeats
                next(response.response)
            response.close()
        self.assertEqual(waits, [events.ACTIVE_SECONDS, events.IDLE_SECONDS])

    def test_wait_returns_when_notified(self):
        bus = events.Bus()
        threading.Timer(0.05, bus.notify).start()
        self.assertEqual(bus.wait(0, 5), 1)
        self.assertEqual(bus.wait(1, 0.01), 1)   # timeout: nothing new


class FakeConnection:
    def __init__(self):
        self.token = "token"
        self.busy = False
        self.expires = NOW + timedelta(hours=4)


class TestAutoRefreshDue(unittest.TestCase):   # F7, F9, F10
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.database = str(Path(self.tmp.name) / "test.sqlite3")
        db.init_db(self.database)
        self.connection = FakeConnection()
        self.now = NOW
        self.fetcher = Fetcher(self.database, self.connection, spawn=lambda work: None, now=lambda: self.now)
        self.fetcher.booted_at = NOW - timedelta(days=1)   # started long ago (F9 is tested apart)

    def tearDown(self):
        self.tmp.cleanup()

    def last_round(self, minutes_ago):
        db.set_setting(self.database, S_LAST_FETCH, (NOW - timedelta(minutes=minutes_ago)).isoformat())

    def test_an_hour_after_the_last_round(self):
        self.last_round(59)
        self.assertFalse(self.fetcher.auto_refresh_due())
        self.last_round(60)
        self.assertTrue(self.fetcher.auto_refresh_due())

    def test_never_before_the_first_round(self):
        self.assertFalse(self.fetcher.auto_refresh_due())

    def test_only_with_a_valid_token_and_no_login_running(self):
        self.last_round(90)
        self.connection.token = None
        self.assertFalse(self.fetcher.auto_refresh_due())
        self.connection.token = "token"
        self.connection.busy = True
        self.assertFalse(self.fetcher.auto_refresh_due())
        self.connection.busy = False
        self.connection.expires = NOW - timedelta(minutes=1)
        self.assertFalse(self.fetcher.auto_refresh_due())

    def test_not_while_a_round_runs(self):
        self.last_round(90)
        self.fetcher.running = True
        self.assertFalse(self.fetcher.auto_refresh_due())

    def test_the_hour_counts_from_the_last_start_also_when_it_failed(self):
        self.last_round(90)
        self.now = NOW - timedelta(minutes=10)
        self.assertTrue(self.fetcher.start([1], screen=True))   # spawn does nothing: it never completes
        self.fetcher.running = False
        self.now = NOW
        self.assertFalse(self.fetcher.auto_refresh_due())
        self.now = NOW + timedelta(minutes=50)
        self.assertTrue(self.fetcher.auto_refresh_due())


    def test_off_when_the_setting_is_off(self):   # F7
        self.last_round(90)
        save_auto_refresh(self.database, False, "60")
        self.assertFalse(self.fetcher.auto_refresh_due())
        save_auto_refresh(self.database, True, "60")
        self.assertTrue(self.fetcher.auto_refresh_due())

    def test_the_chosen_interval(self):   # F7
        save_auto_refresh(self.database, True, "120")
        self.assertEqual(auto_refresh_setting(self.database), (True, 120))
        self.last_round(90)
        self.assertFalse(self.fetcher.auto_refresh_due())
        self.last_round(120)
        self.assertTrue(self.fetcher.auto_refresh_due())
        save_auto_refresh(self.database, True, "7")   # not a choice: the saved one stays
        self.assertEqual(auto_refresh_setting(self.database), (True, 120))

    def test_the_button_says_automatic_after_an_automatic_round(self):   # F11
        self.last_round(90)
        db.set_setting(self.database, "fetch_last_changed", "3")
        self.assertTrue(self.fetcher.start([1], screen=True, automatic=True))
        self.fetcher.running = False
        self.assertTrue(self.fetcher.status()["text"].endswith("· 3 nieuw · automatisch"))
        self.assertTrue(self.fetcher.start([1], screen=True))
        self.fetcher.running = False
        self.assertNotIn("automatisch", self.fetcher.status()["text"])

    def test_on_and_every_hour_by_default(self):   # F7
        self.assertEqual(auto_refresh_setting(self.database), (True, 60))

    def test_not_right_after_start_up(self):   # F9
        self.last_round(180)
        self.fetcher.booted_at = NOW - timedelta(minutes=1)
        self.assertFalse(self.fetcher.auto_refresh_due())
        self.now = NOW + timedelta(minutes=59)
        self.assertTrue(self.fetcher.auto_refresh_due())

    def test_not_right_after_waking_from_sleep(self):   # F9
        self.connection.expires = NOW + timedelta(days=1)
        self.last_round(90)
        self.fetcher.note_check()                     # the loop checks every 30 s ...
        self.now = NOW + timedelta(seconds=30)
        self.fetcher.note_check()
        self.assertTrue(self.fetcher.auto_refresh_due())
        self.now = NOW + timedelta(hours=3)           # ... until the laptop sleeps for three hours
        self.fetcher.note_check()
        self.assertFalse(self.fetcher.auto_refresh_due())
        self.now = NOW + timedelta(hours=4)
        self.fetcher.note_check()                     # one interval after waking (no gap noted here)
        self.assertFalse(self.fetcher.auto_refresh_due())   # the 3-to-4 hour jump counts as sleep too
        self.now = NOW + timedelta(hours=5, seconds=30)
        self.fetcher._last_check = self.now - timedelta(seconds=30)
        self.fetcher.note_check()
        self.assertTrue(self.fetcher.auto_refresh_due())


class TestAutoRefreshRound(AppTestCase):   # F8
    def test_students_of_overzicht_with_its_saved_filters(self):
        third = self.add_student("Anna Verzonnen", semester=3)
        self.add_student("Bram Verzonnen", semester=4)
        self.add_student("Cas Verzonnen", semester=3, hidden=True)
        conn = db.connect(str(self.db_path))
        try:
            with self.app.app_context():
                self.assertEqual(len(auto_refresh_students(conn, None, NOW.date())), 2)   # not the hidden one
                db.set_setting(str(self.db_path), "filters_overview", json.dumps({"semester": "3"}))
                db.set_setting(str(self.db_path), "filters_students", json.dumps({"semester": "4"}))
                self.assertEqual(auto_refresh_students(conn, None, NOW.date()), [third])
        finally:
            conn.close()

    def test_starts_a_screen_round_and_wakes_the_streams(self):
        third = self.add_student("Anna Verzonnen", semester=3)
        db.set_setting(str(self.db_path), "filters_overview", json.dumps({"semester": "3"}))
        fetcher = self.app.extensions["fetcher"]
        calls = []
        fetcher.auto_refresh_due = lambda: True
        fetcher.start = lambda ids, screen=False, full=False, automatic=False: calls.append((ids, screen, full, automatic)) or True
        bus = self.app.extensions["events"]
        before = bus.version
        self.assertTrue(auto_refresh(self.app))
        self.assertEqual(calls, [([third], True, False, True)])
        self.assertGreater(bus.version, before)

    def test_nothing_when_not_due(self):
        fetcher = self.app.extensions["fetcher"]
        fetcher.auto_refresh_due = lambda: False
        fetcher.start = lambda *a, **k: self.fail("no round")
        self.assertFalse(auto_refresh(self.app))


if __name__ == "__main__":
    unittest.main()
