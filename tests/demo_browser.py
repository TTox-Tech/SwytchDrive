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

# Device sign-in pages open too. They hold no single-use state, so they may open again later.
for good in ("https://swytchcode.com/device?code=AB-12", "https://app.swytchcode.com/device",
             "https://auth.openai.com/codex/device"):
    assert demo["device_page"](good), good
for bad in ("https://auth.swytchcode.com/?state=x&extra=1", "https://swytchcode.com.evil/device",
            "https://evil@swytchcode.com/", "https://swytchcode.com:8443/", "https://swytchcode.com/#x",
            "https://auth.openai.com/codex/device?x=1", "https://auth.openai.com/", "http://swytchcode.com/",
            "https://evil.example/.swytchcode.com/", "https://app.swytchcode.com\\@evil.example/"):
    assert not demo["device_page"](bad) and not demo["validated_state"](bad), bad
opened = []
page = "https://swytchcode.com/device?code=AB-12"
with redirect_stdout(io.StringIO()) as events, patch("time.monotonic", side_effect=[0, 10, 40]):
    demo["relay"](io.BytesIO((page + "\n").encode() * 3), opened.append)
assert opened == [page, page] and "AB-12" not in events.getvalue()
print("PASS device sign-in pages open, look-alikes do not, and a repeat waits 30 seconds")

# The container's opener passes only those hosts on.
import subprocess
import tempfile
root = Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory() as folder:
    pipe = f"{folder}/requests"
    os.mkfifo(pipe)
    opener = f"{folder}/opener"
    Path(opener).write_text((root / "scripts/demo-xdg-open").read_text().replace(
        "/tmp/swytchdrive-browser/requests", pipe))
    reader = os.open(pipe, os.O_RDWR | os.O_NONBLOCK)
    for link, passes in ((url, True), (page, True), ("https://auth.openai.com/codex/device", True),
                         ("https://evil.example/.swytchcode.com/", False), ("https://evil.example/?a.swytchcode.com", False),
                         ("http://swytchcode.com/", False), ("https://swytchcode.com/a b", False)):
        assert (subprocess.run(["sh", opener, link]).returncode == 0) is passes, link
        if passes:
            assert os.read(reader, 4096).decode() == link + "\n"
    os.close(reader)

    # A new window in browsers that know the flag, from the desktop entry's own command.
    apps = Path(folder, "applications")
    apps.mkdir()
    Path(folder, "xdg-settings").write_text(f"#!/bin/sh\ncat {folder}/default\n")
    os.chmod(f"{folder}/xdg-settings", 0o755)
    for name, command, expected in (
            ("org.mozilla.firefox", "flatpak run --file-forwarding org.mozilla.firefox @@u %u @@",
             ["flatpak", "run", "--file-forwarding", "org.mozilla.firefox"]),
            ("google-chrome", "/usr/bin/google-chrome-stable %U", ["/usr/bin/google-chrome-stable"]),
            ("org.gnome.Epiphany", "epiphany %U", None)):
        Path(folder, "default").write_text(name + ".desktop\n")
        (apps / f"{name}.desktop").write_text(f"[Desktop Entry]\nExec={command}\n[Desktop Action x]\nExec=other\n")
        with patch.dict(os.environ, {"PATH": f"{folder}:{os.environ['PATH']}", "XDG_DATA_HOME": folder}):
            assert demo["default_browser"]() == expected, name

    # The channel in the container: links pass, a killed client's leftovers are cleared, a new
    # client takes over, and closing it removes everything.
    Path(folder, "podman").write_text('#!/bin/sh\nshift 3\nexec "$@"\n')
    os.chmod(f"{folder}/podman", 0o755)
    box = f"{folder}/swytchdrive-browser"
    remote = demo["REMOTE"].replace("/tmp/swytchdrive-browser", box)
    env = {**os.environ, "PATH": f"{folder}:{os.environ['PATH']}"}

    def channel():
        c = subprocess.Popen(["sh", "-c", remote], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env)
        assert c.stdout.readline() == b"ready\n"
        return c

    os.mkdir(box)
    os.mkfifo(f"{box}/requests")  # left by a client that was killed
    first = channel()
    second = channel()
    first.wait(timeout=5)
    with open(f"{box}/requests", "w") as out:
        out.write(page + "\n")
    assert second.stdout.readline().decode() == page + "\n"
    second.stdin.close()
    second.wait(timeout=5)
    assert not os.path.exists(box)
print("PASS opener hosts, new-window command, stale handoff cleared and newest client takes over")
