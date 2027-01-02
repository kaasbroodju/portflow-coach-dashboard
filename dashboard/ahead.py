"""Vooruit werken (spec 085): with one click, all the heavy AI work for the requests that wait on the user,
for instance at night. First the search index (only what is new), then one by one the AI overviews that
are missing, then the themes. Never by itself, always with the local model, and the laptop stays awake.
"""

import ctypes
import logging
import subprocess
import sys
import threading
import time
from datetime import datetime

from . import ai_advice, ai_log, db, ollama
from .requests_to_review import OPEN_STATUSES

POLL = 2.0          # seconds between looks at a job that runs elsewhere
log = logging.getLogger(__name__)


class Awake:
    """F6: the laptop does not go to sleep by itself while this is open; the screen may go off."""

    def __init__(self):
        self.process = None

    def __enter__(self):
        try:
            if sys.platform == "win32":   # ES_CONTINUOUS | ES_SYSTEM_REQUIRED, for this thread
                ctypes.windll.kernel32.SetThreadExecutionState(0x80000000 | 0x00000001)
            elif sys.platform == "darwin":
                self.process = subprocess.Popen(["caffeinate", "-i"])
        except Exception:
            log.exception("Keeping the laptop awake failed")
        return self

    def __exit__(self, *_):
        try:
            if sys.platform == "win32":
                ctypes.windll.kernel32.SetThreadExecutionState(0x80000000)
            elif self.process:
                self.process.terminate()
        except Exception:
            log.exception("Letting the laptop sleep again failed")


def waiting(conn) -> list[int]:
    """The requests that wait on the user, oldest first."""
    return [r[0] for r in conn.execute(
        f"SELECT review_request_id FROM received_requests WHERE status IN ({', '.join('?' * len(OPEN_STATUSES))}) "
        "AND EXISTS (SELECT 1 FROM evaluations e WHERE e.review_request_id = received_requests.review_request_id) "
        "ORDER BY created_at", OPEN_STATUSES)]


def plan(database: str) -> dict:
    """F1: what there is to do, before starting."""
    conn = db.connect(database)
    try:
        requests = waiting(conn)
        done = {r[0] for r in conn.execute("SELECT review_request_id FROM ai_advice")}
        themes = conn.execute("SELECT COUNT(*) FROM themes WHERE active = 1").fetchone()[0]
        return {"requests": len(requests), "overviews": len([r for r in requests if r not in done]), "themes": themes}
    finally:
        conn.close()


class Ahead:
    def __init__(self, database: str, indexer, advice_jobs, checker, *, has_model=ollama.has_model, spawn=None, awake=Awake):
        self.database, self.indexer, self.advice_jobs, self.checker = database, indexer, advice_jobs, checker
        self.has_model, self.awake = has_model, awake
        self.spawn = spawn or (lambda target: threading.Thread(target=target, daemon=True).start())
        self.lock = threading.Lock()
        self.cancel = threading.Event()
        self.state = {"running": False, "step": "", "done": 0, "total": 0, "results": [], "ended": "", "error": ""}

    def status(self) -> dict:
        with self.lock:
            return {**self.state, "results": list(self.state["results"])}

    def start(self) -> bool:
        with self.lock:
            if self.state["running"]:
                return False
            self.cancel.clear()
            self.state = {"running": True, "step": "Starten…", "done": 0, "total": 0, "results": [], "ended": "", "error": ""}
        self.spawn(self._run)
        return True

    def stop(self) -> None:
        with self.lock:
            if not self.state["running"]:
                return
            self.cancel.set()
            self.state["step"] = "Stoppen…"
        self.indexer.stop()
        self.checker.stop()
        for request_id in self.advice_jobs.ids():
            self.advice_jobs.stop(request_id)

    def _set(self, **values) -> None:
        with self.lock:
            self.state.update(values)

    def _result(self, what: str, ok: bool, detail: str = "") -> None:
        with self.lock:
            self.state["results"].append({"what": what, "ok": ok, "detail": detail})

    def _wait(self, busy) -> None:
        while busy():
            if self.cancel.wait(POLL):
                while busy():   # the job itself was asked to stop as well
                    time.sleep(0.2)
                return

    def _run(self) -> None:
        try:
            with self.awake():
                self._index()
                if not self.cancel.is_set():
                    self._overviews()
                if not self.cancel.is_set():
                    self._themes()
        except Exception:
            log.exception("Vooruit werken failed")
            self._set(error="Er ging iets mis; wat al klaar was, blijft bewaard.")
        finally:
            ok = sum(r["ok"] for r in self.state["results"])
            ai_log.add(self.database, "Vooruit werken", not self.cancel.is_set(),
                       f"{'Gestopt' if self.cancel.is_set() else 'Klaar'}: {ok} van {len(self.state['results'])} gelukt")
            self._set(running=False, step="", ended=datetime.now().strftime("%d-%m-%Y %H:%M"),
                      error=self.state["error"] or ("Gestopt. Wat al klaar was, blijft bewaard." if self.cancel.is_set() else ""))

    def _index(self) -> None:
        """F2: the search index, only what is new or changed; skipped without an embedding model."""
        self._set(step="Teksten indexeren", done=0, total=0)
        if not self.indexer.start():
            self._result("Zoekindex", False, "Er liep al iets anders met de zoekindex.")
            return
        self._wait(lambda: self.indexer.status()["running"])
        error = self.indexer.status()["error"]
        if not self.cancel.is_set():
            self._result("Zoekindex bijgewerkt", not error, error)

    def _overviews(self) -> None:
        """F2-F5: one by one; a request that has an overview is skipped (the user refreshes it by hand)."""
        conn = db.connect(self.database)
        try:
            done = {r[0] for r in conn.execute("SELECT review_request_id FROM ai_advice")}
            todo = [r for r in waiting(conn) if r not in done]
            titles = {r[0]: r[1] for r in conn.execute("SELECT review_request_id, title FROM received_requests")}
        finally:
            conn.close()
        url, model = ai_advice.settings(self.database)
        try:
            if todo and not self.has_model(url, model):
                self._result("AI-overzichten", False, f"Het model {model} staat niet in Ollama.")
                return
        except ollama.OllamaError as error:
            self._result("AI-overzichten", False, error.message)
            return
        for number, request_id in enumerate(todo, start=1):
            if self.cancel.is_set():
                return
            self._set(step=f"AI-overzicht {number} van {len(todo)}", done=number - 1, total=len(todo))
            if not self.advice_jobs.start(request_id, "lokaal", model):   # F3: never Claude
                self._result(f"AI-overzicht: {titles.get(request_id, request_id)}", False, "Er liep al een overzicht.")
                continue
            self._wait(lambda: (self.advice_jobs.status(request_id) or {}).get("state") == "running")
            if self.cancel.is_set():
                return
            job = self.advice_jobs.status(request_id) or {}
            self._result(f"AI-overzicht: {titles.get(request_id, request_id)}", job.get("state") == "done", job.get("error", ""))

    def _themes(self) -> None:
        """Spec 084: every waiting request against the themes that were not checked yet."""
        conn = db.connect(self.database)
        try:
            if not conn.execute("SELECT 1 FROM themes WHERE active = 1").fetchone():
                return
            todo = waiting(conn)
            titles = {r[0]: r[1] for r in conn.execute("SELECT review_request_id, title FROM received_requests")}
        finally:
            conn.close()
        for number, request_id in enumerate(todo, start=1):
            if self.cancel.is_set():
                return
            self._set(step=f"Thema's toetsen bij verzoek {number} van {len(todo)}", done=number - 1, total=len(todo))
            try:
                count = self.checker.check(request_id, stopped=self.cancel.is_set)
            except ollama.OllamaError as error:
                if self.cancel.is_set():
                    return
                self._result(f"Thema's: {titles.get(request_id, request_id)}", False, error.message)
                continue
            if count:
                self._result(f"Thema's: {titles.get(request_id, request_id)}", True, f"{count} keer getoetst")
