"""Spec 048: the LEF colours of the Open-ICT guilds, and guilds as a dot with their code.
Based on the tests of Morris in pull request #2."""

import re
import sqlite3
import tempfile
import unittest
from pathlib import Path

from dashboard import create_app, db, guilds

LEF = {"UX": "#880E4F", "BIT": "#9A7300", "CS": "#085308", "CI": "#59C759", "FE": "#D35400",
       "BE": "#B71C1C", "AI": "#4B0082", "GD": "#8950C7", "TI": "#001F3F"}


class GuildColorsCase(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.db_path = str(Path(self.tmp.name) / "test.sqlite3")
        db.init_db(self.db_path)

    def tearDown(self):
        self.tmp.cleanup()

    def sql(self, query, args=()):
        conn = sqlite3.connect(self.db_path)
        try:
            with conn:
                return conn.execute(query, args).fetchall()
        finally:
            conn.close()

    def colors(self):
        return dict(self.sql("SELECT code, color FROM guilds"))


class TestPresetColors(GuildColorsCase):   # F1
    def test_every_open_ict_guild_has_its_lef_colour(self):
        self.assertEqual(guilds.preset_colors(), LEF)
        self.assertEqual({code for code, _, _ in guilds.read_preset()}, set(LEF))   # the fourth column does not disturb

    def test_add_preset_uses_the_lef_colours(self):
        conn = db.connect(self.db_path)
        try:
            self.assertEqual(guilds.add_preset(conn), 9)
            self.assertEqual(guilds.add_preset(conn), 0)
        finally:
            conn.close()
        self.assertEqual(self.colors(), LEF)

    def test_own_guild_keeps_the_default_colour(self):
        self.assertEqual(guilds.DEFAULT_COLOR, "#909DB9")


class TestExistingGuilds(GuildColorsCase):   # F2
    def test_acceptance_once_and_only_the_default_colour(self):
        self.sql("INSERT INTO guilds (code, name, color) VALUES ('BE', 'Back-end gilde', '#909DB9'), "
                 "('FE', 'Front-end gilde', '#123456'), ('XY', 'Eigen gilde', '#909DB9')")
        self.sql("DELETE FROM settings WHERE key = ?", (guilds.S_PRESET_COLORS_APPLIED,))   # a database from before
        db.init_db(self.db_path)
        self.assertEqual(self.colors(), {"BE": "#B71C1C", "FE": "#123456", "XY": "#909DB9"})

        self.sql("UPDATE guilds SET color = '#909DB9' WHERE code = 'BE'")   # chosen by the user afterwards
        db.init_db(self.db_path)
        self.assertEqual(self.colors()["BE"], "#909DB9")

    def test_new_database_is_marked_too(self):
        self.assertEqual(self.sql("SELECT value FROM settings WHERE key = ?", (guilds.S_PRESET_COLORS_APPLIED,)),
                         [("1",)])


class TestTextColor(unittest.TestCase):   # F4
    def test_acceptance_best_readable(self):
        self.assertEqual(guilds.text_color("#59C759"), guilds.DARK_TEXT)   # CI
        self.assertEqual(guilds.text_color("#909DB9"), guilds.DARK_TEXT)   # the default colour
        for code in ("UX", "BIT", "CS", "FE", "BE", "AI", "GD", "TI"):
            self.assertEqual(guilds.text_color(LEF[code]), "#fff", code)

    def test_unknown_colour_gives_white(self):
        self.assertEqual(guilds.text_color(""), "#fff")
        self.assertEqual(guilds.text_color("rood"), "#fff")


class TestPages(GuildColorsCase):   # F3, F4
    def setUp(self):
        super().setUp()
        app = create_app(self.db_path)
        self.client = app.test_client()
        conn = db.connect(self.db_path)
        try:
            guilds.add_preset(conn)
        finally:
            conn.close()

    def test_guild_cards_have_readable_codes(self):   # F4
        html = self.client.get("/gildes").get_data(as_text=True)
        self.assertIn('class="code-block on-light" style="background: #59C759; color: #1f1f1f">CI<', html)
        self.assertIn('class="code-block" style="background: #B71C1C; color: #fff">BE<', html)

    def test_macro_shows_a_dot_per_guild(self):   # F3
        with self.client.application.app_context():
            template = self.client.application.jinja_env.from_string(
                '{% from "_guild_badge.html" import guild_badges %}{{ guild_badges(gs) }}|{{ guild_badges([]) }}'
                '|{{ guild_badges([], "Nog geen gilde") }}')
            html = template.render(gs=[{"code": "CI", "guild_name": "Cloud & Infra gilde", "guild_color": "#59C759"},
                                       {"code": "CS", "name": "Cybersecurity gilde", "color": "#085308"}])
        dots, none, staff_none = html.split("|")
        self.assertEqual(re.findall(r'title="([^"]+)"><span class="guild-dot" style="background: (#\w+)"', dots),
                         [("Cloud &amp; Infra gilde", "#59C759"), ("Cybersecurity gilde", "#085308")])
        self.assertIn("</span>CI</span>", dots)
        self.assertIn(">–<", none)
        self.assertIn(">Nog geen gilde<", staff_none)


if __name__ == "__main__":
    unittest.main()
