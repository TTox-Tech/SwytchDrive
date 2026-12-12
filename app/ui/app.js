// SwytchDrive UI. Talks to the Rust core only through invoke(); file names are always set
// with textContent, never as HTML.
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (s, el = document) => el.querySelector(s);
const $$ = (s, el = document) => [...el.querySelectorAll(s)];

const state = { accounts: {}, nodes: new Map(), boxes: new Map(), picked: new Set(), destFree: null };

function show(step) {
  $$("[data-screen]").forEach(s => (s.hidden = s.dataset.screen !== String(step)));
  $$("#steps li").forEach(li => {
    const n = Number(li.dataset.step);
    li.classList.toggle("done", n < step);
    li.classList.toggle("now", n === step);
  });
}
function fail(err) {
  const box = $("#error");
  box.textContent = String(err);
  box.hidden = false;
  setTimeout(() => (box.hidden = true), 9000);
}
async function call(cmd, args) {
  try { return await invoke(cmd, args); } catch (e) { fail(e); throw e; }
}
function el(tag, props = {}, ...kids) {
  const n = Object.assign(document.createElement(tag), props);
  n.append(...kids);
  return n;
}
const fmt = b => {
  const u = ["B", "KB", "MB", "GB", "TB"]; let i = 0;
  while (b >= 1024 && i < u.length - 1) { b /= 1024; i++; }
  return `${b >= 100 || i === 0 ? Math.round(b) : b.toFixed(1)} ${u[i]}`;
};

// 1. Swytchcode
$("#save-token").onclick = async () => {
  const t = $("#token").value;
  if (t) await call("save_token", { token: t });
  $("#token").value = "";
  $("#token-state").textContent = "Setting up SwytchDrive's Swytchcode project and safety rules…";
  await call("setup");
  show(2);
};

// 2. Accounts
$$(".card").forEach(card => {
  const account = card.dataset.account;
  $(".connect", card).onclick = async () => {
    const email = $("input", card).value.trim();
    if (!/^[^@\s]+@[^@\s]+$/.test(email)) return fail("Type the account's email first.");
    const link = await call("connect", { account });
    $(".info", card).replaceChildren(
      el("p", { className: "hint", textContent: "Finish signing in in your browser. If it didn't open, copy this link into it:" }),
      el("input", { value: link, readOnly: true, onclick: ev => ev.target.select() })
    );
    const until = Date.now() + 10 * 60 * 1000;
    while (Date.now() < until) {
      await new Promise(r => setTimeout(r, 3000));
      try {
        const a = await invoke("confirm", { account, email });
        state.accounts[account] = a;
        const info = $(".info", card);
        info.replaceChildren(
          el("p", { textContent: `✓ ${a.email}` }),
          el("p", { className: "hint", textContent: `${a.plan} · used ${a.used} (Drive ${a.drive}) · free ${a.free ?? "unlimited"}` })
        );
        if (account === "dest") state.destFree = a.free_bytes;
        $("#to-pick").disabled = !(state.accounts.source && state.accounts.dest);
        return;
      } catch (e) {
        if (String(e).includes("you typed")) { $(".info", card).textContent = ""; return fail(e); }
      }
    }
    fail("Sign-in timed out. Try Connect again.");
  };
});
$("#to-pick").onclick = async () => {
  if (state.accounts.source.email === state.accounts.dest.email) return fail("Account A and B must be different.");
  show(3);
  const top = await call("scan");
  $("#tree").replaceChildren(...top.map(n => renderNode(n)));
  updateFit();
};

// 3. Pick
function renderNode(n, insidePicked = false) {
  state.nodes.set(n.id, n);
  // Inside a ticked folder: shown ticked and locked, since the folder moves as a whole.
  const box = el("input", { type: "checkbox", checked: insidePicked || state.picked.has(n.id), disabled: insidePicked });
  state.boxes.set(n.id, box);
  let sub;
  box.onchange = () => {
    box.checked ? state.picked.add(n.id) : state.picked.delete(n.id);
    if (sub) $$("input[type=checkbox]", sub).forEach(b => { b.checked = box.checked; b.disabled = box.checked; });
    updateFit();
  };
  const label = el("span", { className: "name", textContent: n.name });
  const li = el("li", {}, el("label", {}, box, label, el("span", { className: "size", textContent: n.size })));
  if (n.folder) {
    sub = el("ul", { hidden: true });
    label.classList.add("folder");
    label.onclick = async ev => {
      ev.preventDefault();
      if (!sub.childElementCount) sub.append(...(await call("children", { folder: n.id })).map(c => renderNode(c, box.checked)));
      sub.hidden = !sub.hidden;
    };
    li.append(sub);
  }
  return li;
}
function updateFit() {
  const bytes = [...state.picked].reduce((s, id) => s + (state.nodes.get(id)?.bytes ?? 0), 0);
  const free = state.destFree;
  const pct = free == null ? 0 : Math.min(100, (bytes / Math.max(free, 1)) * 100);
  $("#fit-fill").style.width = `${pct}%`;
  $("#fit-fill").classList.toggle("over", free != null && bytes > free);
  $("#fit-text").textContent = `${state.picked.size} selected · ${fmt(bytes)} of ${free == null ? "unlimited" : fmt(free) + " free"} in Account B`;
  $("#to-review").disabled = state.picked.size === 0 || (free != null && bytes > free);
}
$("#agent-go").onclick = async () => {
  const ids = await call("agent_pick", { which: $("#agent").value, ask: $("#agent-ask").value, url: null, key: $("#agent-key").value || null });
  $("#agent-key").value = "";
  ids.forEach(id => { state.picked.add(id); const b = state.boxes.get(id); if (b) b.checked = true; });
  fail(`The helper picked ${ids.length} item(s). Items inside closed folders are counted on the Review screen.`);
  updateFit();
};
$("#to-review").onclick = () => { show(4); review(); };

// 4. Review
async function review() {
  const p = await call("plan", { select: [...state.picked], copy: $("#copy-mode").checked });
  const rows = [
    ["Folders to rebuild", p.folders], ["Files handed over", p.transfer], ["Files copied", p.copy],
    ["Space needed in B", p.needed], ["Free in B", p.free ?? "unlimited"], ["Kept spare", p.margin],
  ];
  const table = el("table", {}, ...rows.map(([k, v]) => el("tr", {}, el("th", { textContent: k }), el("td", { textContent: String(v) }))));
  const skipped = p.skipped.length ? el("details", {}, el("summary", { textContent: `${p.skipped.length} skipped` }), el("ul", {}, ...p.skipped.map(s => el("li", { textContent: s })))) : "";
  const verdict = el("p", { className: p.fits ? "ok" : "bad", textContent: p.fits ? "It fits." : "Not enough space in Account B. Upgrade its storage or pick less." });
  $("#plan").replaceChildren(table, verdict, skipped);
  $("#start").disabled = !p.fits;
}
$("#copy-mode").onchange = review;

// 5. Move
$("#start").onclick = async () => { show(5); await call("start_move"); };
$("#stop").onclick = () => { invoke("stop_move"); $("#move-text").textContent = "Pausing after the current file…"; };
$("#resume").onclick = async () => { $("#resume").hidden = true; $("#stop").hidden = false; await call("start_move"); };
listen("progress", ({ payload: p }) => {
  $("#move-fill").style.width = `${p.total ? (p.done / p.total) * 100 : 0}%`;
  $("#move-text").textContent = `${p.done} of ${p.total} done · ${p.failed} failed · ${p.waiting} waiting for approval`;
  $("#move-current").textContent = p.current;
});
listen("finished", ({ payload }) => {
  const p = payload.progress;
  $("#move-notes").replaceChildren(...payload.notes.map(n => el("li", { textContent: n })));
  const complete = p.done === p.total;
  $("#move-text").textContent = complete ? `All ${p.total} items moved.` : `${p.done} of ${p.total} done. ${p.failed} failed, ${p.waiting} waiting for approval.`;
  $("#stop").hidden = true;
  $("#resume").hidden = complete;
  $("#resume").textContent = p.failed || p.waiting ? "Retry the rest" : "Resume";
  $("#to-check").hidden = !complete;
});
listen("failed", ({ payload }) => { fail(payload); $("#stop").hidden = true; $("#resume").hidden = false; });
$("#to-check").onclick = async () => { show(6); $("#verify-text").textContent = await call("verify"); };

// 6. Check
$("#disconnect").onclick = async () => {
  await call("disconnect", { account: "source" });
  await call("disconnect", { account: "dest" });
  $("#verify-text").textContent = "Both accounts are disconnected.";
};

$$("[data-back]").forEach(b => (b.onclick = () => show(Number(b.dataset.back))));
invoke("has_token").then(has => { $("#token-state").textContent = has ? "A token is already saved. Continue, or paste a new one." : ""; });
show(1);

// Chat with the local assistant. Replies are plain text (textContent), like file names.
const chat = [];
$("#chat-form").onsubmit = async ev => {
  ev.preventDefault();
  const ask = $("#chat-ask").value.trim();
  if (!ask) return;
  $("#chat-ask").value = "";
  const add = (who, text) => $("#chat-log").append(el("li", { className: who, textContent: text }));
  chat.push(["user", ask]);
  add("user", ask);
  try {
    const reply = await call("agent_chat", { which: $("#agent").value, history: chat });
    chat.push(["assistant", reply]);
    add("assistant", reply);
  } catch { chat.pop(); }
};
