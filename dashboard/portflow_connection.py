"""The Portflow connection: one state machine for spec 003 (F1-F17).

States (spec 003, F12):
    disconnected -> logging_in -> connected -> refreshing -> connected
                                            -> needs_login -> expired
Everything that touches the browser runs in a background thread; the web
pages only read `status()`. The token itself never leaves this module and the
TokenStore.
"""

import base64
import concurrent.futures
import hashlib
import platform
import threading
from datetime import datetime, timedelta, timezone
from enum import StrEnum
from pathlib import Path
from typing import Callable

from . import browsers, db, portflow_api, portflow_login
from .login_window import LoginWindow, OpenError
from .portflow_login import DEFAULT_CANVAS_URL, CaptureResult, LoginError
from .portflow_token import TokenStore, decode_payload, expires_at

REFRESH_BEFORE = timedelta(hours=1)       # F7
RETRY_INTERVAL = timedelta(minutes=15)    # F9
VISIBLE_TIMEOUT_S = 300                   # F4
HEADLESS_TIMEOUT_S = 60                   # F7
OPEN_WAIT_S = 40                          # spec 074, F8: how long a page waits for "geopend"

MONTHS = ["jan", "feb", "mrt", "apr", "mei", "jun", "jul", "aug", "sep", "okt", "nov", "dec"]


def window_hint(system: str | None = None) -> str:
    """F19: where to look when the login window is hidden behind other windows."""
    place = "het Dock" if (system or platform.system()) == "Darwin" else "de taakbalk"
    return f"Zie je het niet? Kijk in {place}."


class State(StrEnum):
    DISCONNECTED = "disconnected"
    LOGGING_IN = "logging_in"
    CONNECTED = "connected"
    REFRESHING = "refreshing"
    NEEDS_LOGIN = "needs_login"
    EXPIRED = "expired"


# Dot colour, text and whether the dot pulses (spec 003, F12).
DISPLAY = {
    State.DISCONNECTED: ("grey", "Niet verbonden", False),
    State.LOGGING_IN: ("blue", "Inloggen…", True),
    State.CONNECTED: ("green", "Verbonden", False),
    State.REFRESHING: ("green", "Verversen…", True),
    State.NEEDS_LOGIN: ("orange", "Opnieuw inloggen nodig", False),
    State.EXPIRED: ("red", "Verlopen", False),
}

# Setting keys in the database (the token has its own key, see portflow_token.py).
S_CANVAS_URL = "portflow_canvas_url"
S_ALWAYS_VISIBLE = "portflow_always_visible"
S_KEEP_OPEN = "portflow_keep_login_browser"   # spec 074, F12
S_PORTFOLIO_ID = "portflow_portfolio_id"
S_USER_NAME = "portflow_user_name"
S_USER_PICTURE = "portflow_user_picture"   # spec 060: "<media type>;<base64>"
S_LAST_REFRESH = "portflow_last_refresh"
S_LAST_REFRESH_KIND = "portflow_last_refresh_kind"


def _spawn(target: Callable[[], None]) -> None:
    threading.Thread(target=target, daemon=True).start()


def local_time(moment: datetime, now: datetime) -> str:
    """'16:59' today, otherwise '10 nov 16:59'."""
    local, today = moment.astimezone(), now.astimezone()
    text = local.strftime("%H:%M")
    if local.date() != today.date():
        text = f"{local.day} {MONTHS[local.month - 1]} {text}"
    return text


def initials(name: str | None) -> str:
    """'Anna van der Berg' -> 'AB' (first and last name part, without tussenvoegsels)."""
    skip = {"van", "de", "der", "den", "ten", "ter", "te", "het"}
    parts = [p for p in (name or "").replace("-", " ").split() if p.lower() not in skip]
    letters = [p[0].upper() for p in parts if p[0].isalpha()]
    return "".join(letters[:1] + letters[1:][-1:])


def picture_version(stored: str | None) -> str | None:
    """Short fingerprint of the stored picture (spec 060): changes the image address when it changes."""
    return hashlib.sha1(stored.encode()).hexdigest()[:10] if stored else None


def remaining(until: datetime, now: datetime) -> str:
    minutes = max(0, int((until - now).total_seconds() // 60))
    hours, minutes = divmod(minutes, 60)
    return f"nog {hours} u {minutes} min" if hours else f"nog {minutes} min"


class PortflowConnection:
    def __init__(
        self,
        database: str,
        store: TokenStore,
        profile_dir: Path,
        *,
        capture: Callable[..., CaptureResult] = portflow_login.capture_token,
        api=portflow_api,
        now: Callable[[], datetime] = lambda: datetime.now(timezone.utc),
        spawn: Callable[[Callable[[], None]], None] = _spawn,
        login_browsers: Callable[[], list[str]] = browsers.installed_login_ids,
        window: LoginWindow | None = None,
    ):
        self.database = database
        self.store = store
        self.profile_dir = profile_dir
        self.capture = capture
        self.api = api
        self.now = now
        self.spawn = spawn
        self.login_browsers = login_browsers   # spec 045, F1: which login browsers are installed
        self.window = window or LoginWindow()  # spec 074: the login browser that stays open

        self.state = State.DISCONNECTED
        self.message: str | None = None
        self.expires: datetime | None = None
        self.last_auto_attempt: datetime | None = None
        self._token: str | None = None
        self._lock = threading.Lock()
        self._busy = False
        self._cancel = threading.Event()
        # Called after a successful connection (spec 019, F2: the first fetch round starts by itself).
        self.after_connect: Callable[[], None] | None = None

    # Settings ---------------------------------------------------------------

    def setting(self, key: str, default: str | None = None) -> str | None:
        return db.get_setting(self.database, key, default)

    @property
    def canvas_url(self) -> str:
        return self.setting(S_CANVAS_URL) or DEFAULT_CANVAS_URL

    @property
    def always_visible(self) -> bool:
        # Default on: headless refresh gets stuck on the SURFconext account choice,
        # because the Canvas session cookie does not survive a closed browser (2026-11-09).
        return self.setting(S_ALWAYS_VISIBLE, "1") == "1"

    @property
    def keep_open(self) -> bool:
        """Spec 074, F12: keep the login browser open (out of sight) to open reviews in Portflow. Default on."""
        return self.setting(S_KEEP_OPEN, "1") == "1"

    def set_keep_open(self, on: bool) -> None:
        """F12: switching it off closes an open login browser."""
        db.set_setting(self.database, S_KEEP_OPEN, "1" if on else "0")
        if not on and self.window.is_open:
            self.window.close()

    def save_settings(self, canvas_url: str, always_visible: bool) -> None:
        db.set_setting(self.database, S_CANVAS_URL, canvas_url.strip() or DEFAULT_CANVAS_URL)
        db.set_setting(self.database, S_ALWAYS_VISIBLE, "1" if always_visible else "0")

    @property
    def user_name(self) -> str | None:
        return self.setting(S_USER_NAME)

    # Starting up (F6) -------------------------------------------------------

    def start_up(self) -> None:
        token = self.store.read()
        expiry = expires_at(token) if token else None
        if token and expiry and expiry > self.now():
            self._set_token(token, expiry)
            self.state = State.CONNECTED
            portfolio_id = self.setting(S_PORTFOLIO_ID)
            if portfolio_id:   # spec 060, F4: also at start-up, when no new login is needed
                self.spawn(lambda: self._save_picture(token, portfolio_id))
            self._connected()
        elif token:
            self._set_token(token, expiry)
            self.state = State.EXPIRED
            self.refresh()
        else:
            self.connect()

    # Actions ----------------------------------------------------------------

    def connect(self) -> None:
        """Visible login window (F1); does nothing if an attempt is already running (F3)."""
        if not self._begin():
            return
        previous = self.state
        self.state, self.message = State.LOGGING_IN, None
        self._cancel.clear()

        def work():
            try:
                result = self._capture_kept(show=True, may_show=True) if self.keep_open else self._capture(headless=False)
                self._apply(result, kind="handmatig")
            except LoginError as error:
                self.message = error.message
                self.state = self._fallback_state(previous)
            except Exception as error:  # never leave the app stuck in "Inloggen…"
                self.message = f"Inloggen is mislukt door een onverwachte fout ({type(error).__name__})."
                self.state = self._fallback_state(previous)
            finally:
                self._end()

        self.spawn(work)

    def refresh(self, visible_fallback: bool = True) -> None:
        """Automatic refresh: headless first, then a visible window (F7, F8).

        Retries after a failure (F9) use visible_fallback=False, so no browser
        window pops up every 15 minutes while the user may be away.
        """
        if not self._begin():
            return
        self.last_auto_attempt = self.now()
        self.state, self.message = State.REFRESHING, None
        self._cancel.clear()

        def work():
            try:
                result = None
                if self.keep_open:   # spec 074, F10: in the open browser, unseen unless a login is needed
                    def shown():
                        self.state = State.LOGGING_IN
                    result = self._capture_kept(show=False, may_show=visible_fallback, on_show=shown)
                elif not self.always_visible:
                    try:
                        result = self._capture(headless=True)
                    except LoginError as error:
                        if error.kind in ("playwright_missing", "browser_missing", "cancelled"):
                            raise
                if result is None and not self.keep_open:
                    if not visible_fallback:
                        raise LoginError("headless_failed", "Automatisch verversen is niet gelukt. Log opnieuw in.")
                    self.state = State.LOGGING_IN  # a visible window is open now
                    result = self._capture(headless=False)
                self._apply(result, kind="automatisch")
            except LoginError as error:
                self.message = error.message
                self.state = self._after_failed_refresh()
            except Exception as error:
                self.message = f"Verversen is mislukt door een onverwachte fout ({type(error).__name__})."
                self.state = self._after_failed_refresh()
            finally:
                self._end()

        self.spawn(work)

    def cancel(self) -> None:
        self._cancel.set()

    def paste_token(self, token: str, portfolio_id: str | None = None) -> str | None:
        """Reserve route (F5). Returns None on success, otherwise a message in Dutch."""
        token = token.strip()
        if decode_payload(token) is None:
            return "Dit lijkt geen Portflow-token te zijn. Kopieer het hele token (drie delen, gescheiden door punten)."
        expiry = expires_at(token)
        if expiry and expiry <= self.now():
            return "Dit token is al verlopen. Haal een nieuw token op."
        status = self.api.check_token(token)
        if status == 0:
            return "Portflow is niet bereikbaar. Controleer je internetverbinding."
        if status != 200:
            return "Portflow accepteert dit token niet. Haal een nieuw token op."
        portfolio_id = (portfolio_id or "").strip() or self.setting(S_PORTFOLIO_ID)
        if not portfolio_id:
            return ("Vul ook je eigen portfolio-id in. Je vindt het in de adresbalk van je eigen portfolio: "
                    "portfolio.drieam.app/portfolio/<id>/…")
        error = self.api.own_portfolio_error(token, portfolio_id)
        if error:
            return error
        self._apply(CaptureResult(token=token, portfolio_id=portfolio_id), kind="handmatig")
        return None

    def disconnect(self) -> None:
        """F11: remove the token; the browser profile stays."""
        self.store.delete()
        if self.window.is_open:   # spec 074: the open login browser goes too
            self.window.close()
        self._token, self.expires = None, None
        self.state, self.message = State.DISCONNECTED, None

    def mark_unauthorized(self) -> None:
        """Called when Portflow answers 401 (F10)."""
        if self.state in (State.CONNECTED, State.NEEDS_LOGIN):
            self.state = State.EXPIRED

    @property
    def busy(self) -> bool:
        """Logging in or refreshing the token right now (a browser window may be open)."""
        return self._busy

    @property
    def token(self) -> str | None:
        """For API calls only; never pass this to templates or logs."""
        return self._token if self.state in (State.CONNECTED, State.REFRESHING, State.NEEDS_LOGIN) else None

    # Scheduler (F7, F9, F10) -----------------------------------------------

    def tick(self) -> None:
        """Called about every 30 seconds by a background thread."""
        if self._busy:
            return
        now = self.now()
        if self.expires and self.expires <= now and self.state in (State.CONNECTED, State.NEEDS_LOGIN):
            self.state = State.EXPIRED
        due = self.state == State.CONNECTED and self.expires and self.expires - now <= REFRESH_BEFORE
        retry = (self.state in (State.NEEDS_LOGIN, State.EXPIRED) and self._token is not None
                 and (not self.always_visible or self.keep_open))
        if due and self._may_retry(now):
            self.refresh()
        elif retry and self._may_retry(now):
            self.refresh(visible_fallback=False)

    def _may_retry(self, now: datetime) -> bool:
        return self.last_auto_attempt is None or now - self.last_auto_attempt >= RETRY_INTERVAL

    # Status for the pages (F12-F14) ----------------------------------------

    def status(self) -> dict:
        now = self.now()
        dot, label, pulse = DISPLAY[self.state]
        sub = ""
        if self.state == State.LOGGING_IN:
            sub = f"Log in in het {self.browser_name()}-venster"
        elif self.expires and self.state == State.CONNECTED:
            sub = f"tot {local_time(self.expires, now)}"
        elif self.expires and self.state == State.NEEDS_LOGIN:
            sub = f"verloopt om {local_time(self.expires, now)}"
        elif self.expires and self.state == State.EXPIRED:
            sub = f"sinds {local_time(self.expires, now)}"

        last = self.setting(S_LAST_REFRESH)
        valid = bool(self.expires and self.expires > now and self._token)
        return {
            "state": str(self.state),
            "dot": dot,
            "pulse": pulse,
            "label": label,
            "sub": sub,
            "busy": self._busy,
            "message": self.message,
            "user_name": self.user_name,
            "browser": self.browser_name(),                     # spec 045, F8
            "window_hint": window_hint(),                       # F19
            "user_initials": initials(self.user_name),
            "user_picture": picture_version(self.setting(S_USER_PICTURE)),   # spec 060
            "portfolio_id": self.setting(S_PORTFOLIO_ID),
            "valid_until": local_time(self.expires, now) if valid else None,
            "remaining": remaining(self.expires, now) if valid else None,
            "last_refresh": local_time(datetime.fromisoformat(last), now) if last else None,
            "last_refresh_kind": self.setting(S_LAST_REFRESH_KIND),
            "poll_ms": 2000 if self._busy else 60000,
        }

    # Internals ----------------------------------------------------------------

    def _begin(self) -> bool:
        with self._lock:
            if self._busy:
                return False
            self._busy = True
            return True

    def _end(self) -> None:
        with self._lock:
            self._busy = False

    def login_choice(self) -> browsers.LoginChoice:
        """Spec 045, F1, F9: the browser that logs in, or why there is none."""
        return browsers.resolve_login(browsers.login_setting(self.database), self.login_browsers())

    def browser_name(self) -> str:
        """For the texts (spec 045, F8): 'Firefox', or 'browser' if there is no login browser."""
        browser = self.login_choice().browser
        return browsers.name_of(browser) if browser else "browser"

    def profile_for(self, browser: str) -> Path:
        """Spec 045: every login browser has a profile of its own; Chrome keeps browser-profile."""
        return self.profile_dir if browser == "chrome" else self.profile_dir.with_name(f"{self.profile_dir.name}-{browser}")

    def _capture(self, headless: bool) -> CaptureResult:
        def validate(token: str) -> bool:
            return self.api.check_token(token) == 200

        choice = self.login_choice()
        if choice.browser is None:
            raise LoginError("browser_missing", choice.message)
        return self.capture(
            self.canvas_url,
            self.profile_for(choice.browser),
            headless=headless,
            timeout_s=HEADLESS_TIMEOUT_S if headless else VISIBLE_TIMEOUT_S,
            validate=validate,
            cancel=self._cancel,
            browser=choice.browser,
        )

    def _capture_kept(self, show: bool, may_show: bool, on_show: Callable[[], None] | None = None) -> CaptureResult:
        """Spec 074, F9, F10: the token from the login browser that stays open."""
        choice = self.login_choice()
        if choice.browser is None:
            raise LoginError("browser_missing", choice.message)
        return self.window.capture(
            self.canvas_url, self.profile_for(choice.browser), choice.browser, show=show, may_show=may_show,
            timeout_s=VISIBLE_TIMEOUT_S, validate=lambda token: self.api.check_token(token) == 200,
            cancel=self._cancel, exclude=self._token, on_show=on_show)

    def open_review(self, invitation_id: int, portfolio_id: int, wait_s: float = OPEN_WAIT_S) -> dict:
        """Spec 074, F7, F8, F11: show the review in the login browser. Answers a status for the page:
        'uit' (setting off: use the Canvas link), 'geopend', 'bezig' (still loading or logging in) or 'fout'."""
        if not self.keep_open:
            return {"status": "uit"}
        choice = self.login_choice()
        if choice.browser is None:
            return {"status": "fout", "message": choice.message}
        name = browsers.name_of(choice.browser)
        future = self.window.open_review(self.canvas_url, self.profile_for(choice.browser), choice.browser,
                                         invitation_id, portfolio_id, timeout_s=VISIBLE_TIMEOUT_S)
        try:
            future.result(timeout=wait_s)
        except concurrent.futures.TimeoutError:
            return {"status": "bezig", "message": f"Log in in het {name}-venster als daarom gevraagd wordt; "
                                                  "daarna opent de evaluatie vanzelf."}
        except (OpenError, LoginError) as error:
            return {"status": "fout", "message": error.message}
        except Exception as error:
            return {"status": "fout", "message": f"Het openen is mislukt door een onverwachte fout ({type(error).__name__})."}
        return {"status": "geopend", "message": f"Portflow is geopend in het {name}-venster."}

    def _set_token(self, token: str, expiry: datetime | None) -> None:
        self._token, self.expires = token, expiry

    def _apply(self, result: CaptureResult, kind: str) -> None:
        self.store.save(result.token)
        self._set_token(result.token, expires_at(result.token))
        portfolio_id = result.portfolio_id or self.setting(S_PORTFOLIO_ID)
        if portfolio_id:
            db.set_setting(self.database, S_PORTFOLIO_ID, portfolio_id)
            name = self.api.own_name(result.token, portfolio_id)
            if name:
                db.set_setting(self.database, S_USER_NAME, name)
                db.add_user_as_coach(self.database, name)
            self._save_picture(result.token, portfolio_id)
        db.set_setting(self.database, S_LAST_REFRESH, self.now().isoformat())
        db.set_setting(self.database, S_LAST_REFRESH_KIND, kind)
        self.state, self.message = State.CONNECTED, None
        self._connected()

    def _save_picture(self, token: str, portfolio_id: str) -> None:
        """Spec 060, F4: fetched again at every (re)connect; a failed download keeps the old one."""
        picture = self.api.own_picture(token, portfolio_id)
        if picture:
            media_type, body = picture
            db.set_setting(self.database, S_USER_PICTURE, f"{media_type};{base64.b64encode(body).decode()}")

    def user_picture(self) -> tuple[str, bytes] | None:
        value = self.setting(S_USER_PICTURE)
        if not value or ";" not in value:
            return None
        media_type, data = value.split(";", 1)
        try:
            return media_type, base64.b64decode(data)
        except ValueError:
            return None

    def _connected(self) -> None:
        if self.after_connect:
            self.after_connect()

    def _token_still_valid(self) -> bool:
        return bool(self._token and self.expires and self.expires > self.now())

    def _fallback_state(self, previous: State) -> State:
        if self._token_still_valid():
            return State.NEEDS_LOGIN if previous == State.NEEDS_LOGIN else State.CONNECTED
        return State.EXPIRED if self._token else State.DISCONNECTED

    def _after_failed_refresh(self) -> State:
        if self._token_still_valid():
            return State.NEEDS_LOGIN
        return State.EXPIRED if self._token else State.DISCONNECTED

