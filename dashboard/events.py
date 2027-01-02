"""Live updates over Server-Sent Events (spec 063).

The browser keeps one connection open to /events (app.js shares it between the tabs). The server
sends the current state of every kind when the connection opens (a snapshot), and after that the
new state of a kind whenever it changes. A message always holds the whole state of its kind, so a
missed message is made good by the next one or by the snapshot of the next connection (F6).

Changes are noticed in two ways: every POST wakes the streams (the user did something), and while
a background task runs (fetching, logging in, AI, export, download, updating) each
stream looks again every second. When nothing runs it looks every 15 seconds, which also sends a
heartbeat so a broken connection is noticed.
"""

import hashlib
import json
import threading
import time

from flask import Blueprint, Response, current_app, render_template, stream_with_context, url_for

from . import portflow_routes
from .db import get_db
from .version import VERSION

bp = Blueprint("events", __name__)

ACTIVE_SECONDS = 1.0      # while something runs in the background
IDLE_SECONDS = 15.0       # otherwise; also the heartbeat
RETRY_MS = 2000           # how soon the browser connects again after losing the connection


class Bus:
    """Wakes every open stream; it carries no data, the streams look at the state themselves."""

    def __init__(self):
        self._cond = threading.Condition()
        self.version = 0

    def notify(self) -> None:
        with self._cond:
            self.version += 1
            self._cond.notify_all()

    def wait(self, seen: int, timeout: float) -> int:
        """Until something was notified after `seen`, or the timeout; returns the new version."""
        with self._cond:
            self._cond.wait_for(lambda: self.version != seen, timeout)
            return self.version


def init_app(app) -> None:
    app.extensions["events"] = Bus()
    app.register_blueprint(bp)

    @app.after_request
    def wake_streams(response):
        # A POST may start, stop or change something: let the open tabs know right away.
        from flask import request
        if request.method == "POST":
            app.extensions["events"].notify()
        return response


def notify(app) -> None:
    app.extensions["events"].notify()


# What is sent --------------------------------------------------------------------------------------

def _fingerprint(value) -> str:
    return hashlib.sha1(json.dumps(value, sort_keys=True, default=str).encode()).hexdigest()


def _sources() -> dict[str, tuple[object, callable]]:
    """Every kind: (its raw state, to see whether it changed; a function that makes the message)."""
    ext = current_app.extensions
    sources: dict[str, tuple[object, callable]] = {}

    raw = portflow_routes.raw_status()
    sources["portflow"] = (raw, lambda raw=raw: portflow_routes.live_status("/", raw))

    updater = ext["updater"]
    update = {"version": VERSION, "update": dict(updater.state), "result": updater.result()}
    sources["update"] = (update, lambda: update)

    # Spec 020, U2: the bar for a new version, also on pages that are already open.
    available = updater.available()
    release = {"version": available["version"] if available else "", "can_update": updater.can_update()}
    sources["release"] = (release, lambda: _release_message(release))

    pull = ext["ollama_pull"].status()
    sources["pull"] = (pull, lambda: pull)

    export = ext["exports"].status()
    sources["export"] = (export, lambda: _export_message(export))

    # Spec 083: the question that runs (or ran last) on the page Vragen, and the search index.
    asked = ext["ask"].status()
    if asked:
        sources["ask"] = (asked, lambda: _ask_message(asked))
    index = ext["embeddings"].status()
    sources["index"] = (index, lambda: index)
    checking = ext["themes"].status()            # spec 084: the themes of one request
    sources["themes"] = (checking, lambda: checking)
    working = ext["ahead"].status()              # spec 085: Vooruit werken
    sources["ahead"] = (working, lambda: working)

    jobs = ext["ai_jobs"]
    for request_id in jobs.ids():
        status = jobs.status(request_id) or {}
        running = status.get("state") == "running"
        # While it runs, the card also shows how long ago the model wrote: look again every 2 s.
        raw_job = (status, int(time.time() / 2) if running else 0)
        sources[f"advice:{request_id}"] = (raw_job, lambda request_id=request_id, running=running:
                                           _advice_message(request_id, running))
    return sources


def _release_message(release: dict) -> dict:
    banner = render_template("_update_banner.html", update_available=release if release["version"] else None,
                             can_update=release["can_update"], app_version=VERSION, next_path="/")
    return dict(release, banner_html=banner)


def _export_message(status: dict) -> dict:
    from .export_routes import panel_html
    message = dict(status)
    if status.get("student_id") is not None:
        message["panel_html"] = panel_html(status["student_id"])
    return message


def _advice_message(request_id: int, running: bool) -> dict:
    from .ai_routes import card_context
    return {"url": url_for("ai.advice_card", request_id=request_id), "busy": running,
            "html": render_template("_ai_advice.html", **card_context(get_db(), request_id))}


def _ask_message(job: dict) -> dict:
    from .ask_routes import live_message
    return live_message(job)


def _active() -> bool:
    """Whether a background task runs; then the streams look every second."""
    ext = current_app.extensions
    return bool(ext["fetcher"].running or ext["portflow"].status()["busy"] or ext["ollama_pull"].status()["running"]
                or ext["exports"].status()["running"]
                or ext["updater"].state.get("busy")
                or ext["ask"].running() or ext["embeddings"].status()["running"]
                or ext["themes"].status()["running"] or ext["ahead"].status()["running"]
                or any((ext["ai_jobs"].status(i) or {}).get("state") == "running" for i in ext["ai_jobs"].ids()))


def changes(sent: dict[str, str]) -> list[tuple[str, object]]:
    """The messages for the kinds that changed since `sent` (key -> fingerprint), which is updated.
    With an empty `sent` this is the snapshot: every kind."""
    found = []
    sources = _sources()
    for key, (raw, make) in sources.items():
        mark = _fingerprint(raw)
        if sent.get(key) != mark:
            sent[key] = mark
            found.append((key, make()))
    for key in [k for k in sent if k not in sources]:
        del sent[key]
    return found


def message(key: str, data) -> str:
    return f"data: {json.dumps({'key': key, 'data': data}, default=str)}\n\n"


@bp.get("/events")
def stream():
    bus: Bus = current_app.extensions["events"]
    idle = current_app.config.get("EVENTS_IDLE_SECONDS", IDLE_SECONDS)

    def generate():
        sent: dict[str, str] = {}
        yield f"retry: {RETRY_MS}\n\n"
        while True:
            seen = bus.version
            # Asked before looking: a task that ends in between is then seen after a second, not after IDLE_SECONDS.
            active = _active()
            for key, data in changes(sent):
                yield message(key, data)
            if bus.wait(seen, ACTIVE_SECONDS if active else idle) == seen:
                yield ": ping\n\n"   # heartbeat: a closed connection shows up as an error here

    return Response(stream_with_context(generate()), mimetype="text/event-stream",
                    headers={"Cache-Control": "no-store", "X-Accel-Buffering": "no"})
