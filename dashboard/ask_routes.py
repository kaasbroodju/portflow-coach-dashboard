"""The page Vragen (spec 083). It belongs to the blueprint of routes.py, so that the menu links to it like to
every other page; __init__.py imports this module before registering it."""

from datetime import datetime

from flask import current_app, redirect, render_template, request, url_for

from . import ai_advice, ask_jobs, ask_talks, ask_tools, db, embeddings, hide_names, ollama
from .db import get_db
from .hide_names import anonymize, numbers
from .routes import bp, render_page

MAX_QUESTION = 2000
EXAMPLES = ["Welke reflecties die ik heb nagekeken zijn gebaseerd op Korthagen, en welke feedback gaf ik?",
            "Welke feedback gaf ik dit semester over testen?",
            "Welke evaluaties wachten nog op mijn beoordeling?",
            "Stel een thema voor op basis van mijn feedback bij OC"]   # spec 084, F5


def _jobs() -> ask_jobs.Jobs:
    return current_app.extensions["ask"]


def live(turn: dict) -> dict | None:
    """What the job does now, when it is busy with this question (F3, F7); the estimate in plain words."""
    job = _jobs().status()
    if not job or not job["running"] or job["turn_id"] != turn["id"]:
        return None
    best = ask_tools.MANY_TEXTS
    return {**job, "left": ask_jobs.duration((job["total"] - job["read"]) * job["pace"]),
            "all_time": ask_jobs.duration((job["confirm"] or 0) * job["pace"]), "best": best, "best_time": ask_jobs.duration(best * job["pace"])}


def turn_html(turn_id: int) -> str:
    """One question with its answer, as the page and /events show it."""
    conn = get_db()
    turn = ask_talks.turn(conn, turn_id)
    if turn is None:
        return ""
    return render_template("_ask_turn.html", t=ask_talks.view(conn, turn), live=live(turn))


def live_message(job: dict) -> dict:
    """For /events. Spec 033: the names are hidden here too, because that stream is no normal page."""
    html = turn_html(job["turn_id"])
    return {"turn": job["turn_id"], "running": job["running"], "html": anonymize(html, numbers(get_db())) if hide_names.is_on() else html}


def _page(talk=None, *, error: str = "", question: str = "", status: int = 200):
    conn = get_db()
    turns = [(ask_talks.view(conn, t), live(t)) for t in ask_talks.turns(conn, talk["id"])] if talk else []
    return render_page("ask", talk=talk, turns=turns, talks=ask_talks.talks(conn), examples=EXAMPLES, error=error, question=question,
                       confirm=bool(talk) and request.args.get("verwijder") == "1", busy=_jobs().running(), max_length=MAX_QUESTION), status


@bp.get("/vragen")
def ask():
    return _page()


@bp.get("/vragen/<int:talk_id>")
def ask_talk(talk_id: int):
    """F11."""
    talk = ask_talks.find(get_db(), talk_id)
    if talk is None:
        return redirect(url_for("pages.ask"))
    return _page(talk)


@bp.post("/vragen")
def ask_question():
    """F2: in the conversation `gesprek`, or in a new one."""
    number = request.form.get("gesprek", "")
    talk = ask_talks.find(get_db(), int(number)) if number.isdigit() else None
    question = request.form.get("vraag", "").strip()
    if not question:
        return _page(talk, error="Typ eerst een vraag.", status=400)
    if len(question) > MAX_QUESTION:
        return _page(talk, error=f"Deze vraag is te lang (hooguit {MAX_QUESTION} tekens).", question=question, status=400)
    talk_id = _jobs().start(question, talk["id"] if talk else None)
    if talk_id is None:
        return _page(talk, error="Er loopt nog een vraag. Wacht tot die klaar is, of stop hem eerst.", question=question, status=409)
    return redirect(url_for("pages.ask_talk", talk_id=talk_id) + "#laatste")


@bp.post("/vragen/<int:talk_id>/keuze")
def ask_choose(talk_id: int):
    """F4, F7: what to read of many texts, or stop."""
    job = _jobs().status()
    if job and job["talk_id"] == talk_id:
        choice = request.form.get("keuze")
        if choice in ("alles", "beste"):
            _jobs().choose(choice == "beste")
        elif choice == "stop":
            _jobs().stop()
    return redirect(url_for("pages.ask_talk", talk_id=talk_id) + "#laatste")


@bp.post("/vragen/<int:talk_id>/verwijderen")
def ask_delete(talk_id: int):
    """F11: also a question that is still running in it stops."""
    job = _jobs().status()
    if job and job["talk_id"] == talk_id:
        _jobs().stop()
    ask_talks.delete(get_db(), talk_id)
    return redirect(url_for("pages.ask"))


@bp.get("/vragen/model")
def ask_status():
    """F1, F12: the local model and the search index; loaded by app.js after the page, so that the page
    does not wait for a stopped Ollama (spec 070)."""
    database = current_app.config["DATABASE"]
    url, model = ai_advice.settings(database)
    searching = embeddings.model_name(database)
    state = {"model": model, "embedding": searching, "error": "", "has_model": False, "has_embedding": False}
    try:
        installed = ollama.models(url)
        state.update(has_model=ollama.model_in(installed, model), has_embedding=ollama.model_in(installed, searching))
    except ollama.OllamaError as error:
        state["error"] = error.message
    return render_template("_ask_status.html", ai=state, index=index_state(database))


def index_state(database: str) -> dict:
    """F12, F16: how many texts can be searched on meaning, and since when."""
    total, ready = get_db().execute("SELECT COUNT(*), COUNT(CASE WHEN model = ? THEN search_vector END) FROM emb_chunks",
                                     (embeddings.model_name(database),)).fetchone()
    updated = db.get_setting(database, embeddings.S_UPDATED)
    if updated:
        moment = datetime.fromisoformat(updated).astimezone()
        updated = f"{moment:%d-%m-%Y} om {moment:%H:%M}"
    return {"job": current_app.extensions["embeddings"].status(), "total": total, "ready": ready, "updated": updated}

