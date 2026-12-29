# Source assets (not shipped in `dist/`)

This folder keeps the unmodified originals needed to regenerate the small
runtime assets under `assets/`:

- `fonts/SmileySans-Oblique.ttf` (2.51 MB) and
  `fonts/LXGWWenKai-Medium.ttf` (24.6 MB) are the full OFL 1.1 fonts downloaded
  from the official releases listed in `docs/CREDITS.md`.
- `tools/subset_fonts.py` scans the Rust sources + `assets/data/*.ron`, writes
  the glyph manifest `tools/font_glyphs.txt` and rebuilds the runtime subsets
  (`assets/fonts/*.ttf`, ~0.5 MB total) that are bundled into the game.

```powershell
python -m pip install fonttools   # one-time build dependency
python tools/subset_fonts.py      # rebuild assets/fonts/*.ttf + glyph manifest
python tools/subset_fonts.py --check
```

The packaged `dist/TinyIsle/` copies only `assets/`, so these originals stay out
of the release zip while keeping regeneration reproducible offline.
