"""Exporteren (spec 054): the side panel on the student page, starting, following and stopping an
export, and downloading the zip. The work itself is in student_export."""

from datetime import date

from flask import Blueprint, abort, current_app, jsonify, redirect, render_template, request, send_file, url_for

from . import hide_names, student_edit, student_export
from .db import get_db
from .export_pages import zip_name

bp = Blueprint("export", __name__)


def _exports() -> student_export.Exports:
    return current_app.extensions["exports"]


def _student(student_id: int):
    row = get_db().execute("SELECT id, name, student_number FROM students WHERE id = ?", (student_id,)).fetchone()
    if row is None:
        abort(404)
    return row


def panel_html(student_id: int) -> str:
    """Spec 063: the panel of the student whose export runs, sent along with every change."""
    return render_template("_export_panel.html", **_panel_context(student_id))


def _panel(student_id: int, message: str | None = None, values: dict | None = None):
    """F1, F3, F4: the panel shows the form, the progress or the outcome of this student's export."""
    context = _panel_context(student_id, message, values)
    student = context["student"]
    if request.headers.get("X-Requested-With") == "fetch":
        return render_template("_export_panel.html", **context)
    return render_template("feedback_page.html", page={"title": "Exporteren", "label": f"Exporteren · {student['name']}"},
                           active="overview", panel_template="_export_panel.html", student_id=student_id, **context)


def _panel_context(student_id: int, message: str | None = None, values: dict | None = None) -> dict:
    student = _student(student_id)
    exports = _exports()
    status = exports.status(student_id)
    start, end, source = student_export.default_period(get_db(), student_id, date.today())
    context = {
        "student": student, "status": status, "message": message, "values": values or {},
        "start": start, "end": end, "source": source, "connected": bool(current_app.extensions["portflow"].token),
        "busy_with": exports.running_for(), "names_hidden": hide_names.is_on(),
        "zip_example": zip_name(student["name"], (student["student_number"] or "").strip() or "studentnummer",
                                date.today()) + ".zip",
    }
    return context


@bp.get("/studenten/<int:student_id>/exporteren")
def panel(student_id: int):
    return _panel(student_id)


@bp.post("/studenten/<int:student_id>/exporteren")
def start(student_id: int):
    """F1: save a missing student number (spec 011) and start with the chosen period."""
    student = _student(student_id)
    values = {key: " ".join(request.form.get(key, "").split()) for key in ("van", "tot", "studentnummer")}
    try:
        start_date, end_date = date.fromisoformat(values["van"]), date.fromisoformat(values["tot"])
    except ValueError:
        return _panel(student_id, "Vul een geldige begin- en einddatum in.", values)
    if not (student["student_number"] or "").strip():
        if not values["studentnummer"]:
            return _panel(student_id, "Vul het studentnummer in.", values)
        conn = get_db()
        owner = student_edit.number_owner(conn, values["studentnummer"], student_id)
        if owner:
            return _panel(student_id, f"Studentnummer {values['studentnummer']} hoort al bij {owner}.", values)
        with conn:
            conn.execute("UPDATE students SET student_number = ? WHERE id = ?", (values["studentnummer"], student_id))
    default_start, default_end, source = student_export.default_period(get_db(), student_id, date.today())
    if (start_date, end_date) != (default_start, default_end):
        source = "aangepast bij exporteren"
    message = _exports().start(student_id, start_date, end_date, source)
    if request.headers.get("X-Requested-With") != "fetch" and message is None:
        return redirect(url_for("export.panel", student_id=student_id))
    return _panel(student_id, message, values)


@bp.get("/exporteren/status")
def status():
    """F3: for the button on the page while an export runs."""
    student_id = request.args.get("student", type=int)
    return jsonify(_exports().status(student_id))


@bp.post("/exporteren/stoppen")
def stop():
    _exports().stop()
    return ("", 204)


@bp.get("/exporteren/download")
def download():
    """F4: the zip as a download, as long as the panel is open."""
    found = _exports().file()
    if found is None:
        abort(404)
    path, name = found
    return send_file(path, mimetype="application/zip", as_attachment=True, download_name=name, max_age=0)


@bp.post("/exporteren/opruimen")
def discard():
    """F4: the panel closed: remove the temporary zip."""
    _exports().discard()
    return ("", 204)
