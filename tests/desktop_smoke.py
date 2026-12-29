"""UI regression test. From repo root run python3 tests/desktop_smoke.py with Playwright and Chromium."""
import json
import os
import re
from random import Random
from pathlib import Path
from shutil import which
from urllib.parse import urlsplit
from playwright.sync_api import sync_playwright

root = Path("app/ui").resolve()
# docs/ERRORS.md has the app's own catalogue (a Rust test keeps the two the same).
codes = [dict(zip(("code", "title", "fix"), row)) for row in re.findall(r"^\| (E-\d+) \| (.+?) \| (.+?) \|$", Path("docs/ERRORS.md").read_text(), re.M)]
coded = lambda code, raw: f"{raw}\n{code}: {next(c['fix'] for c in codes if c['code'] == code)}"

def route(request):
    file = (root / urlsplit(request.request.url).path.lstrip("/")).resolve()
    if file.is_relative_to(root) and file.is_file():
        request.fulfill(path=file)
    else:
        request.abort()

with sync_playwright() as pl:
    browser = pl.chromium.launch(executable_path=which("chromium") or which("google-chrome"))
    page = browser.new_page()
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.set_default_timeout(5000)
    page.route("**/*", route)
    page.add_init_script(f"window.errorCodes = {json.dumps(codes)}")
    page.add_init_script("""
    window.queue = []; window.events = {};
    window.notes = [];
    window.Notification = class { static permission = 'default';
      static requestPermission() { Notification.permission = 'granted'; return Promise.resolve('granted'); }
      constructor(title, o) { window.notes.push([title, o.body, o.tag]); } };
    window.hermes = {installed:true, signed_in:null, gemini:false, running:false};
    if(!sessionStorage.getItem('fresh-test')) sessionStorage.setItem('fresh-asked','1');
    const mock = {core:{invoke:async (name,opts)=>{
      if(name==='drive_preflight') {
        if(window.checked) throw 'synthetic-secret';
        window.checked=true;
        return {workspace:'fixture',production:true,destination_free:1073741824};
      }
      if(name==='scan') { window.scans=(window.scans||0)+1; return {files:1,size:'1 KB',restricted:0,top:[{id:'F9',name:'Fresh',folder:true,files:1,size:'1 KB'}], calls:12}; }
      if(name==='drive_pairs') return window.book ??= {workspace:'demo',revision:'',pairs:[]};
      if(name==='pair_progress') return {items:window.pairStates ? 23331 : 0, size:window.pairStates ? '41 GB' : '0 B', lines:(window.book?.pairs ?? []).map((p,i)=>[p,i]).filter(([p])=>!p.archived).map(([,i])=>({index:i, state:window.pairStates?.[i]?.[0] ?? 'waiting', items:window.pairStates?.[i]?.[1] ?? null}))};
      if(name==='add_drive_pairs') { window.csv = opts.text; const seen = opts.text.trim().split('\\n').map(l=>l.split(',')); seen.filter(c=>c[1]).forEach(c=>book.pairs.push({name:c[0],source:c[0],dest:c[1],archived:false})); return {added:seen.filter(c=>c[1]).length, already:0, wrong:seen.filter(c=>!c[1]).map((c,i)=>({line:i+3,text:c[0],why:'needs two email addresses'}))}; }
      if(name==='save_drive_pair') {
        if(opts.workspaceName!=='demo' || opts.revision!==book.revision) throw 'stale';
        book.pairs[opts.index ?? book.pairs.length]=opts.pair;
        book.revision += 'x';
        return book;
      }
      if(name==='hermes_sign_in') {window.loginRequested=true; window.hermes.signed_in='app'; return null;}
      if(name==='hermes_status') return {...window.hermes};
      // The app's settings.json, kept in sessionStorage like the chats.
      if(name==='error_codes') return window.errorCodes;
      if(name==='app_settings') return JSON.parse(sessionStorage.getItem('settings') || '{"agent":"none","mode":"agentic","stored":false}');
      if(name==='save_agent_model') { if(window.modelFails) throw window.modelFails; window.modelSaved=opts; if(opts.model) window.hermes.model=opts.model; if(opts.thinking) window.hermes.thinking=opts.thinking; return {}; }
      if(name==='save_shared_drives') { window.sharedDrives = opts.on; return {agent:'none',mode:'manual',shared_drives:opts.on}; }
      if(name==='save_private_names') { const cur = JSON.parse(sessionStorage.getItem('settings') || '{"agent":"none","mode":"agentic"}'); const next = {...cur, private_names: opts.on, stored: true}; sessionStorage.setItem('settings', JSON.stringify(next)); window.privateNames = opts.on; return next; }
      if(name==='save_app_settings') { const cur = JSON.parse(sessionStorage.getItem('settings') || '{"agent":"none","mode":"agentic"}'); const next = {agent: opts.agent ?? cur.agent, mode: opts.mode ?? cur.mode, stored: true}; sessionStorage.setItem('settings', JSON.stringify(next)); window.savedSettings = next; return next; }
      if(name==='readiness') return {agent: window.health ?? 'running', plan: 'none', move_request: false, policy_request: false, question: false, background: [], busy: null};
      if(name==='start_hermes') {window.startedHermes=opts; window.hermes.running=true; return null;}
      if(name==='start_fresh') {window.fresh=opts; return null;}
      if(name==='stop_hermes') {window.stopped=true; return true;}
      if(name==='agent_key_status') return opts.which==='hermes' && !window.forgot;
      if(name==='forget_agent_key') {window.forgot=opts; return null;}
      if(name==='test_agent') {window.tested=opts; return null;}
      if(name==='assistant_cli') return [opts.which==='hermes' || !!window.installed, true];
      if(name==='assistant_install') { window.installed=opts; return null; }
      if(name==='agent_port_open') {
        window.probe=opts;
        if(window.delayProbe) return new Promise(resolve=>window.finishProbe=resolve);
        return opts.which==='hermes';
      }
      window.library ??= {revision:'', active:[], versions:[], changes:[]};
      if(name==='studio_library') return structuredClone(library);
      if(name==='studio_preview') return {before:1,after:0,held:1,sample:[['Legal/file <b>.pdf','Review']],revision:library.revision};
      if(name==='studio_update') {
        window.ruleUpdate=opts;
        if(opts.revision!==library.revision) throw 'stale';
        const named = r => r.name===opts.rule.name;
        if(opts.operation==='activate') library.active=[...library.active.filter(r=>JSON.stringify(r)!==JSON.stringify(opts.replaces)), opts.rule];
        if(opts.operation==='retire') library.active=library.active.filter(r=>!named(r));
        if(opts.operation==='forget') library.versions=library.versions.filter(r=>!named(r));
        else library.versions.unshift(opts.rule);
        library.changes=[{at:'2026-12-20T10:00:00Z',operation:opts.replaces ? 'replace' : opts.operation,rule:opts.rule},...(library.changes??[])];
        library.revision+='x';
        return structuredClone(library);
      }
      if(name==='studio_validate') { if(window.packEdited) throw 'CLI rules differ from this build: synthetic-secret'; return null; }
      if(name==='rules') return [{id:'sd-allow-only-migration-methods',effect:'ALLOW',targets:['drive.*'],text:'x'},{id:'sd-never-delete',effect:'BLOCK',targets:['drive.*'],text:'x'},{id:'sd-mail-never-send',effect:'BLOCK',targets:['gmail.*'],text:'x'}];
      if(name==='studio_suggest') return {name:'Suggested',type:'PDF',folder:'Tax',effect:'Review',action:'Any'};
      if(name==='children') return [{id:'sub',name:'Child',files:1,restricted:0,size:'1 MB'}];
      // Saved chats, like the app's per-account store: kept in sessionStorage so a reload keeps them.
      const db = () => JSON.parse(sessionStorage.getItem('chats') || '{}'), put = d => sessionStorage.setItem('chats', JSON.stringify(d));
      const chatFor = id => { const d = db(); const c = d[id] ?? {id: Math.random().toString(16).slice(2, 18).padEnd(16, '0'), title: 'New chat', updated: '', agent: 'hermes', messages: []}; return [d, c]; };
      const keep = (d, c) => { c.updated = new Date(Date.now() + Object.keys(d).length).toISOString(); d[c.id] = c; put(d); sessionStorage.setItem('chat-last', c.id); };
      if(name==='chat_rename') { const d = db(); d[opts.id].title = opts.title.trim(); put(d); return null; }
      if(name==='chat_list') return Object.values(db()).filter(c=>!opts.query || (c.title+' '+c.messages.map(m=>m.text).join(' ')).toLowerCase().includes(opts.query.toLowerCase())).sort((a,b)=>b.updated.localeCompare(a.updated)).map(c=>({id:c.id,title:c.title,updated:c.updated,agent:c.agent,messages:c.messages.filter(m=>!m.kind).length,work:c.messages.filter(m=>m.kind).length,last_work:(c.messages.filter(m=>m.kind).pop()||{}).text??null}));
      if(name==='chat_open') { const id = opts.id ?? sessionStorage.getItem('chat-last'); if (id) sessionStorage.setItem('chat-last', id); return db()[id] ?? null; }
      if(name==='chat_note') { const [d, c] = chatFor(opts.id); c.messages.push({role:'assistant',text:opts.text,kind:opts.work?'work':null}); keep(d, c); return c.id; }
      if(name==='chat_stop') { window.stoppedChat = true; return null; }
      if(name==='chat_delete') { const d = db(); delete d[opts.id]; put(d); window.deletedChat = opts.id; return null; }
      if(name==='swytchcode_usage') { window.usageReads = (window.usageReads || 0) + 1; return window.usage ?? {month:'2026-12', used:40, limit:null, plan:null, here:40, reached:false}; }
      if(name==='agent_chat') {
        let [d, c] = chatFor(opts.chat);
        if (!c.messages.some(m=>m.role==='user')) c.title = opts.text.slice(0, 60);
        // Like the app: a key-shaped word never reaches the saved chat or the model.
        const sentText = opts.text.replace(/AKIA[A-Z0-9]{16}/g, '[key removed]');
        c.messages.push({role:'user',text:sentText}); keep(d, c);
        window.chatArgs={...opts, history:c.messages.map(m=>[m.role,m.text])};
        window.stoppedChat = false; window.liveChat = c.id;
        const finish = reply => { if (window.stoppedChat) throw 'assistant stopped: you stopped this reply'; [d, c] = chatFor(c.id); if (!['CHECK_DRIVE','PREVIEW_COPY_ALL'].includes(reply)) c.messages.push(...(window.stepRows ?? []), {role:'assistant',text:reply,...(window.trace ? {trace:window.trace, took_ms:34000} : {})}); keep(d, c); return {chat:c.id, reply, trace:window.trace ?? [], took_ms:34000, keys_removed: sentText !== opts.text}; };
        if(window.reply==='FAIL') { c.messages.pop(); keep(d, c); throw window.chatError; }
        if(window.reply==='LIMIT') { c.messages.pop(); keep(d, c); throw 'usage limit: the model provider refused more requests for now'; }
        if(window.reply==='HANG') return new Promise(r=>window.release=r).then(finish);
        return finish(window.reply);
      }
      if(name==='agent_request') return window.request ?? null;
      if(name==='agent_request_decide') { const {seen, ...answer} = opts; if (opts.approve && window.swapTo) { window.request=window.swapTo; window.swapTo=null; } if (opts.approve && JSON.stringify(seen) !== JSON.stringify(window.request)) throw 'The assistant replaced its request. Review the new one.'; window.decided=answer; window.request=null; return opts.approve ? 'plan1' : null; }
      if(name==='start_move') { window.started=opts; return null; }
      if(name==='stop_move') { window.stopped=(window.stopped||0)+1; return null; }
      if(name==='assistant_copy_preview') {window.previews=(window.previews||0)+1;return {copy_preview:{eligible:3,skipped:1,bytes:120,fits:true}};}
      if(name==='agent_pick') return ['stale'];
      if(name==='console') { window.ran=opts.input; throw 'Another task is running. synthetic-secret'; }
      const privateLink = window.retry==='manual' ? 'https://auth.invalid/?state=synthetic-secret' : null;
      if(name==='swytchcode_login') { window.loggedIn=true; return {manual:privateLink}; }
      if(name==='mail_connect') return privateLink;
      if(name==='swytchcode_session') return 'test';
      if(name==='mail_status') return window.mailJob ?? null;
      if(name==='mail_settle') { window.settled = opts; window.mailJob.unsure.shift(); window.mailJob.progress.unsure--; window.mailJob.progress[opts.found==='there' ? 'done' : 'skipped']++; return structuredClone(window.mailJob); }
      if(name==='copy_again') { window.copiedAgain = opts; window.wrong = null; return 2; }
      if(name==='remove_access') { window.accessRemoved = true; return 0; }
      if(name==='mail_accounts') return {source:null,dest:null};
      if(name==='operator_login' && window.operatorReady) return privateLink;
      if(name==='operator_login') throw 'setup_required synthetic-secret';
      if(name==='setup' && window.packDiffers) { window.attempts++; throw 'Policy pack differs. The installed policy pack is from another SwytchDrive version or was edited. No rules replaced.'; }
      if(name==='setup' && window.askWorkspace && !opts.workspaceName) return ['team', 'photos'];
      if(name==='setup' && window.askWorkspace) { window.workspace=opts.workspaceName; window.created=opts.create; window.askWorkspace=false; return null; }
      if(name==='check_workspace') { window.checked=(window.checked??0)+1; if (window.checkFails) throw window.checkFails; return window.otherAccount ? ['team', 'photos'] : null; }
      if(name==='workspaces') return {current: window.workspace ?? 'team', names: ['team', 'photos']};
      if(name==='setup') { window.workspace=opts.workspaceName; window.attempts++; throw 'synthetic-secret'; }
      if(name==='swytchcode_logout') { window.loggedOut=true; window.loggedIn=false; sessionStorage.setItem('signedOut','1'); return null; }
      if(name==='keep_sign_in') { if (window.keepFails) throw 'Could not synthetic-secret'; sessionStorage.setItem('kept', opts.keep); if (opts.keep==='browser') { sessionStorage.removeItem('keySaved'); sessionStorage.removeItem('signedOut'); } else { sessionStorage.setItem('signedOut','1'); window.loggedIn=false; } return null; }
      if(name==='change_workspace') { window.workspace=opts.name; window.created=opts.create; return null; }
      if(name==='export_calls' || name==='export_audit') { window.exported=[name, opts]; return {path:'/data/swytchdrive/exports/calls.csv', count:3}; }
      if(name==='calls') { window.callsAsked=opts; const call = {at:'2026-12-20T10:00:00Z',actor:'app',tool:'drive.files.copy',target:'item-1',decision:'ALLOW',result:'Succeeded',ms:120}; return {total:3, others:window.otherCalls ?? 0, matched:3, rows:[...(window.otherCalls ? [{...call, at:new Date().toISOString(), account:'aaa'}] : []), call]}; }
      if(name==='past_moves') { if (window.pastFails) throw 'synthetic-secret'; return window.past ?? []; }
      if(name==='mail_line') return window.mailLine ?? null;
      if(name==='resume_past') { window.resumedPast = opts.id; return null; }
      if(name==='audit_integrity') return window.chainCut ? {lines:3,before_chain:0,unreadable:0,breaks:[],cut:true,head:'ab'} : window.chainBreaks ? {lines:3,before_chain:0,unreadable:0,breaks:[2],head:'ab'} : {lines:3,before_chain:1,unreadable:0,breaks:[],head:'ab'};
      if(name==='signed_report') return {path:'/data/swytchdrive/exports/report-20261220.json', signer:'0123456789abcdef0123.fedcba'};
      if(name==='export_diagnostics') return {count:12, path:'/data/swytchdrive/exports/diagnostics-20261220.json'};
      if(name==='data_key') return window.dataKey ??= '3f9a0c1d2e4b5a67';
      if(name==='rotate_data_key') { window.dataKey = '8c21de07f4a9b310'; return {retired:'3f9a0c1d2e4b5a67', current:window.dataKey, rewritten:6}; }
      if(name==='updates_offered') return !!window.updates;
      if(name==='update_check') { if (window.updates==='offline') throw 'synthetic-secret'; return window.updates==='new' ? {version:'0.2.0',notes:['Faster scans of large accounts','Paste works on remote screens']} : null; }
      if(name==='update_install') { window.installed=opts; throw 'signature synthetic-secret'; }
      if(name==='update_continues') return sessionStorage.getItem('continues');
      if(name==='settings_info') return {data_dir:'/data/swytchdrive',project:'/data/swytchdrive/swy-project',telegram:false,version:'0.9.0'};
      if(name==='list_endpoints') return window.endpoints ?? [];
      if(name==='forget_endpoint_keys') { window.forgotKeys = opts.name; return null; }
      if(name==='endpoint_test') return {listed:3,more:false,read_ok:true,guards_overwrite:true,keeps_metadata:true,pins_reads:false};
      if(name==='endpoint_destination') { (window.endpoints ?? []).forEach(e => { if(e.name===opts.name) e.approved = opts.approved; }); return []; }
      if(name==='endpoint_remove') { window.endpoints = (window.endpoints ?? []).filter(e => e.name!==opts.name); window.removedEndpoint = opts.name; return null; }
      // B6a: the saved spec. The fake checks nothing; the core's parser is tested in Rust and e2e.
      if(name==='spec_current') return window.specStore ?? null;
      if(name==='spec_save') {
        const sp = opts.spec, scope = sp.scope.include.length ? `${sp.scope.include.length} selected` : 'everything';
        const place = p => p.kind==='google_drive' ? `Google Drive ${p.account}` : `endpoint ${p.name}`;
        const v = {spec: structuredClone(sp), hash: '5eed5eed5eed' + '0'.repeat(52), planned: false, summary: `${sp.name}: ${sp.method} ${scope} from ${place(sp.source)} to ${place(sp.destination)}; conflicts keep both, verify ${sp.verify}, once`};
        if(opts.save) { window.savedSpec = structuredClone(sp); window.specStore = v; }
        return v;
      }
      if(name==='plan_from_spec') { window.planFromSpec = opts; window.specStore.planned = true; if(window.noSpace) return {job:'', groups:[{id:'F1',name:'Photos',items:2,size:'2 KB',method:'Copy',skipped:0,transfer:0,copy:2}], in_scope:2, excluded:0, folders:1, transfer:0, copy:2, unchanged:0, skipped:[], shortcuts:0, others:window.savedSpec.scope.owned_only ? 0 : window.others ?? 0, left_behind:{copies:2,shared:1,shortcuts:0,google:0}, needed:'2 KB', free:'1 KB', margin:'1 GB', fits:false, copy_size:'2 KB', copy_days:0}; return {job:'spec1', groups:[{id:'F1',name:'Photos',items:2,size:'2 KB',method:'Copy',skipped:0,transfer:0,copy:2}], in_scope:2, excluded:0, folders:1, transfer:0, copy:2, skipped:[], shortcuts:0, others:window.savedSpec.scope.owned_only ? 0 : window.others ?? 0, left_behind:{copies:2,shared:1,shortcuts:0,google:0}, needed:'2 KB', free:'15 GB', margin:'1 GB', fits:true, copy_size:'1.6 TB', copy_days:3}; }
      if(name==='objects_plan_from_spec') { window.objectsPlan = opts; return {path:'/data/swytchdrive/objects-plans/5eed5eed5eed.db', source:'aws my-archive', dest:'r2 photos', prefix:'photos/', items:1200, bytes:3.4e9, skipped:2, skips:[['photos/a.jpg','photos/a.jpg is already in the destination with the same size; not copied again']], route:'streamed', source_reads:3.4e9, dest_writes:3.4e9, verify_reads:3.4e9, hash:'ab12cd34ef56'+'0'.repeat(52), command:'swytchdrive objects copy /data/swytchdrive/objects-plans/5eed5eed5eed.db --approve ab12cd34ef56'+'0'.repeat(52), notes:['An object already at the destination is never overwritten: it is listed as skipped.']}; }
      if(name==='share_people') return window.peopleList ?? [{reach:'person',who:'asha@example.org',files:212,from:'edit',to:'edit'},{reach:'group',who:'team@example.org',files:96,from:'view',to:'edit'},{reach:'link',who:'',files:4,from:'view',to:'view'}];
      if(name==='share_again') { window.sharedAgain = true; return [{path:'Photos/one.jpg',who:'team@example.org',why:'invalidSharingRequest'}]; }
      if(name==='filter_count') { window.counted = opts; return {items: opts.filter.types ? 1 : 2, size:'1 KB', of:2}; }
      if(name==='job_view' && window.trialView) return structuredClone(window.trialView);
      if(name==='objects_status') return window.objStatus ?? null;
      if(name==='objects_start') { window.objStarted = opts; return null; }
      if(name==='objects_verify') { window.objVerified = (window.objVerified ?? 0) + 1; return null; }
      if(name==='save_endpoint') { window.savedEndpoint=opts; const f=opts.fields, n=f.name.toUpperCase().replaceAll('-','_');
        const vars = f.kind==='gcs' ? [`SWYTCHDRIVE_${n}_GCS_CREDENTIALS`] : f.kind==='azure' ? [`SWYTCHDRIVE_${n}_AZURE_${f.sas?'SAS_TOKEN':'ACCOUNT_KEY'}`] : [`SWYTCHDRIVE_${n}_ACCESS_KEY_ID`,`SWYTCHDRIVE_${n}_SECRET_ACCESS_KEY`];
        return {saved:{name:f.name,kind:f.provider ?? f.kind,key_vars:f.ambient_credentials ? [] : vars,path:'/data/endpoints/x.toml'},approved:true}; }
      if(name==='agent_ask') return window.askReq ?? null;
      if(name==='save_endpoint_keys') { window.savedKeys = opts; return null; }
      if(name==='agent_ask_clear') { window.askReq=null; window.askCleared=(window.askCleared||0)+1; return null; }
      if(name==='replace_policy_pack') { window.packDiffers=false; window.packEdited=false; window.replaced=true; return 'policies-1.json'; }
      if(name==='doctor') return {demo:location.search==='?demo',cli:true,configured:true,token:!!window.keySaved || !!sessionStorage.getItem('keySaved'),locked:!!sessionStorage.getItem('locked'),session:sessionStorage.getItem('signedOut') && !window.loggedIn ? null : 'test'};
      if(name==='connect' && window.retry==='failed') throw 'Browser launch failed. synthetic-secret';
      if(name==='connect' && window.retry) return privateLink;
      if(name==='connect' && window.connectError) throw window.connectError;
      if(name==='connect') throw new Error('No usable HTTPS link https://auth.invalid/?state=synthetic-secret');
      if(name==='accounts' && sessionStorage.getItem('fresh-test')) return window.fresh ? {source:null,dest:null} : {source:{email:'old@example.org',used:0},dest:{email:'older@example.org',used:0}};
      if(name==='accounts' && window.googleBoth) return structuredClone(window.googleBoth);
      if(name==='accounts' && window.navigationPass) return {source:null,dest:null};
      if(name==='accounts') return new Promise(resolve=>queue.push(resolve));
      if(name==='job_view' && sessionStorage.getItem('job-test')) return JSON.parse(sessionStorage.getItem('job-test'));
      if(name==='ownership_review') return window.accepted ? null : window.ownership ?? null;
      if(name==='accept_ownership') { window.accepted = opts; return 1; }
      if(name==='cleanup_info') return structuredClone(window.cleanup ?? null);
      if(name==='cleanup_enable') { window.cleanup.enabled = opts.on; return null; }
      if(name==='cleanup_keep') { window.cleanup.groups = window.cleanup.groups.filter(g => g.review !== opts.review); window.cleanup.kept++; return 1; }
      if(name==='cleanup_trash') { window.trashed = opts; window.cleanup.groups.shift(); window.cleanup.trashed++; return {trashed:1, kept_back:[['Photos/pic2.jpg','It changed after the copy']], stopped:null}; }
      if(name==='job_view' && window.wrong) return {id:'run3', source:'a@example.org', dest:'b@example.org', resumable:false, matched:opts.filter==='mismatch' ? 2 : 0, rows:opts.filter==='mismatch' ? window.wrong : [],
        progress:{done:3,total:5,failed:0,waiting:0,mismatch:2}, groups:[{name:'Photos',items:5,skipped:0,verified:3,failed:0,waiting:0,mismatch:2,unhashed:0,copy:5,transfer:0}]};
      if(name==='job_view' && window.jobRows && opts.filter!=='unchecked') {
        const rows = window.jobRows.filter(x => opts.filter==='all' || x.status===opts.filter || (opts.filter==='done' && x.status==='placed'));
        return {id:'run2', source:'a@example.org', dest:'b@example.org', resumable:true, matched:rows.length, rows, progress:{done:1,total:4,failed:1,waiting:2}, groups:[{name:'Photos',items:1,skipped:0},{name:'Work',items:2,skipped:0}]}; }
      if(name==='job_view' && opts.filter==='unchecked') return {
        id:'review',dest:'b@example.org',matched:1,progress:{done:201,total:201,waiting:0,no_checksum:2},
        groups:[{name:'Photos',items:201,verified:200,copy:201,transfer:0,failed:0,waiting:0,skipped:0,unhashed:0}],
        rows:[{status:'placed',path:'photo201',size:'10 KB'}]};
      return null;
    }}};
    // The window must use the pinned API module, never a global (withGlobalTauri is off, UX-9).
    // This stands in for what Tauri injects: commands go to the mock, listeners land in window.events.
    const cbs = {}; let next = 1;
    window.__TAURI_INTERNALS__ = {
      transformCallback: (fn) => { const id = next++; cbs[id] = fn; return id; },
      unregisterCallback: (id) => { delete cbs[id]; },
      invoke: async (cmd, args) => {
        if (cmd === 'plugin:event|listen') { (window.events[args.event] ??= []).push(cbs[args.handler]); return args.handler; }
        if (cmd === 'plugin:event|unlisten') return null;
        return mock.core.invoke(cmd, args);
      },
    };
    window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };
    """)
    places = {"rules": "policies", "policy": "policies", "history": "policies", "moves": "activity", "calls": "activity", "files": "activity", "accounts": "accounts", "pairs": "accounts", "settings": "settings"}
    def visit(screen):
        """Open a screen the way a person does: its place in the menu, then its tab or step link."""
        page.locator(f"#nav [data-place={places.get(screen, 'console')}]").click()
        page.locator("#main h1").first.wait_for()
        link = page.locator(f".links [data-go={screen}]")
        if page.evaluate("location.hash") == f"#/{screen}":
            return
        if link.count():
            link.click()
        elif screen not in ("accounts", "settings", "console", "rules", "moves"):  # Agentic: the chat has no step links
            page.evaluate("name => import('/js/app.js').then(a => a.go(name))", screen)
        page.wait_for_function("name => location.hash === `#/${name}`", arg=screen)
    page.goto("http://localhost/index.html")
    page.wait_for_function("queue.length===1")
    # UX-9: the shell's static text and labels come from strings.js.
    page.wait_for_function("document.querySelector('.skip').textContent === 'Skip to workspace'")
    assert page.get_attribute("#nav", "aria-label") == "Workspace"
    assert page.locator("#nav button").all_inner_texts() == ["Console", "Accounts", "Policies", "Activity", "Settings"]
    assert page.evaluate("import('/js/strings.js').then(m => [m.plural('notify.held', 1), m.plural('notify.held', 3), m.t('eta.hours', {h: 2, m: 5})])") == ["1 item held for your approval.", "3 items held for your approval.", "About 2 h 5 min left"]
    print("PASS shell text, labels and plurals come from strings.js")
    # The plan method and the Agentic/Manual view are separate: switching to Manual must not turn copies into transfers.
    assert page.evaluate("import('/js/state.js').then(m=>{const a=[m.S.mode,m.S.view]; m.setMode('manual'); const b=[m.S.mode,m.S.view]; m.setMode('agentic'); return [a,b]})") == [["copy", "agentic"], ["copy", "manual"]]
    visit("accounts")
    page.wait_for_function("queue.length===2")
    page.evaluate("queue[1]({source:{email:'a@example.org',used:0},dest:{email:'b@example.org',used:0}})")
    accounts = page.get_by_role("table", name="Accounts")
    accounts.get_by_role("button", name="b@example.org").wait_for()
    page.evaluate("queue[0]({source:null,dest:null})")
    assert accounts.locator("tbody tr").count() == 2
    assert page.evaluate("import('/js/state.js').then(m=>m.S.accounts.dest.email)") == "b@example.org"
    def press(name, where=page):
        where.get_by_role("button", name=name, exact=True).click()
    popup = page.locator("dialog")
    def shot(name):
        if os.environ.get("SMOKE_SHOTS"):
            page.screenshot(path=os.path.join(os.environ["SMOKE_SHOTS"], f"{name}.png"))
    visit("pairs")
    press("New pair")
    popup.get_by_label("Name").fill("Home")
    assert popup.get_by_label("From", exact=True).input_value() == "a@example.org"
    press("Save", popup)
    press("Home")
    press("Duplicate", popup)
    popup.last.get_by_label("Name").fill("Work")
    popup.last.get_by_label("To", exact=True).fill("A@example.org")
    press("Save", popup.last)
    page.get_by_text("Type two different email addresses.").wait_for()
    popup.last.get_by_label("To", exact=True).fill("c@example.org")
    press("Save", popup.last)
    pair = lambda name: page.locator("tbody tr").filter(has_text=name)
    pair("Work").wait_for()
    popup.wait_for(state="hidden")
    press("Work")
    press("Archive", popup)
    page.locator("summary", has_text="Archived pairs").click()
    press("Restore")
    page.wait_for_function("!document.querySelector('details.stay')")
    press("Work")
    popup.get_by_label("Name").fill("Office")
    press("Save", popup)
    pair("Office").wait_for()
    # Using a pair asks only for the side that is not signed in yet, and never changes an account by itself.
    press("Use", pair("Office"))
    assert popup.get_by_label("Google account email").input_value() == "c@example.org"
    popup.get_by_text("takes the place of b@example.org", exact=False).wait_for()
    press("Cancel", popup)
    assert page.evaluate("import('/js/state.js').then(m=>m.S.accounts.dest.email)") == "b@example.org"
    # F-213: many accounts from a CSV file. Wrong lines are named, each account says where it stands, and the next one starts with its own sign-in.
    press("Add from CSV")
    popup.locator("input[type=file]").set_input_files({"name": "team.csv", "mimeType": "text/csv", "buffer": b"asha@old.example,asha@new.example\nravi@old.example,ravi@new.example\nomar@old.example\n"})
    press("Add pairs", popup)
    popup.get_by_role("cell", name="needs two email addresses", exact=True).wait_for()
    press("Done", popup)
    page.evaluate("window.pairsBefore = book; window.book = {...book, pairs: book.pairs.filter(p => p.source.endsWith('old.example'))}; window.pairStates = [['verified', 14020], ['waiting', null]]")
    visit("pairs")
    page.locator("tbody tr").filter(has_text="asha@old.example").get_by_text("Verified", exact=True).wait_for()
    press("Go on with ravi@old.example")
    assert popup.get_by_label("Google account email").input_value() == "ravi@old.example"
    press("Cancel", popup)
    page.evaluate("window.book = window.pairsBefore; window.pairStates = null")
    print("PASS saved pairs: new, duplicate, two different emails, archive, restore, rename, use")
    # Signing in to Google: the one-time link never shows unless no browser could be opened.
    page.evaluate("window.googleBoth={source:null,dest:null}")
    visit("accounts")
    page.get_by_role("heading", name="No accounts yet").wait_for()
    press("Add account", page.locator("#main"))
    assert popup.get_by_label("Used for").input_value() == "source"
    popup.get_by_label("Account type").select_option("google")
    popup.get_by_label("Google account email").fill("a@example.org")
    press("Add", popup)
    popup.get_by_text("Swytchcode returned no sign-in page.", exact=False).wait_for()
    # F-186: the reason Swytchcode gave, not one message for everything.
    for error, shown in [("Swytchcode refused the saved API key.\nE-112: Forget it", "Swytchcode refused the saved API key."),
                         ("Not signed in to Swytchcode.", "You are not signed in to Swytchcode"),
                         ("No Swytchcode workspace is chosen for this account.", "Your Swytchcode account has no workspace chosen"),
                         ("SwytchDrive is busy: scan (app, 2 min).", "Another task is running.")]:
        page.evaluate("e => window.connectError = e", error)
        press("Add", popup)
        popup.get_by_text(shown, exact=False).wait_for()
        assert ("(E-112)" in popup.inner_text()) == ("E-112" in error)
    # F-234: the workspace can be chosen right there.
    page.evaluate("window.connectError = 'No Swytchcode workspace is chosen for this account.'")
    press("Add", popup)
    popup.get_by_role("radio", name="photos").check()
    page.evaluate("window.connectError = null; window.retry = 'failed'")
    press("Use this workspace", popup)
    page.wait_for_function("window.workspace === 'photos'")
    # The sign-in goes on by itself.
    popup.get_by_text("Your browser did not open.", exact=False).wait_for()
    assert "synthetic-secret" not in page.locator("body").inner_text()
    page.evaluate("window.retry = true")
    press("Add", popup)
    popup.get_by_text("Finish the Google sign-in for a@example.org in your browser.").wait_for()
    assert not page.get_by_label("Sign-in link").count()
    press("Cancel", popup)
    page.evaluate("window.retry = 'manual'")
    press("Add account", page.locator("#main"))
    popup.get_by_label("Account type").select_option("google")
    popup.get_by_label("Google account email").fill("a@example.org")
    press("Add", popup)
    page.get_by_label("Sign-in link").wait_for()
    assert page.get_by_label("Sign-in link").input_value().endswith("synthetic-secret")
    assert "synthetic-secret" not in page.evaluate("JSON.stringify({...sessionStorage, ...localStorage})")
    press("Cancel", popup)
    page.get_by_label("Sign-in link").wait_for(state="detached")
    page.reload()
    page.wait_for_function("queue.length===1")
    page.evaluate("queue[0]({source:{email:'verified@example.org',used:'3 KB',limit:'15 GB',free:'14 GB'},dest:null})")
    page.get_by_role("button", name="verified@example.org").wait_for()
    page.evaluate("window.googleBoth={source:{email:'verified@example.org',used:'3 KB',limit:'15 GB',free:'14 GB'},dest:null}")
    press("verified@example.org")
    page.get_by_text("3 KB of 15 GB used", exact=True).wait_for()
    press("Disconnect")
    page.get_by_role("heading", name="Disconnect verified@example.org?").wait_for()
    press("Cancel", popup)
    press("Accounts /")
    page.get_by_role("table", name="Accounts").wait_for()
    page.evaluate("window.googleBoth=null; window.retry=undefined")
    page.evaluate("""async () => {
      const {signInLink} = await import('/js/ui.js');
      Object.defineProperty(navigator, 'clipboard', {configurable:true, value:{writeText: async text => { window.copied = text; }}});
      document.body.append(signInLink('https://auth.invalid/?state=sample'));
    }""")
    assert page.evaluate("window.copied") is None
    page.get_by_role("button", name="Copy link").click()
    assert page.evaluate("window.copied") == "https://auth.invalid/?state=sample"
    page.evaluate("() => { navigator.clipboard.writeText = async () => { throw Error('denied') }; }")
    page.get_by_role("button", name="Copy link").click()
    page.get_by_text("Press Ctrl+C", exact=False).wait_for()
    assert page.evaluate("document.activeElement.selectionEnd === document.activeElement.value.length")
    visit("verify")
    page.get_by_text("1 of 201 items needs another look", exact=True).wait_for()
    page.get_by_text("photo201", exact=True).wait_for()
    # F-106: Google's own formats have no checksum; Verify says what it checked for them.
    page.get_by_text("For those 2 files SwytchDrive checked the type and the owner", exact=False).wait_for()
    print("PASS session startup, overlapping Accounts reads, OAuth redaction, pending file after 200 verified items")
    # No assistant: no chat anywhere, not even the toggle. Console is the move page and there is no Agentic/Manual switch.
    page.keyboard.press("Alt+1")
    page.wait_for_function("location.hash === '#/verify'")  # the step it was left at
    page.locator("#steps").wait_for()
    assert not page.locator("#view-switch").count() and not page.get_by_label("Message the agent").count()
    page.evaluate("import('/js/state.js').then(m=>m.setAssistant('hermes'))")
    visit("console")
    page.get_by_label("Message the agent").wait_for()
    assert page.locator("#view-switch").is_visible() and not page.locator("#steps").count()
    page.set_viewport_size({"width":800,"height":600})
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    page.set_viewport_size({"width":1280,"height":800})
    tab = "name => import('/js/app.js').then(m => m.go('settings', {tab: name}))"
    page.evaluate(tab, "device")
    press("View", page.locator(".line", has_text="Diagnostics"))
    page.locator("#activity").get_by_text("doctor", exact=True).first.wait_for()
    page.evaluate("events.progress.forEach(fn=>fn({payload:{done:4,total:10,current:'synthetic-secret'}}))")
    page.locator("#activity").get_by_text("4/10", exact=False).wait_for()
    assert "synthetic-secret" not in page.locator("#activity").inner_text()
    # Advanced runs a fixed list of read-only commands. There is no box to type one.
    page.evaluate(tab, "advanced")
    assert not page.locator("#main input").count()
    press("Run", page.locator("tr", has_text="swy whoami"))
    page.get_by_text("Another task is running", exact=False).wait_for()
    assert page.evaluate("window.ran") == "swy whoami"
    assert "synthetic-secret" not in page.locator("#command-output").inner_text()
    visit("console")
    assert "undefined" not in page.locator("#main").inner_text()
    page.evaluate("import('/js/state.js').then(m=>{m.S.scan={};m.setAssistant('hermes')})")
    page.evaluate("window.reply='PREVIEW_COPY_ALL'")
    page.get_by_label("Message the agent").fill("preview all copies")
    page.get_by_label("Message the agent").press("Enter")
    page.get_by_role("button", name="Cancel", exact=True).click()
    page.get_by_text("Nothing was scanned.", exact=False).wait_for()
    assert page.evaluate("window.previews") is None
    page.get_by_label("Message the agent").fill("preview all copies")
    page.get_by_label("Message the agent").press("Enter")
    page.get_by_role("button", name="Scan everything", exact=True).click()
    page.locator(".thread").get_by_text("3 files can be copied", exact=False).wait_for()
    assert page.evaluate("window.previews") == 1
    page.evaluate("window.reply='START_MOVE'")
    page.get_by_label("Message the agent").fill("show status")
    page.get_by_label("Message the agent").press("Enter")
    page.get_by_text("START_MOVE", exact=False).wait_for()
    assert page.evaluate("window.previews") == 1
    page.get_by_label("Message the agent").fill("pick photos")
    page.get_by_text("Suggest a selection", exact=True).click()
    page.get_by_text("Use these files", exact=True).wait_for()
    page.evaluate("import('/js/state.js').then(m=>{m.S.scan={}})")
    page.get_by_text("Use these files", exact=True).click()
    page.get_by_text("Your files or selection changed", exact=False).wait_for()
    assert page.evaluate("import('/js/state.js').then(m=>!m.S.picked.has('stale'))")
    page.evaluate("import('/js/state.js').then(m=>m.setMode('agentic'))")
    ask_request = "window.request={job_id:'plan1',fingerprint:'abc123',summary:'Copy 2 files (Photos) from a@example.org to b@example.org.',at:'now'}; window.reply='I asked SwytchDrive to move them.'"
    page.evaluate(ask_request)
    page.get_by_label("Message the agent").fill("move photos")
    page.get_by_label("Message the agent").press("Enter")
    page.get_by_text("I asked SwytchDrive to move them.", exact=True).wait_for()
    # A request names its plan's accounts: with either one signed out the card stays hidden.
    page.evaluate("import('/js/state.js').then(m=>{window.chatAccounts={...m.S.accounts}; m.S.accounts.source=null; m.S.accounts.dest=null})")
    page.wait_for_timeout(1500)
    assert page.locator("#main [aria-label='Move request']").get_by_text("abc123", exact=True).count() == 0
    page.evaluate("import('/js/state.js').then(m=>{m.S.accounts.source={email:'a@example.org',used:0}; m.S.accounts.dest={email:'b@example.org',used:0}})")
    page.get_by_label("Message the agent").fill("move photos")
    page.get_by_label("Message the agent").press("Enter")
    page.locator("#main [aria-label='Move request']").get_by_text("abc123", exact=True).wait_for()
    assert page.evaluate("window.chatArgs.agentic") is True
    assert page.evaluate("window.started") is None
    page.get_by_role("button", name="Deny", exact=True).click()
    page.locator(".thread").get_by_text("You denied this move. Nothing was copied.", exact=True).wait_for()
    assert page.evaluate("window.decided") == {"approve": False, "confirmedLarge": False} and page.evaluate("window.started") is None
    page.evaluate(ask_request)
    page.get_by_label("Message the agent").fill("move photos again")
    page.get_by_label("Message the agent").press("Enter")
    # F-180: the agent swaps the request as the person presses Approve. Nothing starts and the new
    # request is on screen.
    page.evaluate("window.swapTo={...window.request, fingerprint:'swapped1'}")
    page.get_by_role("button", name="Approve and start", exact=True).click()
    page.get_by_text("The agent replaced this request before you answered, so nothing was done. Review the new one.", exact=True).wait_for()
    page.locator("#main [aria-label='Move request']").get_by_text("swapped1", exact=True).wait_for()
    assert page.evaluate("window.started") is None
    page.get_by_role("button", name="Approve and start", exact=True).click()
    page.wait_for_function("window.started")
    assert page.evaluate("window.decided") == {"approve": True, "confirmedLarge": False} and page.evaluate("window.started") == {"plan": "plan1"}
    # The move runs inside the chat: its card follows the progress and pauses it.
    move = page.get_by_role("region", name="Move progress")
    page.evaluate("events.progress.forEach(fn=>fn({payload:{done:4,total:10,failed:0,waiting:1,current:''}}))")
    move.get_by_text("40% copied", exact=True).wait_for()
    move.get_by_text("1 item is waiting for you. The rest keeps going.", exact=True).wait_for()
    assert move.get_by_role("button", name="Pause", exact=True).is_visible()
    assert page.evaluate("location.hash") == "#/console"
    # F-245: the fix of a timeout has the words "usage limit"; the chat must not read them as one.
    page.evaluate("e => { window.chatError = e; window.reply = 'FAIL'; }", coded("E-402", "assistant timed out: no reply in time"))
    page.get_by_label("Message the agent").fill("status?")
    page.get_by_label("Message the agent").press("Enter")
    page.get_by_text("did not reply in time. It may still be working, so look at the plan before you ask again. (E-402)", exact=False).wait_for()
    assert not page.get_by_text("Your model has reached its limit").count()
    page.evaluate("window.reply='LIMIT'")
    page.get_by_label("Message the agent").fill("status?")
    page.get_by_label("Message the agent").press("Enter")
    page.get_by_text("Your model has reached its limit", exact=True).wait_for()
    page.get_by_text("hermes fallback add", exact=True).wait_for()
    print("PASS agentic request needs the person's Approve, Deny moves nothing, usage limit hint")
    visit("move")
    page.keyboard.press("Alt+1")
    page.get_by_text("Your model has reached its limit", exact=True).wait_for()
    page.evaluate("window.request={job_id:'plan2',fingerprint:'def456',summary:'Copy 3 files (Tax) from a@example.org to b@example.org.',at:'now'}; window.reply='Asked.'; window.started=null")
    page.get_by_label("Message the agent").fill("move tax")
    page.get_by_label("Message the agent").press("Enter")
    page.locator("#main [aria-label='Move request']").get_by_text("def456", exact=True).wait_for()
    assert page.evaluate("window.started") is None
    page.get_by_role("button", name="Deny", exact=True).click()
    page.locator(".thread").get_by_text("You denied this move. Nothing was copied.", exact=True).last.wait_for()
    sent = page.evaluate("window.chatArgs.history.length")
    # The command palette is gone: Ctrl K opens nothing and the top bar has no jump button.
    page.keyboard.press("Control+k")
    assert not page.locator("dialog[open]").count()
    assert page.evaluate("window.chatArgs.history.length") == sent and page.evaluate("window.started") is None
    print("PASS the chat is kept when you leave Console, inline Deny moves nothing, no command palette")
    # SE-6: a large request shows what changed and asks once more before it starts.
    page.evaluate("import('/js/state.js').then(m=>{window.wasRunning=m.S.running; m.S.running=false})")
    page.evaluate("window.request={job_id:'plan3',fingerprint:'fed789',summary:'Copy 12000 items from a@example.org to b@example.org.',at:'now',items_left:12000,bytes_left:14200000000,large:true,changes:{previous:'abc123',added:11000,added_bytes:14000000000,removed:2,removed_bytes:3000000}}; window.reply='Asked.'")
    page.get_by_label("Message the agent").fill("move everything")
    page.get_by_label("Message the agent").press("Enter")
    card = page.locator("#main [aria-label='Move request']")
    card.get_by_text("Since the plan you last started: 11,000 items added (14.0 GB), 2 items removed (3.0 MB).", exact=True).wait_for()
    card.get_by_text("12,000 items, 14.2 GB", exact=True).wait_for()
    # F-139: a long chat scrolls inside the thread, so the newest card sits above the message box.
    page.wait_for_function("""(()=>{const t=document.querySelector('.thread[role=log]'), c=document.querySelector("[aria-label='Move request']"); return t.scrollHeight > t.clientHeight && c.getBoundingClientRect().bottom <= t.getBoundingClientRect().bottom + 1 && t.getBoundingClientRect().bottom <= innerHeight})()""")
    # F-140: an empty slot in the status panel never shows as the word "null".
    around = page.locator(".chat").inner_text()
    assert "null" not in around, around
    card.get_by_role("button", name="Approve and start").click()
    page.get_by_role("heading", name="Start a large move?").wait_for()
    page.get_by_role("button", name="Cancel", exact=True).click()
    assert page.evaluate("window.decided?.confirmedLarge") is not True
    card.get_by_role("button", name="Approve and start").click()
    page.get_by_role("button", name="Start with 12,000 items").click()
    page.wait_for_function("window.decided && window.decided.confirmedLarge === true")
    page.evaluate("import('/js/state.js').then(m=>{m.S.running=window.wasRunning})")
    print("PASS large agent move shows the plan diff and needs a second confirmation")
    page.evaluate("import('/js/state.js').then(m=>{m.S.accounts.source=window.chatAccounts.source; m.S.accounts.dest=window.chatAccounts.dest})")
    # F-89: a slow reply never locks the window. The person can leave, come back and stop waiting.
    page.keyboard.press("Alt+1")
    page.evaluate("window.reply='HANG'")
    box = page.get_by_label("Message the agent")
    box.fill("slow question")
    box.press("Enter")
    page.get_by_role("button", name="Stop", exact=True).wait_for()
    assert box.is_disabled()
    # F-96: the steps, thinking and text stream in while the reply is pending.
    live = "(p) => window.events['chat-live'].forEach(f => f({payload: {chat: window.liveChat, ...p}}))"
    page.evaluate(f"({live})({{kind:'thinking', text:'**Looking at the source**\\n\\nFirst I need '}})")
    page.evaluate(f"({live})({{kind:'thinking', text:'the <i>top</i> folders.'}})")
    # F-188: thinking is open while the agent works, in order with its steps, as text only.
    page.locator(".live .trace strong", has_text="Looking at the source").wait_for()
    page.locator(".live .trace").get_by_text("First I need the <i>top</i> folders.", exact=True).wait_for()
    step = "id:'c1', kind:'tool', tool:'mcp_swytchdrive_scan_source', text:'Scan the source'"
    page.evaluate(f"({live})({{{step}, status:'running', ms:0}})")
    page.locator(".live .trace [data-status=running]", has_text="Scan the source").wait_for()
    page.wait_for_function("document.querySelector('#main [role=status]').textContent.startsWith('Scan the source…')")  # the status line names the running step
    page.evaluate(f"({live})({{{step}, status:'completed', outcome:'1,204 files, 3.2 GB', ms:2100}})")
    page.evaluate(f"({live})({{kind:'thinking', text:'There are two top folders.'}})")
    page.evaluate(f"({live})({{kind:'text', text:'Partial <b>answer</b>'}})")
    page.get_by_text("Partial <b>answer</b>").wait_for()  # shown as text, never as HTML
    page.locator(".live .trace [data-status=completed]").get_by_text("1,204 files, 3.2 GB").wait_for()
    assert page.locator(".live .trace li").evaluate_all("l => l.map(x => x.className)") == ["thinking", "tool", "thinking"]
    visit("verify")
    page.get_by_text("1 of 201 items needs another look", exact=True).wait_for()
    page.keyboard.press("Alt+1")
    page.get_by_role("button", name="Stop", exact=True).click()
    page.wait_for_function("window.stoppedChat")
    page.wait_for_function("!document.querySelector('#main textarea').disabled")
    page.evaluate("window.release('LATE REPLY'); window.reply='Asked.'")
    page.wait_for_timeout(300)
    assert page.get_by_text("LATE REPLY").count() == 0
    # What it did before Stop stays with the reply, folded.
    page.locator(".msg .trace summary").last.click()
    page.locator(".msg .trace").last.get_by_text("There are two top folders.").wait_for()
    # A finished reply keeps its trace, also after a reload, and its steps are not listed twice.
    page.evaluate("""window.trace=[{kind:'thinking',text:'The copy needs 3 GB.'},{kind:'tool',text:'Build the plan',tool:'draft_copy_plan',status:'completed',outcome:'1,204 files, 3.2 GB',ms:2000},
      {kind:'tool',text:'Ask you to approve the move',tool:'request_move',status:'failed',outcome:'The plan changed.',ms:10}];
      window.stepRows=[{role:'assistant',text:'Build the plan',kind:'work',tool:'draft_copy_plan'}]; window.reply='The plan is ready.'""")
    box.fill("plan it"); box.press("Enter")
    for again in (False, True):
        if again:
            page.reload()
        page.get_by_text("The plan is ready.", exact=True).wait_for()
        fold = page.locator(".msg .trace").last
        assert fold.get_attribute("open") is None and page.locator(".thread .work", has_text="Build the plan").count() == 0
        fold.get_by_text("Thought for 34 s, 2 steps", exact=True).click()
        fold.get_by_text("The copy needs 3 GB.").wait_for()
        fold.locator("[data-status=failed]").get_by_text("The plan changed.").wait_for()
    # Reading further up is not interrupted by new text.
    page.evaluate("window.reply='HANG'")
    box = page.get_by_label("Message the agent")
    box.fill("one more"); box.press("Enter")
    page.get_by_role("button", name="Stop", exact=True).wait_for()
    page.evaluate(f"({live})({{kind:'text', text:'line\\n'.repeat(80)}})")
    page.wait_for_function("(t => t.scrollTop > 200 && t.scrollHeight - t.scrollTop - t.clientHeight < 2)(document.querySelector('.thread'))")
    page.evaluate("document.querySelector('.thread').scrollTop = 40")
    page.evaluate(f"({live})({{kind:'text', text:'line\\n'.repeat(20)}})")
    page.wait_for_timeout(200)
    assert page.evaluate("document.querySelector('.thread').scrollTop") == 40
    page.get_by_role("button", name="Stop", exact=True).click()
    # F-189: the usage indicator is in one place, says the number in words, and warns near the limit.
    assert page.locator(".usage").count() == 1
    # Only a circle: its numbers are in the name, the tooltip and the card.
    meter = page.locator(".composer .usage > button")
    meter.locator("svg").wait_for()
    assert meter.inner_text() == "" and meter.get_attribute("title") == "Swytchcode calls: 40 calls"
    page.evaluate("window.usage={month:'2026-12', used:850, limit:1000, plan:'Free', here:40, reached:false, used_for:[['copy',30],['look',10]]}; events['agent-files'].forEach(f => f({}))")
    page.wait_for_function("document.querySelector('.composer .usage > button').title === 'Swytchcode calls: 85%'")
    assert meter.get_attribute("aria-label") == "Swytchcode 85%, 850 of 1,000 calls this month. Show details"
    meter.click()
    pop = page.locator(".usagepop")
    pop.get_by_text("Free plan. 40 from this computer. Starts again on 1 January.", exact=True).wait_for()
    pop.get_by_text("Close to the limit.", exact=False).wait_for()
    assert pop.locator("dl > div").all_inner_texts() == ["Copying and sharing\n30", "Scanning and checking\n10"]
    inside = pop.bounding_box()
    assert inside["x"] >= 0 and inside["y"] >= 0 and inside["y"] + inside["height"] <= meter.bounding_box()["y"], inside
    page.keyboard.press("Escape")
    pop.wait_for(state="hidden")
    meter.click()
    pop.get_by_role("button", name="Every call").click()
    page.wait_for_function("location.hash === '#/calls'")
    assert page.locator(".usage").count() == 1
    page.wait_for_timeout(1000)
    reads = page.evaluate("window.usageReads")
    page.evaluate("for (let i = 0; i < 500; i++) events['agent-files'].forEach(f => f({}))")
    page.wait_for_timeout(500)
    assert page.evaluate("window.usageReads") - reads <= 1, "a fast move must not read the count for every file"
    page.keyboard.press("Alt+1")
    print("PASS the trace stays with its reply, scrolling up is left alone, one Swytchcode usage indicator per screen")
    print("PASS slow reply: other screens work, steps, thinking and text stream in, Stop ends the reply and frees the box")
    page.evaluate("localStorage.removeItem('assistant-mode'); localStorage.removeItem('assistant'); sessionStorage.removeItem('settings')")
    # F-78: a browser session is enough in the demo container too; Setup no longer reopens every launch.
    page.goto("http://localhost/index.html?demo")
    page.wait_for_function("queue.length===1")
    assert not page.locator(".setup").count()
    page.evaluate("import('/js/app.js').then(m=>m.go('setup'))")
    # Signed in already: one question is left. No device, workspace, operator or Start/Stop noise.
    page.get_by_role("heading", name="How do you want to work?").wait_for()
    for gone in ["Start operator authorization", "Device details", "Workspace operator", "Check local port", "Advanced", "Install Hermes"]:
        assert not any(l.is_visible() for l in page.get_by_text(gone, exact=True).all()), gone
    assert page.get_by_role("radio", name="With an agent", exact=False).is_checked()  # default: the chat
    page.get_by_role("combobox", name="Agent").wait_for()
    page.wait_for_function("document.querySelector('.setup option').textContent === 'Hermes, found here'")
    page.get_by_text("What the agent sees").click()
    assert "never reach it" in page.locator("#agent-sees").inner_text()
    assert page.get_by_role("switch", name="Hide names from the agent").is_visible()
    assert page.evaluate("localStorage.getItem('assistant-mode')") is None
    # Manual opens the steps and is saved in the app's settings, not only the window.
    page.get_by_role("radio", name="Manual", exact=False).check()
    assert not page.locator("#agent-sees").is_visible(), "no disclosure without an agent"
    page.get_by_role("button", name="Open SwytchDrive").click()
    page.wait_for_function("location.hash==='#/connect'")
    assert page.evaluate("localStorage.getItem('assistant-mode')") == "manual"
    assert page.evaluate("window.savedSettings.mode") == "manual"
    assert not page.evaluate("window.startedHermes"), "Manual needs no agent"
    # Hermes without a model: one more step, its ChatGPT sign-in.
    open_setup = "import('/js/app.js').then(m=>m.go('setup'))"
    page.evaluate(open_setup)
    page.get_by_role("radio", name="With an agent", exact=False).check()
    page.get_by_role("button", name="Open SwytchDrive").click()
    page.get_by_role("heading", name="Connect Hermes").wait_for()
    page.get_by_role("button", name="Sign in with ChatGPT").click()
    page.get_by_text("From your ChatGPT plan", exact=True).wait_for()
    page.wait_for_function("!document.querySelector('#main').textContent.includes('Finish the sign-in')")
    assert page.evaluate("window.loginRequested")
    assert not page.get_by_role("button", name="Sign in with ChatGPT").is_visible()
    assert not page.get_by_text("Advanced", exact=True).is_visible()
    # OpenClaw: its gateway key is the setup.
    page.get_by_role("button", name="Back", exact=True).click()
    page.get_by_role("combobox", name="Agent").select_option("openclaw")
    page.get_by_role("button", name="Open SwytchDrive").click()
    page.get_by_role("heading", name="Connect OpenClaw").wait_for()
    page.get_by_role("button", name="Install OpenClaw").click()
    assert page.evaluate("window.installed") == {"which":"openclaw"}
    page.get_by_text("OpenClaw found", exact=True).wait_for()
    assert page.get_by_label("Connection key").is_visible()
    # "Not you?": sign out here, then sign in with the right account.
    page.get_by_role("button", name="Back", exact=True).click()
    page.get_by_role("button", name="Not you?").click()
    page.get_by_role("button", name="Sign out", exact=True).click()
    page.wait_for_function("window.loggedOut")
    page.evaluate("sessionStorage.setItem('signedOut','1'); window.loggedIn=false")
    page.goto("http://localhost/index.html?demo")
    page.get_by_role("heading", name="Sign in to Swytchcode").wait_for()
    # An API key: never echoed, a failure comes back to the same step.
    page.get_by_role("button", name="Use an API key").click()
    page.locator("#sc-key").fill("synthetic-secret")
    page.evaluate("window.attempts=0")
    page.get_by_role("button", name="Continue", exact=True).click()
    page.get_by_text("Setup could not finish", exact=False).wait_for()
    assert page.evaluate("attempts") == 1 and not page.locator("#sc-key").input_value()
    assert "synthetic-secret" not in page.locator("body").inner_text()
    # A policy from another version: never overwritten silently; one explicit button backs it up.
    page.evaluate("window.packDiffers=true; window.attempts=0")
    page.locator("#sc-key").fill("synthetic-secret")
    page.get_by_role("button", name="Continue", exact=True).click()
    page.get_by_role("heading", name="Your policy is from another version").wait_for()
    assert not page.evaluate("window.replaced")
    page.get_by_role("button", name="Back it up and use this version's").click()
    page.wait_for_function("window.attempts===2")
    assert page.evaluate("window.replaced")
    page.get_by_text("Setup could not finish", exact=False).wait_for()
    # F-234: the account of this key has workspaces already, so the person picks one.
    page.evaluate("window.packDiffers=false; window.askWorkspace=true")
    page.locator("#sc-key").fill("synthetic-secret")
    page.get_by_role("button", name="Continue", exact=True).click()
    page.get_by_role("heading", name="Choose a workspace").wait_for()
    assert page.get_by_role("radio", name="New workspace for SwytchDrive").is_checked()
    assert page.get_by_label("Name of the new workspace").input_value() == "swytchdrive"
    page.get_by_role("radio", name="team").check()
    page.get_by_role("button", name="Continue", exact=True).click()
    page.wait_for_function("window.askWorkspace === false")
    assert page.evaluate("[workspace, created]") == ["team", False]
    page.goto("http://localhost/index.html?demo")
    page.get_by_role("button", name="Use an API key").click()
    # Browser sign-in: a waiting step, a link only when no browser could be opened, then the next step.
    page.get_by_role("button", name="Back", exact=True).click()
    page.get_by_role("button", name="Sign in with browser").click()
    page.get_by_role("heading", name="Finish signing in").wait_for()
    assert not page.get_by_label("Sign-in link").count() and page.get_by_role("button", name="Open the page again").is_visible()
    page.get_by_role("button", name="Cancel", exact=True).click()
    page.evaluate("window.retry='manual'")
    page.get_by_role("button", name="Sign in with browser").click()
    page.get_by_label("Sign-in link").wait_for()
    page.evaluate("window.retry=null; window.hermes.signed_in='hermes'")
    page.get_by_role("heading", name="How do you want to work?").wait_for()
    page.get_by_role("radio", name="With an agent", exact=False).check()
    page.get_by_role("combobox", name="Agent").select_option("hermes")
    page.get_by_role("button", name="Open SwytchDrive").click()
    page.wait_for_function("window.startedHermes")
    assert page.evaluate("window.startedHermes") == {"agentic": True}
    page.get_by_label("Message the agent").wait_for()
    # F-187: a key and a browser sign-in together: the app asks, and one of them goes.
    for button, kept in [("Use the browser sign-in", "browser"), ("Use the API key", "key")]:
        page.evaluate("sessionStorage.setItem('keySaved','1'); sessionStorage.removeItem('signedOut')")
        page.goto("http://localhost/index.html?demo")
        page.reload()
        page.get_by_role("heading", name="Which sign-in should SwytchDrive use?").wait_for()
        page.get_by_text("Swytchcode does not say whose key it is.", exact=False).wait_for()
        page.evaluate("window.keepFails=true")
        page.get_by_role("button", name=button).click()
        page.get_by_text("Could not change the sign-in.", exact=False).wait_for()
        assert "synthetic-secret" not in page.locator("body").inner_text()
        page.evaluate("window.keepFails=false")
        page.get_by_role("button", name=button).click()
        page.locator("#app:not(.gate)").or_(page.get_by_role("heading", name="Welcome back")).first.wait_for()
        assert page.evaluate("sessionStorage.getItem('kept')") == kept
    # From Settings with only a key: the browser sign-in takes the key's place.
    page.evaluate("sessionStorage.removeItem('kept')")
    page.evaluate("import('/js/app.js').then(m => m.go('settings'))")
    page.get_by_role("button", name="Sign in with browser").click()
    page.locator("#app:not(.gate)").or_(page.get_by_role("heading", name="Welcome back")).first.wait_for()
    assert page.evaluate("sessionStorage.getItem('kept')") == "browser"
    page.evaluate("sessionStorage.removeItem('keySaved'); sessionStorage.removeItem('kept'); sessionStorage.removeItem('signedOut')")
    page.goto("http://localhost/index.html?demo")
    page.reload()
    page.get_by_label("Message the agent").wait_for()
    print("PASS one Swytchcode sign-in: asks when there are two, a failure keeps both, Settings can switch to the browser")
    print("PASS first run: sign-in, waiting and API key steps, Not you?, existing Hermes sign-in reused, Agentic opens the chat")
    # The agent asks for missing setup with a small form docked right above the message box.
    page.evaluate("""window.askReq={question:'How should this move run?',at:'t1',fields:[
      {id:'mode',label:'Method',kind:'choice',options:['Copy','Transfer ownership']},
      {id:'when',label:'Start',kind:'choice',options:['Now','Tonight','This weekend','Pick a date','Ask me later']},
      {id:'what',label:'Include',kind:'multi',options:['Docs','Photos']},
      {id:'keep',label:'Keep originals in A',kind:'toggle',options:[]}]}; window.reply='Noted.'""")
    page.get_by_label("Message the agent").fill("set me up")
    page.get_by_label("Message the agent").press("Enter")
    form = page.locator("#main form.askform")
    form.wait_for()
    assert page.evaluate("document.querySelector('#main form.askform').parentElement.nextElementSibling.className") == "composer"
    assert form.locator("input[type=radio]").count() == 2 and form.locator("select").count() == 1
    assert form.locator("input[type=checkbox]").count() == 3
    # Nothing is picked for the person.
    assert form.locator("input[type=radio]:checked").count() == 0
    form.get_by_role("button", name="Send answer").click()
    page.get_by_text("Method: choose one.").wait_for()
    form.get_by_text("Copy", exact=True).click()
    form.locator("select").select_option("Tonight")
    form.get_by_text("Photos", exact=True).click()
    form.get_by_role("switch").check()
    form.get_by_role("button", name="Send answer").click()
    page.wait_for_function("window.askCleared===1")
    page.wait_for_function("window.chatArgs.history.some(m=>m[1].includes('Method: Copy'))")
    last = page.evaluate("window.chatArgs.history.find(m=>m[1].includes('Method: Copy'))[1]")
    assert "Start: Tonight" in last and "Include: Photos" in last and "Keep originals in A: Yes" in last, last
    assert not form.count()
    # Account B, nothing set up yet: pick the type, then that provider's standard settings.
    page.evaluate("import('/js/state.js').then(m=>{window.keptAccounts={...m.S.accounts}; m.S.accounts.source=null; m.S.accounts.dest=null})")
    page.evaluate("window.endpoints=[]; window.askReq={question:'Where should the files go?',at:'t2',fields:[{id:'b',label:'Account B',kind:'dest_account',options:[]}]}; window.reply='Thanks.'")
    page.get_by_label("Message the agent").fill("next")
    page.get_by_label("Message the agent").press("Enter")
    form.wait_for()
    kind = form.get_by_label("Account type")
    kind.wait_for()
    assert form.locator("option[disabled]:not([value=''])").count() == 0, "every account type can be picked"
    # BE-10: Google Cloud Storage. This computer's identity first; a key file only when chosen.
    kind.select_option("gcs")
    form.get_by_label("Name in SwytchDrive").fill("gcs-eu")
    form.get_by_label("Bucket", exact=True).fill("media-eu")
    assert not form.get_by_label("Service account key (JSON)").is_visible()
    form.get_by_text("Service account key", exact=True).click()
    form.get_by_text("SWYTCHDRIVE_GCS_EU_GCS_CREDENTIALS", exact=False).wait_for()
    form.get_by_label("Service account key (JSON)").fill('{"type": "service_account", "client_email": "m@p.iam.gserviceaccount.com"}')
    form.get_by_label("Storage class").select_option("NEARLINE")
    form.get_by_role("button", name="Send answer").click()
    page.wait_for_function("window.chatArgs.history.some(m=>m[1].includes('Google Cloud Storage · gcs-eu'))")
    assert page.evaluate("window.savedEndpoint") == {"role": "dest", "fields": {"name": "gcs-eu", "kind": "gcs", "bucket": "media-eu", "ambient_credentials": False, "storage_class": "NEARLINE"}}
    assert page.evaluate("window.savedKeys") == {"name": "gcs-eu", "keyId": "", "secret": '{"type": "service_account", "client_email": "m@p.iam.gserviceaccount.com"}'}
    assert "service_account" not in page.evaluate("JSON.stringify(window.chatArgs.history)"), "the key file reached the agent"
    # BE-10: Azure Blob with a SAS token.
    page.evaluate("window.savedKeys=null; window.askReq={question:'And the Azure side?',at:'t2az',fields:[{id:'b',label:'Account B',kind:'dest_account',options:[]}]}")
    page.get_by_label("Message the agent").fill("azure")
    page.get_by_label("Message the agent").press("Enter")
    form.get_by_label("Account type").select_option("azure")
    form.get_by_label("Name in SwytchDrive").fill("az-arch")
    form.get_by_label("Storage account", exact=True).fill("Acme")
    form.get_by_label("Container").fill("archive")
    form.get_by_text("SAS token", exact=True).click()
    form.get_by_text("SWYTCHDRIVE_AZ_ARCH_AZURE_SAS_TOKEN", exact=False).wait_for()
    assert form.get_by_label("Shared access signature").get_attribute("type") == "password"
    form.get_by_role("button", name="Send answer").click()
    page.get_by_text("Storage account: use 3 to 24 lowercase letters and digits.").wait_for()
    form.get_by_label("Storage account", exact=True).fill("acmemedia")
    form.get_by_label("Shared access signature").fill("sv=2024-11-04&sp=rlc&sig=abc%3D")
    form.get_by_role("button", name="Send answer").click()
    page.wait_for_function("window.chatArgs.history.some(m=>m[1].includes('Azure Blob Storage · az-arch'))")
    assert page.evaluate("window.savedEndpoint")["fields"] == {"name": "az-arch", "kind": "azure", "account": "acmemedia", "container": "archive", "ambient_credentials": False, "sas": True}
    assert page.evaluate("window.savedKeys") == {"name": "az-arch", "keyId": "", "secret": "sv=2024-11-04&sp=rlc&sig=abc%3D"}
    page.evaluate("window.savedKeys=null; window.askReq={question:'Where should the files go?',at:'t2b',fields:[{id:'b',label:'Account B',kind:'dest_account',options:[]}]}")
    page.get_by_label("Message the agent").fill("next again")
    page.get_by_label("Message the agent").press("Enter")
    kind = form.get_by_label("Account type")
    kind.select_option("aws")
    region = form.get_by_label("Region", exact=True)
    assert region.input_value() == ""  # no silent region
    assert form.locator("option[value=us-east-1]").inner_text() == "US East (N. Virginia) · us-east-1"
    assert form.locator("option[value=ap-south-1]").count() == 1
    form.get_by_label("Name in SwytchDrive").fill("archive")
    form.get_by_text("SWYTCHDRIVE_ARCHIVE_ACCESS_KEY_ID", exact=False).wait_for()
    form.get_by_role("button", name="Send answer").click()
    page.get_by_text("Bucket is required.").wait_for()
    form.get_by_label("Bucket", exact=True).fill("my-archive")
    form.get_by_role("button", name="Send answer").click()
    page.get_by_text("Region is required.").wait_for()
    region.select_option("eu-west-1")
    form.get_by_text("More settings").click()
    form.get_by_text("SSE-KMS", exact=True).click()
    form.get_by_label("KMS key (optional)").fill("alias/archive")
    form.get_by_label("Storage class").select_option("STANDARD_IA")
    form.get_by_role("button", name="Send answer").click()
    page.wait_for_function("window.chatArgs.history.some(m=>m[1].includes('Amazon S3 · archive'))")
    assert page.evaluate("window.savedEndpoint") == {"role": "dest", "fields": {"name": "archive", "kind": "s3", "provider": "aws", "bucket": "my-archive", "region": "eu-west-1",
        "ambient_credentials": False, "storage_class": "STANDARD_IA", "encryption": {"mode": "kms", "kms_key_id": "alias/archive"}}}
    line = page.evaluate("window.chatArgs.history.find(m=>m[1].includes('Amazon S3 · archive'))[1]")
    assert "bucket my-archive, eu-west-1" in line and "SWYTCHDRIVE_ARCHIVE_SECRET_ACCESS_KEY" in line, line
    # SE-4: the key card. Masked inputs drawn by the app, saved to the keychain; the agent hears "saved".
    page.evaluate("window.askReq={question:'Add the keys for archive?',at:'t2k',fields:[{id:'k',label:'Storage access',kind:'endpoint_keys',options:['archive']}]}")
    page.get_by_label("Message the agent").fill("keys")
    page.get_by_label("Message the agent").press("Enter")
    form.get_by_text("Keys for archive", exact=True).wait_for()
    assert form.get_by_label("Secret access key").get_attribute("type") == "password"
    form.get_by_label("Access key ID").fill("AKIAEXAMPLEKEYID0001")
    form.get_by_role("button", name="Send answer").click()
    page.get_by_text("Enter both the access key ID and the secret access key", exact=False).wait_for()
    form.get_by_label("Secret access key").fill("s3cr3t/EXAMPLE+value/0123456789abcdefghij")
    form.get_by_role("button", name="Send answer").click()
    page.wait_for_function("window.chatArgs.history.some(m=>m[1].includes('Storage access: saved in this computer'))")
    assert page.evaluate("window.savedKeys") == {"name": "archive", "keyId": "AKIAEXAMPLEKEYID0001", "secret": "s3cr3t/EXAMPLE+value/0123456789abcdefghij"}
    assert "s3cr3t" not in page.evaluate("JSON.stringify(window.chatArgs.history)"), "the secret reached the agent"
    # A key pasted into the message box is taken out; the person is told and the transcript shows what was sent.
    page.get_by_label("Message the agent").fill("my key is AKIAIOSFODNN7EXAMPLE ok")
    page.get_by_label("Message the agent").press("Enter")
    page.get_by_role("log").get_by_text("A key was taken out of your message", exact=False).wait_for()
    page.get_by_text("my key is [key removed] ok", exact=True).wait_for()
    assert page.locator("body").get_by_text("AKIAIOSFODNN7EXAMPLE", exact=False).count() == 0
    # Account A when something exists: use it, or set up new (here Google, through Google's sign-in).
    page.evaluate("window.endpoints=[{name:'archive',kind:'aws',bucket:'my-archive',region:'eu-west-1'}]; window.askReq={question:'Where are the files now?',at:'t3',fields:[{id:'a',label:'Account A',kind:'source_account',options:[]}]}; window.retry=true")
    page.get_by_label("Message the agent").fill("and the source")
    page.get_by_label("Message the agent").press("Enter")
    form.get_by_text("Use existing", exact=True).wait_for()
    form.get_by_text("Amazon S3 · archive (my-archive, eu-west-1)", exact=True).wait_for()
    form.get_by_text("Set up a new one", exact=True).click()
    form.get_by_label("Account type").select_option("google")
    form.get_by_label("Google account email").fill("not-an-email")
    form.get_by_role("button", name="Send answer").click()
    page.get_by_text("Type the full email address.").wait_for()
    form.get_by_label("Google account email").fill("a2@example.org")
    form.get_by_role("button", name="Send answer").click()
    page.wait_for_function("window.chatArgs.history.some(m=>m[1].includes('Google Drive · a2@example.org (connected)'))")
    page.evaluate("window.retry=null; import('/js/state.js').then(m=>{m.S.accounts.source=window.keptAccounts.source; m.S.accounts.dest=window.keptAccounts.dest})")
    # The agent knows the service already: the form opens on it and leaves other services out.
    page.evaluate("window.askReq={question:'Which Cloudflare R2 account should I copy to?',at:'t5',fields:[{id:'dest_account',label:'Destination',kind:'dest_account',options:['r2']}]}")
    page.get_by_label("Message the agent").fill("to r2")
    page.get_by_label("Message the agent").press("Enter")
    page.wait_for_function("document.querySelector('.askform select')?.value === 'r2'")
    assert not form.get_by_text("Amazon S3 · archive", exact=False).count() and form.get_by_label("Account ID").count()
    # Skip clears the form and sends nothing.
    page.evaluate("window.askReq={question:'Anything else?',at:'t3',fields:[{id:'x',label:'Note',kind:'text',options:[]}]}")
    sent = page.evaluate("window.chatArgs.history.length")
    page.get_by_label("Message the agent").fill("ok")
    page.get_by_label("Message the agent").press("Enter")
    form.wait_for()
    form.get_by_role("button", name="Skip").click()
    assert not form.count() and page.evaluate("window.chatArgs.history.length") == sent + 2
    print("PASS agent form above the chat box: no silent defaults, account type then provider fields, existing or new, Skip")
    # The form can arrive while the agent is still replying: the answer waits and is sent after.
    page.evaluate("window.reply='HANG'; window.askReq={question:'Which folder first?',at:'t4',fields:[{id:'f',label:'Folder',kind:'text',options:[]}]}")
    page.get_by_label("Message the agent").fill("start with one folder")
    page.get_by_label("Message the agent").press("Enter")
    # F-103: the app pushes "agent-files" when the agent writes a form; nothing polls for it.
    page.evaluate("window.events['agent-files'].forEach(f => f({payload: null}))")
    form.wait_for()
    sent = page.evaluate("window.chatArgs.history.length")
    form.get_by_label("Folder").fill("Photos")
    form.get_by_role("button", name="Send answer").click()
    page.get_by_text("Your answer is sent when", exact=False).first.wait_for()
    page.wait_for_timeout(1200)  # F-204: the seconds counter must not wipe it
    assert page.get_by_text("Your answer is sent when", exact=False).first.is_visible()
    assert page.evaluate("window.chatArgs.history.length") == sent, "nothing is sent while the agent is busy"
    page.evaluate("window.reply='Got it.'; window.release('Got it.')")
    page.wait_for_function("window.chatArgs.history.some(m=>m[1].includes('Folder: Photos'))")
    assert not page.get_by_text("Your answer is sent when", exact=False).count()
    print("PASS an answer given while the agent is busy is queued, then sent")
    # Manual from the header switch: no chat anywhere; Console is the move page, step by step.
    page.evaluate("""window.googleBoth = {source:{email:'a@example.org',used:'3 KB',used_bytes:3000}, dest:{email:'b@example.org',free:'15 GB',free_bytes:15e9}};
      import('/js/state.js').then(m=>{m.S.accounts.source=googleBoth.source; m.S.accounts.dest=googleBoth.dest; m.S.picked.clear();
      m.S.scan={files:3,size:'3 KB',restricted:0,top:[{id:'F1',name:'Photos',folder:true,files:2,size:'2 KB',restricted:0},{id:'F2',name:'Old <b>tmp</b>',folder:true,files:1,size:'1 KB',restricted:0}]}})""")
    page.evaluate("window.endpoints=[{name:'archive',kind:'aws',bucket:'my-archive',region:'eu-west-1',keys_saved:true,key_vars:['A']},{name:'r2-b',kind:'r2',bucket:'photos',keys_saved:true,key_vars:['B'],approved:false}]")
    page.locator("#view-switch").get_by_role("button", name="Manual", exact=True).click()
    assert page.locator("#view-switch").get_by_role("button", name="Manual").get_attribute("aria-pressed") == "true"
    assert not page.get_by_label("Message the agent").count()
    visit("connect")
    origin, target = page.get_by_role("region", name="From", exact=True), page.get_by_role("region", name="To", exact=True)
    target.get_by_text("15 GB", exact=True).wait_for()
    assert origin.get_by_label("Account").locator("option").all_inner_texts() == ["a@example.org, Google Drive", "archive, Amazon S3", "r2-b, Cloudflare R2", "Add another account…"]
    # Google to storage cannot run yet, and the page says so before anything else is chosen.
    target.get_by_label("Account").select_option(label="r2-b, Cloudflare R2")
    page.get_by_text("Google Drive to storage, or storage to Google Drive, does not work yet.", exact=False).wait_for()
    assert page.get_by_role("button", name="Continue", exact=True).is_disabled()
    target.get_by_label("Account").select_option(label="b@example.org, Google Drive")
    page.get_by_role("button", name="Continue", exact=True).click()
    page.get_by_text("Old <b>tmp</b>", exact=True).wait_for()  # Drive names are text, never HTML
    page.get_by_label("Move Photos").check()
    page.get_by_label("Method for Photos").select_option("transfer")
    page.get_by_role("button", name="Build plan", exact=True).click()
    page.get_by_role("heading", name="Photos to b@example.org", exact=True).wait_for()
    page.get_by_role("region", name="Options").wait_for()
    assert page.evaluate("window.savedSpec") == {"version": 1, "name": "Photos to b@example.org", "source": {"kind": "google_drive", "account": "a@example.org"},
        "destination": {"kind": "google_drive", "account": "b@example.org"}, "scope": {"include": ["F1"], "exclude": []}, "method": "copy",
        "conflicts": "keep_both", "verify": "checksum", "schedule": {"kind": "once"}, "methods": {"F1": "transfer"}}
    assert page.evaluate("window.planFromSpec") == {"hash": "5eed5eed5eed" + "0" * 52, "changes": False}
    page.get_by_text("At least 3 days, at 750 GB a day.", exact=False).wait_for()
    assert page.get_by_label("Check copies by").locator("option", has_text="Reading them back").is_disabled()  # Drive has no read-back check
    page.get_by_label("Repeat").select_option("24")
    page.wait_for_function("window.savedSpec.schedule.every_hours === 24")
    page.get_by_role("button", name="All options").click()
    page.get_by_label("Name of this move").fill("Photos to B")
    page.get_by_role("button", name="Save options").click()
    page.get_by_role("heading", name="Photos to B", exact=True).wait_for()
    page.wait_for_function("window.savedSpec.name === 'Photos to B'")
    # F-202: files of other people are counted, and one click leaves them out. F-201: what a copy
    # does not bring along is said here and before the start.
    page.evaluate("window.others = 3; import('/js/app.js').then(m=>m.go('plan'))")
    page.get_by_role("row", name="Files of other people 3 You get copies of them").wait_for()
    page.get_by_text("They stay with the original", exact=True).wait_for()
    page.get_by_text("The copy starts private", exact=True).wait_for()
    page.get_by_role("button", name="Leave them out", exact=True).click()
    page.get_by_text("They stay behind", exact=True).wait_for()
    assert page.evaluate("window.savedSpec.scope.owned_only") is True
    page.get_by_role("button", name="Copy them too", exact=True).click()
    page.wait_for_function("window.savedSpec.scope.owned_only === undefined")
    # F-208: filters by date, type and size are counted while they are chosen and saved in the spec.
    page.evaluate("import('/js/app.js').then(m=>m.go('inventory'))")
    page.get_by_role("button", name="Filters", exact=True).click()
    page.get_by_text("2 files, 1 KB, match, of 2.", exact=True).wait_for()
    for kind in ("Documents", "Video", "Audio", "Archives", "Everything else"): page.get_by_label(kind, exact=True).uncheck()
    page.get_by_text("1 file, 1 KB, matches, of 2.", exact=True).wait_for()
    page.get_by_label("Changed from").fill("2020-01-01")
    page.get_by_role("button", name="Use these filters").click()
    page.get_by_role("button", name="Filters on", exact=True).wait_for()
    page.evaluate("import('/js/app.js').then(m=>m.go('plan'))")
    page.get_by_text("Your filters leave some files out.", exact=False).wait_for()
    assert page.evaluate("window.savedSpec.scope.filter") == {"after": "2020-01-01", "types": ["photos"]}
    page.evaluate("import('/js/movedraft.js').then(m=>{ m.D.filter = {} })")
    page.get_by_role("button", name="Start move", exact=True).click()
    page.locator("dialog").get_by_text("1 file is shared with other people. Your copy starts private.", exact=True).wait_for()
    page.locator("dialog").get_by_role("button", name="Cancel", exact=True).click()
    # F-212: pick who gets the same access to the copies. A public link can't be picked, and Google mails nobody unless asked.
    page.get_by_role("button", name="Share again", exact=True).click()
    page.get_by_role("heading", name="People who can open your files today").wait_for()
    assert page.get_by_label("Access in the new account for Anyone with the link").is_disabled()
    assert page.get_by_label("Access in the new account for asha@example.org").input_value() == "", "nobody is picked beforehand"
    page.get_by_text("Differs by file", exact=True).wait_for()
    assert not page.get_by_label("Let Google email these people about it").is_visible()
    page.get_by_label("Access in the new account for asha@example.org").select_option("yes")
    assert page.get_by_label("Let Google email these people about it").is_visible()
    page.get_by_role("button", name="Add to plan", exact=True).click()
    page.get_by_text("Shared again with 1 person", exact=True).wait_for()
    assert page.evaluate("window.savedSpec.share") == {"people": ["asha@example.org"]}
    page.get_by_role("button", name="Start move", exact=True).click()
    page.locator("dialog").get_by_text("1 person gets access to the copies. Google sends no email.", exact=True).wait_for()
    page.locator("dialog").get_by_role("button", name="Cancel", exact=True).click()
    page.get_by_role("button", name="Change people", exact=True).click()
    page.get_by_label("Access in the new account for asha@example.org").select_option("")
    page.get_by_role("button", name="Add to plan", exact=True).click()
    page.get_by_role("button", name="Share again", exact=True).wait_for()
    assert page.evaluate("window.savedSpec.share === undefined")
    page.evaluate("window.others = 0")
    # Not enough space: say what is needed, and offer fewer folders instead of a start button.
    page.evaluate("window.noSpace = true; import('/js/app.js').then(m=>m.go('plan'))")
    page.get_by_text("b@example.org does not have enough space", exact=True).wait_for()
    assert not page.get_by_role("button", name="Start move").count()
    page.evaluate("window.noSpace = false")
    page.get_by_role("button", name="Check again").click()
    page.evaluate("window.keptStart = window.started; window.started = null")
    page.get_by_role("button", name="Start move", exact=True).click()
    page.locator("dialog").get_by_text("2 items, 2 KB, will be copied to b@example.org. Your originals stay in a@example.org.", exact=True).wait_for()
    page.locator("dialog").get_by_role("button", name="Cancel").click()
    assert page.evaluate("window.started") is None
    # Back to Agentic: the status panel above the chat shows the same spec and its plan.
    page.locator("#view-switch").get_by_role("button", name="Agentic", exact=True).click()
    visit("console")
    panel = page.get_by_role("region", name="This move")
    panel.get_by_text("Photos to B", exact=True).wait_for()
    panel.get_by_text("From this setup", exact=True).wait_for()
    # A spec the agent saves shows up without a reload (the app's file watcher).
    page.evaluate("window.specStore.spec.name='Agent spec'; events['agent-files'].forEach(fn=>fn({}))")
    panel.get_by_text("Agent spec", exact=True).wait_for()
    # A delta spec whose last run finished: the panel says when the next check is due, then offers it.
    page.evaluate("window.specStore.next_run = Math.floor(Date.now()/1000) + 86400; events['agent-files'].forEach(fn=>fn({}))")
    panel.get_by_text("Next check", exact=False).wait_for()
    page.evaluate("window.specStore.next_run = Math.floor(Date.now()/1000) - 60; events['agent-files'].forEach(fn=>fn({}))")
    panel.get_by_text("It is time to look for new and changed files.", exact=False).wait_for()
    assert panel.get_by_role("button", name="Scan for changes").is_visible()
    page.evaluate("import('/js/state.js').then(m=>{m.S.scan ??= {files:1,size:'1 KB',restricted:0,top:[]}})")
    panel.get_by_role("button", name="Scan for changes").click()
    page.wait_for_function("window.scans === 1")
    page.get_by_text("This scan used 12 Swytchcode calls.", exact=True).wait_for()
    page.evaluate("import('/js/app.js').then(m=>m.go('console'))")
    page.evaluate("delete window.specStore.next_run")
    print("PASS Manual hides every chat surface; the move page writes the spec, builds its plan; Agentic's panel shows it")
    # AR-5: an endpoint to endpoint spec builds its object storage plan in the window too.
    page.locator("#view-switch").get_by_role("button", name="Manual", exact=True).click()
    visit("connect")
    origin.get_by_label("Account").select_option(label="archive, Amazon S3")
    target.get_by_label("Account").select_option(label="r2-b, Cloudflare R2")
    target.get_by_role("button", name="Allow copies").click()
    target.get_by_text("Can add files", exact=True).wait_for()
    page.get_by_role("button", name="Continue", exact=True).click()
    page.get_by_label("Folders to copy").fill("photos/")
    page.get_by_role("button", name="Build plan", exact=True).click()
    page.get_by_text("1,200 items, 3.4 GB", exact=True).wait_for()
    assert page.evaluate("window.objectsPlan") == {"hash": "5eed5eed5eed" + "0" * 52}
    page.get_by_text("Through this computer", exact=True).wait_for()
    page.get_by_text("Which ones are skipped").click()
    page.get_by_text("photos/a.jpg is already in the destination", exact=False).wait_for()
    page.get_by_text("Start it from a terminal instead").click()
    page.get_by_text("--approve ab12cd34ef56", exact=False).wait_for()
    if os.environ.get("SMOKE_SHOTS"):
        page.screenshot(path=os.path.join(os.environ["SMOKE_SHOTS"], "spec-objects-plan.png"))
    # F-206: the copy starts, pauses, resumes and is checked here, with the hash that was shown.
    page.evaluate("window.endpoints.find(e => e.name==='r2-b').approved=false; window.endpoints.find(e => e.name==='r2-b').changed=true; import('/js/app.js').then(m=>m.go('plan'))")
    page.get_by_text("The settings of this account changed").wait_for()
    assert page.get_by_role("button", name="Start the copy").is_disabled()
    page.get_by_role("button", name="Allow copies").click()
    page.wait_for_function("[...document.querySelectorAll('button')].some(b => b.textContent==='Start the copy' && !b.disabled)")
    page.evaluate("window.objStatus={hash:'ab12cd34ef56'+'0'.repeat(52),source:'archive',dest:'r2-b',items:1200,bytes:3.4e9,done:0,failed:0,bytes_done:0,skipped:2,verified:0,different:0,failures:[],differ:[]}")
    page.get_by_role("button", name="Start the copy").click()
    page.get_by_text("1,200 items, 3.4 GB, are copied to r2-b.", exact=False).wait_for()
    page.get_by_role("dialog").get_by_role("button", name="Start the copy").click()
    page.get_by_role("button", name="Pause", exact=True).wait_for()
    assert page.evaluate("window.objStarted") == {"plan": "ab12cd34ef56" + "0" * 52, "limitMb": None}
    page.evaluate("window.events['objects-progress'].forEach(f => f({payload:{phase:'copy',done:600,failed:1,total:1200,bytes_done:1.7e9,current:'photos/2024/b.jpg'}}))")
    page.get_by_text("600 of 1,200", exact=False).first.wait_for()
    page.get_by_text("1.7 GB of 3.4 GB", exact=True).wait_for()
    page.evaluate("Object.assign(window.objStatus,{done:1199,failed:1,bytes_done:3.39e9,failures:[['photos/2024/b.jpg','the source changed']]}); window.events['objects-finished'].forEach(f => f({payload:window.objStatus}))")
    page.get_by_text("the source changed", exact=True).wait_for()
    page.get_by_role("button", name="Retry 1 item").click()
    page.get_by_role("button", name="Pause", exact=True).wait_for()
    page.evaluate("Object.assign(window.objStatus,{done:1200,failed:0,bytes_done:3.4e9,failures:[]}); window.events['objects-finished'].forEach(f => f({payload:window.objStatus}))")
    page.get_by_role("button", name="Verify", exact=True).last.click()
    page.get_by_role("button", name="Check now").click()
    page.evaluate("window.events['objects-progress'].forEach(f => f({payload:{phase:'verify',done:300}}))")
    page.get_by_text("300 of 1,200", exact=False).first.wait_for()
    page.evaluate("Object.assign(window.objStatus,{verified:1199,different:1,differ:['photos/2024/c.jpg']}); window.events['objects-finished'].forEach(f => f({payload:window.objStatus}))")
    page.get_by_text("1 copy is not what was sent").wait_for()
    page.get_by_text("c.jpg", exact=True).wait_for()
    # F-239: these events also refresh the count of Swytchcode calls.
    assert page.evaluate("window.events['objects-progress'].length") >= 2
    # A finished copy is not planned over without asking.
    page.evaluate("import('/js/app.js').then(m=>m.go('plan'))")
    page.evaluate("import('/js/movedraft.js').then(m=>{m.D.include=['photos','docs/']})")
    page.evaluate("import('/js/app.js').then(m=>m.go('plan', {fresh:true}))")
    page.wait_for_function("window.savedSpec.scope.include.join() === 'photos/,docs/'")
    page.evaluate("window.objStatus=null")
    # F-239: "Open the plan" under the agent's own plan shows the move it saved, not the one chosen here.
    page.evaluate("window.specStore.spec = {...window.savedSpec, name:'', scope:{...window.savedSpec.scope, include:['from-chat/']}}; window.savedSpec = null")
    page.evaluate("import('/js/app.js').then(m=>m.go('plan', {review:'spec'}))")
    page.wait_for_function("window.savedSpec?.scope.include.join() === 'from-chat/'")
    page.get_by_text("1,200 items, 3.4 GB", exact=True).wait_for()
    print("PASS a storage copy starts from the window, pauses, retries, is checked, and asks again when the destination's settings changed")
    page.locator("#view-switch").get_by_role("button", name="Agentic", exact=True).click()
    page.evaluate("window.endpoints=[]; window.specStore=null; import('/js/movedraft.js').then(m=>Object.assign(m.D, {source:null, destination:null, include:[], name:''}))")
    print("PASS an endpoint spec builds its object storage plan in the window: counts, route, skips, hash and the copy command")
    # Settings holds what Setup no longer shows: workspace, device details, Drive app, Start/Stop.
    page.evaluate(tab, "connections")
    page.get_by_text("/data/swytchdrive/swy-project", exact=True).wait_for()
    setrow = lambda label: page.locator("#main .line").filter(has=page.get_by_text(label, exact=True)).first
    setrow("Usage this month").get_by_text("40 calls", exact=True).wait_for()
    # F-186: with a saved key and a browser sign-in, the account line names the one in use.
    page.evaluate("window.keySaved=true")
    page.evaluate(tab, "connections")
    setrow("Account").get_by_text("Signed in with an API key", exact=True).wait_for()
    setrow("Account").get_by_text("not the browser sign-in of test", exact=False).wait_for()
    page.evaluate("window.keySaved=false")
    page.evaluate(tab, "connections")
    setrow("Account").get_by_text("Signed in with your browser", exact=True).wait_for()
    press("Change", setrow("Workspace"))
    popup.get_by_role("radio", name="New workspace for SwytchDrive").check()
    popup.get_by_label("Name of the new workspace").fill("")
    press("Use this workspace", popup)
    popup.get_by_text("Type a name for the new workspace.").wait_for()
    popup.get_by_label("Name of the new workspace").fill("my-drive")
    press("Use this workspace", popup)
    page.get_by_text("Workspace changed.", exact=False).wait_for()
    assert page.evaluate("[workspace, created]") == ["my-drive", True]
    press("Set up", setrow("Google sign-in app"))
    press("Continue in browser", popup)
    popup.get_by_text("Swytchcode is not set up for Google yet", exact=False).wait_for()
    page.evaluate("window.operatorReady=true")
    press("Continue in browser", popup)
    page.get_by_text("Google opened in your browser. Finish there", exact=False).wait_for()
    page.keyboard.press("Escape")
    page.evaluate("window.operatorReady=false")
    categories = page.get_by_role("navigation", name="Settings sections")
    press("This computer", categories)
    page.get_by_text("SwytchDrive 0.9.0", exact=True).wait_for()
    press("View", setrow("Keyboard"))
    page.get_by_text("Console, Accounts, Policies, Activity", exact=True).wait_for()
    page.keyboard.press("Escape")
    press("Approvals", categories)
    press("Set up", setrow("On your phone"))
    popup.get_by_text("swytchdrive approvals telegram", exact=True).wait_for()
    page.keyboard.press("Escape")
    # The agent's own program: test it, forget its key, and never keep a typed key in the page.
    page.evaluate("window.hermes={...window.hermes, running:true}")
    page.evaluate(tab, "assistant")
    # The model and how deeply it thinks are picked here, and a running agent restarts with them.
    page.evaluate("window.hermes={...window.hermes, signed_in:'app', gemini:false, model:'gpt-6.1-sol', thinking:'high'}; window.stopped=null; import('/js/app.js').then(a=>a.go('settings',{focus:false}))")
    setrow("Thinking").get_by_role("combobox").select_option("xhigh")
    page.wait_for_function("window.modelSaved?.thinking === 'xhigh' && window.stopped === true")
    page.wait_for_function("!document.querySelector('select[aria-label=Model]')?.disabled")
    setrow("Model").get_by_role("combobox").select_option("gpt-6.3-astra")
    page.wait_for_function("window.modelSaved?.model === 'gpt-6.3-astra' && document.querySelector('select[aria-label=Model]')?.value === 'gpt-6.3-astra'")
    assert setrow("Thinking").get_by_role("combobox").input_value() == "xhigh"
    # A failed save looks like every other error: the code, and the original text only in Details.
    page.evaluate("window.modelFails='disk said no\\nE-900: Try again.'")
    setrow("Thinking").get_by_role("combobox").select_option("low")
    page.locator(".setbody .problem > code", has_text="E-900").wait_for()
    assert not page.get_by_text("disk said no").is_visible()
    page.evaluate("window.modelFails=null")
    setrow("Thinking").get_by_role("combobox").select_option("xhigh")
    page.wait_for_function("!document.querySelector('.setbody .problem')")
    press("Setup", setrow("Agent"))
    press("Test", setrow("Local connection"))
    page.get_by_text("The agent answered.").wait_for()
    assert page.evaluate("window.tested") == {"which":"hermes"}
    press("Forget", setrow("Connection key"))
    press("Forget", popup)
    setrow("Connection key").get_by_text("Not saved", exact=True).wait_for()
    assert page.evaluate("window.forgot") == {"which":"hermes"}
    press("Add key", setrow("Connection key"))
    popup.locator("input[type=password]").fill("synthetic-secret")
    press("Cancel", popup)
    assert "synthetic-secret" not in page.content()
    # The agent changes while its status is still being read: the late answer belongs to the old one.
    page.evaluate("window.delayProbe=true")
    page.get_by_role("combobox", name="Agent").select_option("openclaw")
    page.wait_for_function("!!window.finishProbe")
    page.evaluate("window.delayProbe=false; import('/js/state.js').then(m=>{m.setAssistant('hermes'); return import('/js/app.js')}).then(a=>a.go('settings',{focus:false}))")
    setrow("ChatGPT").wait_for()
    page.evaluate("window.finishProbe(true)")
    page.wait_for_timeout(200)
    assert page.get_by_role("combobox", name="Agent").input_value() == "hermes" and page.locator(".linelist").count() == 1
    print("PASS Settings: workspace, usage, Google sign-in app, shortcuts, phone approval, the agent's program and key")
    page.evaluate("localStorage.setItem('assistant','none'); sessionStorage.removeItem('signedOut'); sessionStorage.removeItem('settings')")
    page.goto("http://localhost/index.html")
    page.wait_for_function("queue.length===1")
    # Gmail has no rail entry: it opens from Connect, and only for a Google source.
    assert not page.locator('[data-go=mail]').count()
    page.evaluate("import('/js/state.js').then(m=>{window.keptSource=m.S.accounts.source; m.S.accounts.source=null})")
    page.evaluate("import('/js/app.js').then(m=>m.go('mail'))")
    page.get_by_text("Gmail needs a Google account on the From side.", exact=False).wait_for()
    page.evaluate("window.googleBoth = {source:{email:'a@example.org',used:'3 KB',used_bytes:3000}, dest:{email:'b@example.org',free:'15 GB',free_bytes:15e9}}")
    visit("connect")
    page.get_by_role("button", name="Set up", exact=True).click()
    assert page.locator('[data-go=connect]').get_attribute("aria-current") == "page"
    page.get_by_label("Gmail address to copy from").wait_for()
    assert page.locator('input[type=email]').first.input_value() == 'a@example.org'
    page.get_by_role("button", name="Connect Gmail").first.click()
    page.get_by_text("Google opened in your browser.", exact=False).wait_for()
    assert not page.get_by_label("Sign-in link").count()
    page.evaluate("window.retry='manual'")
    page.locator('input[type=email]').last.fill('b@example.org')
    page.get_by_role("button", name="Connect Gmail").last.click()
    page.get_by_label("Sign-in link").wait_for()
    page.evaluate("import('/js/state.js').then(m=>{m.S.accounts.source=window.keptSource; window.googleBoth=null})")
    print("PASS device login, tenant, Gmail under a Google source and operator handoffs")
    page.evaluate("window.hermes = {...window.hermes, running: true, sandbox: {state: 'sandboxed'}}; import('/js/state.js').then(m=>m.setAssistant('hermes'))")
    visit("settings")
    page.evaluate(tab, "agent")
    page.get_by_text("The model behind the agent sees your messages, account emails, counts, sizes, and file and folder names.", exact=False).wait_for()
    # SE-7: hiding names is one switch; the line under it says what changes.
    hide = page.get_by_role("switch", name="Hide names from the agent")
    hide.check()
    page.get_by_text("counts, sizes and file types.", exact=False).wait_for()
    assert page.evaluate("window.privateNames") is True
    hide.uncheck()
    page.get_by_text("sizes, and file and folder names.", exact=False).wait_for()
    assert page.evaluate("window.privateNames") is False
    print("PASS Hide names switch and what the agent sees")
    press("Setup", setrow("Agent"))
    page.get_by_text("Runs without access to your files or keys", exact=True).wait_for()
    page.evaluate("window.hermes.sandbox = {state: 'open', why: 'bubblewrap is not installed'}")
    page.evaluate(tab, "agent")
    press("Setup", setrow("Agent"))
    page.get_by_text("Not closed off: bubblewrap is not installed", exact=True).wait_for()
    print("PASS the agent's limits in Settings")
    def click(label):
        page.locator("#main").get_by_role("button", name=label, exact=True).click()

    # A rule: typed names stay text, only the five fields pass as JSON, nothing is on until asked twice.
    page.evaluate("import('/js/state.js').then(m=>{m.S.scan=null; m.S.picked.clear()})")
    visit("rules")
    page.get_by_role("heading", name="No rules of your own yet").wait_for()
    click("New rule")
    click("Save and turn on")
    page.get_by_text("Give the rule a name first.").wait_for()
    page.get_by_label("Name", exact=True).fill("<b>Review</b>")
    click("Save, keep off")
    page.get_by_role("button", name="<b>Review</b>", exact=True).wait_for()
    on = page.get_by_role("switch", name="Use <b>Review</b>")
    assert not on.is_checked() and page.evaluate("library.active.length") == 0
    on.click()
    press("Cancel", popup)
    assert not on.is_checked() and page.evaluate("library.active.length") == 0
    on.click()
    press("Turn on", popup)
    page.wait_for_function("document.querySelector('#main [role=switch]').checked")
    page.get_by_role("button", name="<b>Review</b>", exact=True).click()
    click("Edit as JSON")
    popup.get_by_label("Edit as JSON").fill('{"effect":"Allow"}')
    press("Use this", popup)
    popup.get_by_text("This is not a valid rule.", exact=False).wait_for()
    press("Cancel", popup)
    page.get_by_label("Folder name contains").fill("Private")
    click("Save changes")
    press("Turn on", popup)
    page.locator("#main tbody").get_by_text("All files in folders with “Private” in the name", exact=True).wait_for()
    assert page.evaluate("library.active.map(r=>r.folder)") == ["Private"], "the version that was on is replaced, not added to"
    click("Try your rules")
    assert page.locator("#main tbody tr").count() == 6
    assert page.locator("#main tbody .pending").count() == 1
    page.get_by_label("Action for Return.pdf").select_option("Transfer")
    page.get_by_text("Owner changed", exact=True).last.wait_for()
    visit("history")
    page.get_by_text("Changed while on. Folder: every folder to Private", exact=True).wait_for()
    visit("rules")
    page.get_by_role("switch").click()
    press("Turn off", popup)
    page.wait_for_function("!document.querySelector('#main [role=switch]').checked")
    # The agent only fills in the form.
    click("New rule")
    page.get_by_label("Or describe it").fill("Review PDFs")
    click("Fill in")
    page.wait_for_function("document.querySelector('#main h1').textContent === 'Suggested'")
    assert page.get_by_label("File type").input_value() == "PDF" and page.evaluate("library.active.length") == 0
    page.get_by_text("Scan an account to see which files", exact=False).wait_for()
    visit("rules")
    page.get_by_role("button", name="<b>Review</b>", exact=True).click()
    click("Remove")
    press("Remove", popup)
    page.get_by_role("heading", name="No rules of your own yet").wait_for()
    click("Start from a template")
    popup.get_by_role("button").first.wait_for()
    page.keyboard.press("Escape")
    print("PASS rules: text only, strict JSON, on and off ask first, a change replaces, history, agent draft, remove")
    visit("policy")
    page.get_by_text("The installed policy matches this version", exact=True).wait_for()
    page.get_by_role("row", name="Delete files").get_by_text("Blocked").wait_for()
    page.evaluate("window.packEdited=true")
    click("Check again")
    page.get_by_text("The installed policy is different", exact=True).wait_for()
    assert "synthetic-secret" not in page.locator("#main").inner_text()
    click("Back it up and use this version's")
    press("Cancel", popup)
    assert not page.evaluate("Boolean(window.replaced)")
    click("Back it up and use this version's")
    press("Back up and replace", popup)
    page.get_by_text("The installed policy matches this version", exact=True).wait_for()
    assert page.evaluate("window.replaced")
    assert not page.evaluate("Boolean(window.checked)"), "the account check runs only when asked for"
    click("Safety check")
    page.get_by_text("1.0 GiB free in the new account.", exact=False).wait_for()
    page.get_by_text("SwytchDrive cannot read those.", exact=False).wait_for()
    click("Check again")
    page.get_by_role("row", name="Accounts").get_by_text("Failed").wait_for()
    assert "synthetic-secret" not in page.locator("#main").inner_text() and "1.0 GiB" not in page.locator("#main").inner_text()
    print("PASS Swytchcode policy in words, an edited policy is named, safety check hides raw errors")
    page.evaluate("""async () => {
      const {S} = await import('/js/state.js');
      S.accounts.source={email:'pilot@example.org'};
      S.scan={top:['Alpha','Beta','Gamma'].map((name,i)=>({id:String(i),name,folder:i===0,files:1,restricted:0,size:'1 MB',reason:i===2?'Blocked':null})), files:3,size:'3 MB',restricted:1};
    }""")
    visit("inventory")
    # F-214: shared drives are looked at only when asked, and asking lists the account again.
    page.evaluate("import('/js/state.js').then(m=>{window.keptScan=m.S.scan})")
    page.get_by_label("Look in shared drives too").check()
    page.wait_for_function("window.sharedDrives===true")
    page.evaluate("import('/js/state.js').then(m=>{m.S.sharedDrives=false; m.S.scan=keptScan})")
    visit("console"); visit("inventory")
    page.get_by_label("Expand Alpha").click()
    page.get_by_label("Move Child").check()
    click("Select all 2")
    assert page.evaluate("import('/js/state.js').then(m=>Array.from(m.S.picked))") == ["0", "1"]
    page.get_by_label("Collapse Alpha").click()
    page.get_by_label("Expand Alpha").click()
    page.get_by_label("Method for Child").select_option("exclude")
    click("Saved selections")
    page.locator("dialog").get_by_role("button", name="Save current selection").click()
    page.locator("dialog").get_by_role("button", name="Close").last.click()
    page.get_by_label("Method for Child").select_option("copy")
    click("Clear")
    assert page.get_by_text("Build plan").is_disabled()
    click("Saved selections")
    page.locator("dialog").get_by_role("button", name="Use").click()
    assert page.get_by_label("Method for Child").input_value()=="exclude"
    page.get_by_label("Collapse Alpha").click()
    click("Change owner")
    assert page.locator("#main tbody select").evaluate_all("nodes=>nodes.map(n=>n.value)") == ["transfer","transfer"]
    click("Undo")
    assert page.locator("#main tbody select").evaluate_all("nodes=>nodes.map(n=>n.value)") == ["copy","copy"]
    click("Clear")
    page.get_by_label("Move Alpha").check()
    page.get_by_label("Move Beta").click(modifiers=["Shift"])
    assert page.locator("#main input:checked").count() == 2
    page.get_by_label("Search folders").fill("Alpha")
    click("Invert")
    assert page.evaluate("import('/js/state.js').then(m=>Array.from(m.S.picked))") == ["1"]
    # A rule is checked against the folders that are selected in the scan.
    page.evaluate("import('/js/app.js').then(m=>m.go('rule',{rule:null}))")
    page.get_by_text("Checked against the folders you selected.").wait_for()
    page.get_by_text("file <b>.pdf", exact=True).wait_for()
    print("PASS inventory scope, nested methods, and a rule checked against the selected folders")
    # Reproducible monkey pass over navigation only. Never click a submit action.
    page.evaluate('window.navigationPass=true')
    rng = Random(1316)
    screens = ["inventory", "rules", "policy", "calls", "verify", "accounts"]
    for width in (1280, 1600, 1024, 1280):
        page.set_viewport_size({"width": width, "height": 800})
        rng.shuffle(screens)
        for screen in screens:
            visit(screen)
            place = page.locator("#nav [aria-current=page]")
            assert place.count() == 1 and place.get_attribute("data-place") == places.get(screen, "console"), (width, screen)
            page.locator("#main h1").first.wait_for()
            assert not errors, (width, screen, errors)
    print("PASS navigation seed 1316, 24 transitions across four viewport changes")
    # A new app session that finds Google still connected asks once: keep or start fresh.
    page.evaluate("sessionStorage.clear(); sessionStorage.setItem('fresh-test','1'); localStorage.setItem('assistant','none')")
    page.goto("http://localhost/index.html")
    page.get_by_role("heading", name="Welcome back").wait_for()
    page.locator(".setup").get_by_text("old@example.org").wait_for()
    assert not page.locator("#nav").is_visible(), "one question, no menu behind it"
    page.get_by_role("button", name="Continue", exact=True).click()
    page.locator(".accounts").wait_for()
    assert page.evaluate("window.fresh") is None
    page.reload()
    page.locator(".accounts").wait_for()
    assert not page.locator(".setup").count()
    # An unfinished move: say how far it got, and go back to it.
    page.evaluate("""sessionStorage.removeItem('fresh-asked'); sessionStorage.setItem('job-test', JSON.stringify({id:'d1',source:'old@example.org',dest:'new@example.org',
      progress:{done:4812,total:12000,failed:0,waiting:0},resumable:true,groups:[],matched:0,rows:[]}))""")
    page.goto("http://localhost/index.html")
    page.get_by_text("4,812 of 12,000 items copied").wait_for()
    page.get_by_role("button", name="Start fresh").click()
    page.locator("dialog").get_by_text("The unfinished move goes to Activity", exact=False).wait_for()
    page.locator("dialog").get_by_role("button", name="Cancel").click()
    page.get_by_role("button", name="Resume", exact=True).click()
    page.wait_for_function("location.hash==='#/move'")
    page.evaluate("sessionStorage.removeItem('fresh-asked'); sessionStorage.removeItem('job-test')")
    page.goto("http://localhost/index.html")
    page.get_by_role("button", name="Start fresh").click()
    page.locator("dialog").get_by_label("Also sign out of Swytchcode").check()
    page.locator("dialog").get_by_role("button", name="Start fresh").click()
    page.locator(".setup h1", has_text="work").wait_for()
    assert page.evaluate("window.fresh") == {"signOut": True}
    # A locked keychain hides everything saved, so it is asked for first and nothing looks lost.
    page.evaluate("sessionStorage.setItem('fresh-asked','1'); sessionStorage.setItem('locked','1')")
    page.goto("http://localhost/index.html")
    page.get_by_role("heading", name="Unlock your keychain").wait_for()
    page.get_by_role("button", name="I unlocked it, try again").click()
    page.get_by_text("Still locked", exact=False).wait_for()
    page.evaluate("sessionStorage.removeItem('locked')")
    page.get_by_role("button", name="I unlocked it, try again").click()
    page.locator(".accounts").wait_for()
    assert not errors, errors
    print("PASS welcome back asks once per session: continue, resume, start fresh; a locked keychain is asked for first")

    # F-94: a drafted plan nobody started must not pull the window to Move, and a reload stays put.
    draft = '{"id":"d1","source":"a@example.org","dest":"b@example.org","progress":{"done":0,"total":5,"failed":0,"waiting":0},"resumable":false,"groups":[],"matched":0,"rows":[]}'
    page.evaluate(f"sessionStorage.clear(); sessionStorage.setItem('fresh-asked','1'); sessionStorage.setItem('fresh-test','1'); sessionStorage.setItem('job-test', {draft!r}); localStorage.setItem('assistant','none')")
    page.goto("http://localhost/index.html")
    page.locator("#main .accounts").wait_for()
    assert page.evaluate("location.hash") == "#/connect"
    visit("plan")
    page.wait_for_function("location.hash==='#/plan'")
    page.reload()
    page.locator("#main h1").first.wait_for()
    assert page.locator("[data-go=plan]").get_attribute("aria-current") == "page"
    page.evaluate("sessionStorage.setItem('job-test', sessionStorage.getItem('job-test').replace('\"resumable\":false','\"resumable\":true'))")
    page.goto("http://localhost/index.html")
    page.wait_for_function("location.hash==='#/move'")
    page.evaluate("history.replaceState(null, '', '#/toString')")
    page.reload()
    page.wait_for_function("location.hash==='#/move'")  # an unknown route falls back, never a blank page
    assert not errors, errors
    # F-229: the move an update paused goes on by itself, once, and only if the app says so.
    assert page.evaluate("window.started === undefined")
    page.evaluate("sessionStorage.setItem('continues', 'd1')")
    page.reload()
    page.wait_for_function("window.started?.plan === 'd1'")
    page.wait_for_function("location.hash==='#/move'")
    page.evaluate("sessionStorage.removeItem('continues')")
    page.reload()
    page.wait_for_function("location.hash==='#/move'")
    assert page.evaluate("window.started === undefined") and not errors, errors
    print("PASS a drafted plan opens on the home screen, a reload keeps the screen, only a started move opens Move")

    # F-95: chats are saved, survive a reload, list on the left of the console, and reopen.
    page.evaluate("sessionStorage.clear(); sessionStorage.setItem('fresh-asked','1'); sessionStorage.setItem('fresh-test','1'); localStorage.setItem('assistant','hermes'); localStorage.setItem('assistant-mode','agentic')")
    page.evaluate("history.replaceState(null, '', '#/console')")
    page.reload()
    page.evaluate("window.reply='Both accounts are connected. Which folder first?'")
    page.get_by_label("Message the agent").fill("Plan the Photos move")
    page.get_by_role("button", name="Send", exact=True).click()
    page.get_by_text("Both accounts are connected. Which folder first?").wait_for()
    page.reload()
    page.get_by_text("Both accounts are connected. Which folder first?").wait_for()
    open_chats = lambda: page.locator(".chattop").get_by_role("button", name="Chats").click()
    assert page.locator(".chattop h1").inner_text() == "Plan the Photos move"
    open_chats()
    chats = page.get_by_role("region", name="Saved chats")
    chats.get_by_text("Plan the Photos move").wait_for()
    chats.get_by_role("button", name="New chat").click()
    assert not page.get_by_text("Both accounts are connected. Which folder first?").count()
    page.evaluate("window.reply='Second answer.'")
    page.get_by_label("Message the agent").fill("Check my policies")
    page.get_by_role("button", name="Send", exact=True).click()
    page.get_by_text("Second answer.").wait_for()
    open_chats()
    assert chats.locator("li").count() == 2 and "Check my policies" in chats.locator("li").first.inner_text()
    chats.get_by_text("Plan the Photos move").click()
    page.get_by_text("Both accounts are connected. Which folder first?").wait_for()
    assert not page.get_by_text("Second answer.").count()
    open_chats()
    chats.get_by_role("button", name="Rename chat: Check my policies").click()
    chats.get_by_label("Chat title").fill("Policy review")
    chats.get_by_label("Chat title").press("Enter")
    chats.get_by_text("Policy review").wait_for()
    chats.get_by_label("Search chats").fill("folder first")
    page.wait_for_function("document.querySelectorAll('.chats li').length===1")
    assert "Plan the Photos move" in chats.locator("li").first.inner_text()
    chats.get_by_label("Search chats").fill("")
    page.wait_for_function("document.querySelectorAll('.chats li').length===2")
    chats.get_by_role("button", name="Remove chat: Policy review").click()
    page.locator("dialog").get_by_role("button", name="Remove chat").click()
    page.wait_for_function("window.deletedChat")
    page.wait_for_function("document.querySelectorAll('.chats li').length===1")
    assert not errors, errors
    print("PASS chats are saved, survive a reload, are listed under Chats, reopen and remove")
    # F-102: the agent and mode the window kept in localStorage moved into the app's settings once.
    assert page.evaluate("JSON.parse(sessionStorage.getItem('settings'))") == {"agent": "hermes", "mode": "agentic", "stored": True}
    # F-103: one dot above the box says whether the agent answers; the app pushes changes.
    open_chats()  # back to the conversation
    kept = page.locator(".chattop h1").inner_text()
    visit("calls")
    page.keyboard.press("Control+n")
    page.get_by_text("What do you want to move?").wait_for()
    open_chats()
    chats.get_by_text(kept).click()
    page.get_by_text("Both accounts are connected. Which folder first?").wait_for()
    health = page.locator("#main .composer .health")
    health.get_by_text("Hermes ready").wait_for()
    page.evaluate("window.events['agent-health'].forEach(f => f({payload: 'stopped'}))")
    health.get_by_text("Hermes is not running").wait_for()
    window_start = health.get_by_role("button", name="Start")
    window_start.click()
    page.wait_for_function("window.startedHermes && window.startedHermes.agentic === true")
    health.get_by_text("Hermes ready").wait_for()
    # A step the agent ran links to the screen that shows its result.
    page.evaluate("""(() => { const d = JSON.parse(sessionStorage.getItem('chats')); const id = sessionStorage.getItem('chat-last');
      d[id].messages.push({role:'assistant', text:'Ran Listing the source account', kind:'work', tool:'mcp_swytchdrive_scan_source'}); sessionStorage.setItem('chats', JSON.stringify(d)); })()""")
    page.reload()
    page.get_by_role("button", name="Open the scan").click()
    page.wait_for_function("document.querySelector('[data-go=inventory]').getAttribute('aria-current')==='page'")
    assert not errors, errors
    print("PASS settings moved to the app, agent health dot with Start, agent steps link to their screen")

    # A Drive name can carry a right-to-left override so "invoice\u202Efdp.exe" reads as a PDF.
    shown = page.evaluate("""import('./js/ui.js').then(({el, table}) => {
      const t = table(['Item'], [[{name: 'invoice\\u202Efdp.exe'}]]);
      const span = el('span', {title: 'a\\u2066b'}, 'Hindi क्\\u200Dष stays');
      return [t.querySelector('td').textContent, t.querySelector('td').title, span.title, span.textContent];
    })""")
    assert shown == ["invoice⟨U+202E⟩fdp.exe", "invoice⟨U+202E⟩fdp.exe", "a⟨U+2066⟩b", "Hindi क्\u200dष stays"], shown
    print("PASS hidden and direction-changing characters in names are shown, joiners kept")

    # F-190: history belongs to the Swytchcode account in use and is grouped by day.
    page.evaluate("""() => { const p = {done:4,total:4,failed:0,waiting:0}, at = d => new Date(Date.now() - d * 864e5).toISOString();
      window.otherCalls = 7;
      window.past = [{id:'m1',source:'a@example.org',dest:'b@example.org',at:at(1),recorded:true,resumable:true,names:['Photos'],progress:{...p,done:1}},
        {id:'m0',source:'a@example.org',dest:'b@example.org',at:'2026-11-02T10:00:00Z',recorded:false,resumable:false,names:['Work'],progress:p},
        {id:'g1',source:'a@example.org',dest:'b@example.org',at:at(1),recorded:true,resumable:true,mail:true,names:['label:work'],progress:{...p,done:2}}];
      window.mailLine = {id:'g2',source:'a@example.org',dest:'b@example.org',at:at(0),recorded:true,resumable:true,mail:true,names:[],progress:{...p,done:3}}; }""")
    visit("moves")
    page.get_by_text("History of test.", exact=False).wait_for()
    page.get_by_role("heading", name="Yesterday", exact=True).wait_for()
    page.get_by_role("heading", name="2026, account not recorded", exact=False).wait_for()
    # F-227: Gmail moves stand in the same list, without a file list of their own.
    page.get_by_role("button", name="Gmail", exact=True).wait_for()
    page.get_by_text("Gmail: label:work", exact=True).wait_for()
    assert page.get_by_role("button", name="Gmail: label:work", exact=True).count() == 0
    page.get_by_role("button", name="Photos to b@example.org", exact=True).click()
    page.get_by_text("Files of an earlier move: Photos to b@example.org, Yesterday.", exact=True).wait_for()
    visit("calls")
    page.get_by_role("heading", name="Today", exact=True).wait_for()
    page.get_by_text("7 requests belong to another Swytchcode account", exact=False).wait_for()
    visit("moves")
    page.get_by_role("region", name="Yesterday").get_by_role("button", name="Resume").first.click()
    page.wait_for_function("window.resumedPast === 'm1'")
    page.evaluate("window.pastFails = true")
    visit("moves")
    page.get_by_text("Earlier moves could not be read.", exact=True).wait_for()
    assert "synthetic-secret" not in page.locator("body").inner_text()
    page.evaluate("window.pastFails = false; window.past = undefined; window.mailLine = undefined; window.otherCalls = 0")
    print("PASS history: this account's moves and requests by day, an earlier move opens and resumes")
    # F-229: updates are offered only by a build that can check them, and installed only from the dialog.
    visit("settings"); page.evaluate(tab, "device")
    page.get_by_role("group", name="Version").wait_for()
    assert page.get_by_role("button", name="Check for updates").count() == 0
    page.evaluate("window.updates = 'offline'")
    visit("settings"); page.evaluate(tab, "device")
    check = page.get_by_role("button", name="Check for updates")
    check.click(); page.get_by_text("GitHub could not be reached.", exact=False).wait_for()
    page.evaluate("window.updates = 'newest'"); check.click(); page.get_by_text("This is the newest version.", exact=True).wait_for()
    page.evaluate("window.updates = 'new'"); check.click()
    box = page.get_by_role("dialog", name="Version 0.2.0 is ready")
    assert box.get_by_role("listitem").all_inner_texts() == ["Faster scans of large accounts", "Paste works on remote screens"]
    assert page.evaluate("window.installed === undefined")
    box.get_by_role("button", name="Install and restart").click()
    box.get_by_text("The update was not installed.", exact=False).wait_for()
    assert page.evaluate("window.installed.drive") is False and "synthetic-secret" not in page.locator("body").inner_text()
    box.get_by_role("button", name="Later").click()
    page.evaluate("window.updates = undefined")
    print("PASS updates: offered only where they can be checked, installed only from the dialog")
    # F-107 to F-109: integrity check, signed report, diagnostics export.
    visit("calls")
    state = page.locator("#log-state")
    state.get_by_text("Log is intact, 3 lines", exact=True).wait_for()
    assert "1 older lines" in state.get_attribute("title")
    page.get_by_label("Decision").select_option("ALLOW")
    page.wait_for_function("window.callsAsked.decision === 'ALLOW'")
    page.get_by_label("Search by ID").fill("item-1")
    page.get_by_label("Search by ID").press("Enter")
    page.wait_for_function("window.callsAsked.query === 'item-1'")
    page.locator("#main tbody .rowname").click()
    popup.get_by_text("drive.files.copy", exact=True).last.wait_for()
    press("Close", popup.locator(".dialogfoot"))
    press("Export", page.locator("#main"))
    popup.get_by_label("Format").select_option("jsonl")
    press("Export", popup)
    page.get_by_text("Saved to /data/swytchdrive/exports/calls.csv").wait_for()
    assert page.evaluate("window.exported") == ["export_calls", {"format": "jsonl"}]
    page.evaluate("window.chainCut = true")
    press("Check the log")
    page.get_by_text("Lines are missing from the log", exact=True).wait_for()
    page.evaluate("window.chainCut = false; window.chainBreaks = true")
    press("Check the log")
    page.get_by_text("The log does not add up at line 2", exact=True).wait_for()
    page.get_by_text("Lines 2 to 3", exact=True).wait_for()
    page.evaluate("import('/js/app.js').then(m=>m.go('verify'))")
    page.get_by_role("button", name="Save signed report").click()
    page.locator("dialog").get_by_text("report --verify", exact=False).wait_for()
    page.locator("dialog").get_by_role("button", name="Done").click()
    page.evaluate(tab, "device")
    press("View", setrow("Diagnostics"))
    press("Export for support")
    page.get_by_text("No emails, file names or keys are in it.", exact=False).wait_for()
    assert not errors, errors
    print("PASS every call: filter, search, detail, export, broken log; signed report and support file")

    # B8a: Data and privacy shows the data key's id (never the key) and makes a new one.
    page.evaluate(tab, "data")
    page.locator("#data-key").get_by_text("3f9a0c1d2e4b5a67", exact=True).wait_for()
    press("Make a new key")
    press("Make a new key", popup)
    page.get_by_text("New key made. 6 records were encrypted again.", exact=True).wait_for()
    page.locator("#data-key").get_by_text("8c21de07f4a9b310", exact=True).wait_for()
    assert not errors, errors
    print("PASS data key id in Settings and rotation")

    # UX-7: an account page tests, allows and removes storage without a terminal.
    page.evaluate("""window.endpoints=[{name:'archive',kind:'aws',bucket:'my-archive',region:'eu-west-1',path:'/d/endpoints/archive.toml',key_vars:['A','B'],keys_saved:true,approved:false},
      {name:'disk',kind:'local',bucket:null,region:null,path:'/d/endpoints/disk.toml',key_vars:[],keys_saved:false,approved:true}]""")
    visit("accounts")
    page.get_by_role("row", name="archive").get_by_text("Copy from", exact=True).wait_for()
    press("archive")
    setrow("Keys").get_by_text("Saved in this computer's keychain").wait_for()
    press("Test connection")
    page.get_by_role("heading", name="archive is connected").wait_for()
    popup.get_by_text("3 files seen", exact=True).wait_for()
    popup.get_by_text("Not tried", exact=True).wait_for()
    press("Allow copies", popup)
    setrow("Used for").get_by_text("Copy from or to", exact=True).wait_for()
    press("Stop copies to it", setrow("Used for"))
    setrow("Used for").get_by_text("Swytchcode blocks copies to it until you allow them.").wait_for()
    press("Replace keys")
    popup.get_by_label("Access key ID").fill("AKIAEXAMPLEEXAMPLE01")
    press("Save to keychain", popup)
    page.get_by_text("Enter both the access key ID and the secret access key, or neither.", exact=True).wait_for()
    popup.get_by_label("Secret access key").fill("wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY")
    press("Save to keychain", popup)
    page.get_by_text("Keys for archive saved in this computer's keychain.", exact=True).wait_for()
    assert page.evaluate("window.savedKeys") == {"name": "archive", "keyId": "AKIAEXAMPLEEXAMPLE01", "secret": "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY"}
    assert "wJalrXUtn" not in page.content(), "the key is not left in the page"
    page.evaluate("import('/js/app.js').then(m=>m.go('account',{name:'disk'}))")
    page.get_by_role("heading", name="disk").wait_for()
    assert not page.get_by_role("button", name="Add keys").count(), "local disk takes no keys"
    press("Remove", setrow("Remove"))
    press("Cancel", popup)
    assert page.evaluate("window.removedEndpoint") is None
    press("Remove", setrow("Remove"))
    press("Remove", popup)
    page.get_by_role("table", name="Accounts").wait_for()
    assert page.evaluate("window.removedEndpoint") == "disk" and not page.get_by_role("button", name="disk", exact=True).count()
    page.evaluate("window.endpoints=[]")
    assert not errors, errors
    print("PASS storage accounts: test, allow, stop, replace keys, remove asks first")

    # B6b: the run screen shows speed, time left and what it waits on; notifications only when unfocused, counts only.
    page.evaluate("""import('/js/state.js').then(m=>{m.S.job={id:'run1',source:'a@example.org',dest:'b@example.org',progress:{done:0,total:100,failed:0,waiting:0}}; m.S.running=true; m.S.progress=null;
      window.realNow = Date.now; window.shift = 0; Date.now = () => window.realNow() + window.shift;
      document.hasFocus = () => !window.away;
      return import('/js/app.js').then(a=>a.go('move'))})""")
    page.locator("#prog-wait").wait_for(state="attached")
    fire = "(p) => events.progress.forEach(fn => fn({payload: {failed:0, waiting:0, total:100, current:'tax-return-2025.pdf', ...p}}))"
    page.evaluate(fire, {"done": 2})
    assert page.locator("#prog-speed").inner_text() == "Measuring"
    page.evaluate("window.shift = 60000")
    page.evaluate(fire, {"done": 12})
    assert page.locator("#prog-speed").inner_text() == "10 items a minute", page.locator("#prog-speed").inner_text()
    assert page.locator("#prog-eta").inner_text() == "About 9 min left", page.locator("#prog-eta").inner_text()
    page.evaluate("window.shift = 60000 + 125000; import('/js/app.js').then(a=>a.go('move'))")
    page.get_by_text("No item finished for 2 min", exact=False).wait_for()
    page.evaluate("import('/js/notify.js').then(m=>m.askToNotify())")
    page.wait_for_function("Notification.permission === 'granted'")
    page.evaluate(fire, {"done": 12, "waiting": 3})
    page.get_by_text("3 items need you. The rest keeps going.", exact=True).wait_for()
    assert page.evaluate("window.notes") == [], "no notification while the window has focus"
    page.evaluate("window.away = true")
    page.evaluate(fire, {"done": 12, "waiting": 4})
    page.evaluate("events.finished.forEach(fn => fn({payload: {progress: {done:100,total:100,failed:0,waiting:0}, notes: []}}))")
    notes = page.evaluate("window.notes")
    assert [n[0] for n in notes] == ["Approval needed", "Move finished"], notes
    assert all(n[2] == "swytchdrive-move" and "tax-return" not in n[1] for n in notes), notes
    page.evaluate("events.failed.forEach(fn => fn({payload: 'synthetic-secret'}))")
    assert page.evaluate("window.notes.at(-1)[0]") == "Move stopped" and "synthetic-secret" not in page.evaluate("window.notes.at(-1)[1]")
    page.evaluate("Date.now = window.realNow")
    assert not errors, errors
    print("PASS run screen speed, time left, waits and desktop notifications (counts only, never while focused)")

    # B7b: at Google's daily copy limit the run says when it goes on and starts again by itself;
    # a resume says which item it picked up from.
    page.evaluate("""import('/js/state.js').then(m=>{m.S.running=false; m.S.progress={done:40,total:100,failed:0,waiting:0}; window.started=null;
      return import('/js/app.js').then(a=>a.go('move'))})""")
    page.evaluate("events['paused-until'].forEach(fn => fn({payload: {until: Math.floor(Date.now()/1000) - 58, message: 'Paused at Google\\'s 750 GB a day copy limit for b@example.org. Resume after 2027-01-01 00:00 UTC; the checkpoint is saved.'}}))")
    assert page.evaluate("window.notes.at(-1)[0]") == "Move paused"
    page.get_by_text("It starts again by itself at", exact=False).wait_for()
    page.wait_for_function("window.started && window.started.plan === 'run1'", timeout=10000)
    page.get_by_text("Resumed at item 41. The 40 before it were already done.", exact=True).wait_for()
    page.evaluate("""import('/js/state.js').then(m=>{m.S.running=false; window.started=null; return import('/js/app.js').then(a=>a.go('move'))})""")
    page.evaluate("events['paused-until'].forEach(fn => fn({payload: {until: Math.floor(Date.now()/1000) + 3600, message: 'Paused at the daily copy limit.'}}))")
    page.get_by_role("button", name="Do not restart by itself").click()
    page.get_by_role("button", name="Try again", exact=True).wait_for()
    assert page.evaluate("window.started") is None
    assert not errors, errors
    print("PASS daily copy limit pause starts again by itself, can be cancelled, and a resume names its item")
    # F-207: hours. A start outside them waits, runs when they come, pauses when they end and says so.
    page.evaluate("""(async()=>{ const h=await import('/js/hours.js'), {S}=await import('/js/state.js'), app=await import('/js/app.js');
      const at=(day,hm)=>new Date(`2026-12-${day}T${hm}:00`), night={...h.NONE,from:'22:00',to:'06:00'};
      const want=[[night,22,'23:00',true],[night,22,'05:59',true],[night,22,'06:00',false],[{...night,weekends:true},26,'12:00',true],[{...h.NONE,from:'09:00',to:'17:00'},22,'17:00',false],[{...h.NONE,start:+at(23,'22:00')},22,'23:00',false]];
      want.forEach(([v,d,hm,ok],i)=>{ if (h.allowed(at(d,hm),v)!==ok) throw `hours case ${i}`; });
      if (+h.nextStart(at(22,'12:30'),night)!==+at(22,'22:00')) throw 'next start';
      const now=new Date(), hm=m=>new Date(+now+m*60000).toTimeString().slice(0,5);
      window.jobBefore=S.job; window.started=null; h.saveHours({...h.NONE,from:hm(120),to:hm(180)}); S.running=false; S.progress=null;
      await app.go('move',{start:true,plan:S.job.id}); })()""")
    page.get_by_text("Keep this computer on, with SwytchDrive open.", exact=False).wait_for()
    assert page.evaluate("window.started") is None and page.evaluate("JSON.parse(localStorage.getItem('run-armed'))") == {"kind": "drive", "plan": "run1", "held": True}
    page.evaluate("""import('/js/hours.js').then(async h=>{ h.saveHours(h.NONE); await h.tick(); })""")
    page.wait_for_function("window.started && window.started.plan === 'run1'")
    page.evaluate("""(async()=>{ const h=await import('/js/hours.js'); const hm=m=>new Date(Date.now()+m*60000).toTimeString().slice(0,5);
      window.stopped=0; h.saveHours({...h.NONE,from:hm(120),to:hm(180)}); await h.tick(); })()""")
    assert page.evaluate("window.stopped") == 1 and page.evaluate("JSON.parse(localStorage.getItem('run-armed')).held") is True
    page.evaluate("""Promise.all([import('/js/hours.js'),import('/js/state.js')]).then(([h,{S}])=>{ h.disarm(); h.saveHours(h.NONE); S.running=false; S.job=window.jobBefore; })""")
    assert not errors, errors
    print("PASS a move waits for its hours, starts in them and pauses when they end")
    # F-209: a test copies a few files, checks them and lists the result; the full move starts from it.
    page.evaluate("""import('/js/state.js').then(async m=>{ window.jobBefore=m.S.job; window.started=null; const row=(i,s,c=true)=>({id:`t${i}`,path:`Photos/${i}.jpg`,action:'copy',status:s,size:'2 MB',checksum:c,note:null});
      window.trialRows=[row(1,'verified'),row(2,'verified',false)];
      window.trialView={id:'run1',source:'a@example.org',dest:'b@example.org',resumable:false,matched:2,groups:[{name:'Photos',items:90,skipped:0}],progress:{done:0,total:90,failed:0,waiting:0,trial_total:2,trial_done:0},rows:window.trialRows};
      m.S.running=false; m.S.progress=null; (await import('/js/app.js')).go('move',{start:true,plan:'run1',first:20}); })""")
    page.wait_for_function("window.started && window.started.first === 20")
    page.evaluate("events['progress'].forEach(fn => fn({payload: {done:1,total:90,failed:0,waiting:0,current:'x',trial_total:2,trial_done:1}}))")
    page.get_by_text("1 of 2 items", exact=True).wait_for()
    page.evaluate("events['finished'].forEach(fn => fn({payload: {progress:{done:2,total:90,failed:0,waiting:0,trial_total:2,trial_done:2}, notes:[]}}))")
    page.get_by_text("All 2 test files are right", exact=True).wait_for()
    page.get_by_text("Copied, no checksum", exact=True).wait_for()
    page.get_by_role("button", name="Start the full move").click()
    page.wait_for_function("window.started.first === null && window.started.plan === 'run1'")
    page.evaluate("import('/js/state.js').then(m=>{ m.S.running=false; m.S.trying=true; window.trialRows[1].status='mismatch'; window.trialRows[1].note='other content'; return import('/js/app.js').then(a=>a.go('move')); })")
    page.get_by_text("1 of 2 test files are not right", exact=True).wait_for()
    page.get_by_text("other content", exact=True).wait_for()
    page.evaluate("import('/js/state.js').then(m=>{ m.S.trying=undefined; window.trialView=null; m.S.job=window.jobBefore; })")
    assert not errors, errors
    print("PASS a test of a few files is checked before the full move")
    # F-158: a finished copy whose shares could not be taken back says so on the Move screen.
    page.evaluate("""import('/js/state.js').then(m=>{m.S.running=false; m.S.progress={done:5,total:5,failed:0,waiting:0,shares_left:2};
      return import('/js/app.js').then(a=>a.go('move'))})""")
    page.get_by_text("b@example.org can still open 2 originals", exact=True).wait_for()
    page.evaluate("""import('/js/state.js').then(m=>{m.S.progress={done:5,total:5,failed:0,waiting:0,shares_left:0};
      return import('/js/app.js').then(a=>a.go('move'))})""")
    page.get_by_text("Finished", exact=True).wait_for()
    assert page.get_by_text("can still open", exact=False).count() == 0
    assert not errors, errors
    print("PASS a finished copy names the read shares it could not take back")
    # F-199: copies that do not match are named first, and Copy again starts the move.
    page.evaluate("""window.started=null; window.wrong=[{id:'w1',path:'Photos/beach.jpg',action:'copy',status:'mismatch',note:'checksum differs',size:'2 MB',checksum:true},{id:'w2',path:'Photos/sun.jpg',action:'copy',status:'mismatch',note:"no longer at the destination, or in its Trash",size:'2 MB',checksum:true}];
      import('/js/app.js').then(a=>a.go('verify'))""")
    page.get_by_text("2 copies do not match their originals", exact=True).wait_for()
    page.get_by_role("cell", name="checksum differs", exact=True).wait_for()
    page.get_by_role("button", name="Copy again", exact=True).click()
    page.wait_for_function("window.started")
    assert page.evaluate("[window.copiedAgain, window.started]") == [{"ids": []}, {"plan": "run3", "first": None}]
    page.evaluate("import('/js/state.js').then(m=>{m.S.running=false})")
    # F-212: access the move could not give is one of the last steps; a refusal is named with its reason.
    page.evaluate("""window.trialView={id:'run4',source:'a@example.org',dest:'b@example.org',resumable:false,matched:0,rows:[],progress:{done:2,total:2,failed:0,waiting:0,shares_left:0,access_left:1},
      groups:[{name:'Photos',items:2,verified:2,copy:2,transfer:0,failed:0,waiting:0,mismatch:0,skipped:0,unhashed:0}]}; import('/js/app.js').then(a=>a.go('verify'))""")
    page.get_by_text("1 share is still missing.", exact=True).wait_for()
    page.get_by_role("button", name="Share now", exact=True).click()
    page.locator("dialog").get_by_role("cell", name="invalidSharingRequest", exact=True).wait_for()
    page.locator("dialog").get_by_role("button", name="Done", exact=True).click()
    page.evaluate("window.trialView=null; import('/js/state.js').then(m=>{m.S.job=null})")
    # F-203: a message whose import lost its answer waits for the person; each has three answers.
    page.evaluate("""window.mailJob={id:'mail1',source:'a@example.org',dest:'b@example.org',query:'',progress:{total:40,done:38,verified:0,failed:0,unsure:2,skipped:0},notes:[],unsure:[['m1','ab12@mail.example.org'],['m2',null]]};
      import('/js/state.js').then(m=>{m.S.accounts.source={email:'a@example.org'}; return import('/js/app.js')}).then(a=>a.go('mail'))""")
    page.get_by_role("heading", name="Did 2 messages arrive?", exact=True).wait_for()
    page.get_by_text("rfc822msgid:ab12@mail.example.org", exact=True).wait_for()
    assert not page.get_by_role("button", name="Resume import").count()
    page.get_by_role("button", name="It is there", exact=True).first.click()
    page.get_by_role("heading", name="Did 1 message arrive?", exact=True).wait_for()
    assert page.evaluate("window.settled") == {"ids": ["m1"], "found": "there"}
    page.get_by_role("button", name="Skip", exact=True).click()
    page.get_by_text("The import is finished.", exact=False).wait_for()
    page.evaluate("window.mailJob=null; import('/js/state.js').then(m=>{m.S.accounts.source=null})")
    assert not errors, errors
    print("PASS copies that differ can be copied again, and unsure mail is settled by the person")
    # Move lists every item; "Needs you" holds both decisions a move can wait on.
    page.evaluate("""import('/js/state.js').then(m=>{ const row = (id, path, status, note=null) => ({id, path, action:'copy', status, note, size:'10 KB', checksum:true});
      window.jobRows = [row('i1','Photos/2024/beach.jpg','placed'), row('i2','Work/plan <b>x.docx','failed','The file changed during the copy.'), row('i3','Tax/2025.pdf','waiting','Policy: ask first'), row('i4','Work/budget.xlsx','waiting')];
      window.ownership = {id:'AB12CD34', actor:'b@example.org', source:'a@example.org', rows:[{item:'i4', path:'Work/budget.xlsx'}]};
      m.S.running=false; m.S.progress={done:1,total:4,failed:1,waiting:2}; m.S.job={id:'run2',source:'a@example.org',dest:'b@example.org',groups:[{name:'Photos',items:1,skipped:0},{name:'Work',items:2,skipped:0}],progress:m.S.progress};
      return import('/js/app.js').then(a=>a.go('move'))})""")
    page.get_by_role("heading", name="Photos and Work to b@example.org").wait_for()
    ledger = page.locator("#ledger")
    ledger.get_by_role("button", name="plan <b>x.docx").click()
    page.locator("dialog").get_by_text("The file changed during the copy.", exact=True).wait_for()
    page.keyboard.press("Escape")
    page.get_by_role("button", name="Failed", exact=True).click()
    page.wait_for_function("document.querySelectorAll('#ledger tbody tr').length === 1")
    page.locator("#main").get_by_role("button", name="Needs you", exact=True).click()
    held = page.get_by_role("region", name="Held by a policy")
    held.get_by_text("1 file is held by a Swytchcode policy", exact=True).wait_for()
    held.get_by_text("Policy: ask first", exact=True).wait_for()
    assert page.locator("#nav .count").first.inner_text() == "2"
    owner = page.get_by_role("region", name="Files waiting for their new owner").first
    owner.get_by_role("button", name="Accept 1 file").click()
    page.locator("dialog").get_by_role("button", name="Not now").click()
    assert page.evaluate("window.accepted") is None
    owner.get_by_role("button", name="Accept 1 file").click()
    page.locator("dialog").get_by_role("button", name="Accept 1 file").click()
    page.get_by_text("Accepted 1 file. Resume the move to finish it.", exact=True).wait_for()
    assert page.evaluate("window.accepted") == {"review": "AB12CD34"}
    held.get_by_role("button", name="Retry 1 file").click()
    page.wait_for_function("window.started && window.started.plan === 'run2'")
    # Clean up: off until turned on, then one reviewed group at a time.
    page.evaluate("""import('/js/state.js').then(m=>{ m.S.running=false; const f = (i) => ({source:'s'+i, dest:'d'+i, path:`Photos/pic${i}.jpg`, md5:'0f'.repeat(16)});
      window.cleanup = {enabled:false, trashed:0, kept:0, source:'a@example.org', dest:'b@example.org', groups:[{id:'TR-01',folder:'Photos',review:'R1',files:[f(1),f(2)]},{id:'TR-02',folder:'Work',review:'R2',files:[f(3)]}]};
      return import('/js/app.js').then(a=>a.go('cleanup'))})""")
    page.get_by_role("heading", name="Clean up originals?").wait_for()
    page.get_by_role("button", name="Turn on", exact=True).click()
    page.get_by_role("button", name="Move to Trash", exact=True).click()
    page.locator("dialog").get_by_role("button", name="Cancel").click()
    assert page.evaluate("window.trashed") is None
    page.get_by_role("button", name="Move to Trash", exact=True).click()
    page.locator("dialog").get_by_role("button", name="Move 2 to Trash").click()
    page.get_by_text("1 original is in Trash", exact=True).wait_for()
    page.get_by_text("It changed after the copy", exact=True).wait_for()
    assert page.evaluate("window.trashed") == {"review": "R1"}
    page.get_by_role("button", name="Keep these", exact=True).click()
    page.get_by_text("No originals are left to clean up.", exact=False).wait_for()
    page.evaluate("window.cleanup.groups=[{id:'TR-03',folder:'Photos',review:'R3',files:[{source:'s1',dest:'d1',path:'Photos/pic1.jpg',md5:'0f'}]}]")
    assert not errors, errors
    print("PASS Move lists items and their details, Needs you takes both decisions, clean up asks for each group")
    # F-244: an error is a title, what to do and a code. The original text waits behind Details.
    raw = "swy exec drive.files.copy: Google returned HTTP 403: insufficientFilePermissions"
    page.evaluate("""raw => import('/js/state.js').then(m => { m.S.running = true; window.jobRows[1].note = raw;
      return import('/js/app.js').then(a => a.go('move')); })""", coded("E-107", raw))
    page.evaluate("raw => events.failed.forEach(fn => fn({payload: raw}))", coded("E-107", raw))
    stopped = page.locator("#main .problem")
    stopped.get_by_text("Google refused access", exact=True).wait_for()
    assert stopped.get_by_text("E-107", exact=True).is_visible() and not stopped.get_by_text(raw).is_visible()
    shot("error-move")
    stopped.get_by_text("Details", exact=True).click()
    assert stopped.get_by_text(raw).is_visible()
    shot("error-move-details")
    page.get_by_role("button", name="Failed", exact=True).click()
    page.locator("#ledger").get_by_text("Google refused access (E-107)", exact=True).wait_for()
    page.locator("#ledger").get_by_role("button", name="plan <b>x.docx").click()
    assert popup.get_by_text("E-107", exact=True).is_visible() and not popup.get_by_text(raw).is_visible()
    page.keyboard.press("Escape")
    # A toast has the same parts and stays while its details are open. A plain message is only itself.
    page.evaluate("e => import('/js/ui.js').then(u => import('/js/problem.js').then(p => u.say(p.problem(e), true)))", coded("E-900", "reading job.db: <b>invalid</b> type"))
    toast = page.locator("#live")
    toast.get_by_text("Unexpected error", exact=True).wait_for()
    assert not toast.get_by_text("invalid", exact=False).is_visible()
    toast.get_by_text("Details", exact=True).click()
    assert toast.locator("pre").inner_text() == "reading job.db: <b>invalid</b> type"
    page.wait_for_timeout(6300)
    assert toast.locator("pre").is_visible()
    page.evaluate("import('/js/ui.js').then(u => import('/js/problem.js').then(p => u.say(p.problem('region is required for this provider'), true)))")
    assert toast.inner_text() == "Region is required for this provider" and not toast.locator("details").count()
    # Every code is listed in Settings, and can be found by number or word.
    page.evaluate(tab, "device")
    press("View", setrow("Error codes"))
    listed = page.locator("#main tbody tr")
    listed.first.wait_for()
    assert "`" not in page.locator("#main tbody").inner_text()
    assert listed.count() == len(codes) >= 57
    shot("error-codes")
    page.get_by_label("Find a code or a word").fill("e-204")
    assert listed.count() == 1 and "Not enough space" in listed.first.inner_text()
    page.get_by_label("Find a code or a word").fill("nothing like this")
    page.get_by_text("No code matches.", exact=True).wait_for()
    assert not errors, errors
    print("PASS errors: title, fix and code first, original text behind Details, the list in Settings")
    # UX-8: axe-core (pinned in tests/vendor) checks WCAG 2.2 A and AA on every screen, in the
    # Agentic and Manual views, at 1280 px and at 640 px (what 200% zoom gives a 1280 px window),
    # and on the shortcuts dialog. Any violation fails the run.
    axe = Path("tests/vendor/axe-core/axe.min.js").read_text()
    def a11y(where):
        if not page.evaluate("!!window.axe"):
            page.add_script_tag(content=axe)
        found = page.evaluate("""axe.run(document, {runOnly: {type: 'tag', values: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa']}})
          .then(r => r.violations.map(v => `${v.id} (${v.impact}): ${v.nodes.slice(0, 3).map(n => n.target.join(' ')).join(' | ')}`))""")
        return [f"{where}: {v}" for v in found]
    found = []
    for width in (1280, 640):
        page.set_viewport_size({"width": width, "height": 800})
        for view in ("agentic", "manual"):
            page.evaluate(f"import('/js/state.js').then(m => m.setMode('{view}'))")
            for screen in ["console", "connect", "accounts", "inventory", "plan", "move", "verify", "cleanup", "mail", "pairs", "rules", "rule", "try", "policy", "history", "moves", "calls", "files", "settings"]:
                page.evaluate(f"import('/js/app.js').then(a => a.go('{screen}'))")
                page.locator("#main h1").first.wait_for()
                found += a11y(f"{screen} {view} {width}px")
            page.evaluate(tab, "device")
            press("View", setrow("Error codes"))
            page.locator("#main tbody tr").first.wait_for()
            found += a11y(f"error codes {view} {width}px")
    page.set_viewport_size({"width": 1280, "height": 800})
    page.locator("#main").focus()
    page.keyboard.press("?")
    page.get_by_role("heading", name="Keyboard shortcuts").wait_for()
    found += a11y("shortcuts dialog")
    page.keyboard.press("Escape")
    for f in sorted(set(found)):
        print("A11Y", f)
    assert not found, f"{len(found)} accessibility violations"
    assert not errors, errors
    print("PASS axe WCAG 2.2 AA: every screen in both views at 1280 and 640 px, and the shortcuts dialog")
    browser.close()
