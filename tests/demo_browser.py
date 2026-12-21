"""Offline checks for the demo browser trust boundary."""
import io
import runpy
from pathlib import Path
from unittest.mock import patch

demo = runpy.run_path(str(Path(__file__).resolve().parents[1] / "scripts/demo_browser.py"))
url = "https://auth.swytchcode.com/?state=a.b-c_d&api=https%3A%2F%2Fapi-v2.swytchcode.com%2Fv3"
assert demo["validated_state"](url)
for bad in ("http://auth.swytchcode.com/?state=test", "file:///tmp/a",
            url.replace(".com/", ".com.evil/"), url.replace(".com/", ".com@evil/"),
            url + "#redirect", url + "&extra=1", url.replace("api-v2.", "other."),
            url.replace("a.b-c_d", ""), url.replace("a.b-c_d", "a%0Ab"),
            "https://auth.swytchcode.com/?state=x&state=y", url + "\n"):
    assert not demo["validated_state"](bad), bad
opened = []
with patch("time.monotonic", side_effect=[0, 4, 5, 6, 12]):
    demo["relay"](io.BytesIO(("\n".join([url, url, url.replace("a.b", "b.c"),
        url.replace("a.b", "c.d"), url.replace("a.b", "d.e")]) + "\n").encode()), opened.append)
assert opened == [url, url.replace("a.b", "b.c"), url.replace("a.b", "d.e")]
demo["relay"](io.BytesIO(b"x"*4097 + b"\n" + url.encode() + b"\n"), opened.append)
assert len(opened) == 3
print("PASS exact HTTPS origin, API target, state, replay, rate and length limits")

# Query order and encoding can change while the provider state stays identical.
from contextlib import redirect_stdout, redirect_stderr
events = io.StringIO()
opened = []
alternate = "https://auth.swytchcode.com/?api=https://api-v2.swytchcode.com/v3&state=%61.b-c_d"
with redirect_stdout(events), redirect_stderr(events), patch("time.monotonic", side_effect=[0, 6, 12]):
    demo["relay"](io.BytesIO(("\n".join([url, alternate, url.split("&")[0]]) + "\n").encode()), opened.append)
assert opened == [url]
assert events.getvalue().count("Duplicate sign-in blocked") == 2
assert "a.b-c_d" not in events.getvalue() and "https://" not in events.getvalue()
print("PASS equivalent OAuth states open once without logging links")

# Ctrl+C or a closed terminal must end the viewer instead of leaving it behind.
import os
import signal
import threading
for signum in (signal.SIGINT, signal.SIGTSTP, signal.SIGTERM, signal.SIGHUP):
    threading.Timer(0.3, os.kill, (os.getpid(), signum)).start()
    with redirect_stdout(io.StringIO()):
        assert demo["run_viewer"](["sleep", "30"]) == 130, signum
assert demo["run_viewer"](["true"]) == 0
print("PASS Ctrl+C, Ctrl+Z, hangup and kill close the viewer")

# Paste needs the viewer to send this computer's clipboard. It can be switched off.
for setting, sent in ((None, "1"), ("on", "1"), ("off", "0")):
    os.environ.pop("SWYTCHDRIVE_CLIPBOARD", None)
    if setting:
        os.environ["SWYTCHDRIVE_CLIPBOARD"] = setting
    argv = demo["viewer_argv"]("vncviewer", "/run/x")
    assert f"-SendClipboard={sent}" in argv and "-SendPrimary=0" in argv and argv[-1] == "/run/x/vnc", argv
print("PASS clipboard is sent by default, never the mouse selection, and can be switched off")
