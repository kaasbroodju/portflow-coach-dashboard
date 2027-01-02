"""Tests for spec 083: the read-only functions (F8, F9) and the harness, with a fake model. Invented data."""

import json
import sqlite3
import tempfile
import unittest
from pathlib import Path

from dashboard import ask, db, notes, ollama
from dashboard.ask_tools import PAGE, SPECS, Tools, as_text, open_read_only
from tests import ask_data
from tests.test_ai_advice import OllamaServer


class AskCase(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.addCleanup(folder.cleanup)
        self.path = ask_data.make(Path(folder.name) / "test.sqlite3")
        self.tools = Tools(self.path, ask_data.TODAY)
        self.addCleanup(lambda: self.tools.close())

    def numbers(self, result, key="resultaten"):
        self.assertNotIn("fout", result)
        return {r["nummer"] for r in result[key]}


class TestReadOnly(AskCase):
    def test_writing_fails(self):
        for conn in (self.tools.conn, open_read_only(self.path, guarded=False)):
            for sql in ("DELETE FROM notes", "UPDATE students SET name = 'x'", "INSERT INTO settings VALUES ('a', 'b')",
                        "DROP TABLE notes", "CREATE TABLE x (y)"):
                with self.subTest(sql=sql), self.assertRaises(sqlite3.DatabaseError):
                    conn.execute(sql)

    def test_secrets_and_attendance_are_blocked(self):
        for sql in ("SELECT value FROM settings", "SELECT count(*) FROM settings", "SELECT * FROM meetings",
                    "SELECT * FROM attendance", "SELECT (SELECT value FROM settings LIMIT 1) FROM notes",
                    "ATTACH DATABASE ':memory:' AS other", "PRAGMA query_only = OFF"):
            with self.subTest(sql=sql), self.assertRaises(sqlite3.DatabaseError):
                self.tools.conn.execute(sql).fetchall()

    def test_no_function_returns_the_token(self):
        for spec in SPECS:
            name = spec["function"]["name"]
            values = {"student": "Lina", "nummer": "E101-RE", "vaardigheid": "RE", "niveau": 1, "criterium": "x",
                      "titel": "Bronnen", "beschrijving": "In de tekst.", "vaardigheden": ["OC"]}
            wanted = {k: values[k] for k in spec["function"]["parameters"]["required"]}
            self.assertNotIn("geheim-token", json.dumps(self.tools.call(name, wanted)), name)


class TestFunctions(AskCase):
    def test_own_assessments_of_a_skill(self):
        result = self.tools.call("zoek_evaluaties", {"vaardigheid": "RE", "beoordelaar": "ik"})
        self.assertEqual(self.numbers(result), {"E101-RE", "E102-RE", "E103-RE", "E104-RE"})
        self.assertEqual(result["totaal"], 4)
        self.assertEqual(result["resultaten"][0]["nummer"], "E104-RE")   # newest first

    def test_search_words_period_level_and_status(self):
        call = lambda **values: self.numbers(self.tools.call("zoek_evaluaties", values))
        self.assertEqual(call(zoekwoorden="korthagen, starr"), {"E101-RE", "E103-RE", "E105-RE"})
        self.assertEqual(call(student="sem", vanaf="2026-11-01"), {"E120-KPM"})
        self.assertEqual(call(student="daan", niveau=2), {"E107-PL"})
        self.assertEqual(call(status="wacht op mij"), {"E110-PL", "E111-SW"})
        self.assertEqual(call(status="wacht op mij", beoordelaar="ik"), {"E110-PL", "E111-SW"})

    def test_one_evaluation_completely(self):
        result = self.tools.call("lees_evaluatie", {"nummer": "e101-re"})
        self.assertEqual(result["beoordelingen"][0]["tekst"], "Ga dieper in op wat dit over jou zegt.")
        self.assertEqual(result["beoordelingen"][0]["door"], "ik (de gebruiker)")
        self.assertEqual(result["algemene_toelichtingen"][0]["tekst"], "Een duidelijke stap vooruit.")
        self.assertEqual(result["genoemde_bewijsstukken"], [{"nummer": "B1-501", "naam": "Retro sprint 3"}])

    def test_feedback_notes_and_evidence(self):
        feedback = self.tools.call("zoek_feedback", {"schrijver": "ik", "zoekwoorden": "test"})
        self.assertEqual(self.numbers(feedback), {"F302"})
        self.assertEqual(self.numbers(self.tools.call("zoek_feedback", {"schrijver": "ik", "zoekwoorden": "testen"})), {"F302"})
        self.assertIn("Niets gevonden", self.tools.call("zoek_feedback", {"zoekwoorden": "paard"})["let_op"])
        self.assertIn("zoek_evaluaties", self.tools.call("zoek_feedback", {"zoekwoorden": "paard"})["let_op"])
        self.assertEqual(feedback["resultaten"][0]["reactie_op"], "Zijn mijn tests zo voldoende?")
        self.assertEqual(self.numbers(self.tools.call("zoek_notities", {"over": "horizon"})), {"N1", "N2"})
        self.assertIn("zoek_feedback", self.tools.call("zoek_notities", {"over": "Sem"})["let_op"])   # written elsewhere
        evidence = self.tools.call("zoek_bewijsstukken", {"zoekwoorden": "database"})
        self.assertEqual(self.numbers(evidence), {"B2-502"})
        self.assertIn("3 van de 6", evidence["niet_bekeken"])   # F6

    def test_notes_that_are_off_are_not_searched(self):   # spec 058, F17
        conn = db.connect(self.path)
        notes.set_enabled(conn, False)
        conn.close()
        tools = Tools(self.path, ask_data.TODAY)
        self.addCleanup(tools.close)
        self.assertIn("uitgezet", tools.call("zoek_notities", {"over": "Horizon"})["fout"])

    def test_students_levels_lef_and_drafts(self):
        self.assertEqual(self.numbers(self.tools.call("zoek_studenten", {"squad": "lantaarn"})), {"S4", "S5", "S6"})
        levels = self.tools.call("lees_voortgang", {"student": "Daan Mol"})["resultaten"][0]
        self.assertEqual((levels["behaald"]["PL"], levels["behaald"]["BD"]), ("niveau 1, daarna niveau 2", "nog geen"))
        self.assertTrue(self.tools.call("lees_lef", {"vaardigheid": "RE", "niveau": 2})["tekst"])
        self.assertEqual(self.numbers(self.tools.call("zoek_concepten", {})), {"E110-PL"})

    def test_reading_evidence(self):
        self.assertIn("fout", self.tools.call("lees_bewijsstuk", {"nummer": "B2-502"}))   # not connected
        self.tools.read_evidence = lambda student, evidence: f"inhoud van {student}-{evidence}"
        self.assertEqual(self.tools.call("lees_bewijsstuk", {"nummer": "B2-502"})["tekst"], "inhoud van 2-502")
        self.assertIn("bestaat niet", self.tools.call("lees_bewijsstuk", {"nummer": "B1-502"})["fout"])

    def test_mistakes_give_a_message(self):
        for name, values, expected in (
                ("verwijder_notitie", {}, "bestaat niet"), ("zoek_evaluaties", {"vaardigheid": "XX"}, "een van deze"),
                ("zoek_evaluaties", {"kleur": "rood"}, "kent 'kleur' niet"), ("zoek_evaluaties", {"student": "Piet"}, "Geen student"),
                ("zoek_notities", {"vanaf": "gisteren"}, "JJJJ-MM-DD"), ("zoek_notities", {"over": "opdrachtgever"}, "zoekwoorden"), ("lees_evaluatie", {}, "heeft nog nodig"),
                ("zoek_evaluaties", "geen object", "object")):
            with self.subTest(name=name, values=values):
                self.assertIn(expected, self.tools.call(name, values)["fout"])

    def test_pages(self):
        rows = [{"nummer": f"N{i}"} for i in range(PAGE + 2)]
        first, second = self.tools._listed(rows), self.tools._listed(rows, 2)
        self.assertEqual((first["totaal"], len(first["resultaten"]), len(second["resultaten"])), (PAGE + 2, PAGE, 2))
        self.assertIn("bladzijde 2", first["let_op"])
        self.assertNotIn("let_op", second)

    def test_shortened_result_is_valid_json_and_says_so(self):
        result = json.loads(as_text({"totaal": 50, "resultaten": [{"nummer": f"N{i}", "tekst": "x" * 100} for i in range(50)]}, 2000))
        self.assertEqual(result["totaal"], 50)
        self.assertLess(len(result["resultaten"]), 20)
        self.assertIn("weggelaten", result["ingekort"])


class TestJudging(AskCase):
    """F7."""

    def judge(self, outcomes):
        self.tools.judge = lambda criterion, text: next((o for word, o in outcomes.items() if word in text),
                                                        {"uitkomst": "nee", "citaat": ""})
        return self.tools.call("beoordeel_teksten", {"criterium": "Korthagen", "vaardigheid": "RE", "beoordelaar": "ik"})

    def test_yes_needs_a_literal_quote(self):
        result = self.judge({"Korthagen": {"uitkomst": "ja", "citaat": '"Volgens de cirkel van Korthagen"'},
                             "vijf fasen": {"uitkomst": "ja", "citaat": "dit staat er niet"}})
        self.assertEqual(self.numbers(result, "voldoet"), {"E101-RE"})
        self.assertEqual(self.numbers(result, "mogelijk"), {"E102-RE"})
        self.assertEqual((result["gelezen"], result["totaal"]), (4, 4))

    def test_stopping_keeps_what_was_found(self):
        seen = []
        self.tools.stopped = lambda: len(seen) >= 2
        self.tools.judge = lambda criterion, text: seen.append(text) or {"uitkomst": "nee"}
        result = self.tools.call("beoordeel_teksten", {"criterium": "x", "vaardigheid": "RE", "beoordelaar": "ik"})
        self.assertEqual((result["gelezen"], result["let_op"]), (2, "Gestopt na 2 van 4."))


def call(name, **values):
    return {"role": "assistant", "content": "", "tool_calls": [{"function": {"name": name, "arguments": values}}]}


def say(text):
    return {"role": "assistant", "content": text}


class TestHarness(AskCase):
    def run_model(self, *messages, **options):
        """Ask with a model that gives these messages one by one (the last one again and again)."""
        self.turns = []

        def turn(conversation, specs):
            self.turns.append((list(conversation), specs))
            return messages[min(len(self.turns), len(messages)) - 1]
        return ask.ask("vraag", self.tools, turn, **options)

    def test_search_then_answer(self):
        steps = []
        result = self.run_model(call("zoek_notities", over="Horizon"), say("Er zijn twee notities [N1] en [N2]."),
                                on_step=steps.append)
        self.assertEqual(result["nummers"], ["N1", "N2"])
        self.assertTrue(result["zelf_klaar"])
        self.assertEqual((steps[0]["functie"], steps[0]["totaal"]), ("zoek_notities", 2))
        self.assertIn("Standup liep uit", self.turns[1][0][-1]["content"])

    def test_made_up_numbers_are_left_out(self):
        result = self.run_model(call("zoek_notities", over="Horizon"), say("Zie [N1], [N99] en [E101-RE]."))
        self.assertEqual(result["nummers"], ["N1"])

    def test_an_error_goes_back_to_the_model(self):
        result = self.run_model(call("zoek_alles"), call("zoek_notities", over="Horizon"), say("[N1]"))
        self.assertIn("bestaat niet", self.turns[1][0][-1]["content"])
        self.assertEqual(result["nummers"], ["N1"])

    def test_arguments_as_text(self):
        message = {"role": "assistant", "content": "", "tool_calls": [
            {"function": {"name": "zoek_notities", "arguments": '{"over": "Horizon"}'}}]}
        self.assertEqual(self.run_model(message, say("[N2]"))["nummers"], ["N2"])

    def test_the_same_call_twice_ends_the_search(self):
        result = self.run_model(call("zoek_notities", over="Horizon"), call("zoek_notities", over="Horizon"), say("[N1]"))
        self.assertFalse(result["zelf_klaar"])
        self.assertEqual(self.turns[-1][1], [])   # no functions any more
        self.assertEqual(result["tekst"], "[N1]")

    def test_at_most_max_steps(self):
        calls = [call("zoek_notities", zoekwoorden=f"woord{i}") for i in range(30)]
        result = self.run_model(*calls)
        self.assertEqual((len(self.turns), len(result["stappen"])), (ask.MAX_STEPS + 1, ask.MAX_STEPS))
        self.assertFalse(result["zelf_klaar"])

    def test_results_fit_in_the_context(self):
        conn = sqlite3.connect(self.path)
        with conn:
            conn.executemany("INSERT INTO notes (squad_id, created_at, text) VALUES (1, '2026-12-05', ?)",
                             [("woord " * 190 + str(i),) for i in range(60)])
        conn.close()
        self.run_model(*[call("zoek_notities", over="Horizon", bladzijde=i) for i in range(1, 5)], say("klaar"), num_ctx=4096)
        results = sum(len(m["content"]) for m in self.turns[-1][0] if m["role"] == "tool")
        self.assertLess(results, 4096 * ask.CHARS_PER_TOKEN)

    def test_judged_texts_are_in_the_answer(self):
        self.tools.judge = lambda criterion, text: {"uitkomst": "ja" if "Korthagen" in text else "nee", "citaat": "cirkel van Korthagen"}
        result = self.run_model(call("beoordeel_teksten", criterium="Korthagen", beoordelaar="ik"), say("Eén reflectie."))
        self.assertEqual(result["nummers"], ["E101-RE"])

    def test_history_goes_along(self):
        self.run_model(say("ok"), history=[{"role": "user", "content": "eerder"}, {"role": "assistant", "content": "antwoord"}])
        self.assertEqual([m["content"] for m in self.turns[0][0]][1:], ["eerder", "antwoord", "vraag"])


class TestOllamaTools(unittest.TestCase):
    def test_functions_are_sent_and_calls_come_back(self):
        with OllamaServer(chunks=("Even ", "zoeken")) as server:
            message = ollama.chat_tools(server.url, "model", [{"role": "user", "content": "hoi"}], SPECS, num_ctx=4096)
        self.assertEqual(message, {"role": "assistant", "content": "Even zoeken"})
        self.assertEqual(len(server.bodies[0]["tools"]), len(SPECS))
        self.assertEqual(server.bodies[0]["options"]["num_ctx"], 4096)

    def test_only_on_this_laptop(self):
        with self.assertRaises(ollama.OllamaError):
            ollama.chat_tools("http://voorbeeld.nl:11434", "model", [], SPECS)


if __name__ == "__main__":
    unittest.main()
