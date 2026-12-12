# SwytchDrive · C1 Classic

Open `preview.html` offline to inspect type, controls and policy states. Sample data only. No build or account required.

- Read `BRAND.md` for copyable rules or `SwytchDrive-Brand-Guide.pdf` for the visual reference.
- Copy `tokens/` and `fonts/` together. Import `tokens/components.css` and wrap the UI in `class="sd"`. It includes fonts and variables. Keep the supplied OFL notices with the font files.
- Use `logos/mark.svg` for the master, `logos/tray.svg` at 16–24 px and `logos/lockup.svg` for headers. The original Afacad wordmark is outlined. Use inline SVGs from `icons/` so currentColor inherits the foreground.
- Paste `copy/README-intro.md`, adapt the plural examples in `copy/en.json` and use `review/PR-checklist.md` with pull requests. A one-page PDF is included.
- Edit `tokens/tokens.json` first, mirror changes in CSS, and run `python3 tools/check.py` from the kit root. The script verifies default token parity, contrast, selected counts, SVG syntax and font paths. Re-export contrast.csv and update docs after color changes.

The app is Apache-2.0. Bundled fonts have separate SIL Open Font Licenses. The partner credit is typeset text. No third-party partner logo is included.
