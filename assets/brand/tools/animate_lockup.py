#!/usr/bin/env python3
"""Write the animated README lockups from the static ones. No third-party dependencies.

    python3 assets/brand/tools/animate_lockup.py

Files leave the block and wait at a gate, a cursor presses Approve, the gate opens and the name
follows the files. Without animation the drawing is the approved logo.
"""
from pathlib import Path
import re

LOGOS = Path(__file__).resolve().parents[1] / "logos"
LOOP, LEAVE = 9.0, 8.0  # seconds: loop length, start of the exit
CLICK = 2.75
RUN = CLICK + 0.3  # the gate is open
FILES = 5
ORANGE, DARK = "#F29424", "#161614"
OUT, IN, IO = "cubic-bezier(.2,.8,.2,1)", "cubic-bezier(.6,0,.9,.4)", "cubic-bezier(.65,0,.25,1)"
POP = "cubic-bezier(.3,1.6,.5,1)"
OPACITY_OFF = ' opacity="0"'


class Sheet:
    def __init__(self):
        self.css = []

    def add(self, *frames):
        """frames: (seconds, declarations[, easing to the next frame]). The first and last are held."""
        name = f"a{len(self.css)}"
        frames = [(0, frames[0][1]), *frames, (LOOP, frames[-1][1])]
        assert all(a[0] <= b[0] for a, b in zip(frames, frames[1:])), "frames must be in time order"
        body = "".join(
            f"{f[0] / LOOP * 100:.2f}%{{{f[1]}{';animation-timing-function:' + f[2] if len(f) > 2 else ''}}}" for f in frames)
        self.css.append(f"@keyframes {name}{{{body}}}.{name}{{animation:{name} {LOOP:g}s linear infinite both}}")
        return name


def tr(x=0.0, y=0.0, sx=1.0, sy=None):
    return f"transform:translate({x:.4g}px,{y:.4g}px) scale({sx:.3g},{sx if sy is None else sy:.3g})"


def on(d):
    return "opacity:1;" + d


def off(d):
    return "opacity:0;" + d


def tick(color):
    return f'<path d="M1798 323L1840 365L1915 278" fill="none" stroke="{color}" stroke-width="28"/>'


def build(static, light):
    ink = re.search(r'<path fill="([^"]+)"', static).group(1)
    letters = re.findall(r'<path fill="[^"]+" d="([^"]+)"', static)
    allow = "#2E9E66" if light else "#73D6A2"
    s, out = Sheet(), []

    # The name, left to right behind the last file.
    for i, d in enumerate(letters):
        t, away = RUN + 0.34 + i * 0.05, LEAVE + (len(letters) - 1 - i) * 0.025
        k = s.add((t, off(tr(-30, 60, 0.85)), OUT), (t + 0.2, on(tr(0, -12, 1.02)), "ease-in-out"), (t + 0.4, on(tr())),
                  (away, on(tr()), IN), (away + 0.2, off(tr(0, 60, 1, 0.2))))
        out.append(f'<path class="b {k}" fill="{ink}" d="{d}"/>')

    # The gate.
    k = s.add((1.0, off(tr(0, 0, 1, 0)), OUT), (1.3, on(tr())), (CLICK + 0.05, on(tr()), IO), (RUN, on(tr(0, 0, 1, 0))),
              (RUN + 0.01, off(tr(0, 0, 1, 0))))
    out.append(f'<rect class="b {k}"{OPACITY_OFF} x="1468" y="150" width="24" height="340" fill="{ORANGE}"/>')

    # The files queue, then run.
    leaves = [1.0 + i * 0.16 for i in range(FILES)]
    for i, t in enumerate(leaves):
        wait, go = 890 - i * 130, RUN + i * 0.04
        k = s.add((t - 0.01, off(tr(sx=0.4))), (t, on(tr(sx=0.4)), OUT), (t + 0.5, on(tr(wait))),
                  (go, on(tr(wait)), "cubic-bezier(.5,0,.8,.7)"), (go + 0.7, on(tr(2560))), (go + 0.8, off(tr(2700))))
        out.append(f'<path class="b {k}"{OPACITY_OFF} d="M390 254H456L490 288V386H390Z" fill="{ORANGE}"/>')

    # Approve, and the cursor that presses it.
    k = s.add((1.35, off(tr(sx=0.6)), POP), (1.7, on(tr())), (CLICK - 0.06, on(tr()), OUT), (CLICK, on(tr(sx=0.92)), POP),
              (CLICK + 0.2, on(tr())), (RUN - 0.05, on(tr()), IN), (RUN + 0.15, off(tr(sx=0.7))))
    pressed = s.add((CLICK, "opacity:0"), (CLICK + 0.06, "opacity:1"))
    out.append(f'<g class="b {k}"{OPACITY_OFF}><rect x="1650" y="230" width="410" height="180" rx="90" fill="none" stroke="{ink}" stroke-width="20"/>{tick(ink)}'
               f'<g class="{pressed}"><rect x="1640" y="220" width="430" height="200" rx="100" fill="{allow}"/>{tick(DARK)}</g></g>')
    k = s.add((1.75, off(tr(420, 260)), IO), (2.5, on(tr())), (CLICK - 0.06, on(tr())), (CLICK, on(tr(-8, -8, 0.85))),
              (CLICK + 0.15, on(tr())), (RUN + 0.05, off(tr(60, 60))))
    out.append(f'<path class="b {k}"{OPACITY_OFF} d="M1930 350V560L1980 512L2012 584L2048 568L2016 498H2086Z" fill="{ink}" '
               f'stroke="{"#FFFFFF" if light else DARK}" stroke-width="14" paint-order="stroke"/>')

    # The mark. Copying never empties the source, so the block only nods as each file leaves.
    gone = LEAVE + 0.35
    frame = s.add((0.05, "opacity:1;stroke-dashoffset:1", IO), (0.7, "opacity:1;stroke-dashoffset:0"),
                  (gone, "opacity:1;stroke-dashoffset:0", IO), (gone + 0.4, "opacity:1;stroke-dashoffset:-1"),
                  (gone + 0.41, "opacity:0;stroke-dashoffset:-1"))
    dash = s.add((0.4, off(tr(-60, 0, 0, 1)), OUT), (0.75, on(tr())), (LEAVE + 0.15, on(tr()), IN), (gone, off(tr(-60, 0, 0, 1))))
    nods = [f for t in leaves for f in ((t, tr(), OUT), (t + 0.06, tr(6, 0, 0.9), OUT), (t + 0.15, tr()))]
    block = s.add((0.5, tr(sx=0), POP), (0.85, tr()), *nods, (LEAVE + 0.1, tr(), IN), (gone, tr(sx=0)))
    out.append(f'<path class="{frame}" d="M320 180H580V460H60V180H321" fill="none" stroke="{ink}" stroke-width="40" pathLength="1" stroke-dasharray="1 1"/>'
               f'<rect class="b {dash}" x="140" y="300" width="120" height="40" fill="{ink}"/>'
               f'<rect class="b {block}" x="360" y="240" width="160" height="160" fill="{ORANGE}"/>')

    css = (".b{transform-box:fill-box;transform-origin:center}" + "".join(s.css)
           + "@media (prefers-reduced-motion:reduce){*{animation:none!important}}")
    return ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 2910 640" width="291" height="64" role="img" aria-label="SwytchDrive">'
            f"<style>{css}</style>{''.join(out)}</svg>\n")


if __name__ == "__main__":
    for name in ("lockup", "lockup-light"):
        (LOGOS / f"{name}-animated.svg").write_text(build((LOGOS / f"{name}.svg").read_text(), "light" in name))
