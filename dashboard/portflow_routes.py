"""Routes for the Portflow connection (spec 003). The token never appears in a response."""

from urllib.parse import urlencode

from flask import Blueprint, Response, abort, current_app, jsonify, redirect, render_template, request, url_for

bp = Blueprint("portflow", __name__, url_prefix="/portflow")


def connection():
    return current_app.extensions["portflow"]


def back(open_panel: bool = False):
    """Redirect to the page the form came from (only local paths)."""
    target = request.form.get("next", "")
    if not target.startswith("/") or target.startswith("//"):
        target = url_for("pages.overview")
    target = target.split("?", 1)[0]
    if open_panel:
        target += "?" + urlencode({"portflow": "open"})
    return redirect(target)


@bp.get("/status")
def status():
    """Live status (F14): state plus freshly rendered pieces of the page. app.js gets the same
    through /events (spec 063); this route stays for a quick look and the tests."""
    return jsonify(live_status(request.args.get("pad", "/")))


def raw_status() -> tuple[dict, dict]:
    """The connection and the fetch round, before rendering (spec 063: to see whether anything changed)."""
    return connection().status(), current_app.extensions["fetcher"].status()


def live_status(next_path: str = "/", raw: tuple[dict, dict] | None = None) -> dict:
    """The status of the top bar with its HTML. Spec 063: app.js fills the "next" fields of the
    forms in it with the path of its own tab, so the same HTML serves every tab."""
    portflow, fetch = raw or raw_status()
    context = {"portflow": portflow, "fetch": fetch, "portflow_open": False, "next_path": next_path}
    return dict(
        state=portflow["state"],
        poll_ms=1500 if fetch["running"] else portflow["poll_ms"],
        fetch_running=fetch["running"],
        fetch_last=fetch["last"],
        fetch_round=fetch["round"],
        fetch_students=fetch["fetched"],
        fingerprint="|".join(str(portflow[k]) for k in
                             ("state", "sub", "message", "user_name", "user_picture", "last_refresh", "busy"))
                    + "|" + fetch["text"] + str(fetch["can_start"]),
        status_html=render_template("_portflow_status.html", **context),
        refresh_html=render_template("_refresh.html", **context),
        banner_html=render_template("_portflow_banner.html", **context),
        user_html=render_template("_user_menu_name.html", **context),
        avatar_html=render_template("_topbar_avatar.html", **context),
    )


@bp.get("/foto")
def picture():
    """Spec 064, F3: the user's own Portflow picture, served from the local database."""
    found = connection().user_picture()
    if not found:
        abort(404)
    media_type, body = found
    # The address carries a version (?v=...), so the browser may keep it.
    return Response(body, mimetype=media_type, headers={"Cache-Control": "private, max-age=31536000"})


@bp.post("/verbinden")
def connect():
    connection().connect()
    return back(open_panel=True)


@bp.post("/verversen")
def refresh_data():
    """Spec 005, F6: start a fetch round (does nothing while one runs or when not connected).
    Spec 041: app.js sends the students on the screen and `scherm=1` on a page that shows
    students; then only those are fetched. Without `scherm`: everyone, these first (spec 019, F14).
    Spec 047, F4: Shift+click (app.js sends full=1) fetches them fully, also when unchanged."""
    ids = [int(v) for v in request.form.getlist("student") if v.isdigit()]
    current_app.extensions["fetcher"].start(ids, screen=request.form.get("scherm") == "1",
                                            full=request.form.get("full") == "1")
    if request.headers.get("X-Requested-With") == "fetch":
        return "", 204   # spec 041, F7: started from app.js; the page stays as it is
    return back()


@bp.post("/annuleren")
def cancel():
    connection().cancel()
    return back(open_panel=True)


@bp.post("/token")
def paste_token():
    error = connection().paste_token(request.form.get("token", ""), request.form.get("portfolio_id"))
    connection().message = error
    return back(open_panel=True)


@bp.post("/verbreken")
def disconnect():
    connection().disconnect()
    return redirect(url_for("pages.settings", _anchor="portflow-koppeling"))   # spec 053, F9


@bp.post("/instellingen")
def save_settings():
    connection().save_settings(request.form.get("canvas_url", ""), request.form.get("always_visible") == "1")
    return redirect(url_for("pages.settings", _anchor="portflow-koppeling"))   # spec 053, F9
