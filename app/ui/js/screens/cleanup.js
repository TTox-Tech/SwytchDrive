// Clean up originals: off until turned on, then one reviewed group of up to 100 files at a time.
// Only copies with a matching checksum are offered; each file is checked again right before its call.
import { el, button, chip, call, quiet, busy, head, notice, table, dialog, n } from "../ui.js";
import { S } from "../state.js";
import { go } from "../app.js";
import { alertBox } from "./plan.js";
import { splitPath } from "./move.js";
import { showProblem } from "../problem.js";
import { t, plural } from "../strings.js";

let picked = null, report = null;

export default {
  async render(main) {
    const render = () => go("cleanup", { focus: false });
    const ci = await quiet("cleanup_info").catch(() => null);
    if (!main.isConnected) return;
    main.append(head(t("cleanup.title")));
    if (!ci) { main.append(notice(t("cleanup.verifyFirst"), "", button(t("cleanup.openVerify"), () => go("verify")))); return; }
    const status = el("p", { role: "status", className: "small" });
    const turn = on => ev => busy(ev.currentTarget, async () => { await call("cleanup_enable", { on }); render(); });
    if (!ci.enabled) {
      main.append(el("div", { className: "blank" }, el("h2", {}, t("cleanup.offTitle")), el("p", {}, t("cleanup.offText", { from: ci.source })), el("p", { className: "quiet" }, t("cleanup.offNote")),
        el("div", { className: "actions" }, button(t("cleanup.turnOn"), turn(true), { primary: true }), button(t("cleanup.back"), () => go("verify"))),
        ci.trashed ? el("small", {}, plural("cleanup.already", ci.trashed, { n: n(ci.trashed) })) : null));
      return;
    }
    main.append(el("div", { className: "sectionhead" }, el("p", { className: "quiet" }, t("cleanup.note", { from: ci.source })), button(t("cleanup.turnOff"), turn(false), { flat: true })));
    if (report) {
      const r = report;
      report = null;
      main.append(alertBox(r.stopped ? "pending" : "ok", plural("cleanup.done", r.trashed, { n: n(r.trashed) }), r.stopped ? t("cleanup.stopped", { why: r.stopped }) : r.kept_back.length ? plural("cleanup.kept", r.kept_back.length, { n: n(r.kept_back.length) }) : t("cleanup.restore")));
      if (r.kept_back.length) main.append(el("div", { className: "plain" }, table([t("scan.name"), t("cleanup.whyStayed")], r.kept_back.map(([path, why]) => [{ name: path }, { note: why }]), t("cleanup.stayed"))));
    }
    if (!ci.groups.length) { main.append(el("p", { className: "empty quiet" }, t("cleanup.none", { trashed: n(ci.trashed), kept: n(ci.kept) }))); return; }
    const g = ci.groups.find(x => x.review === picked) ?? ci.groups[0], k = g.files.length;
    picked = g.review;
    const keep = button(t("cleanup.keep"), ev => busy(ev.currentTarget, async () => {
      try { const kept = await call("cleanup_keep", { review: g.review }); status.textContent = plural("cleanup.keptNow", kept, { n: n(kept) }); picked = null; setTimeout(() => status.isConnected && render(), 800); }
      catch (e) { showProblem(status, e); }
    }));
    const trash = button(t("cleanup.trash"), () => {
      const yes = button(plural("cleanup.trashN", k, { n: n(k) }), ev => busy(ev.currentTarget, async () => {
        status.textContent = t("cleanup.moving");
        try { report = await call("cleanup_trash", { review: g.review }); d.close(); picked = null; render(); }
        catch (e) { d.close(); showProblem(status, e); }
      }), { primary: true });
      const d = dialog({ title: plural("cleanup.trashTitle", k, { n: n(k) }), body: [el("p", {}, t("cleanup.trashText", { from: ci.source })), el("p", { className: "quiet" }, t("cleanup.trashNote"))], actions: [button(t("plan.cancel"), () => d.close()), yes] });
    }, { primary: true, disabled: S.running });
    const files = list => table([t("scan.name"), t("move.folder"), t("cleanup.copy")], list.map(f => { const [name, folder] = splitPath(f.path); return [{ name }, { note: folder }, chip("ok", t("cleanup.matches"))]; }), t("cleanup.files"));
    const exact = () => { const d = dialog({ title: t("cleanup.files"), wide: true, body: [el("p", { className: "quiet small mono" }, `${g.id} · ${g.review}`),
      table([t("scan.name"), t("cleanup.originalId"), "MD5", t("cleanup.copyId")], g.files.map(f => [{ name: f.path }, el("code", {}, f.source), el("code", {}, f.md5), el("code", {}, f.dest)]), t("cleanup.files"))], actions: [button(t("scan.close"), () => d.close())] }); };
    main.append(el("div", { className: "groups" },
      el("nav", { ariaLabel: t("cleanup.groups") }, ...ci.groups.map(x => el("button", { type: "button", ariaCurrent: x === g ? "true" : null, onclick: () => { picked = x.review; render(); } }, el("strong", {}, x.folder), el("small", {}, plural("cleanup.nFiles", x.files.length, { n: n(x.files.length) }))))),
      el("section", { className: "box", ariaLabel: t("cleanup.files") }, el("div", { className: "boxhead" }, el("h2", {}, plural("cleanup.trashTitle", k, { n: n(k) })), el("div", { className: "actions" }, keep, trash)),
        files(g.files.slice(0, 8)), el("div", { className: "boxfoot" }, button(plural("cleanup.showAll", k, { n: n(k) }), exact, { flat: true }), status))));
  },
};
