"""Spec 083: the dashboard as an installable app."""

import struct
import tempfile
import unittest
from pathlib import Path

from dashboard import create_app
from dashboard.version import VERSION

STATIC = Path(__file__).resolve().parent.parent / "dashboard" / "static"


class PwaTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.addCleanup(folder.cleanup)
        self.client = create_app(Path(folder.name) / "test.sqlite3").test_client()

    def get(self, url):
        response = self.client.get(url, base_url="http://127.0.0.1:5050")
        self.addCleanup(response.close)
        self.assertEqual(response.status_code, 200, url)
        return response

    def test_pages_link_to_the_manifest(self):
        page = self.get("/").get_data(as_text=True)
        self.assertIn('rel="manifest" href="/manifest.webmanifest"', page)
        self.assertIn("apple-touch-icon", page)

    def test_manifest_has_name_own_window_and_icons_of_the_right_size(self):
        response = self.get("/manifest.webmanifest")
        self.assertEqual(response.mimetype, "application/manifest+json")
        manifest = response.get_json(force=True)
        self.assertEqual(manifest["name"], "Portflow coach dashboard")
        self.assertEqual((manifest["display"], manifest["start_url"]), ("standalone", "/"))
        self.assertEqual([icon["sizes"] for icon in manifest["icons"]], ["192x192", "512x512"])
        for icon in manifest["icons"]:
            data = self.get(icon["src"]).data
            self.assertEqual("%dx%d" % struct.unpack(">II", data[16:24]), icon["sizes"])

    def test_service_worker_comes_from_the_root_and_changes_with_the_version(self):
        response = self.get("/service-worker.js")
        self.assertEqual(response.mimetype, "text/javascript")
        self.assertTrue(response.get_data(as_text=True).startswith(f"// {VERSION}\n"))

    def test_only_the_offline_page_is_cached_and_it_needs_nothing_else(self):
        script = (STATIC / "service-worker.js").read_text(encoding="utf-8")
        self.assertEqual(script.count("cache.add"), 1)
        self.assertNotIn("cache.put", script)
        page = self.get("/static/offline.html").get_data(as_text=True)
        self.assertNotIn("src=", page)
        self.assertNotIn("<link", page)


if __name__ == "__main__":
    unittest.main()
