"""Spec 045, F16, F17: the login browser Chrome on Linux."""

import contextlib
import io
import unittest
from pathlib import Path
from unittest import mock

from dashboard import browsers
from dashboard.portflow_login import chrome_options, start_error


class ChromeOnLinuxTest(unittest.TestCase):
    def test_linux_finds_chrome_on_the_search_path(self):
        with mock.patch("shutil.which", lambda name: __file__ if name == "google-chrome-stable" else None):
            self.assertEqual(browsers.known_path("chrome", "Linux"), Path(__file__))
        with mock.patch("shutil.which", lambda name: None):
            self.assertIsNone(browsers.known_path("chrome", "Linux"))

    def test_linux_starts_the_program_that_was_found(self):
        path = Path("/somewhere/google-chrome")
        self.assertEqual(chrome_options(path, "Linux"), {"executable_path": str(path)})
        for system in ("Darwin", "Windows"):
            self.assertEqual(chrome_options(path, system), {"channel": "chrome"})

    def test_a_missing_program_is_not_reported_as_an_open_window(self):
        with contextlib.redirect_stdout(io.StringIO()) as log:
            missing = start_error(Exception("Chromium distribution 'chrome' is not found at /opt/x"))
            locked = start_error(Exception("Opening in existing browser session."))
        self.assertEqual((missing.kind, locked.kind), ("browser_missing", "profile_locked"))
        self.assertIn("/opt/x", log.getvalue())


if __name__ == "__main__":
    unittest.main()
