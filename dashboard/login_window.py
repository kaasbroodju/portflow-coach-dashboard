"""Spec 074: the login browser that stays open, out of sight.

After logging in, the login browser (Chrome, Edge or Firefox; spec 045) is not closed but minimized:
- refreshing the token happens in that browser, in a temporary tab (F10), so an evaluation the user
  has open in the main tab is not reloaded;
- "Naar Portflow" brings the window back and switches Portflow, inside its Canvas frame, to the
  review (F8). Loading the review address as a new page does not work, because Portflow keeps its
  session in the loaded page (API §4.16);
- after the user submits in Portflow, the window goes out of sight again (F9).

One thread owns the browser: Playwright objects belong to the thread that made them, and the BiDi
socket of Firefox has one reader. The rest of the app gives that thread jobs. The token never
leaves the Python side.
"""

import atexit
import json
import queue
import re
import subprocess
import threading
import time
from concurrent.futures import Future
from pathlib import Path
from typing import Callable
from urllib.parse import urlparse

from . import browsers, window_front
from .portflow_login import (OWN_PORTFOLIO_ID_JS, PORTFOLIO_ID_GRACE_S, CaptureResult, LoginError, _host_matches,
                             find_chrome, playwright_available)

QUIET_LOGIN_S = 20          # F10: refresh unseen this long, then show the window (a login is needed)
STALE_S = 7 * 3600          # Portflow's page token lasts 8 hours; an older page is loaded again (F8)
SETTLE_S = 8                # F8: how long Portflow may take to show the review
CLOSED = "Het Portflow-venster is gesloten. Probeer het opnieuw."
SUBMIT = re.compile(r"/progress-review/reviews/\d+/submit(?:[?#]|$)")

SWITCH_JS = """(target) => {
  window.history.pushState({}, '', target);
  window.dispatchEvent(new PopStateEvent('popstate', {state: {}}));
  return true;
}"""
WHERE_JS = """() => JSON.stringify({
  path: location.pathname,
  error: !!(document.body && document.body.innerText.includes('Something went wrong')),
})"""


class OpenError(Exception):
    """The review could not be opened in the login browser; the message is shown to the user (F11)."""

    def __init__(self, message: str):
        super().__init__(message)
        self.message = message


def review_path(invitation_id: int, portfolio_id: int) -> str:
    """The route of the review in the Portflow web app (API §4.16)."""
    return f"/portfolio/progress-review/start-review/{int(invitation_id)}/portfolio/{int(portfolio_id)}"


def _portflow_frame_url(url: str) -> bool:
    """A Portflow page inside Canvas, not the LTI launch on its way there."""
    parsed = urlparse(url or "")
    return (parsed.hostname or "").endswith("drieam.app") and not parsed.path.startswith("/lti/")


def _is_api(url: str) -> bool:
    parsed = urlparse(url or "")
    return (parsed.hostname or "").endswith("drieam.app") and parsed.path.startswith("/api/")


def _shown(path: str, portfolio_id: int) -> bool:
    """F8: Portflow shows the review: its route, or the portfolio it redirects to, with the review open."""
    return f"/portfolio/{int(portfolio_id)}" in (path or "")


# Chrome and Edge, through Playwright -------------------------------------------------------------

class ChromiumSession:
    def __init__(self, browser: str, profile_dir: Path, show: bool):
        if not playwright_available():
            raise LoginError("playwright_missing",
                             f"Voor inloggen via {browsers.name_of(browser)} is het pakket Playwright nodig. "
                             "Installeer het met: pip install -r requirements.txt. Je kunt ook een token plakken.")
        from playwright.sync_api import Error as PlaywrightError
        from playwright.sync_api import sync_playwright

        self.browser, self.profile_dir = browser, profile_dir
        self.error = PlaywrightError
        self.tokens: list[str] = []
        self.api_seen = False
        self.submitted = False
        self.loaded_at: float | None = None
        profile_dir.mkdir(parents=True, exist_ok=True)
        self._pw = sync_playwright().start()
        kwargs = dict(user_data_dir=str(profile_dir), headless=False, no_viewport=True, chromium_sandbox=True)
        if browser == "edge":
            kwargs["channel"] = "msedge"
        elif find_chrome():
            kwargs["channel"] = "chrome"
        elif not Path(self._pw.chromium.executable_path).exists():
            self._pw.stop()
            raise LoginError("browser_missing", "Google Chrome is niet gevonden. Installeer Chrome, of voer uit: "
                                                "python -m playwright install chromium. Je kunt ook een token plakken.")
        before = window_front.snapshot()
        try:
            self.context = self._pw.chromium.launch_persistent_context(**kwargs)
        except PlaywrightError:
            self._pw.stop()
            raise LoginError("profile_locked", "Er staat nog een inlogvenster open. Sluit dat en probeer het opnieuw.") from None
        self.context.on("request", self._on_request)
        self.context.on("response", self._on_response)
        self.page = self.context.pages[0] if self.context.pages else self.context.new_page()
        if show:   # spec 003, F18
            window_front.bring_forward(before=before, pid=self.pid, stop=threading.Event())
        else:
            self.minimize()

    def pid(self) -> int | None:
        return window_front.chromium_pid(self.profile_dir)

    # Events (only flags here: Playwright calls are not allowed inside its event handlers)

    def _on_request(self, request) -> None:
        if not _host_matches(request.url):
            return
        auth = request.headers.get("authorization", "")
        if not auth.startswith("Bearer "):
            return
        self.tokens.append(auth[7:].strip())
        try:
            on_main = request.frame.page == self.page
        except Exception:
            on_main = False
        if on_main and _is_api(request.url):
            self.api_seen = True

    def _on_response(self, response) -> None:
        try:
            if response.request.method == "POST" and SUBMIT.search(urlparse(response.url).path) and 200 <= response.status < 300:
                self.submitted = True
        except Exception:
            pass

    # State

    def alive(self) -> bool:
        try:
            pages = self.context.pages
        except Exception:
            return False
        if not pages:
            return False
        if self.page.is_closed():          # the user closed the main tab: the first other tab takes over
            self.page, self.api_seen, self.loaded_at = pages[0], False, None
        return True

    def take_tokens(self) -> list[str]:
        tokens, self.tokens = self.tokens, []
        return tokens

    def ready(self) -> bool:
        return self.api_seen and self._frame(self.page) is not None

    def _frame(self, page):
        for frame in page.frames:
            if _portflow_frame_url(frame.url):
                return frame
        return None

    def pump(self, seconds: float) -> None:
        try:
            self.page.wait_for_timeout(int(seconds * 1000))   # lets Playwright handle its events
        except self.error:
            time.sleep(min(seconds, 0.2))

    # Tabs

    def load_portflow(self, url: str) -> None:
        self.api_seen, self.loaded_at = False, time.monotonic()
        try:
            self.page.goto(url, wait_until="commit")
        except self.error:
            pass   # keep waiting: the login page may still lead to Portflow

    def open_tab(self, url: str):
        """F10: a tab in the background; a new page through Playwright would bring the window back."""
        before = set(self.context.pages)
        try:
            cdp = self.context.new_cdp_session(self.page)
            cdp.send("Target.createTarget", {"url": url, "background": True})
            cdp.detach()
        except self.error:
            tab = self.context.new_page()
            try:
                tab.goto(url, wait_until="commit")
            except self.error:
                pass
            return tab
        deadline = time.monotonic() + 5
        while time.monotonic() < deadline:
            new = [page for page in self.context.pages if page not in before]
            if new:
                return new[0]
            self.pump(0.1)
        return None

    def close_tab(self, tab) -> None:
        try:
            if tab is not None and not tab.is_closed():
                tab.close()
        except self.error:
            pass

    def portfolio_id(self, tab=None) -> str | None:
        deadline = time.monotonic() + PORTFOLIO_ID_GRACE_S
        page = tab or self.page
        while time.monotonic() < deadline:
            for frame in page.frames:
                if not (urlparse(frame.url).hostname or "").endswith("drieam.app"):
                    continue
                try:
                    value = frame.evaluate(OWN_PORTFOLIO_ID_JS)
                except self.error:
                    continue
                if value and str(value).isdigit():
                    return str(value)
            self.pump(0.5)
        return None

    def goto_review(self, path: str, portfolio_id: int, settle_s: float = SETTLE_S) -> None:
        frame = self._frame(self.page)
        if frame is None:
            raise OpenError("Portflow is niet geladen in het venster.")
        try:
            frame.evaluate(SWITCH_JS, path)
        except self.error:
            raise OpenError("Portflow reageerde niet op het openen van de evaluatie.") from None
        self._wait_shown(lambda: self._where(), portfolio_id, settle_s)

    def _where(self) -> dict | None:
        frame = self._frame(self.page)
        try:
            return json.loads(frame.evaluate(WHERE_JS)) if frame else None
        except (self.error, ValueError):
            return None

    def _wait_shown(self, where: Callable, portfolio_id: int, settle_s: float) -> None:
        deadline, last = time.monotonic() + settle_s, None
        while time.monotonic() < deadline:
            self.pump(1)
            last = where()
            if last and last["error"]:
                raise OpenError("Portflow toonde een foutpagina bij het openen van de evaluatie.")
        if not last or not _shown(last["path"], portfolio_id):
            raise OpenError("Portflow opende de evaluatie niet; misschien is Portflow veranderd.")

    # Window

    def _window(self, state: str | None = None) -> str | None:
        """Read the window state, or set it ('minimized', 'normal'). Never raises."""
        try:
            cdp = self.context.new_cdp_session(self.page)
            window = cdp.send("Browser.getWindowForTarget")
            if state:
                cdp.send("Browser.setWindowBounds", {"windowId": window["windowId"], "bounds": {"windowState": state}})
            cdp.detach()
            return state or window.get("bounds", {}).get("windowState")
        except Exception:
            return None

    def visible(self) -> bool:
        return self._window() not in ("minimized", None)

    def minimize(self) -> None:
        self._window("minimized")

    def restore(self) -> None:
        self._window("normal")
        try:
            self.page.bring_to_front()
        except self.error:
            pass
        window_front.raise_process(self.pid())

    def close(self) -> None:
        try:
            self.context.close()
        except Exception:
            pass
        try:
            self._pw.stop()
        except Exception:
            pass


# Firefox, through WebDriver BiDi -------------------------------------------------------------------

class FirefoxSession:
    def __init__(self, profile_dir: Path, show: bool, executable: Path | None = None,
                 start: Callable = subprocess.Popen, connect: Callable | None = None):
        from . import firefox_login as ff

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
        self.browser, self.profile_dir = "firefox", profile_dir
        self.tokens: list[str] = []
        self.api_seen = False
        self.submitted = False
        self.loaded_at: float | None = None
        self._temp: str | None = None
        profile_dir.mkdir(parents=True, exist_ok=True)
        if ff.profile_in_use(profile_dir):
            raise LoginError("profile_locked", "Er staat nog een inlogvenster open. Sluit dat en probeer het opnieuw.")
        ff.write_prefs(profile_dir)
        port = ff.free_port()
        before = window_front.snapshot()
        try:
            self.process = start([str(executable), "--remote-debugging-port", str(port), "--profile", str(profile_dir),
                                  "--no-remote"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        except OSError as error:
            raise LoginError("browser_error", f"Firefox kon niet worden gestart ({error}).") from None
        if show:   # spec 003, F18
            window_front.bring_forward(before=before, pid=lambda: self.process.pid, stop=threading.Event())
        connect = connect or (lambda url: websocket.create_connection(url, timeout=0.5, suppress_origin=True))
        self.ws = None
        try:
            self.ws = ff._wait_for_bidi(connect, port, self.process, threading.Event())
            self.bidi = ff.BiDi(self.ws)
            self.bidi.command("session.new", {"capabilities": {}})
            self.bidi.command("session.subscribe", {"events": ["network.beforeRequestSent", "network.responseCompleted",
                                                               "browsingContext.contextDestroyed"]})
            tree = self.bidi.command("browsingContext.getTree").get("contexts", [])
            self.main = tree[0]["context"] if tree else self.bidi.command("browsingContext.create", {"type": "tab"})["context"]
        except Exception:
            ff._close(self.ws, self.process)
            raise
        if not show:
            self.minimize()

    def pid(self) -> int | None:
        return self.process.pid

    # Events

    def _handle(self, event: dict) -> None:
        from .firefox_login import bearer_token

        method, params = event.get("method"), event.get("params", {})
        if method == "network.beforeRequestSent":
            token = bearer_token(event)
            if token:
                self.tokens.append(token)
                if self._temp is None and _is_api(params.get("request", {}).get("url", "")):
                    self.api_seen = True
        elif method == "network.responseCompleted":
            request, response = params.get("request", {}), params.get("response", {})
            if (request.get("method") == "POST" and SUBMIT.search(urlparse(request.get("url", "")).path)
                    and 200 <= int(response.get("status") or 0) < 300):
                self.submitted = True
        elif method == "browsingContext.contextDestroyed" and not params.get("parent"):
            if params.get("context") == self.main:
                self.main, self.api_seen, self.loaded_at = None, False, None

    def pump(self, seconds: float) -> None:
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            event = self.bidi.next_event()   # waits at most the socket timeout (0.5 s)
            if event:
                self._handle(event)

    def _drain(self) -> None:
        while self.bidi.events:
            self._handle(self.bidi.events.pop(0))

    # State

    def _tree(self, root: str | None = None) -> list[dict]:
        params = {"root": root} if root else {}
        tree = self.bidi.command("browsingContext.getTree", params).get("contexts", [])
        self._drain()
        return tree

    def alive(self) -> bool:
        if self.process.poll() is not None:
            return False
        try:
            tree = self._tree()
        except Exception:
            return False
        if not tree:
            return False   # macOS keeps Firefox running after its last window closes
        if self.main is None or all(c["context"] != self.main for c in tree):
            self.main, self.api_seen, self.loaded_at = tree[0]["context"], False, None
        return True

    def take_tokens(self) -> list[str]:
        self._drain()
        tokens, self.tokens = self.tokens, []
        return tokens

    def _frames(self, root: str) -> list[tuple[str, str]]:
        found: list[tuple[str, str]] = []

        def walk(contexts):
            for c in contexts:
                found.append((c["context"], c.get("url", "")))
                walk(c.get("children") or [])

        try:
            walk(self._tree(root))
        except Exception:
            return []
        return found

    def _frame(self, root: str | None) -> str | None:
        return next((c for c, url in self._frames(root) if _portflow_frame_url(url)), None) if root else None

    def ready(self) -> bool:
        return self.api_seen and self._frame(self.main) is not None

    def _call(self, context: str, function: str, *args: str):
        result = self.bidi.command("script.callFunction", {
            "functionDeclaration": function, "awaitPromise": False, "target": {"context": context},
            "arguments": [{"type": "string", "value": a} for a in args]})
        self._drain()
        if result.get("type") == "exception":
            raise RuntimeError("script")
        return (result.get("result") or {}).get("value")

    # Tabs

    def load_portflow(self, url: str) -> None:
        self.api_seen, self.loaded_at = False, time.monotonic()
        self.bidi.command("browsingContext.navigate", {"context": self.main, "url": url, "wait": "none"})
        self._drain()

    def open_tab(self, url: str):
        self._temp = self.bidi.command("browsingContext.create", {"type": "tab", "background": True})["context"]
        self.bidi.command("browsingContext.navigate", {"context": self._temp, "url": url, "wait": "none"})
        self._drain()
        return self._temp

    def close_tab(self, tab) -> None:
        if tab is None:
            return
        try:
            self.bidi.command("browsingContext.close", {"context": tab})
            self._drain()
        except Exception:
            pass
        self._temp = None

    def portfolio_id(self, tab=None) -> str | None:
        deadline = time.monotonic() + PORTFOLIO_ID_GRACE_S
        while time.monotonic() < deadline:
            for context, url in self._frames(tab or self.main):
                if not (urlparse(url).hostname or "").endswith("drieam.app"):
                    continue
                try:
                    value = self._call(context, OWN_PORTFOLIO_ID_JS)
                except (RuntimeError, TimeoutError):
                    continue
                if value and str(value).isdigit():
                    return str(value)
            self.pump(0.5)
        return None

    def goto_review(self, path: str, portfolio_id: int, settle_s: float = SETTLE_S) -> None:
        frame = self._frame(self.main)
        if frame is None:
            raise OpenError("Portflow is niet geladen in het venster.")
        try:
            self._call(frame, SWITCH_JS, path)
        except (RuntimeError, TimeoutError):
            raise OpenError("Portflow reageerde niet op het openen van de evaluatie.") from None
        deadline, last = time.monotonic() + settle_s, None
        while time.monotonic() < deadline:
            self.pump(1)
            frame = self._frame(self.main)
            try:
                last = json.loads(self._call(frame, WHERE_JS)) if frame else None
            except (RuntimeError, TimeoutError, ValueError, TypeError):
                last = None
            if last and last["error"]:
                raise OpenError("Portflow toonde een foutpagina bij het openen van de evaluatie.")
        if not last or not _shown(last["path"], portfolio_id):
            raise OpenError("Portflow opende de evaluatie niet; misschien is Portflow veranderd.")

    # Window: BiDi browser.setClientWindowState where Firefox has it, otherwise the operating system

    def _client_window(self) -> dict | None:
        try:
            windows = self.bidi.command("browser.getClientWindows").get("clientWindows", [])
            self._drain()
            return windows[0] if windows else None
        except Exception:
            return None

    def visible(self) -> bool:
        window = self._client_window()
        return True if window is None else window.get("state") != "minimized"

    def minimize(self) -> None:
        window = self._client_window()
        try:
            if window is None:
                raise RuntimeError("no client window")
            self.bidi.command("browser.setClientWindowState", {"clientWindow": window["clientWindow"], "state": "minimized"})
            self._drain()
        except Exception:
            window_front.hide_process(self.pid())

    def restore(self) -> None:
        window = self._client_window()
        try:
            if window is not None:
                self.bidi.command("browser.setClientWindowState", {"clientWindow": window["clientWindow"], "state": "normal"})
            if self.main:
                self.bidi.command("browsingContext.activate", {"context": self.main})
            self._drain()
        except Exception:
            pass
        window_front.raise_process(self.pid())

    def close(self) -> None:
        from .firefox_login import _close

        _close(self.ws, self.process)


def start_session(browser: str, profile_dir: Path, show: bool):
    if browser == "firefox":
        return FirefoxSession(profile_dir, show)
    return ChromiumSession(browser, profile_dir, show)


# The thread that owns the browser ---------------------------------------------------------------------

class LoginWindow:
    """Spec 074: one open login browser, driven by one thread. Every public method may be called
    from any thread; the work happens in the owner thread, in the order the jobs came in."""

    def __init__(self, factory: Callable | None = None, *, clock: Callable[[], float] = time.monotonic,
                 quiet_login_s: float = QUIET_LOGIN_S, settle_s: float = SETTLE_S, idle_s: float = 0.5,
                 register_exit: bool = True):
        self._factory = factory   # None: start_session, looked up when needed (the tests replace it)
        self._clock = clock
        self._quiet_login_s = quiet_login_s
        self._settle_s = settle_s
        self._idle_s = idle_s
        self._jobs: queue.Queue = queue.Queue()
        self._session = None
        self._thread: threading.Thread | None = None
        self._start_lock = threading.Lock()
        if register_exit:
            atexit.register(self.shutdown)

    @property
    def is_open(self) -> bool:
        return self._session is not None

    # Public jobs

    def capture(self, canvas_url: str, profile_dir: Path, browser: str, *, show: bool, may_show: bool,
                timeout_s: float, validate: Callable[[str], bool], cancel: threading.Event,
                exclude: str | None = None, on_show: Callable[[], None] | None = None) -> CaptureResult:
        """F9, F10: a valid token from the open browser (started when needed), then out of sight.
        show: the user asked (Verbinden): the window comes forward. Otherwise it stays unseen for
        quiet_login_s, then comes forward for a login, unless may_show is False. Raises LoginError."""
        return self._submit(lambda: self._capture(canvas_url, profile_dir, browser, show, may_show, timeout_s,
                                                  validate, cancel, exclude, on_show)).result()

    def open_review(self, canvas_url: str, profile_dir: Path, browser: str, invitation_id: int, portfolio_id: int,
                    *, timeout_s: float) -> Future:
        """F8: bring the window forward and show the review. The future raises OpenError or LoginError."""
        return self._submit(lambda: self._open(canvas_url, profile_dir, browser, invitation_id, portfolio_id, timeout_s))

    def close(self) -> Future:
        """F12: close the open browser (setting off, connection removed)."""
        return self._submit(self._drop)

    def shutdown(self) -> None:
        """At exit: close the browser, so no Firefox stays behind."""
        if self._session is None:
            return
        try:
            self.close().result(timeout=5)
        except Exception:
            session = self._session
            process = getattr(session, "process", None)
            if process is not None:
                try:
                    process.kill()
                except Exception:
                    pass

    # The owner thread

    def _submit(self, work: Callable) -> Future:
        future: Future = Future()
        with self._start_lock:
            if self._thread is None or not self._thread.is_alive():
                self._thread = threading.Thread(target=self._loop, daemon=True, name="login-window")
                self._thread.start()
        self._jobs.put((work, future))
        return future

    def _loop(self) -> None:
        while True:
            try:
                work, future = self._jobs.get(timeout=self._idle_s)
            except queue.Empty:
                self._idle()
                continue
            if not future.set_running_or_notify_cancel():
                continue
            try:
                future.set_result(work())
            except BaseException as error:  # handed to the caller
                future.set_exception(error)

    def _idle(self) -> None:
        session = self._session
        if session is None:
            return
        try:
            if not session.alive():
                self._drop()
                return
            session.pump(0.3)
            if session.submitted:            # F9: submitted in Portflow, back out of sight
                session.submitted = False
                session.pump(1.5)            # let Portflow show its confirmation first
                session.minimize()
        except Exception:
            self._drop()

    def _drop(self) -> None:
        session, self._session = self._session, None
        if session is not None:
            session.close()

    def _ensure(self, browser: str, profile_dir: Path, show: bool):
        session = self._session
        if session is not None and (session.browser != browser or session.profile_dir != profile_dir
                                    or not session.alive()):
            self._drop()
            session = None
        if session is None:
            self._session = session = (self._factory or start_session)(browser, profile_dir, show)
            return session, True
        return session, False

    def _capture(self, canvas_url, profile_dir, browser, show, may_show, timeout_s, validate, cancel, exclude, on_show):
        session, new = self._ensure(browser, profile_dir, show)
        was_hidden = new and not show or not session.visible()
        shown = show
        if show and not new:
            session.restore()
        tab = None
        if new:
            session.load_portflow(canvas_url)   # the main tab: ready for "Naar Portflow" afterwards
        else:
            tab = session.open_tab(canvas_url)  # F10: leaves what the user has open alone
        session.take_tokens()
        try:
            start = self._clock()
            token = None
            while token is None:
                if cancel.is_set():
                    raise LoginError("cancelled", "Inloggen is afgebroken.")
                if not session.alive():
                    self._drop()
                    raise LoginError("closed", "Inloggen is niet afgerond: het venster is gesloten. Probeer het opnieuw.")
                token = next((t for t in session.take_tokens() if t and t != exclude and validate(t)), None)
                if token:
                    break
                elapsed = self._clock() - start
                if elapsed > timeout_s:
                    raise LoginError("timeout", "Inloggen is niet afgerond binnen de tijd. Probeer het opnieuw.")
                if not shown and elapsed > self._quiet_login_s:
                    if not may_show:
                        raise LoginError("headless_failed", "Automatisch verversen is niet gelukt. Log opnieuw in.")
                    session.restore()
                    shown = True
                    if on_show:
                        on_show()
                session.pump(0.5)
            portfolio_id = session.portfolio_id(tab)
        finally:
            if tab is not None and self._session is session:
                session.close_tab(tab)
        if show or shown or was_hidden:   # F9: after a login out of sight; a window in use stays
            session.minimize()
        return CaptureResult(token=token, portfolio_id=portfolio_id)

    def _open(self, canvas_url, profile_dir, browser, invitation_id, portfolio_id, timeout_s) -> str:
        session, new = self._ensure(browser, profile_dir, True)
        if not new:
            session.restore()
        stale = session.loaded_at is None or self._clock() - session.loaded_at > STALE_S
        if new or stale or not session.ready():
            session.load_portflow(canvas_url)
            start = self._clock()
            while not session.ready():
                if not session.alive():
                    self._drop()
                    raise OpenError(CLOSED)
                if self._clock() - start > timeout_s:
                    raise OpenError("Portflow is niet op tijd geladen in het venster.")
                session.pump(0.5)
            session.take_tokens()
        session.goto_review(review_path(invitation_id, portfolio_id), portfolio_id, self._settle_s)
        return "geopend"
