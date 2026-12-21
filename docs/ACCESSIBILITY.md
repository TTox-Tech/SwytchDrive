# Accessibility

Target: WCAG 2.2 level AA for the desktop window, keyboard only and with a screen reader.

## Contents

- [1. What CI checks](#1-what-ci-checks)
- [2. Release checklist: keyboard, Orca, zoom](#2-release-checklist-keyboard-orca-zoom)
- [3. Rules for new UI](#3-rules-for-new-ui)

## 1. What CI checks

`tests/desktop_smoke.py` runs [axe-core](https://github.com/dequelabs/axe-core) 4.14.1 (copied into `tests/vendor/axe-core`, checked against npm by `scripts/check_vendor.py`) with the `wcag2a`, `wcag2aa`, `wcag21a`, `wcag21aa` and `wcag22aa` rules on:

- every screen in the rail plus Settings, in the Agentic and the Manual view;
- at 1280 px wide and at 640 px wide, which is what a 1280 px window shows at 200% zoom;
- the keyboard shortcuts dialog.

Any violation fails the `browser` job. The same smoke test also walks the keyboard paths it covers (Alt shortcuts, `?`, Escape, focus after dialogs).

axe finds roughly a third to a half of WCAG problems. It cannot judge whether a label makes sense, whether the reading order matches the visual order, or how a screen reader announces live updates. That is what the release checklist is for.

## 2. Release checklist: keyboard, Orca, zoom

Run before every release tag, on the Linux build (WebKitGTK), with [Orca](https://orca.gnome.org/) on. Record the date, build and result in the release notes; a failed line blocks the release or gets a FIXES entry with the reason it waits.

**Keyboard only (unplug the mouse)**

- [ ] Tab reaches every control on Console, Connect, Scan, Plan, Move, Verify, Approvals, Audit log and Settings, in reading order, with a visible focus ring.
- [ ] "Skip to workspace" is the first Tab stop and moves focus to the screen.
- [ ] Alt+0 to Alt+8, Alt+J, Alt+P, Alt+R, `?` and Escape do what the shortcuts dialog says.
- [ ] No shortcut approves or starts a move; Approve and Start need Enter or Space on the button.
- [ ] A dialog traps focus while open and returns focus to the control that opened it.
- [ ] Wide tables (Plan, Move ledger, Audit log) take focus and scroll with the arrow keys.
- [ ] The agent's question form above the message box: every control (pills, switches, selects, key fields) works with Tab, arrows, Space and Enter; Skip and Send answer are reachable.

**Orca**

- [ ] Each screen announces its heading when opened.
- [ ] Rail buttons announce their name and "current page" for the open screen; step pills announce done, next or later.
- [ ] Chat: a new agent message and an inline Approve/Deny card are announced once, not repeated while text streams.
- [ ] Move: progress and "time left" are announced politely, not on every tick; a pause, stop or finish is announced.
- [ ] Key fields announce as password fields and never read the secret back.
- [ ] Error messages are announced when they appear and name what to fix.
- [ ] File names with hidden or direction-changing characters are read with the visible code, not reordered.

**Zoom and display**

- [ ] At 200% zoom nothing is cut off or overlaps, and no screen needs scrolling in two directions except wide tables.
- [ ] With "reduce motion" on in the desktop settings, nothing slides or pulses.
- [ ] Text contrast holds on the dark theme (axe checks this; spot-check the quiet grey on panels).

## 3. Rules for new UI

- Use real elements: `button`, `a`, `label` with `for`, `fieldset`/`legend` for groups, `table` with `th scope`.
- Every control has a visible label or an `aria-label` from `strings.js`.
- Status that changes on its own goes in a `role="status"` or `role="log"` region; don't move focus to it.
- A region that scrolls gets `tabindex="0"` and a name (F-150).
- Untrusted text with `textContent`, as everywhere else.
- Add the new screen or dialog to the axe pass in `tests/desktop_smoke.py`.
