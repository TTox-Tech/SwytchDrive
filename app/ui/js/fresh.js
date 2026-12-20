// Start fresh: sign both Google accounts out of this device, so the next person or session
// connects their own. Files in Google and local records are not touched.
import { el, button, quiet, dialog, say } from "./ui.js";
import { S } from "./state.js";

/** Ask once. `unfinished` keeps "Keep" as the first (focused) choice so a move can resume. */
export function offerFreshStart({ title = "Start fresh?", unfinished = false, onDone }) {
  const { source: a, dest: b } = S.accounts;
  const signOut = el("input", { type: "checkbox", id: "fresh-sign-out" });
  const out = el("p", { role: "status", className: "small" });
  const connected = [a && `A · ${a.email}`, b && `B · ${b.email}`].filter(Boolean);
  const keep = button("Keep these accounts", () => { d.close(); onDone?.(false); });
  // The button itself, not ev.currentTarget: that is null again once the first await returns.
  const fresh = button("Start fresh", async () => {
    fresh.disabled = true;
    out.textContent = "Signing out of Google…";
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
      onDone?.(true, signOut.checked);
    } catch (e) {
      out.textContent = String(e).startsWith("Not fully reset") || String(e).startsWith("Device busy") ? String(e) : "Could not reset. Check access and retry.";
      fresh.disabled = false;
    }
  }, { primary: !unfinished });
  const d = dialog({ title, body: [
    connected.length ? el("p", {}, "Still connected from last time:") : el("p", {}, "No Google account is connected."),
    connected.length ? el("ul", {}, ...connected.map(t => el("li", {}, el("code", {}, t)))) : null,
    unfinished ? el("p", {}, "A move is unfinished. Keep these accounts to resume it.") : null,
    el("p", { className: "quiet small" }, "Start fresh signs both Google accounts (Drive and Gmail) out of SwytchDrive. Nothing in Google is changed."),
    el("label", { className: "row", for: "fresh-sign-out" }, signOut, el("span", {}, "Also sign out of Swytchcode")),
    out,
  ], actions: unfinished ? [keep, fresh] : [fresh, keep] });
  return d;
}
