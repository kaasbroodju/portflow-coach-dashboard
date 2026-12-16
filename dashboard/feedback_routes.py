"""Pages of Feedback (spec 080). They belong to the blueprint of routes.py, so that the menu links to
them like to every other page; __init__.py imports this module before registering it."""

from datetime import date
from functools import wraps

from flask import abort, current_app, jsonify, redirect, render_template, request, url_for

from . import db, evidence, portflow_api
from . import feedback_requests as data
from .db import get_db
from .portflow_fetch import S_LAST_FETCH
from .routes import PAGES_BY_ENDPOINT, bp

ENDPOINT = "feedback_requests"


def _page(title: str | None = None, parent: dict | None = None) -> dict:
    page = dict(PAGES_BY_ENDPOINT[ENDPOINT])
    if title:
        page.update(title=title, label=title)
    if parent:
        page["parent"] = parent
    return page


def _is_fetch() -> bool:
    return request.headers.get("X-Requested-With") == "fetch"


def when_on(view):
    """F1: switched off, the page says so (with a link to the setting) and nothing can be sent."""
    @wraps(view)
    def checked(*args, **kwargs):
        if data.enabled(get_db()):
            return view(*args, **kwargs)
        if request.method == "POST" or _is_fetch():
            abort(404)
        return render_template("feedback_requests.html", page=_page(), active=ENDPOINT, feedback_off=True)
    return checked


@bp.get("/feedback")
@when_on
def feedback_requests():
    """F4, F9: the open requests to the user, and the completed ones of the last 30 days."""
    conn = get_db()
    today = date.today()
    fetched = conn.execute("SELECT 1 FROM feedback_invitations LIMIT 1").fetchone() is not None \
        or db.get_setting(current_app.config["DATABASE"], S_LAST_FETCH) is not None
    return render_template("feedback_requests.html", page=_page(), active=ENDPOINT,
                           open_items=data.items(conn, today, completed=False),
                           done_items=data.items(conn, today, completed=True), fetched=fetched,
                           recent_days=data.RECENT_DAYS)


def _data(invitation_id: int) -> dict:
    found = data.page(get_db(), invitation_id)
    if found is None:
        abort(404)
    return found


def _evidence(conn, item: dict, evidence_id: int | None = None) -> dict | None:
    """F5: the piece of evidence the question is about, live from Portflow (as the evaluation page does,
    spec 036, 038); F11: or one a text names. Files only for a student in the dashboard, whose files the
    dashboard may show."""
    if evidence_id is None:
        if not item["is_evidence"] or item["evidence_id"] is None:
            return None
        evidence_id = item["evidence_id"]
    token = current_app.extensions["portflow"].token
    if item["student_id"] is not None:
        details, error = evidence.detail(conn, item["student_id"], evidence_id, token)
    else:
        details, error = _detail_in_portfolio(item["portfolio_id"], evidence_id, token)
    return {"details": details, "error": error}


def _detail_in_portfolio(portfolio_id: int, evidence_id: int, token):
    """evidence.detail for a student who is not in the dashboard: from the portfolio of the request."""
    if not token:
        return None, "Niet verbonden met Portflow: het bewijsstuk kan niet worden opgehaald."
    status, raw = portflow_api.evidence_detail(token, portfolio_id, evidence_id)
    if status == 401:
        current_app.extensions["portflow"].mark_unauthorized()
        return None, "Portflow accepteert de verbinding niet meer; verbind opnieuw."
    if status != 200 or not isinstance(raw, dict):
        return None, "Dit bewijsstuk is niet (meer) te openen; misschien is het niet meer gedeeld."
    return evidence.describe(raw, portfolio_id), None


def _mention(invitation_id: int):
    """F11: a named piece of evidence opens in the side panel."""
    return lambda evidence_id, label: url_for("pages.feedback_evidence", invitation_id=invitation_id,
                                              evidence_id=evidence_id)


@bp.get("/feedback/<int:invitation_id>")
@when_on
def feedback_request(invitation_id: int):
    """F5, F6: on the left the question, who was asked, the answers of others and the evidence; on the
    right the own answer (a local draft) with Versturen and Afronden zonder antwoord (F7, F8)."""
    conn = get_db()
    item = data.page(conn, invitation_id, _mention(invitation_id))
    if item is None:
        return render_template("feedback_request.html", page=_page("Feedbackverzoek niet gevonden"),
                               active=ENDPOINT, item=None), 404
    previous, following = data.neighbours(conn, invitation_id)
    parent = {"title": item["student"],
              "href": url_for("pages.student_page", student_id=item["student_id"]) if item["student_id"] else None}
    connection = current_app.extensions["portflow"]
    role = data.answer_role(conn, item["student_portflow_id"], connection.user_name)
    return render_template(
        "feedback_request.html", page=_page(item["name"], parent), active=ENDPOINT, item=item,
        student_id=item["student_id"],   # for the files of the evidence (spec 038)
        evidence_view=_evidence(conn, item), previous=previous, following=following,
        role=role, role_name=data.ROLE_NAMES.get(role, role), canvas_url=connection.canvas_url,
        split=db.evaluation_split(current_app.config["DATABASE"]), saved=request.args.get("bewaard") == "1")


@bp.get("/feedback/<int:invitation_id>/bewijsstuk/<int:evidence_id>")
@when_on
def feedback_evidence(invitation_id: int, evidence_id: int):
    """F11: a piece of evidence a text names, for the side panel (or, without JavaScript, as a page)."""
    item = _data(invitation_id)
    view = _evidence(get_db(), item, evidence_id)
    if _is_fetch():
        return render_template("_feedback_evidence_panel.html", view=view, student_id=item["student_id"])
    parent = {"title": item["name"], "href": url_for("pages.feedback_request", invitation_id=invitation_id)}
    return render_template("feedback_evidence.html", page=_page("Bewijsstuk", parent), active=ENDPOINT,
                           view=view, student_id=item["student_id"])


@bp.post("/feedback/<int:invitation_id>/concept")
@when_on
def save_feedback_draft(invitation_id: int):
    """F6: keep the own answer as a local draft (sent while typing, or with the button)."""
    item = _data(invitation_id)
    if item["completed"]:
        abort(409)
    data.save_draft(get_db(), invitation_id, item, request.form)
    if _is_fetch():
        return "", 204
    return redirect(url_for("pages.feedback_request", invitation_id=invitation_id, bewaard=1))


def _answer(result: dict) -> tuple:
    if result.pop("unauthorized", False):
        current_app.extensions["portflow"].mark_unauthorized()
    if result["status"] == "fout":
        result["link"] = current_app.extensions["portflow"].canvas_url   # Open in Portflow, via Canvas
    return jsonify(result)


@bp.post("/feedback/<int:invitation_id>/versturen")
@when_on
def send_feedback_answer(invitation_id: int):
    """F7: send the answer to Portflow. app.js only posts this after the user confirmed it."""
    conn = get_db()
    item = _data(invitation_id)
    if not item["completed"]:
        data.save_draft(conn, invitation_id, item, request.form)   # what is on the screen
    connection = current_app.extensions["portflow"]
    role = data.answer_role(conn, item["student_portflow_id"], connection.user_name)
    return _answer(data.send(conn, connection.token, invitation_id, item, role))


@bp.post("/feedback/<int:invitation_id>/afronden")
@when_on
def complete_feedback_request(invitation_id: int):
    """F8: complete the request without an answer. app.js only posts this after the user confirmed it."""
    conn = get_db()
    item = _data(invitation_id)
    if not item["completed"]:
        data.save_draft(conn, invitation_id, item, request.form)   # the draft stays
    connection = current_app.extensions["portflow"]
    return _answer(data.complete(conn, connection.token, invitation_id, item))


@bp.post("/instellingen/feedback")
def save_feedback_setting():
    """F1."""
    data.save_enabled(get_db(), request.form.get("aan") == "1")
    return redirect(url_for("pages.settings", feedback="ok") + "#feedbackverzoeken")
