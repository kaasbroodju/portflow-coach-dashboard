"""Bring the login window to the front (spec 003, F18; issue #9).

The dashboard runs as an invisible background process (pythonw on Windows, nohup on macOS), so
the operating system does not always let the login window it opens come to the front:

- Windows only lets the foreground process (or the one that got the last input) activate a
  window. The login window therefore goes on top for a moment ("always on top" on and off again),
  which changes the stacking order without taking the keyboard focus, and its taskbar button
  flashes.
- macOS (14 and later) does not let one app activate another without permission. System Events
  can do it; macOS asks the user once for permission. Without it, NSRunningApplication is tried.

Everything here is best effort: it runs in a background thread and never raises, so logging in
goes on when it does not work. Only the standard library is used (ctypes, osascript).
"""

import os
import platform
import subprocess
import threading
import time
from dataclasses import dataclass
from pathlib import Path
from typing import Callable

FIND_TIMEOUT_S = 15        # how long to wait for the login window to appear
POLL_S = 0.25
PERMISSION_TIMEOUT_S = 120 # osascript waits while macOS asks for permission
NOT_AUTHORIZED = "-1743"   # macOS: the user did not allow controlling System Events

# Window classes of the login browsers on Windows: Chrome and Edge, and Firefox.
WINDOW_CLASSES = ("Chrome_WidgetWin_1", "MozillaWindowClass")


@dataclass(frozen=True)
class Window:
    handle: int
    class_name: str
    titled: bool


def snapshot(system: str | None = None) -> frozenset[int]:
    """Windows: the visible top-level windows now, so the new login window can be told apart."""
    if (system or platform.system()) != "Windows":
        return frozenset()
    try:
        return frozenset(window.handle for window in _windows())
    except Exception:
        return frozenset()


def bring_forward(*, before: frozenset[int], pid: Callable[[], int | None], stop: threading.Event,
                  system: str | None = None) -> None:
    """Bring the login window to the front in a background thread. Never raises."""
    system = system or platform.system()
    threading.Thread(target=_bring_forward, args=(before, pid, stop, system), daemon=True,
                     name="login-window-front").start()


def _bring_forward(before, pid, stop, system) -> None:
    try:
        if system == "Windows":
            handle = _wait_for(lambda: pick_new_window(before, _windows()), stop)
            if handle:
                _raise_windows(handle)
        elif system == "Darwin":
            raise_mac(lambda: _wait_for(pid, stop), stop)
    except Exception:
        pass  # F18: logging in goes on without it


def _wait_for(find: Callable, stop: threading.Event, timeout_s: float = FIND_TIMEOUT_S):
    deadline = time.monotonic() + timeout_s
    while time.monotonic() < deadline and not stop.is_set():
        found = find()
        if found:
            return found
        stop.wait(POLL_S)
    return None


def chromium_pid(profile_dir: Path) -> int | None:
    """The process of Chrome or Edge with this profile (macOS, Linux).

    Chromium keeps a link SingletonLock in its profile that points to '<hostname>-<pid>'.
    """
    try:
        target = os.readlink(profile_dir / "SingletonLock")
    except OSError:
        return None
    tail = target.rsplit("-", 1)[-1]
    return int(tail) if tail.isdigit() else None


# Windows --------------------------------------------------------------------

def pick_new_window(before: frozenset[int], windows: list[Window]) -> int | None:
    """The first (topmost) new browser window with a title that was not there before."""
    for window in windows:
        if window.handle not in before and window.class_name in WINDOW_CLASSES and window.titled:
            return window.handle
    return None


def _windows() -> list[Window]:
    """The visible top-level windows, topmost first."""
    import ctypes
    from ctypes import wintypes

    user32 = ctypes.windll.user32
    found: list[Window] = []

    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def visit(hwnd, _):
        if user32.IsWindowVisible(hwnd):
            name = ctypes.create_unicode_buffer(256)
            user32.GetClassNameW(hwnd, name, 256)
            found.append(Window(int(hwnd), name.value, user32.GetWindowTextLengthW(hwnd) > 0))
        return True

    user32.EnumWindows(visit, 0)
    return found


def _raise_windows(handle: int) -> None:
    import ctypes
    from ctypes import wintypes

    user32 = ctypes.windll.user32
    user32.SetWindowPos.argtypes = [wintypes.HWND, wintypes.HWND, ctypes.c_int, ctypes.c_int,
                                    ctypes.c_int, ctypes.c_int, wintypes.UINT]
    flags = 0x0001 | 0x0002 | 0x0010 | 0x0040   # NOSIZE | NOMOVE | NOACTIVATE | SHOWWINDOW
    hwnd = wintypes.HWND(handle)
    user32.SetWindowPos(hwnd, wintypes.HWND(-1), 0, 0, 0, 0, flags)   # HWND_TOPMOST
    user32.SetWindowPos(hwnd, wintypes.HWND(-2), 0, 0, 0, 0, flags)   # HWND_NOTOPMOST: stays above

    class FLASHWINFO(ctypes.Structure):
        _fields_ = [("cbSize", wintypes.UINT), ("hwnd", wintypes.HWND), ("dwFlags", wintypes.DWORD),
                    ("uCount", wintypes.UINT), ("dwTimeout", wintypes.DWORD)]

    info = FLASHWINFO(ctypes.sizeof(FLASHWINFO), hwnd, 0x2 | 0xC, 0, 0)  # TRAY | TIMERNOFG
    user32.FlashWindowEx(ctypes.byref(info))


# macOS ----------------------------------------------------------------------

def raise_mac(pid: Callable[[], int | None], stop: threading.Event, run: Callable = subprocess.run) -> bool:
    """Make the process the frontmost app; first via System Events, else via NSRunningApplication."""
    process_id = pid()
    if not process_id:
        return False
    script = (f'tell application "System Events" to set frontmost of '
              f'(first process whose unix id is {int(process_id)}) to true')
    deadline = time.monotonic() + FIND_TIMEOUT_S
    while not stop.is_set():
        result = run(["osascript", "-e", script], capture_output=True, text=True,
                     timeout=PERMISSION_TIMEOUT_S)
        if result.returncode == 0:
            return True
        if NOT_AUTHORIZED in (result.stderr or "") or time.monotonic() > deadline:
            break                      # no permission, or the process never showed up
        stop.wait(POLL_S * 2)          # System Events does not know the new process yet
    if stop.is_set():
        return False
    activate = (f"ObjC.import('AppKit'); $.NSRunningApplication"
                f".runningApplicationWithProcessIdentifier({int(process_id)}).activateWithOptions(2)")
    result = run(["osascript", "-l", "JavaScript", "-e", activate], capture_output=True, text=True, timeout=10)
    return result.returncode == 0 and "true" in (result.stdout or "")


# An open login window (spec 074) ---------------------------------------------

def raise_process(pid: int | None, system: str | None = None) -> bool:
    """Spec 074, F8: bring the windows of a running login browser back and to the front. Never raises."""
    system = system or platform.system()
    if not pid:
        return False
    try:
        if system == "Darwin":
            return raise_mac(lambda: pid, threading.Event())
        if system == "Windows":
            handles = _windows_of(pid)
            for handle in handles:
                _show_windows(handle, 9)        # SW_RESTORE
                _raise_windows(handle)
            return bool(handles)
    except Exception:
        pass
    return False


def hide_process(pid: int | None, system: str | None = None, run: Callable = subprocess.run) -> bool:
    """Spec 074, F9: put the windows of the login browser out of sight, when the browser itself cannot
    (Firefox without browser.setClientWindowState). macOS hides the app (it stays in the Dock),
    Windows minimizes its windows. Never raises."""
    system = system or platform.system()
    if not pid:
        return False
    try:
        if system == "Darwin":
            script = (f'tell application "System Events" to set visible of '
                      f'(first process whose unix id is {int(pid)}) to false')
            return run(["osascript", "-e", script], capture_output=True, text=True,
                       timeout=PERMISSION_TIMEOUT_S).returncode == 0
        if system == "Windows":
            handles = _windows_of(pid)
            for handle in handles:
                _show_windows(handle, 6)        # SW_MINIMIZE
            return bool(handles)
    except Exception:
        pass
    return False


def _windows_of(pid: int) -> list[int]:
    """Windows: the visible browser windows of one process."""
    import ctypes
    from ctypes import wintypes

    user32 = ctypes.windll.user32
    found: list[int] = []

    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def visit(hwnd, _):
        owner = wintypes.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and user32.IsWindowVisible(hwnd):
            name = ctypes.create_unicode_buffer(256)
            user32.GetClassNameW(hwnd, name, 256)
            if name.value in WINDOW_CLASSES and user32.GetWindowTextLengthW(hwnd) > 0:
                found.append(int(hwnd))
        return True

    user32.EnumWindows(visit, 0)
    return found


def _show_windows(handle: int, command: int) -> None:
    import ctypes
    from ctypes import wintypes

    ctypes.windll.user32.ShowWindow(wintypes.HWND(handle), command)
