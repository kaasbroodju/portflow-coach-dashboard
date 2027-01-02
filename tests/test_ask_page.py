"""Tests for the page Vragen (spec 083, F1-F7, F11, F14, F15), with invented data and a fake model."""

import re
import tempfile
import threading
import time
import unittest
from unittest import mock
from pathlib import Path

from dashboard import ask_jobs, ask_talks, create_app, db, embeddings, events, hide_names, notes, ollama, reset
from tests import ask_data


def call(name, **arguments):
    return {"role": "assistant", "content": "", "tool_calls": [{"function": {"name": name, "arguments": arguments}}]}


def say(text):
    return {"role": "assistant", "content": text}


KORTHAGEN = [call("beoordeel_teksten", criterium="gebaseerd op Korthagen", vaardigheid="RE", beoordelaar="ik"),
             say("Er zijn twee reflecties: [E101-RE] en [E102-RE]. En [E999-RE].")]


def judge(url, model, system, question, schema, **options):
    text = question.split("Zelfevaluatie:\n", 1)[1]
    if "cirkel van Korthagen" in text:
        return {"uitkomst": "ja", "citaat": "cirkel van Korthagen"}
    if "vijf fasen" in text:
        return {"uitkomst": "ja", "citaat": "dit staat er niet"}
    return {"uitkomst": "nee", "citaat": ""}


class AskPageCase(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.path = ask_data.make(Path(folder.name) / "test.sqlite3")
        self.app = create_app(self.path)
        self.client = self.app.test_client()
        self.messages: list[list[dict]] = []      # what the model got, per turn
        self.judge = judge
        self.threads: list[threading.Thread] = []
        self.conn = db.connect(self.path)
        self.addCleanup(self.conn.close)
        self.use()

    def use(self, *script, wait=True, has_model=True):
        """A model that gives these messages one by one. wait=False: the job runs in a thread."""
        script = list(script)

        def chat_tools(url, model, messages, tools, *, cancel=None, progress=None, **options):
            self.messages.append([dict(m) for m in messages])
            message = script.pop(0)
            if callable(message):
                message = message(cancel)
            progress(message["content"])
            return message

        def spawn(target):
            thread = threading.Thread(target=target, daemon=True)
            self.threads.append(thread)
            thread.start()
            if wait:
                thread.join(20)
        self.jobs = self.app.extensions["ask"] = ask_jobs.Jobs(
            self.path, lambda: None, chat_tools=chat_tools, chat=lambda *a, **k: self.judge(*a, **k),
            has_model=lambda url, model: has_model, query_vector=lambda database, text: None, spawn=spawn)

    def ask(self, question, talk=None, status=302):
        response = self.client.post("/vragen", data={"vraag": question, **({"gesprek": talk} if talk else {})})
        self.assertEqual(response.status_code, status)
        return int(re.search(r"/vragen/(\d+)", response.headers["Location"]).group(1)) if status == 302 else response.get_data(as_text=True)

    def html(self, talk):
        return self.client.get(f"/vragen/{talk}").get_data(as_text=True)

    def until(self, check):
        for _ in range(200):
            if check():
                return
            time.sleep(0.02)
        self.fail("too long")

    def finish(self):
        for thread in self.threads:
            thread.join(20)
        self.assertFalse(self.jobs.running())

    def card(self, html, title):
        return next(a for a in re.findall(r'<article class="ask-card".*?</article>', html, re.S) if title in a)


class AnswerCase(AskPageCase):
    def test_the_page_opens_without_asking_ollama(self):   # F1
        original = ollama._json
        ollama._json = lambda *a, **k: self.fail("asked Ollama")
        try:
            html = self.client.get("/vragen").get_data(as_text=True)
        finally:
            ollama._json = original
        self.assertIn("Wat wil je terugvinden?", html)
        self.assertLess(html.index("Notities"), html.index('<span class="nav-label">Vragen</span>'))

    def test_status_when_ollama_is_off(self):   # F1, acceptatie
        def off(url):
            raise ollama.OllamaError("Ollama is niet bereikbaar. Is Ollama gestart?")
        original, ollama.models = ollama.models, off
        try:
            html = self.client.get("/vragen/model").get_data(as_text=True)
        finally:
            ollama.models = original
        self.assertIn("Ollama is niet bereikbaar", html)
        self.assertIn("/instellingen/ai-advies", html)

    def test_question_answer_steps_and_cards(self):   # F2, F3, F5
        self.use(*KORTHAGEN)
        talk = self.ask("Welke reflecties die ik heb nagekeken zijn gebaseerd op Korthagen?")
        html = self.html(talk)
        self.assertIn("Zelfevaluaties gelezen: <b>&#34;gebaseerd op Korthagen&#34;, RE, beoordeeld door jou</b> · 4 van 4 gelezen", html)
        self.assertIn("Alle 4 teksten zijn gelezen.", html)                         # F6
        self.assertIn("Past bij \"gebaseerd op Korthagen\" <span>· 1</span>", html)
        lina = self.card(html, "Lina Post")
        self.assertIn("<mark>cirkel van Korthagen</mark>", lina)
        self.assertIn("Past volgens het model bij", lina)
        self.assertEqual(html.count("Het model twijfelt of dit past"), 1)
        self.assertIn('"Ga dieper in op wat dit over jou zegt."', lina)              # literally from the database
        self.assertIn('href="/evaluaties/101"', lina)
        self.assertIn("Mogelijk <span>· 1", html)                                    # a quote that is not in the text
        self.assertNotIn("E101-RE", re.sub(r'data-keep="[^"]*"', "", html))          # numbers are for the model
        self.assertNotIn("E999", html)                                               # made up
        self.assertIn(f'href="#kaart-{self.jobs.status()["turn_id"]}-1"', html)

    def test_the_own_texts_are_complete(self):   # F14, acceptatie
        with self.conn:
            self.conn.execute("INSERT INTO evidence_comments (comment_id, student_id, evidence_id, parent_id, created_at, author_name, "
                              "author_role, text) VALUES (306, 1, 501, 304, '2026-10-29', ?, 'coach', 'Kijk ook naar je rol.')", (ask_data.COLLEAGUE,))
        self.use(*KORTHAGEN)
        lina = self.card(self.html(self.ask("Korthagen?")), "Lina Post")
        own = lina[lina.index('class="ask-own"'):]
        self.assertIn("3 teksten, 24 woorden", own)
        for text in ("<mark>Ga dieper in op wat dit over jou zegt.</mark>", "Een duidelijke stap vooruit.",
                     "Welk punt raakte jou het meest? Begin daar je reflectie mee.", "Kan ik deze retro gebruiken voor mijn reflectie?"):
            self.assertIn(text, own)
        self.assertIn("Joost Hendriks · coach", own)                                 # in the conversation, not counted
        self.assertLess(own.index("Kan ik deze retro"), own.index("Welk punt raakte"))

    def test_feedback_is_shown_as_a_conversation(self):   # F15, acceptatie
        self.use(call("zoek_feedback", zoekwoorden="test"), say("Je schreef dat bij [F302]. Joost bij [F303]."))
        html = self.html(self.ask("Feedback over testen?"))
        self.assertEqual(html.count('<article class="ask-card"'), 1)                 # two remarks at one piece of evidence
        self.assertIn("Zijn mijn tests zo voldoende?", html)
        self.assertRegex(html, r'ask-say is-me is-found">\s*<small>Jij')
        self.assertIn("/studenten/3/bewijsstuk?ids=504", html)

    def test_notes_students_and_other_evidence(self):   # F15
        self.use(call("zoek_notities", over="Horizon"), call("zoek_studenten", squad="Lantaarn"), call("zoek_bewijsstukken", zoekwoorden="database"),
                 say("Zie [N1], [S4] en [B2-502]."))
        html = self.html(self.ask("Van alles?"))
        self.assertIn("Standup liep uit.", self.card(html, "Notitie openen"))
        self.assertIn("/notities?over=project-1#notitie-1", html)
        notes.set_enabled(self.conn, False)                                          # spec 058, F17
        self.assertNotIn("Standup liep uit.", self.html(1))
        self.assertIn("Notities staan uit", self.html(1))
        notes.set_enabled(self.conn, True)
        self.assertIn("Student openen", self.card(html, "Daan Mol"))
        self.assertIn("Nog geen feedback bij dit bewijsstuk.", self.card(html, "Database-ontwerp v2"))
        self.assertIn("Van 3 van de 6 studenten zijn de bewijsstukken nog nooit opgehaald.", html)   # F6

    def test_text_of_the_model_is_safe(self):   # F10
        self.use(say('<script>x</script> ![foto](http://kwaad.nl/a.png) [klik](http://kwaad.nl) **vet**'))
        answer = re.search(r'<div class="ask-answer">.*?</div>', self.html(self.ask("Hoi")), re.S).group(0)
        self.assertNotIn("<script", answer)
        self.assertNotIn("kwaad.nl", answer)
        self.assertIn("<strong>vet</strong>", answer)

    def test_follow_up_knows_what_was_found(self):   # F2
        self.use(*KORTHAGEN, say("Alleen [E101-RE]."))
        talk = self.ask("Korthagen?")
        self.assertEqual(self.ask("Alleen die van november", talk), talk)
        sent = self.messages[-1]
        self.assertEqual([m["role"] for m in sent], ["system", "user", "assistant", "user"])
        self.assertIn("[E101-RE] Lina Post · Reflectie sprint 3 · 2026-11-02", sent[-1]["content"])
        last = self.html(talk).rsplit('<article class="ask-turn"', 1)[1]
        self.assertIn("Lina Post", last)                                             # found earlier, so it may be shown
        self.assertNotIn("Eerder in dit gesprek", last)

    def test_wrong_input(self):
        self.assertIn("Typ eerst een vraag.", self.ask("  ", status=400))
        self.assertIn("te lang", self.ask("x" * 2001, status=400))
        self.use(has_model=False)
        self.assertIn("staat niet in Ollama", self.html(self.ask("Hoi")))


class WaitingCase(AskPageCase):
    def many(self, count=30):
        with self.conn:
            for n in range(count):
                self.conn.execute("INSERT INTO evaluations (student_id, skill, kind, date, review_request_id, review_request_title, text) "
                                  "VALUES (1, 'FO', 'self', '2026-11-01', ?, 'FO', ?)", (500 + n, f"Verhaal {n} cirkel van Korthagen"))

    SCRIPT = [call("beoordeel_teksten", criterium="gebaseerd op Korthagen", vaardigheid="FO"), say("Klaar.")]

    def test_asks_first_with_many_texts(self):   # F7
        self.many()
        self.use(*self.SCRIPT, wait=False)
        talk = self.ask("Korthagen bij FO?")
        self.until(lambda: self.jobs.status()["confirm"])
        html = self.html(talk)
        self.assertIn("Het model leest 30 zelfevaluaties één voor één", html)
        self.assertIn("25 minuten", html)                                            # 30 x 50 s, nothing measured yet
        self.assertIn("Er loopt nog een vraag", self.ask("Nog een vraag", status=409))
        self.client.post(f"/vragen/{talk}/keuze", data={"keuze": "beste"})
        self.finish()
        html = self.html(talk)
        self.assertIn("Gelezen zijn 20 van 30 teksten; de rest is niet bekeken.", html)
        self.assertIn("<span>· 20</span>", html)
        self.assertIsNotNone(db.get_setting(self.path, ask_jobs.S_PACE))

    def test_cancel_before_reading(self):   # F7
        self.many()
        self.use(*self.SCRIPT, wait=False)
        talk = self.ask("Korthagen bij FO?")
        self.until(lambda: self.jobs.status()["confirm"])
        self.client.post(f"/vragen/{talk}/keuze", data={"keuze": "stop"})
        self.finish()
        self.assertIn("Gestopt.", self.html(talk))

    def test_stopping_keeps_what_was_found(self):   # F4, F6
        self.many(10)
        read = []

        def slow(*args, cancel=None, **options):
            read.append(1)
            if len(read) == 4:
                self.jobs.stop()
                raise ollama.OllamaError("Gestopt.")
            return judge(*args, **options)
        self.judge = slow
        self.use(*self.SCRIPT)
        html = self.html(self.ask("Korthagen bij FO?"))
        self.assertIn("Gestopt na 3 van 10 teksten; de rest is niet bekeken.", html)
        self.assertEqual(html.count('<article class="ask-card"'), 3)

    def test_live_updates(self):   # F2, F3
        go = threading.Event()

        def wait(cancel):
            go.wait(10)
            return say("Klaar met Lina Post.")
        self.use(call("zoek_notities", over="Horizon"), wait, wait=False)
        talk = self.ask("Notities?")
        self.until(lambda: self.conn.execute("SELECT steps FROM ask_turns").fetchone()[0] != "[]")
        with self.app.test_request_context("/"):
            message = dict(events.changes({}))["ask"]
            self.assertTrue(message["running"])
            self.assertIn("Notities gezocht: <b>Horizon</b> · 2 gevonden", message["html"])
            self.assertTrue(events._active())
        go.set()
        self.finish()
        with self.app.test_request_context("/"):
            hide_names.set_on(self.app, True)
            message = dict(events.changes({}))["ask"]
        self.assertFalse(message["running"])
        self.assertIn("Klaar met Student 1.", message["html"])                       # spec 033, also over /events
        self.assertIsNotNone(talk)

    def test_unfinished_question_after_a_restart(self):   # F11
        with self.conn:
            talk, _ = ask_talks.ask(self.conn, None, "Oude vraag", "m")
        self.use()
        ask_jobs.close_unfinished(self.app.config["DATABASE"])
        self.assertIn("Het dashboard is afgesloten terwijl deze vraag liep.", self.html(talk))


class TalksCase(AskPageCase):
    def test_talks_stay_until_deleted(self):   # F11, acceptatie
        self.use(*KORTHAGEN)
        talk = self.ask("Welke reflecties zijn gebaseerd op Korthagen?")
        self.use()   # a restart
        html = self.client.get("/vragen").get_data(as_text=True)
        self.assertIn("Welke reflecties zijn gebaseerd op Korthagen?<small>", html)
        self.assertIn("Lina Post", self.html(talk))
        self.assertIn("verwijderen?", self.client.get(f"/vragen/{talk}?verwijder=1").get_data(as_text=True))
        self.client.post(f"/vragen/{talk}/verwijderen")
        for table in ("ask_talks", "ask_turns"):
            self.assertEqual(self.conn.execute(f"SELECT COUNT(*) FROM {table}").fetchone()[0], 0)
        self.assertEqual(self.client.get(f"/vragen/{talk}").status_code, 302)

    def test_a_result_that_is_gone(self):   # F11
        self.use(*KORTHAGEN)
        talk = self.ask("Korthagen?")
        self.assertNotIn("Ga dieper", self.conn.execute("SELECT items FROM ask_turns").fetchone()[0])   # only numbers and quotes
        with self.conn:
            self.conn.execute("DELETE FROM evaluations WHERE review_request_id = 101")
        self.assertIn("Deze evaluatie staat niet meer in het dashboard.", self.html(talk))

    def test_last_used_first(self):
        self.use(say("a"), say("b"), say("c"))
        first, second = self.ask("Eerste"), self.ask("Tweede")
        titles = [t["title"] for t in ask_talks.talks(self.conn)["Vandaag"]]
        self.assertEqual(titles, ["Tweede", "Eerste"])
        self.ask("Verder", first)
        self.assertEqual([t["id"] for t in ask_talks.talks(self.conn)["Vandaag"]], [first, second])

    def test_everything_away(self):   # technische eisen
        self.use(say("a"))
        self.ask("Eerste")
        reset._empty_database(self.path)
        self.assertEqual(self.conn.execute("SELECT COUNT(*) FROM ask_turns").fetchone()[0], 0)

    def test_the_log_has_no_content(self):   # spec 042
        self.use(*KORTHAGEN)
        self.ask("Geheime vraag over Lina")
        line = self.conn.execute("SELECT text FROM ai_log WHERE topic = 'Vragen'").fetchone()[0]
        self.assertIn("1 keer gezocht; klaar", line)
        self.assertNotIn("Lina", line)

    def test_the_index_is_in_the_settings(self):   # F16
        installed = [{"name": "gemma4:12b-it-qat", "size_gb": 7.1}, {"name": "bge-m3:latest", "size_gb": 1.2}]
        started = []
        self.app.extensions["embeddings"].start = lambda **kw: started.append(kw)
        with mock.patch.object(ollama, "models", lambda url: installed), mock.patch.object(ollama, "version", lambda url: "0.40"):
            settings = self.client.get("/instellingen/ollama").get_data(as_text=True)
            page = self.client.get("/vragen/model").get_data(as_text=True)
            self.assertNotIn('<option value="bge-m3:latest"', settings)            # makes no answers, so not at Standaardmodel
            self.assertIn('name="wat" value="nieuw" checked', settings)
            self.assertIn("Er is nog niets geïndexeerd.", settings)
            installed.pop()
            self.assertIn("staat nog niet op deze laptop", self.client.get("/instellingen/ai-advies/zoeken").get_data(as_text=True))
        self.assertIn("/instellingen#ai-zoeken", page)
        self.assertNotIn("<button", page)
        self.assertIn("#ai-zoeken", self.client.post("/instellingen/ai-advies/zoeken/starten").location)
        self.client.post("/instellingen/ai-advies/zoeken/starten", data={"wat": "alles"})
        self.assertEqual(started, [{"again": False}, {"again": True}])
        self.client.post("/instellingen/ai-advies/zoeken/model", data={"model": "qwen3-embedding:0.6b"})
        self.assertEqual(embeddings.model_name(self.path), "qwen3-embedding:0.6b")


if __name__ == "__main__":
    unittest.main()
