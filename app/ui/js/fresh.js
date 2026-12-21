// Welcome back, and Start fresh: signs both Google accounts out of this device, so the next person
// or session connects their own. Files in Google and local records are not touched.
import { el, button, quiet, dialog, say, n } from "./ui.js";
import { S } from "./state.js";
import { t } from "./strings.js";

/** Confirm, then sign out. `onDone(signedOut)` runs only when it finished. */
export function offerFreshStart({ unfinished = false, onDone }) {
  const signOut = el("input", { type: "checkbox", id: "fresh-sign-out" });
  const out = el("p", { role: "status", className: "small" });
  const cancel = button(t("fresh.cancel"), () => d.close());
  // The button itself, not ev.currentTarget: that is null again once the first await returns.
  const fresh = button(t("fresh.start"), async () => {
    fresh.disabled = true;
    out.textContent = t("fresh.signingOut");
    try {
      const note = await quiet("start_fresh", { signOut: signOut.checked });
      S.accounts = { source: null, dest: null };
      S.scan = S.plan = null;
      S.nodes.clear();
      S.picked.clear();
      S.per = {};
      try { sessionStorage.removeItem("drive-email-source"); sessionStorage.removeItem("drive-email-dest"); } catch { /* storage off */ }
      if (signOut.checked) S.doctor = await quiet("doctor").catch(() => S.doctor);
      d.close();
      if (note) say(note);
      onDone?.(signOut.checked);
    } catch (e) {
      out.textContent = String(e).startsWith("Not fully reset") || String(e).startsWith("Device busy") ? String(e) : t("fresh.failed");
      fresh.disabled = false;
    }
  }, { primary: true });
  const d = dialog({ title: t("fresh.title"), body: [
    el("p", {}, t(unfinished ? "fresh.explainUnfinished" : "fresh.explain")),
    el("label", { className: "row", for: "fresh-sign-out" }, signOut, el("span", {}, t("fresh.swytchcode"))),
    out,
  ], actions: [cancel, fresh] });
  return d;
}

const bar = p => {
  const fill = el("div", { className: "fill" }), share = Math.floor(100 * p.done / p.total);
  fill.style.width = `${share}%`;
  return el("div", { className: "track", role: "progressbar", ariaLabel: t("fresh.progressLabel"), "aria-valuemin": 0, "aria-valuemax": 100, "aria-valuenow": share }, fill);
};

/** A new app session that finds Google still connected: carry on, or start fresh. */
export const welcome = {
  render(main, { onKeep, onFresh } = {}) {
    const { source: a, dest: b } = S.accounts, p = S.job?.progress;
    const unfinished = !!S.job?.resumable;
    document.title = `${t("fresh.welcome")} · SwytchDrive`;
    const row = (key, account) => account ? [el("div", {}, el("dt", {}, t(key)), el("dd", {}, account.email))] : [];
    main.replaceChildren(el("div", { className: "setup" }, el("img", { className: "lockup", src: "img/lockup.svg", alt: "SwytchDrive" }),
      el("h1", { id: "screen-title" }, t("fresh.welcome")), el("p", { className: "quiet" }, t(unfinished ? "fresh.unfinished" : "fresh.connected")),
      el("section", { className: "box card", ariaLabel: t("fresh.lastTime") },
        unfinished && p ? el("strong", {}, t("fresh.progress", { done: n(p.done), total: n(p.total) })) : null,
        unfinished && p?.total ? bar(p) : null,
        el("dl", {}, ...row("fresh.from", a), ...row("fresh.to", b))),
      button(t(unfinished ? "fresh.resume" : "fresh.continue"), () => onKeep?.(), { primary: true }),
      button(t("fresh.start"), () => offerFreshStart({ unfinished, onDone: signedOut => onFresh?.(signedOut) }))));
  },
};
