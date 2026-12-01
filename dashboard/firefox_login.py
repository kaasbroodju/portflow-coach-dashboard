"""Log in to Portflow with Firefox, directly through WebDriver BiDi (spec 045, F7).

No Selenium and no geckodriver: Firefox itself offers WebDriver BiDi on
ws://127.0.0.1:<port>/session when started with --remote-debugging-port. The steps are the
same as with Chrome (portflow_login.py): open the Portflow tool in Canvas with a profile of our
own, catch the 'Authorization: Bearer …' header, check the token, and read the own portfolio id.
"""

import json
import os
import platform
import socket
import subprocess
import threading
import time
from pathlib import Path
from typing import Callable

from . import browsers
from .portflow_login import OWN_PORTFOLIO_ID_JS, PORTFOLIO_ID_GRACE_S, CaptureResult, LoginError, _host_matches

MIN_VERSION = 129          # the first Firefox that offers WebDriver BiDi without geckodriver
START_TIMEOUT_S = 30
CLOSED = "Inloggen is niet afgerond: het venster is gesloten. Probeer het opnieuw."

# Written to user.js in our own profile on every start: no welcome pages or questions.
PREFS = {
    "browser.shell.checkDefaultBrowser": False,
    "browser.aboutwelcome.enabled": False,
    "browser.startup.homepage_override.mstone": "ignore",
    "browser.startup.page": 0,
    "startup.homepage_welcome_url": "",
    "startup.homepage_welcome_url.additional": "",
    "datareporting.policy.dataSubmissionPolicyBypassNotification": True,
    "toolkit.telemetry.reportingpolicy.firstRun": False,
    "browser.tabs.warnOnClose": False,
    "browser.warnOnQuit": False,
    "browser.sessionstore.resume_from_crash": False,
}


def write_prefs(profile_dir: Path) -> None:
    lines = [f"user_pref({json.dumps(key)}, {json.dumps(value)});" for key, value in PREFS.items()]
    (profile_dir / "user.js").write_text("\n".join(lines) + "\n", encoding="utf-8")


def profile_in_use(profile_dir: Path, system: str | None = None) -> bool:
    """F7 (spec 003, F17): a Firefox still runs with this profile."""
    system = system or platform.system()
    if system == "Windows":
        lock = profile_dir / "parent.lock"
        if not lock.exists():
            return False
        try:
            with open(lock, "a"):     # Firefox opens it without sharing while it runs
                return False
        except OSError:
            return True
    import fcntl

    lock = profile_dir / ".parentlock"   # Firefox holds a lock on it while it runs
    if not lock.exists():
        return False
    try:
        fd = os.open(lock, os.O_RDWR)
    except OSError:
        return False
    try:
        fcntl.lockf(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        return False
    except OSError:
        return True
    finally:
        os.close(fd)                   # also releases our own lock


def free_port() -> int:
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


class BiDi:
    """A small WebDriver BiDi client: commands with an id, events kept until they are read."""

    def __init__(self, ws):
        self.ws = ws
        self.next_id = 0
        self.events: list[dict] = []

    def command(self, method: str, params: dict | None = None, timeout_s: float = 15) -> dict:
        self.next_id += 1
        own_id = self.next_id
        self.ws.send(json.dumps({"id": own_id, "method": method, "params": params or {}}))
        deadline = time.monotonic() + timeout_s
        while time.monotonic() < deadline:
            message = self.receive()
            if message is None:
                continue
            if message.get("id") == own_id:
                if message.get("type") == "error":
                    raise RuntimeError(f"{method}: {message.get('error')} {message.get('message', '')}")
                return message.get("result", {})
            if message.get("type") == "event":
                self.events.append(message)
        raise TimeoutError(method)

    def receive(self) -> dict | None:
        """One message, or None after the receive timeout of the socket."""
        import websocket

        try:
            raw = self.ws.recv()
        except websocket.WebSocketTimeoutException:
            return None
        try:
            return json.loads(raw)
        except ValueError:
            return None

    def next_event(self) -> dict | None:
        if self.events:
            return self.events.pop(0)
        message = self.receive()
        return message if message and message.get("type") == "event" else None


def bearer_token(event: dict) -> str | None:
    """The token from a network.beforeRequestSent event to Portflow, if any."""
    if event.get("method") != "network.beforeRequestSent":
        return None
    request = event.get("params", {}).get("request", {})
    if not _host_matches(request.get("url", "")):
        return None
    for header in request.get("headers", []):
        if str(header.get("name", "")).lower() != "authorization":
            continue
        value = header.get("value")
        value = value.get("value", "") if isinstance(value, dict) else str(value or "")
        if value.startswith("Bearer "):
            return value[7:].strip() or None
    return None


def contexts_on(tree: list[dict], host_suffix: str) -> list[str]:
    """All browsing contexts (tabs and frames) whose address is on host_suffix."""
    from urllib.parse import urlparse

    found = []
    for context in tree:
        if (urlparse(context.get("url", "")).hostname or "").endswith(host_suffix):
            found.append(context["context"])
        found += contexts_on(context.get("children") or [], host_suffix)
    return found


def capture_token(
    canvas_url: str,
    profile_dir: Path,
    *,
    headless: bool,
    timeout_s: float,
    validate: Callable[[str], bool],
    cancel: threading.Event,
    executable: Path | None = None,
    connect: Callable | None = None,
    start: Callable = subprocess.Popen,
) -> CaptureResult:
    """Start Firefox, wait for a valid token. Raises LoginError if that does not work."""
    try:
        import websocket
    except ImportError:
        raise LoginError("playwright_missing",
                         "Voor inloggen via Firefox is het pakket websocket-client nodig. "
                         "Installeer het met: pip install -r requirements.txt. Je kunt ook een token plakken.") from None
    executable = executable or browsers.firefox_executable()
    if executable is None:
        raise LoginError("browser_missing", "Firefox is niet gevonden. Kies een andere browser in "
                                            "Instellingen › Browsers, of plak een token.")
    profile_dir.mkdir(parents=True, exist_ok=True)
    if profile_in_use(profile_dir):
        raise LoginError("profile_locked", "Er staat nog een inlogvenster open. Sluit dat en probeer het opnieuw.")
    write_prefs(profile_dir)

    port = free_port()
    command = [str(executable), "--remote-debugging-port", str(port), "--profile", str(profile_dir), "--no-remote"]
    if headless:
        command.append("--headless")
    try:
        process = start(command, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    except OSError as error:
        raise LoginError("browser_error", f"Firefox kon niet worden gestart ({error}).") from None
    connect = connect or (lambda url: websocket.create_connection(url, timeout=0.5, suppress_origin=True))
    ws = None
    try:
        ws = _wait_for_bidi(connect, port, process, cancel)
        bidi = BiDi(ws)
        bidi.command("session.new", {"capabilities": {}})
        bidi.command("session.subscribe", {"events": ["network.beforeRequestSent",
                                                     "browsingContext.contextDestroyed"]})
        tree = bidi.command("browsingContext.getTree").get("contexts", [])
        if not tree:
            tree = [bidi.command("browsingContext.create", {"type": "tab"})]
        bidi.command("browsingContext.navigate", {"context": tree[0]["context"], "url": canvas_url, "wait": "none"})
        token = _wait_for_token(bidi, validate, cancel, timeout_s)
        return CaptureResult(token=token, portfolio_id=_portfolio_id(bidi))
    except websocket.WebSocketException:
        raise LoginError("closed", CLOSED) from None
    except (OSError, RuntimeError, TimeoutError) as error:
        raise LoginError("browser_error", f"Firefox kon niet worden aangestuurd ({error}).") from None
    finally:
        _close(ws, process)


def _wait_for_bidi(connect, port: int, process, cancel: threading.Event):
    deadline = time.monotonic() + START_TIMEOUT_S
    while time.monotonic() < deadline:
        if cancel.is_set():
            raise LoginError("cancelled", "Inloggen is afgebroken.")
        if process.poll() is not None:
            break
        try:
            return connect(f"ws://127.0.0.1:{port}/session")
        except (OSError, Exception):  # not listening yet
            time.sleep(0.3)
    raise LoginError("browser_error",
                     f"Firefox gaf geen verbinding. Werk Firefox bij naar versie {MIN_VERSION} of nieuwer "
                     "en probeer het opnieuw, of kies een andere browser in Instellingen › Browsers.")


def _wait_for_token(bidi: BiDi, validate, cancel: threading.Event, timeout_s: float) -> str:
    seen: set[str] = set()
    deadline = time.monotonic() + timeout_s
    while time.monotonic() < deadline:
        if cancel.is_set():
            raise LoginError("cancelled", "Inloggen is afgebroken.")
        event = bidi.next_event()
        if event is None:
            continue
        if event.get("method") == "browsingContext.contextDestroyed" and not event["params"].get("parent"):
            if not bidi.command("browsingContext.getTree").get("contexts"):
                raise LoginError("closed", CLOSED)   # the last window is closed (macOS keeps Firefox running)
            continue
        token = bearer_token(event)
        if token and token not in seen:
            seen.add(token)
            if validate(token):
                return token
    raise LoginError("timeout", "Inloggen is niet afgerond binnen de tijd. Probeer het opnieuw.")


def _portfolio_id(bidi: BiDi) -> str | None:
    deadline = time.monotonic() + PORTFOLIO_ID_GRACE_S
    while time.monotonic() < deadline:
        tree = bidi.command("browsingContext.getTree").get("contexts", [])
        for context in contexts_on(tree, "drieam.app"):
            try:
                result = bidi.command("script.callFunction", {
                    "functionDeclaration": OWN_PORTFOLIO_ID_JS, "awaitPromise": False,
                    "target": {"context": context}})
            except (RuntimeError, TimeoutError):
                continue
            value = (result.get("result") or {}).get("value")
            if value and str(value).isdigit():
                return str(value)
        time.sleep(0.5)
    return None


def _close(ws, process) -> None:
    if ws is not None:
        try:
            BiDi(ws).command("browser.close", timeout_s=3)
        except Exception:
            pass
        try:
            ws.close()
        except Exception:
            pass
    try:
        process.wait(timeout=5)
    except Exception:
        try:
            process.kill()
        except Exception:
            pass
