"""Run via tests/loopback.py. Verify the trust action and PTY in one Windows window."""
import ctypes as ct
from ctypes import wintypes as wt
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

assert os.environ["TERO_TEST_KEY"].startswith("SHA256:")
changed = "--changed-key" in sys.argv
env = dict(os.environ, TERO_TEST_TABS="1", SLINT_SCALE_FACTOR="1")
if changed:
    env.pop("TERO_TEST_FIRST_LOGIN", None)
    env["TERO_TEST_KEY"] = "SHA256:" + "A" * 43
else:
    env["TERO_TEST_FIRST_LOGIN"] = "1"
app = subprocess.Popen(["target/release/Tero.exe", "--demo", "--ru", "--bench-loopback", "--bench-trust"],
                       env=env)
marker = Path(tempfile.gettempdir()) / f"tero-bench-{app.pid}.ready"
trust = marker.with_suffix('.trust')
user = ct.windll.user32

def windows():
    result = []
    @ct.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
    def visit(hwnd, _):
        pid = wt.DWORD()
        user.GetWindowThreadProcessId(hwnd, ct.byref(pid))
        if pid.value == app.pid and user.IsWindowVisible(hwnd):
            rect = wt.RECT()
            user.GetClientRect(hwnd, ct.byref(rect))
            if rect.right > 0 and rect.bottom > 0:
                result.append(hwnd)
        return True
    user.EnumWindows(visit, 0)
    return result

try:
    for _ in range(60):
        if windows():
            break
        time.sleep(.05)
    for _ in range(160):
        if trust.exists():
            break
        time.sleep(.05)
    assert trust.exists(), "Trust prompt did not appear"
    time.sleep(.2)
    assert app.poll() is None
    hwnd, = windows()
    assert not marker.exists(), "Session started without trusting the fingerprint"
    rect = wt.RECT()
    assert user.GetClientRect(hwnd, ct.byref(rect))
    x, y = rect.right // 2 + 60, rect.bottom // 2 + (167 if changed else 111)
    for message, flags in [(0x200, 0), (0x201, 1), (0x202, 0)]:
        assert user.PostMessageW(hwnd, message, flags, (y << 16) | x)
        time.sleep(.08)
    for _ in range(140):
        if marker.exists():
            break
        time.sleep(.05)
    assert marker.exists(), "No PTY after the trust click"
    assert windows() == [hwnd], "Unexpected windows"
    print("Changed host key" if changed else "First login", "and live PTY after one click OK")
finally:
    app.terminate()
    app.wait(timeout=5)
    marker.unlink(missing_ok=True)
    trust.unlink(missing_ok=True)
