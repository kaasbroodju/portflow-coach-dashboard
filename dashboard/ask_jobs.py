"""Answering a question of the page Vragen in the background (spec 083, F2-F4, F7).

One question at a time. What was found is saved while it runs, so stopping or closing the dashboard
keeps it. With many texts to read the job first waits for the choice of the user.
"""

import json
import logging
import threading
import time

from . import ai_advice, ai_log, ask, ask_talks, ask_tools, db, embeddings, ollama

S_PACE = "ai_ask_seconds_per_text"    # JSON: {model: seconds}, measured; for the estimate (F7)
DEFAULT_PACE = 50                     # spec 083, Onderzoek: before anything was measured
THINKING = "Het model denkt na"
log = logging.getLogger(__name__)


def duration(seconds: float) -> str:
    minutes = round(seconds / 60)
    if minutes < 1:
        return "minder dan een minuut"
    if minutes < 90:
        return f"ongeveer {minutes} {'minuut' if minutes == 1 else 'minuten'}"
    return f"ongeveer {minutes / 60:.1f} uur".replace(".0 ", " ").replace(".", ",")


def close_unfinished(database: str) -> None:
    """At the start of the dashboard: a question that was running when it closed."""
    conn = db.connect(database)
    try:
        ask_talks.close_unfinished(conn)
    finally:
        conn.close()


class Jobs:
    def __init__(self, database: str, token_source, *, chat_tools=ollama.chat_tools, chat=ollama.chat, has_model=ollama.has_model,
                 query_vector=embeddings.query_vector, spawn=None):
        self.database, self.token_source = database, token_source
        self.chat_tools, self.chat, self.has_model, self.query_vector = chat_tools, chat, has_model, query_vector
        self.spawn = spawn or (lambda target: threading.Thread(target=target, daemon=True).start())
        self.lock = threading.Lock()
        self.job: dict | None = None
        self.cancel, self.chosen = threading.Event(), threading.Event()

    # The state ----------------------------------------------------------------------------------------

    def status(self) -> dict | None:
        """The running or last question: talk_id, turn_id, running, busy (what it does now), text (the answer
        so far), read and total (texts), pace (seconds per text) and confirm: the number of texts to read,
        while it waits for the choice of the user."""
        with self.lock:
            return dict(self.job) if self.job else None

    def running(self) -> bool:
        with self.lock:
            return bool(self.job and self.job["running"])

    def _set(self, **values) -> None:
        with self.lock:
            self.job.update(values)

    def _paces(self) -> dict:
        try:
            return json.loads(db.get_setting(self.database, S_PACE) or "{}")
        except ValueError:
            return {}

    # What the user does ---------------------------------------------------------------------------------

    def start(self, question: str, talk_id: int | None = None) -> int | None:
        """The conversation of the question, or None when another question is still running."""
        model = ai_advice.settings(self.database)[1]
        with self.lock:
            if self.job and self.job["running"]:
                return None
            self.cancel.clear()
            self.chosen.clear()
            conn = db.connect(self.database)
            try:
                talk_id, turn_id = ask_talks.ask(conn, talk_id, question, model)
            finally:
                conn.close()
            self.job = {"talk_id": talk_id, "turn_id": turn_id, "running": True, "busy": THINKING, "text": "", "read": 0, "total": 0,
                        "pace": self._paces().get(model, DEFAULT_PACE), "confirm": None, "limit": 0}
        self.spawn(lambda: self._run(talk_id, turn_id, question, model))
        return talk_id

    def stop(self) -> None:
        with self.lock:
            if not self.job or not self.job["running"]:
                return
            self.cancel.set()
            self.job.update(busy="Stoppen", confirm=None)
        self.chosen.set()

    def choose(self, only_best: bool) -> None:
        """F7: read everything, or only the best candidates."""
        with self.lock:
            if not self.job or not self.job["confirm"]:
                return
            self.job.update(limit=ask_tools.MANY_TEXTS if only_best else self.job["confirm"], confirm=None)
        self.chosen.set()

    # The work -------------------------------------------------------------------------------------------

    def _confirm(self, count: int) -> int:
        self.chosen.clear()
        if not self.cancel.is_set():
            self._set(confirm=count)
            self.chosen.wait()
        if self.cancel.is_set():
            raise ollama.OllamaError("Gestopt.")
        with self.lock:
            return self.job["limit"]

    def _read_evidence(self, student_id: int, evidence_id: int) -> str | None:
        conn = db.connect(self.database)
        try:
            return embeddings.evidence_text(conn, self.token_source(), student_id, evidence_id)
        finally:
            conn.close()

    def _run(self, talk_id: int, turn_id: int, question: str, model: str) -> None:
        started, steps, tools, failure = time.monotonic(), [], None, None
        end = {"state": "error", "error": "Er ging iets mis bij het beantwoorden van de vraag."}
        conn = db.connect(self.database)
        try:
            url, own = ai_advice.settings(self.database)[0], ai_advice.model_options(self.database)
            options = {k: own[k] for k in ("num_ctx", "num_thread", "keep_alive", "timeout")}
            if not self.has_model(url, model):
                raise ollama.OllamaError(f"Het model {model} staat niet in Ollama. Open Instellingen › AI-overzicht.")
            reading = {}

            def save(numbers=()):
                matches = [{k: m[k] for k in ("nummer", "uitkomst", "citaat", "criterium")} for m in tools.matches.values()]
                known = {m["nummer"] for m in matches}
                ask_talks.save(conn, turn_id, steps=steps, items=matches + [{"nummer": n} for n in numbers if n not in known]
                               + [{"voorstel": p} for p in tools.proposals])   # spec 084, F5

            def on_call(name, arguments):
                self._set(busy=ask_talks.busy_text(name), text="", total=0)

            def on_step(step):
                steps.append(step)
                save()
                self._set(busy=THINKING, total=0)

            def on_text(read, total):
                if read == 0:
                    reading["at"] = time.monotonic()
                else:
                    self._set(pace=(time.monotonic() - reading["at"]) / read)
                    save()
                self._set(read=read, total=total)

            def turn(messages, specs):
                if ollama.busy():
                    self._set(busy="Wachten tot het model klaar is met iets anders")
                return self.chat_tools(url, model, messages, specs, cancel=self.cancel, progress=lambda text: self._set(
                    text=text, busy="Het antwoord schrijven" if text else THINKING), **options)

            tools = ask_tools.Tools(self.database, judge=ask.make_judge(url, model, options, self.cancel, self.chat),
                                    read_evidence=self._read_evidence, stopped=self.cancel.is_set, confirm=self._confirm,
                                    on_text=on_text, embed_query=lambda text: self.query_vector(self.database, text))
            history, numbers, found = ask_talks.history(conn, talk_id, turn_id)
            tools.seen.update({n: {} for n in numbers})
            asked = f"{question}\n\n(Eerder in dit gesprek gevonden:\n{found})" if found else question
            answer = ask.ask(asked, tools, turn, history=history, num_ctx=options["num_ctx"], on_step=on_step, on_call=on_call)
            if not answer["tekst"]:
                raise ollama.OllamaError("Het model gaf geen antwoord. Probeer het opnieuw.")
            save(answer["nummers"])
            end = {"state": "done", "answer": answer["tekst"]}
        except ollama.OllamaError as error:
            failure = error
            end = {"state": "stopped", "error": "Gestopt."} if self.cancel.is_set() else {"state": "error", "error": error.message}
        except Exception as error:
            log.exception("Answering a question failed")
            failure = ollama.OllamaError("onverwachte fout in het dashboard", type(error).__name__)
        seconds = round(time.monotonic() - started)
        try:
            status = self.status()
            if failure and status["total"]:   # F4: "Gestopt na 20 van 48"; the step itself never ended
                steps.append({"functie": "beoordeel_teksten", "waarden": {}, "totaal": status["total"], "gelezen": status["read"]})
                end["steps"] = steps
            if status["read"] >= 3:
                db.set_setting(self.database, S_PACE, json.dumps({**self._paces(), model: round(status["pace"], 1)}))
            ask_talks.save(conn, turn_id, seconds=seconds, **end)
            # Spec 042: numbers only, no question and no names.
            how = "klaar" if failure is None else "gestopt door de gebruiker" if self.cancel.is_set() else f"mislukt: {failure.message}"
            ai_log.add(self.database, "Vragen", failure is None, f"Vraag aan {model}: {len(steps)} keer gezocht; {how} na {seconds} s",
                       failure.detail if failure and not self.cancel.is_set() else "")
        finally:
            if tools:
                tools.close()
            conn.close()
            self._set(running=False, confirm=None)
