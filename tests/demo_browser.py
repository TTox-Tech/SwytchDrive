"""Offline checks for the demo browser trust boundary."""
import io
import runpy
from pathlib import Path
from unittest.mock import patch

demo = runpy.run_path(str(Path(__file__).resolve().parents[1] / "scripts/demo_browser.py"))
url = "https://auth.swytchcode.com/?state=a.b-c_d&api=https%3A%2F%2Fapi-v2.swytchcode.com%2Fv3"
assert demo["allowed"](url)
for bad in ("http://auth.swytchcode.com/?state=test", "file:///tmp/a",
            url.replace(".com/", ".com.evil/"), url.replace(".com/", ".com@evil/"),
            url + "#redirect", url + "&extra=1", url.replace("api-v2.", "other."),
            url.replace("a.b-c_d", ""), url.replace("a.b-c_d", "a%0Ab"),
            "https://auth.swytchcode.com/?state=x&state=y", url + "\n"):
    assert not demo["allowed"](bad), bad
opened = []
with patch("time.monotonic", side_effect=[0, 4, 5, 6, 12]):
    demo["relay"](io.BytesIO(("\n".join([url, url, url.replace("a.b", "b.c"),
        url.replace("a.b", "c.d"), url.replace("a.b", "d.e")]) + "\n").encode()), opened.append)
assert opened == [url, url.replace("a.b", "b.c"), url.replace("a.b", "d.e")]
demo["relay"](io.BytesIO(b"x"*4097 + b"\n" + url.encode() + b"\n"), opened.append)
assert len(opened) == 3
print("PASS exact HTTPS origin, API target, state, replay, rate and length limits")
