"""Optional UI regression test. From repo root run python3 tests/desktop_smoke.py with Playwright and Chromium."""
from pathlib import Path
from shutil import which
from urllib.parse import urlsplit
from playwright.sync_api import sync_playwright

root = Path("app/ui").resolve()

def route(request):
    file = (root / urlsplit(request.request.url).path.lstrip("/")).resolve()
    if file.is_relative_to(root) and file.is_file():
        request.fulfill(path=file)
    else:
        request.abort()

with sync_playwright() as pl:
    browser = pl.chromium.launch(executable_path=which("chromium"))
    page = browser.new_page()
    page.set_default_timeout(5000)
    page.route("**/*", route)
    page.add_init_script("""
    window.queue = []; window.events = {};
    window.__TAURI__ = {event:{listen:async(name,fn)=>(window.events[name]??=[]).push(fn)},core:{invoke:async (name,opts)=>{
      if(name==='agent_pick') return ['stale'];
      if(name==='console') { window.ran=opts.input; throw 'Another task is running. synthetic-secret'; }
      if(name==='operator_login') throw 'setup_required synthetic-secret';
      if(name==='setup') { window.workspace=opts.workspaceName; window.attempts++; throw 'synthetic-secret'; }
      if(name==='doctor') return {demo:location.search==='?demo',cli:true,configured:true,token:false,session:'test'};
      if(name==='connect' && window.retry) return 'https://auth.invalid/?state=synthetic-secret';
      if(name==='connect') throw new Error('No usable HTTPS link https://auth.invalid/?state=synthetic-secret');
      if(name==='accounts') return new Promise(resolve=>queue.push(resolve));
      if(name==='job_view' && opts.filter==='unchecked') return {
        id:'review',dest:'b@example.org',matched:1,progress:{done:201,total:201,waiting:0},
        groups:[{name:'Photos',items:201,verified:200,copy:201,transfer:0,failed:0,waiting:0,skipped:0,unhashed:0}],
        rows:[{status:'placed',path:'photo201',size:'10 KB'}]};
      return null;
    }}};
    """)
    page.goto("http://localhost/index.html")
    page.wait_for_function("queue.length===1")
    page.locator('[data-go=accounts]').click()
    page.wait_for_function("queue.length===2")
    page.evaluate("queue[1]({source:{email:'a@example.org',used:0},dest:{email:'b@example.org',used:0}})")
    page.get_by_text("Both connected", exact=True).wait_for()
    page.evaluate("queue[0]({source:null,dest:null})")
    assert page.locator("#main .accounts").count() == 1
    assert page.evaluate("import('/js/state.js').then(m=>m.S.accounts.dest.email)") == "b@example.org"
    page.locator('[data-go=accounts]').click()
    page.wait_for_function("queue.length===3")
    page.evaluate("queue[2]({source:null,dest:null})")
    page.locator('input[type=email]').first.fill('a@example.org')
    page.get_by_text("Connect A in browser", exact=True).click()
    page.get_by_text("Missing sign-in link.", exact=False).wait_for()
    assert "synthetic-secret" not in page.locator("body").inner_text()
    page.locator('input[type=email]').last.fill('b@example.org')
    page.evaluate("window.retry = true")
    page.get_by_text("Connect A in browser", exact=True).click()
    page.get_by_role("button", name="Cancel sign-in").click()
    page.get_by_text("Sign-in cancelled.", exact=True).wait_for()
    assert page.locator('input[type=email]').first.input_value() == 'a@example.org'
    page.reload()
    page.wait_for_function("queue.length===1")
    page.evaluate("queue[0]({source:null,dest:null})")
    page.get_by_text("Email restored.", exact=False).first.wait_for()
    assert page.locator('input[type=email]').first.input_value() == 'a@example.org'
    assert page.locator('input[type=email]').last.input_value() == 'b@example.org'
    assert page.get_by_text("Scan account A", exact=True).is_disabled()
    assert "synthetic-secret" not in page.evaluate("JSON.stringify(sessionStorage)")
    page.get_by_text("Refresh", exact=True).click()
    page.wait_for_function("queue.length===2")
    page.evaluate("queue[1]({source:{email:'verified@example.org',used:0},dest:null})")
    page.get_by_text("verified@example.org", exact=True).wait_for()
    assert "a@example.org" not in page.evaluate("JSON.stringify(sessionStorage)")
    page.evaluate("""async () => {
      const {signInLink} = await import('/js/ui.js');
      Object.defineProperty(navigator, 'clipboard', {configurable:true, value:{writeText: async text => { window.copied = text; }}});
      document.body.append(signInLink('https://auth.invalid/?state=sample'));
    }""")
    assert page.evaluate("window.copied") is None
    page.get_by_role("button", name="Copy sign-in link").click()
    assert page.evaluate("window.copied") == "https://auth.invalid/?state=sample"
    page.evaluate("() => { navigator.clipboard.writeText = async () => { throw Error('denied') }; }")
    page.get_by_role("button", name="Copy sign-in link").click()
    page.get_by_text("Press Ctrl+C", exact=False).wait_for()
    assert page.evaluate("document.activeElement.selectionEnd === document.activeElement.value.length")
    page.locator('[data-go=verify]').click()
    page.get_by_text("Needs a check", exact=True).wait_for()
    page.get_by_text("photo201", exact=True).wait_for()
    print("PASS session startup, overlapping Accounts reads, OAuth redaction, pending file after 200 verified items")
    assert page.get_by_role("heading", name="Hermes").is_visible()
    page.get_by_role("button", name="Collapse", exact=True).click()
    assert not page.locator("#drawer").is_visible()
    page.keyboard.press("Alt+j")
    assert page.locator("#drawer").is_visible()
    page.set_viewport_size({"width":800,"height":600})
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    page.set_viewport_size({"width":1280,"height":800})
    page.locator("#toggle-nav").click()
    assert not page.locator("#nav .navcap").first.is_visible()
    page.locator("#toggle-nav").click()
    assert page.locator("#nav .navcap").first.is_visible()
    page.locator('[data-go=power]').click()
    page.locator("#activity").get_by_text("doctor", exact=True).first.wait_for()
    page.evaluate("events.progress.forEach(fn=>fn({payload:{done:4,total:10,current:'synthetic-secret'}}))")
    page.locator("#activity").get_by_text("4/10", exact=False).wait_for()
    assert "synthetic-secret" not in page.locator("#activity").inner_text()
    page.get_by_label("Console command").fill("swy whoami; id")
    page.get_by_role("button", name="Run", exact=True).click()
    assert page.evaluate("window.ran") is None
    page.get_by_role("button", name="Check access").click()
    page.get_by_label("Console command").press("Enter")
    page.get_by_text("Another task is running", exact=False).wait_for()
    assert page.evaluate("window.ran") == "swy whoami"
    assert "synthetic-secret" not in page.locator("#transcript").inner_text()
    assert "undefined" not in page.locator("#drawer").inner_text()
    page.evaluate("import('/js/state.js').then(m=>{m.S.scan={};m.setAssistant('hermes')})")
    page.get_by_label("Message the assistant").fill("pick photos")
    page.get_by_text("Propose selection", exact=True).click()
    page.get_by_text("Apply to plan", exact=True).wait_for()
    page.evaluate("import('/js/state.js').then(m=>{m.S.scan={}})")
    page.get_by_text("Apply to plan", exact=True).click()
    page.get_by_text("The scan changed", exact=False).wait_for()
    assert page.evaluate("import('/js/state.js').then(m=>!m.S.picked.has('stale'))")
    page.goto("http://localhost/index.html?demo")
    page.get_by_text("Set up this device").wait_for()
    page.evaluate("window.attempts=0")
    page.get_by_text("Check again", exact=True).click()
    assert page.evaluate("attempts") == 0
    page.get_by_text("Workspace operator · Google Drive setup").click()
    page.get_by_text("Start operator authorization").click()
    page.get_by_text("Provider setup required", exact=False).wait_for()
    page.locator("#workspace-name").fill("my-drive")
    page.locator("#sc-key").fill("synthetic-secret")
    page.get_by_text("Save and continue", exact=True).click()
    page.get_by_text("Setup could not finish", exact=False).wait_for()
    assert page.evaluate("workspace") == "my-drive"
    assert page.evaluate("attempts") == 1 and not page.locator("#sc-key").input_value()
    assert "synthetic-secret" not in page.locator("body").inner_text()
    page.get_by_text("Continue without changes").click()
    page.wait_for_function("queue.length===1")
    browser.close()
