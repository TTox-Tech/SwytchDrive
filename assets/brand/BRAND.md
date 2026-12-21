# SwytchDrive · C1 Classic

TTox.Tech · Brand system 1.0 · Dark only · Application license Apache-2.0

Open preview.html locally. All asset paths below are relative to this kit.


## 1 · Brand core

**Move Drive files and Gmail between personal Google accounts with a local tool that checks every API call against your rules.**

Linux desktop and CLI first. Windows, macOS, Dropbox and Notion are planned. Version 1 covers Drive and Gmail between two personal Google accounts. The app runs locally and contacts provider APIs. Tokens stay in the OS keychain.

| Value | In practice |
| --- | --- |
| Control | Review the plan before a move and approve source deletions separately. |
| Evidence | Verify every file at the destination and record each outcome in the audit log. |
| Predictability | Hermes can suggest a plan, while deterministic code executes only what policy permits. |

| What we are | What we are not |
| --- | --- |
| A local desktop app and CLI | A hosted migration service |
| A tool for deliberate transfers | A continuous sync or backup daemon |
| A Swytchcode partner product | The Swytchcode policy engine itself |
| A deterministic mover with optional chat | An autonomous agent with delete access |
| Drive and Gmail for personal accounts in v1 | A claim of support for every provider today |

Swytchcode evaluates every API call. ALLOW permits an attempt. BLOCK stops it. APPROVE waits for a person. Source deletion always requires explicit approval after verification. A failed copy is an execution error, not a policy block.

## 2 · Color

| Token | Hex | Use | Avoid |
| --- | --- | --- | --- |
| ground | #161614 | App canvas and ink on orange | Progress or policy states |
| panel | #1D1D1B | Logs, dialogs and grouped controls | A selection cue on its own |
| line | #2E2D2B | Decorative 1 px dividers | Text, focus or required boundaries |
| text | #EFECE7 | Headings, values and body copy | Text on orange or semantic fills |
| quiet | #918E89 | Hints and control outlines | Reduced-opacity text or tiny warnings |
| action | #F29424 | Primary button fill and links | Success or approval states |
| allow | #73D6A2 | ALLOW or passed checks | Evidence a transfer finished |
| block | #FF8880 | BLOCK or a failed operation | Requests still awaiting a decision |
| pending | #F3D16D | APPROVE pending human review | Confirmation of approval |
| info | #89BFFF | Informational notes and focus rings | Permission to proceed |

Use only the text pairs below at full opacity. Links use an underline. An orange button takes ground text at 7.80:1. Off-white on orange fails at 1.97:1. Never set text on the line or semantic colors.

| Text | On ground | On panel |
| --- | --- | --- |
| text | 15.38:1 | 14.33:1 |
| quiet | 5.55:1 | 5.17:1 |
| action | 7.80:1 | 7.27:1 |
| allow | 10.24:1 | 9.54:1 |
| block | 7.84:1 | 7.30:1 |
| pending | 12.21:1 | 11.38:1 |
| info | 9.46:1 | 8.81:1 |

Use a 1 px quiet border on controls and a 2 px info focus ring with a 2 px dark gap. The line token measures only 1.32:1 on ground and 1.23:1 on panel. Keep it decorative.

WCAG 2.2 relative luminance, opaque sRGB. Test before rounding. Text minimum 4.5:1. Essential non-text cues minimum 3:1. Pair color with an icon and words. Treat APPROVE as a request until a person decides.

| State | Meaning | Token |
| --- | --- | --- |
| ALLOW | Policy permits this call. | allow |
| BLOCK | Policy denies this call. Explain why. | block |
| APPROVE | Waiting for a human decision. | pending |
| INFO | A neutral detail about the move. | info |

## 3 · Typography

Use Hanken Grotesk for reading and actions. Its proportional letters keep longer instructions compact. IBM Plex Mono aligns operational data. Keep Afacad 650 in the outlined C1 wordmark only. Never retype it.

| Role | Family | Weight | Size / line px | Use |
| --- | --- | --- | --- | --- |
| h1 | Hanken Grotesk | 700 | 32 / 40 | Page title |
| h2 | Hanken Grotesk | 650 | 24 / 32 | Section title |
| h3 | Hanken Grotesk | 600 | 20 / 28 | Dialog or panel title |
| body | Hanken Grotesk | 400 | 16 / 24 | Prose and instructions |
| small | Hanken Grotesk | 400 | 14 / 20 | Hints and metadata |
| label | IBM Plex Mono | 500 | 12 / 16 | Short labels and states |
| code | IBM Plex Mono | 400 | 14 / 20 | Logs, paths and commands |

Use mono for policy codes, paths, IDs, counts, commands and logs. Keep prompts, buttons, account names and error explanations in the UI face. Use 500 for labels and 600 for short CLI emphasis. Respect the user’s terminal font, palette and NO_COLOR. Plain text must retain every state.

Labels use 0.04em tracking. Use normal tracking elsewhere. Buttons use 16/24 at 600. Bundle the supplied local fonts and their OFL files.

## 4 · Logo

C1 Classic uses a drive enclosure as the toggle track. The orange square represents the active drive. The dash stays fixed. The symbol never indicates live status.

Let X equal the orange square’s side, 16 units in the 64-unit master. Keep at least X of empty space outside the visible lockup on all sides. Count existing transparent padding once. Fixed OS icon slots use the supplied canvas as is.

| Lockup | File in logos/ | Min width | Placement |
| --- | --- | --- | --- |
| Mark | mark.svg | 32 px | App icons and navigation |
| Tray | tray.svg | 16 px | Tray and favicon at 16–24 px |
| Horizontal | lockup.svg | 146 px | App headers, README and demos |
| Stacked | stacked.svg | 120 px | Splash screens and narrow panels |
| Maker | maker.svg | 204 px | About screen and project credits |
| Partner | partner.svg | 204 px | Partner demos and integration docs |

Use maker.svg for “by TTox.Tech” and partner.svg for “governed by Swytchcode”. Use only one credit per lockup. Use the -mono.svg variants on one-ink dark surfaces. Use an accessible name matching the full lockup.

1. Keep the approved C1 corners square.
2. Preserve proportions. Never stretch the frame.
3. Leave the knob on the right at its original size.
4. Keep the dash and its original spacing.
5. Use only the two supplied inks or off-white mono.
6. Skip shadows, gradients, glows and bevels.
7. Keep the mark off photos, busy fills and light surfaces.
8. Never animate the logo as a switch or fuse it with a partner mark. The one approved animation is lockup-animated.svg (lockup-light-animated.svg on light pages), for web pages and the README: files wait at a gate, Approve is pressed, the name follows them. It comes from tools/animate_lockup.py, and the static lockup replaces it under reduced motion.

### Master SVG

```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="64" height="64" role="img" aria-label="SwytchDrive">
  <path fill="#EFECE7" fill-rule="evenodd" d="M4 16H60V48H4Z M8 20H56V44H8Z"/>
  <rect x="14" y="30" width="12" height="4" fill="#EFECE7"/>
  <rect x="36" y="24" width="16" height="16" fill="#F29424"/>
</svg>
```

## 5 · Iconography

Use a 24 × 24 grid, 2 px stroke, square caps and miter joins. Use integer points, no fills and at least 1 px edge clearance. Default to 24 px in a 40 × 40 target. Inspect smaller renders at 100%. Keep the tray asset separate.

Inline the SVG to inherit currentColor. For decorative icons remove role and aria-label and set aria-hidden="true". Give icon-only buttons an accessible action name. Use the same state words in the CLI.

| Asset | Meaning |
| --- | --- |
| account.svg | Account |
| drive.svg | Drive |
| mail.svg | Mail |
| plan.svg | Plan |
| allow.svg | Allow |
| block.svg | Block |
| approve.svg | Review approval |
| verify.svg | Verify |
| pause.svg | Pause |
| resume.svg | Resume |
| log.svg | Audit log |
| settings.svg | Settings |
| keychain.svg | Keychain |
| transfer.svg | Transfer |
| retry.svg | Retry |
| delete.svg | Delete |
| assistant.svg | Assistant |
| info.svg | Information |
| error.svg | Error |
| export.svg | Export log |

## 6 · Motion

| Event | Duration | Easing | Behavior |
| --- | --- | --- | --- |
| Progress | 160 ms | linear | Interpolate between confirmed counts. With an unknown total, show the count alone. Never invent a percentage. |
| Transfer | 120 ms | out | Fade in a row marker once at the first event. Keep the row still and its labels fully visible. |
| Approval | 100 ms | out | Show the prompt and move focus immediately. Fade in its border only. Keep it open until the person decides. |
| Verification | 140 ms | out | Replace the pending glyph once with the result. Announce the text immediately. Keep failures visible until resolved. |

Out = cubic-bezier(0.2, 0, 0, 1). With reduced motion, set all four durations to 0 ms, disable smooth scrolling and retain focus, text and announcements. Use static output in the CLI.

## 7 · Voice and copy

1. Lead with the action and its object. Use “Review plan” instead of “Continue”.
2. Name the source, destination and item count before a change. Label the account role even when addresses look similar.
3. Keep policy, execution and verification separate. ALLOW means permitted. A verified count needs evidence.
4. For deletion, name what will be removed and where. Offer a clear way to keep the originals.
5. Write failures as fact, impact and next step. Omit secrets and full account identifiers from shared logs.
6. Use sentence case and plain verbs. Attribute suggestions to Hermes and decisions to Swytchcode or the person approving.

| Key | Context | English |
| --- | --- | --- |
| plan.review | Button | Review plan |
| transfer.start | Button | Start transfer |
| transfer.pause | Button | Pause transfer |
| transfer.resume | Button | Resume transfer |
| plan.empty | Empty state | No plan yet. Connect both Google accounts to preview what will move. |
| drive.blocked | Policy block | Swytchcode blocked this copy. Review the destination rule before retrying. |
| drive.error | Error | Couldn’t copy {file}. The source is unchanged. Check destination access and retry. |
| delete.request | Approval | Delete {count} verified files from {source}? The copies in {destination} will stay there. |
| delete.confirm | Destructive button | Delete {count} source files |
| transfer.verified | Success | Verified all {count} files in {destination}. The originals remain in {source}. |

Use plural templates for counts above one. For one file, use “1 verified file” and “Delete 1 source file”. Hide removal at zero. Substitute escaped, human-readable names. Offer “Keep originals” first and focus it by default.

### Taglines

1. Plan the move. Verify every file.
2. Switch accounts. Keep control.
3. Your accounts. Your rules.

### README intro · 50 words

SwytchDrive is an open source desktop app and CLI by TTox.Tech. It moves Google Drive files and Gmail messages between personal Google accounts. Review the plan locally, approve deletions, and verify every file. Swytchcode checks each API call against your rules. An audit log records the outcome of each transfer.

### Avoid

seamless, magic, magical, effortless, revolutionary, game-changing, frictionless, blazingly fast, next-gen, bulletproof, foolproof, guaranteed, zero risk, AI-powered, just, simply.

## 8 · Tokens and implementation

JSON is the source of truth. Join nested keys with hyphens and prefix --sd- for CSS. Space values are multiples of 4 px. Use 8 px inside controls, 16 px between related fields and 24 px around panels. Use 0 radius and no shadows. Z levels share one stacking context.

Load tokens/components.css for a scoped .sd wrapper, or import tokens/fonts.css and tokens/tokens.css separately. The standalone JSON and CSS use identical keys and values. The reduced-motion override applies in CSS only.

```html
<link rel="stylesheet" href="tokens/components.css">
<main class="sd">
  <section class="panel">
    <h2>Review transfer</h2>
    <button type="button" class="primary">Review plan</button>
  </section>
</main>
```

### JSON

```json
{
  "color": {
    "ground": "#161614",
    "panel": "#1D1D1B",
    "line": "#2E2D2B",
    "text": "#EFECE7",
    "quiet": "#918E89",
    "action": "#F29424",
    "allow": "#73D6A2",
    "block": "#FF8880",
    "pending": "#F3D16D",
    "info": "#89BFFF"
  },
  "font": {
    "ui": "\"Hanken Grotesk\", system-ui, sans-serif",
    "mono": "\"IBM Plex Mono\", ui-monospace, monospace"
  },
  "type": {
    "h1": {
      "family": "\"Hanken Grotesk\", system-ui, sans-serif",
      "size": "32px",
      "line": "40px",
      "weight": 700,
      "tracking": "0"
    },
    "h2": {
      "family": "\"Hanken Grotesk\", system-ui, sans-serif",
      "size": "24px",
      "line": "32px",
      "weight": 650,
      "tracking": "0"
    },
    "h3": {
      "family": "\"Hanken Grotesk\", system-ui, sans-serif",
      "size": "20px",
      "line": "28px",
      "weight": 600,
      "tracking": "0"
    },
    "body": {
      "family": "\"Hanken Grotesk\", system-ui, sans-serif",
      "size": "16px",
      "line": "24px",
      "weight": 400,
      "tracking": "0"
    },
    "small": {
      "family": "\"Hanken Grotesk\", system-ui, sans-serif",
      "size": "14px",
      "line": "20px",
      "weight": 400,
      "tracking": "0"
    },
    "label": {
      "family": "\"IBM Plex Mono\", ui-monospace, monospace",
      "size": "12px",
      "line": "16px",
      "weight": 500,
      "tracking": "0.04em"
    },
    "code": {
      "family": "\"IBM Plex Mono\", ui-monospace, monospace",
      "size": "14px",
      "line": "20px",
      "weight": 400,
      "tracking": "0"
    }
  },
  "weight": {
    "regular": 400,
    "medium": 500,
    "semibold": 600,
    "heading": 650,
    "bold": 700
  },
  "space": {
    "0": "0px",
    "1": "4px",
    "2": "8px",
    "3": "12px",
    "4": "16px",
    "5": "20px",
    "6": "24px",
    "7": "28px",
    "8": "32px",
    "9": "36px",
    "10": "40px",
    "11": "44px",
    "12": "48px",
    "14": "56px",
    "16": "64px",
    "20": "80px",
    "24": "96px"
  },
  "border": {
    "width": "1px",
    "style": "solid",
    "radius": "0",
    "default": "1px solid #2E2D2B",
    "control": "1px solid #918E89",
    "focus": "2px solid #89BFFF",
    "offset": "2px"
  },
  "z": {
    "base": 0,
    "sticky": 10,
    "menu": 20,
    "overlay": 30,
    "dialog": 40,
    "toast": 50,
    "tooltip": 60
  },
  "motion": {
    "progress": "160ms",
    "transfer": "120ms",
    "approval": "100ms",
    "result": "140ms",
    "linear": "linear",
    "out": "cubic-bezier(0.2, 0, 0, 1)"
  }
}
```

### CSS

```css
/* SwytchDrive C1 | use fonts.css alongside this sheet */
:root {
  color-scheme: dark;
  --sd-color-ground: #161614;
  --sd-color-panel: #1D1D1B;
  --sd-color-line: #2E2D2B;
  --sd-color-text: #EFECE7;
  --sd-color-quiet: #918E89;
  --sd-color-action: #F29424;
  --sd-color-allow: #73D6A2;
  --sd-color-block: #FF8880;
  --sd-color-pending: #F3D16D;
  --sd-color-info: #89BFFF;
  --sd-font-ui: "Hanken Grotesk", system-ui, sans-serif;
  --sd-font-mono: "IBM Plex Mono", ui-monospace, monospace;
  --sd-type-h1-family: "Hanken Grotesk", system-ui, sans-serif;
  --sd-type-h1-size: 32px;
  --sd-type-h1-line: 40px;
  --sd-type-h1-weight: 700;
  --sd-type-h1-tracking: 0;
  --sd-type-h2-family: "Hanken Grotesk", system-ui, sans-serif;
  --sd-type-h2-size: 24px;
  --sd-type-h2-line: 32px;
  --sd-type-h2-weight: 650;
  --sd-type-h2-tracking: 0;
  --sd-type-h3-family: "Hanken Grotesk", system-ui, sans-serif;
  --sd-type-h3-size: 20px;
  --sd-type-h3-line: 28px;
  --sd-type-h3-weight: 600;
  --sd-type-h3-tracking: 0;
  --sd-type-body-family: "Hanken Grotesk", system-ui, sans-serif;
  --sd-type-body-size: 16px;
  --sd-type-body-line: 24px;
  --sd-type-body-weight: 400;
  --sd-type-body-tracking: 0;
  --sd-type-small-family: "Hanken Grotesk", system-ui, sans-serif;
  --sd-type-small-size: 14px;
  --sd-type-small-line: 20px;
  --sd-type-small-weight: 400;
  --sd-type-small-tracking: 0;
  --sd-type-label-family: "IBM Plex Mono", ui-monospace, monospace;
  --sd-type-label-size: 12px;
  --sd-type-label-line: 16px;
  --sd-type-label-weight: 500;
  --sd-type-label-tracking: 0.04em;
  --sd-type-code-family: "IBM Plex Mono", ui-monospace, monospace;
  --sd-type-code-size: 14px;
  --sd-type-code-line: 20px;
  --sd-type-code-weight: 400;
  --sd-type-code-tracking: 0;
  --sd-weight-regular: 400;
  --sd-weight-medium: 500;
  --sd-weight-semibold: 600;
  --sd-weight-heading: 650;
  --sd-weight-bold: 700;
  --sd-space-0: 0px;
  --sd-space-1: 4px;
  --sd-space-2: 8px;
  --sd-space-3: 12px;
  --sd-space-4: 16px;
  --sd-space-5: 20px;
  --sd-space-6: 24px;
  --sd-space-7: 28px;
  --sd-space-8: 32px;
  --sd-space-9: 36px;
  --sd-space-10: 40px;
  --sd-space-11: 44px;
  --sd-space-12: 48px;
  --sd-space-14: 56px;
  --sd-space-16: 64px;
  --sd-space-20: 80px;
  --sd-space-24: 96px;
  --sd-border-width: 1px;
  --sd-border-style: solid;
  --sd-border-radius: 0;
  --sd-border-default: 1px solid #2E2D2B;
  --sd-border-control: 1px solid #918E89;
  --sd-border-focus: 2px solid #89BFFF;
  --sd-border-offset: 2px;
  --sd-z-base: 0;
  --sd-z-sticky: 10;
  --sd-z-menu: 20;
  --sd-z-overlay: 30;
  --sd-z-dialog: 40;
  --sd-z-toast: 50;
  --sd-z-tooltip: 60;
  --sd-motion-progress: 160ms;
  --sd-motion-transfer: 120ms;
  --sd-motion-approval: 100ms;
  --sd-motion-result: 140ms;
  --sd-motion-linear: linear;
  --sd-motion-out: cubic-bezier(0.2, 0, 0, 1);
}
@media (prefers-reduced-motion: reduce) {
  :root {
    --sd-motion-progress: 0ms;
    --sd-motion-transfer: 0ms;
    --sd-motion-approval: 0ms;
    --sd-motion-result: 0ms;
  }
}
```

## 9 · Contributor checklist


PR ______  Reviewer ______  Date ______

Mark each applicable item. Explain any skipped item in the PR.

### Identity

- [ ] Use C1 unchanged on ground or panel. Check clear space and minimum width.
- [ ] Spell SwytchDrive, TTox.Tech and Swytchcode exactly. Keep partner credit secondary.

### Color and controls

- [ ] Use named tokens, square corners and 1 px borders. Remove shadows and gradients.
- [ ] Check every text pair at 4.5:1 or higher. Use dark ink on orange.
- [ ] Use a visible focus ring. Pair every status with text and a distinct icon.

### Type and icons

- [ ] Load the bundled fonts locally. Use the type scale and 4 px spacing steps.
- [ ] Check 16 px tray art and 24 px icons. Give every icon button an accessible name.

### Transfer behavior

- [ ] Show source, destination, scope and counts before execution. Label Hermes suggestions.
- [ ] Test ALLOW, BLOCK and APPROVE. Require a separate decision for source deletion.
- [ ] Report verified counts from real results. Keep audit messages free of secrets.

### Motion and copy

- [ ] Test reduced motion and keyboard focus. Never dismiss approval requests on a timer.
- [ ] Use sentence case, specific verbs and actionable errors. Check the banned list.

### Evidence

- [ ] Attach a dark screenshot or CLI transcript with private data removed.
- [ ] Run python3 tools/check.py in the kit and record results. Note exceptions with a reason.

## References

- [WCAG text contrast](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html)
- [WCAG non-text contrast](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html)
- [Hanken Grotesk](https://github.com/google/fonts/tree/main/ofl/hankengrotesk)
- [IBM Plex Mono](https://github.com/google/fonts/tree/main/ofl/ibmplexmono)
- [Afacad](https://github.com/google/fonts/tree/main/ofl/afacad)
