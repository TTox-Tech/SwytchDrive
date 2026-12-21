"""The browser view's own page, with noVNC replaced by a recorder. Needs Playwright and Chromium."""
from pathlib import Path
from shutil import which
from urllib.parse import urlsplit
from playwright.sync_api import sync_playwright

root = Path(__file__).resolve().parents[1] / "packaging/container/webvnc"
RFB = """export default class extends EventTarget {
  constructor(screen) {
    super();
    window.rfb = this;
    window.sent = [];
    // Like noVNC: keys go to the server from a focusable canvas.
    const canvas = Object.assign(document.createElement("canvas"), { tabIndex: 0 });
    canvas.addEventListener("keydown", e => sent.push("typed " + e.code));
    screen.append(canvas);
    this.canvas = canvas;
    setTimeout(() => this.dispatchEvent(new Event("connect")));
  }
  focus() { this.canvas.focus(); }
  clipboardPasteFrom(text) { sent.push("clipboard " + text); }
  sendKey(sym, code, down) { sent.push(`${code} ${down ? "down" : "up"}`); }
}"""


def route(r):
    path = urlsplit(r.request.url).path.lstrip("/") or "index.html"
    if path == "core/rfb.js":
        r.fulfill(body=RFB, content_type="text/javascript")
    elif (root / path).is_file():
        r.fulfill(path=root / path)
    else:
        r.abort()


def until(page, condition):
    """The page's own policy forbids eval, which wait_for_function needs."""
    for _ in range(100):
        if page.evaluate(condition):
            return
        page.wait_for_timeout(20)
    raise AssertionError(condition)


with sync_playwright() as pl:
    browser = pl.chromium.launch(executable_path=which("chromium") or which("google-chrome"))
    context = browser.new_context(permissions=["clipboard-read", "clipboard-write"])
    page = context.new_page()
    page.route("**/*", route)
    page.goto("http://localhost:6080/")

    # Before connecting, Ctrl+V belongs to the password field.
    page.evaluate("navigator.clipboard.writeText('secret12')")
    page.focus("#password")
    page.keyboard.press("Control+V")
    assert page.input_value("#password") == "secret12"
    page.click("text=Connect")
    until(page, "document.activeElement.tagName === 'CANVAS'")

    keys = ["ControlLeft down", "KeyV down", "KeyV up", "ControlLeft up"]
    page.evaluate("navigator.clipboard.writeText('key from this computer')")
    page.keyboard.press("Control+V")
    until(page, "sent.includes('ControlLeft up')")
    sent = [s for s in page.evaluate("sent") if not s.startswith("Meta")]
    assert sent == ["typed ControlLeft", "clipboard key from this computer", *keys], sent

    # Ctrl still held: it must stay down in the app, so the next shortcut works.
    page.evaluate("sent.length = 0")
    page.keyboard.down("Control")
    page.keyboard.press("V")
    until(page, "sent.includes('KeyV up')")
    page.keyboard.up("Control")
    sent = page.evaluate("sent")
    assert "typed KeyV" not in sent and not any(s.startswith("ControlLeft") for s in sent), sent

    # An empty clipboard pastes nothing, and other keys pass through untouched.
    page.evaluate("sent.length = 0; navigator.clipboard.writeText('')")
    page.keyboard.press("Control+V")
    page.keyboard.press("a")
    page.wait_for_timeout(120)
    assert page.evaluate("sent") == ["typed ControlLeft", "typed KeyA"]
    browser.close()
print("PASS browser view pastes this computer's text once, keeps a held Ctrl and leaves other keys alone")
