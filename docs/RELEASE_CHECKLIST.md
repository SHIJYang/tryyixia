# Release Checklist — v0.1.0 (radius-5 + upgrade-badge + responsive/fullscreen revision)

Status: updated 2026-12-29 (see `docs/PLAYTEST.md` for commands, numbers and evidence).

## Build & packaging

- [x] `cargo fmt --all -- --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings`
- [x] `cargo test --workspace` (27 tests: 23 core + 4 client)
- [x] `python tools/check_assets.py`
- [x] `powershell -File tools/build_sculta_assets.ps1 -Render` reproduces 50 GLBs, previews and manifest
- [x] `python tools/gen_asset_sheets.py` rebuilds the four contact sheets
- [x] `powershell -File tools/package.ps1` → `dist/TinyIsle/tiny_isle.exe` + `assets/` + `licenses/` + README/CREDITS (116.1 MB)
- [x] Launch `dist/TinyIsle/tiny_isle.exe` from an arbitrary working directory (`--capture menu` outside the repo exits 0 and renders)

## Functional acceptance

- [x] Main menu: attract diorama, start / continue / codex / settings / quit buttons
- [x] Chapter select: three chapters, lock states, difficulty switch, launch, endless locked/unlocked states
- [x] Gameplay low tide: pickups clickable, build ghost + placement, upgrade / raise / sell, inspector stats
- [x] Gameplay tide cycle: visual water rise & fall, flooded buildings stop firing/producing, resume after ebb
- [x] Tide Mill tidal band, Warden dry bubble/discard ring, Ebb Horn, core repair
- [x] Forecast panel matches upcoming wave; flood preview overlay marks tiles below the peak
- [x] Three-card boon picker appears on non-final wave clear and grants the chosen boon
- [x] Victory / Defeat modals, stats, stars, next chapter unlock, endless unlock after Frostveil
- [x] Endless mode launches, records best wave, HUD shows ∞ wave counter
- [x] Codex tabs (buildings / enemies / manual / boons) + rotating 3D preview
- [x] Pause, Help, Settings (window mode, volumes, quality, shake, tutorial hints) and persistence of settings
- [x] Continue restores saved Low tide; results clear the snapshot
- [x] Tutorial checklist completes after first tide; Chapter 2/3 skip it
- [x] Radius-5 island (91 tiles / 70 buildable) renders on the open square walnut tabletop with circular resin inset and water shader, with no gaps/overflow and no circular perimeter wall
- [x] Window adaptation: 1600×900, 1920×1080, 1280×720, 1024×768 and 960×720 captures show scaled HUD, no clipping/overlap, preserved camera horizontal framing and correctly reprojected upgrade badges
- [x] Compact text hint boxes: left column 324 px, right column 286 px, smaller tutorial/forecast/inspector fonts, 30×26 / 28 px upgrade badges, boon chips clear the tutorial panel
- [x] Fullscreen / window mode: saved `fullscreen:true` starts borderless 1920×1080; posted `F11` switches windowed → borderless fullscreen → windowed restoring 1600×900 centered; settings row persists the preference
- [ ] Drag-resize the live window by its title bar on the target desktop (live per-frame `UiScale`/FOV update is implemented and verified at five launch sizes; interactive title-bar dragging remains a manual check)
- [x] Upgrade badges: appear when affordable, expand on hover/selection, hide under modals/build mode/boon/autoplay, nudge on overlap, inspector upgrade button gold highlight
- [x] Click an upgrade badge through real UI picking: posted Win32 mouse events on the compact badge after loading a snapshot produced `upgrade badge click building=6 ok=true level=2` (see PLAYTEST §3)

## Automated acceptance

- [x] `cargo sim` report matches `docs/PLAYTEST.md` (relaxed/standard 5/5; harsh 80% / 60% / 40%)
- [x] `powershell -File tools/autoplay_smoke.ps1` passes all 3 chapters on the packaged release client (seed 101)
- [x] Final captures reviewed: menu, chapters, codex, low, peak, boon, boss, victory, defeat, settings, help

## Repository hygiene

- [x] `docs/CREDITS.md` and `licenses/` complete (Smiley Sans OFL, LXGW WenKai OFL, CC0 notes for original assets/audio)
- [x] `docs/screenshots` contains only the eleven final curated captures (9 core + settings + help)
- [x] `docs/renders` contains 50 four-view previews + 4 contact sheets; `docs/blueprints` has 5 SVG blueprints
- [x] `assets/models/asset_manifest.json` corresponds to the current 50 GLBs
- [x] `.gitignore` excludes `target/`, `dist/`, Python caches; no secrets or machine-specific paths committed
- [x] CHANGELOG updated
- [x] All changes left uncommitted for user review (no git commit executed)
