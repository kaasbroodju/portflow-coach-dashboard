"""Tests for collapsing the sidebar (spec 065). Run with: python -m unittest"""

from dashboard import db
from tests.test_app import ShellTestCase


def part(html: str, start: str, end: str) -> str:
    return html[html.index(start):html.index(end, html.index(start))]


class TestSidebarCollapse(ShellTestCase):
    def html(self, path="/"):
        return self.client.get(path).get_data(as_text=True)

    def test_settings_in_user_menu_not_in_sidebar(self):  # F1
        html = self.html("/instellingen")
        self.assertNotIn("Instellingen", part(html, '<aside class="sidebar">', "</aside>"))
        topbar = part(html, '<header class="topbar">', "</header>")
        self.assertRegex(topbar, r'class="user-menu-item is-active" href="/instellingen" aria-current="page"')
        self.assertNotIn("user-menu-item is-active", part(self.html("/"), '<header class="topbar">', "</header>"))

    def test_expanded_at_first_start(self):  # F2, F6
        html = self.html()
        self.assertIn('<div class="shell" id="shell">', html)
        self.assertIn('name="ingeklapt" value="1"', html)
        self.assertIn('aria-expanded="true"', part(html, '<aside class="sidebar">', "</aside>"))

    def test_collapse_is_remembered(self):  # F2, F6, F7
        response = self.client.post("/zijbalk", data={"ingeklapt": "1", "next": "/evaluaties"})
        self.assertEqual((response.status_code, response.headers["Location"]), (302, "/evaluaties"))
        self.assertEqual(db.get_setting(str(self.db_path), db.S_SIDEBAR_COLLAPSED), "1")
        html = self.html("/notities")
        self.assertIn('<div class="shell is-collapsed" id="shell">', html)   # already in the HTML: no jump when loading
        self.assertIn('name="ingeklapt" value="0"', html)
        self.client.post("/zijbalk", data={"ingeklapt": "0"}, headers={"X-Fetch": "1"})
        self.assertIn('<div class="shell" id="shell">', self.html())

    def test_fetch_gets_no_redirect(self):  # F2: app.js toggles without reloading
        response = self.client.post("/zijbalk", data={"ingeklapt": "1"}, headers={"X-Fetch": "1"})
        self.assertEqual(response.status_code, 204)

    def test_only_local_redirects(self):
        response = self.client.post("/zijbalk", data={"ingeklapt": "1", "next": "//elders.example"})
        self.assertEqual(response.headers["Location"], "/")

    def test_no_heading_werkruimte(self):  # F8
        self.assertNotIn("Werkruimte", self.html())

    def test_icons_have_a_name(self):  # F3: a tooltip with the name next to an icon without label
        sidebar = part(self.html(), '<aside class="sidebar">', "</aside>")
        for label in ("Overzicht", "Evaluaties", "Notities", "Beheer", "Studenten"):
            self.assertIn(f'title="{label}"', sidebar)
