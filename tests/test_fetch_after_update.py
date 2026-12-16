"""Tests for spec 077: a new version fetches every student fully once. Fake Portflow; no real calls."""

import json
from contextlib import closing
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from dashboard import db
from dashboard.portflow_fetch import S_FETCHED_VERSION
from dashboard.updates import build_id
from dashboard.version import VERSION
from tests.test_faster_refresh import SkipCase


class TestAfterUpdate(SkipCase):
    def goals(self):
        return self.calls("goals")

    def test_first_round_counts_for_this_version(self):   # F4
        self.assertEqual(db.get_setting(self.database, S_FETCHED_VERSION), VERSION)
        self.assertFalse(self.fetcher.start_after_update())
        self.assertEqual(self.api.calls, [])

    def test_new_version_fetches_everyone_fully_once(self):   # F1, F3
        db.set_setting(self.database, S_FETCHED_VERSION, "0.0.1")
        self.assertTrue(self.fetcher.start_after_update())
        self.assertEqual(self.goals(), [101, 102, 103])   # unchanged portfolios too
        self.assertEqual(db.get_setting(self.database, S_FETCHED_VERSION), VERSION)
        self.api.calls.clear()
        self.assertFalse(self.fetcher.start_after_update())
        self.assertEqual(self.api.calls, [])

    def test_hidden_students_too(self):   # F1 (2026-12-16)
        with closing(db.connect(self.database)) as conn, conn:   # closed: Windows cannot remove an open file
            conn.execute("UPDATE students SET is_hidden = 1 WHERE id = ?", (self.students[102],))
        self.fetcher.start(full=True)   # Shift+click: not the hidden ones, and no version saved
        self.assertEqual(self.goals(), [101, 103])
        db.set_setting(self.database, S_FETCHED_VERSION, "0.0.1")
        self.api.calls.clear()
        self.fetcher.start_after_update()
        self.assertEqual(self.goals(), [101, 102, 103])
        self.assertEqual(db.get_setting(self.database, S_FETCHED_VERSION), VERSION)

    def test_waits_for_a_connection_and_tries_once_per_start(self):   # F1, F3
        db.set_setting(self.database, S_FETCHED_VERSION, "0.0.1")
        self.connection.token = None
        self.assertFalse(self.fetcher.start_after_update())   # not connected: wait
        self.connection.token = "token"
        with mock.patch.object(self.fetcher, "_run", lambda *a, **k: setattr(self.fetcher, "running", False)):
            self.assertTrue(self.fetcher.start_after_update())   # the round breaks off: version not saved
        self.assertEqual(db.get_setting(self.database, S_FETCHED_VERSION), "0.0.1")
        self.assertFalse(self.fetcher.start_after_update())       # no second try in the same start

    def test_a_beta_counts_as_a_new_version(self):   # F1a
        self.fetcher.version = lambda: f"{VERSION}+beta a1b2c3d"
        self.assertTrue(self.fetcher.start_after_update())
        self.assertEqual(self.goals(), [101, 102, 103])
        self.assertEqual(db.get_setting(self.database, S_FETCHED_VERSION), f"{VERSION}+beta a1b2c3d")
        self.api.calls.clear()
        self.assertFalse(self.fetcher.start_after_update())   # the same beta: no second round
        self.fetcher.version = lambda: VERSION                 # back to the release
        self.fetcher._update_tried = None                      # a new start of the app
        self.assertTrue(self.fetcher.start_after_update())


class TestBuildId(unittest.TestCase):   # F1a
    def test_release_and_beta(self):
        with tempfile.TemporaryDirectory() as folder:
            self.assertEqual(build_id(Path(folder)), VERSION)
            commit = "a1b2c3d" + "0" * 33
            (Path(folder) / ".beta").write_text(json.dumps({"commit": commit, "branch": "main"}), encoding="utf-8")
            self.assertEqual(build_id(Path(folder)), f"{VERSION}+beta a1b2c3d")
