"""The pages of Thema's (spec 084): managing them, the tab on the evaluation page, and saving a proposal of
Vragen (F5). Part of the blueprint of routes.py, like ask_routes.py."""

from flask import abort, current_app, redirect, render_template, request, url_for

from . import ask_talks, themes
from .db import get_db
from .routes import bp
from .skills import NAMES, SKILLS

PAGE = {"title": "Thema's", "label": "Thema's", "parent": {"title": "AI-overzicht", "href": "/instellingen#ai-advies"}}


def _page(form: dict | None = None, *, error: str = "", status: int = 200):
    conn = get_db()
    editing = request.args.get("bewerk", type=int)
    removing = themes.find(conn, request.args.get("verwijder", type=int) or 0)
    return render_template("themes.html", page=PAGE, active="settings", themes=themes.all_themes(conn), skills=SKILLS,
                           skill_names=NAMES, editing=editing, removing=removing, form=form, error=error), status


def _form() -> dict:
    return {"title": request.form.get("titel", ""), "description": request.form.get("beschrijving", ""),
            "skills": request.form.getlist("vaardigheid"), "active": request.form.get("aan", "1") == "1"}


@bp.get("/themas")
def themes_page():
    return _page()


@bp.post("/themas")
@bp.post("/themas/<int:theme_id>")
def theme_save(theme_id: int | None = None):
    """F1: add or edit; the user's own words."""
    conn = get_db()
    if theme_id is not None and themes.find(conn, theme_id) is None:
        abort(404)
    form = _form()
    error = themes.check_values(form["title"], form["description"], form["skills"])
    if error:
        return _page(dict(form, id=theme_id), error=error, status=400)
    saved = themes.save(conn, theme_id, form["title"], form["description"], form["skills"], form["active"])
    return redirect(url_for("pages.themes_page") + f"#thema-{saved}")


@bp.post("/themas/<int:theme_id>/verwijderen")
def theme_delete(theme_id: int):
    themes.delete(get_db(), theme_id)
    return redirect(url_for("pages.themes_page"))


# On the evaluation page (F2, F3) ------------------------------------------------------------------------

def _checker() -> themes.Checker:
    return current_app.extensions["themes"]


@bp.get("/evaluaties/<int:request_id>/themas")
def theme_results(request_id: int):
    job = _checker().status()
    return render_template("_themes_eval.html", request_id=request_id, view=themes.results(get_db(), request_id),
                           job=job if job["request_id"] == request_id else None, busy=job["running"])


@bp.post("/evaluaties/<int:request_id>/themas")
def theme_check(request_id: int):
    if request.form.get("stop"):
        _checker().stop()
    else:
        _checker().start(request_id, again=request.form.get("opnieuw") == "1")
    if request.headers.get("X-Requested-With") == "fetch":
        return theme_results(request_id)
    return redirect(url_for("pages.evaluation_page", request_id=request_id) + "#themas")


# A proposal of Vragen (F5): only saved when the user clicks ----------------------------------------------

@bp.post("/vragen/voorstel/<int:turn_id>/<int:number>")
def theme_proposal(turn_id: int, number: int):
    conn = get_db()
    turn = ask_talks.turn(conn, turn_id)
    proposals = [i for i in (turn or {}).get("items", []) if "voorstel" in i]
    if not turn or not 1 <= number <= len(proposals):
        abort(404)
    item = proposals[number - 1]
    proposal = item["voorstel"]
    replaces = proposal.get("vervangt")
    if replaces and themes.find(conn, replaces) is None:
        replaces = None
    if proposal.get("verwijderen"):
        if replaces:
            themes.delete(conn, replaces)
        item["opgeslagen"] = "verwijderd"
    else:
        skills = proposal.get("vaardigheden") or []
        if themes.check_values(proposal.get("titel", ""), proposal.get("beschrijving", ""), skills):
            abort(400)
        item["opgeslagen"] = themes.save(conn, replaces, proposal["titel"], proposal["beschrijving"], skills)
    ask_talks.save(conn, turn_id, items=turn["items"])
    return redirect(url_for("pages.ask_talk", talk_id=turn["talk_id"]) + f"#voorstel-{turn_id}-{number}")
