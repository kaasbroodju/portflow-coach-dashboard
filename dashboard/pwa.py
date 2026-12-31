"""Spec 083: install the dashboard as an app (PWA): the web manifest and the service worker."""

from pathlib import Path

from flask import Blueprint, Response, jsonify

from .version import VERSION

bp = Blueprint("pwa", __name__)
STATIC = Path(__file__).parent / "static"
NAME = "Portflow coach dashboard"


@bp.get("/manifest.webmanifest")
def manifest():
    """F1, F2: name, icons and the own window."""
    response = jsonify(
        name=NAME, short_name="Portflow", lang="nl", id="/", start_url="/", scope="/",
        display="standalone", background_color="#f5f6f2", theme_color="#223b33",
        icons=[{"src": f"/static/icons/icon-{size}.png", "sizes": f"{size}x{size}", "type": "image/png"}
               for size in (192, 512)],
    )
    response.mimetype = "application/manifest+json"
    return response


@bp.get("/service-worker.js")
def service_worker():
    """F3: served from the root, because its scope is the folder it comes from. The version in the
    first line makes every release a new worker, which then stores the offline page again."""
    script = (STATIC / "service-worker.js").read_text(encoding="utf-8")
    response = Response(f"// {VERSION}\n{script}", mimetype="text/javascript")
    response.headers["Cache-Control"] = "no-cache"
    return response
