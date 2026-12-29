# Release Checklist — v0.1.0 (radius-5 + upgrade-badge + responsive/fullscreen + P0–P2 quality pass)

Status: updated 2026-12-29 (see `docs/PLAYTEST.md`, `docs/PERF.md` and `docs/analysis/td_curve/README.md` for commands, numbers and evidence).

## Build & packaging

- [x] `cargo fmt --all -- --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings`
- [x] `cargo test --workspace` (47 tests: 26 core + 21 client)
- [x] `python tools/check_assets.py` (also verifies subset fonts, glyph coverage when fontTools is available, and full source fonts in `assets_src/fonts/`)
- [x] `python tools/subset_fonts.py --check` (725 needed glyphs; LXGW 303 KB covers all, Smiley Sans 165 KB; runtime payload 27.1 MB → 0.47 MB)
- [x] `powershell -File tools/build_sculta_assets.ps1 -Render` reproduces 50 GLBs, previews and manifest
- [x] `python tools/gen_asset_sheets.py` rebuilds the four contact sheets
- [x] `powershell -File tools/package.ps1` → `dist/TinyIsle/tiny_isle.exe` + `assets/` + `licenses/` + README/CREDITS (~89.5 MB after font subsetting)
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
- [x] Pause, Help, Settings (window mode, volumes, quality, 界面字号, 减弱闪烁, shake, tutorial hints) and persistence of settings; Pause → Help → Esc/Enter returns to Pause, F1 toggles Help
- [x] Keyboard focus on menus/modals/settings (arrows/WASD, Tab, Enter/Space, hover sync, focus trap, default focus, focus retained across Settings rebuilds) via headless ECS tests + background Win32 `PostMessage` probe on packaged release
- [x] UI size preference (紧凑/标准 115%/大 130%) and 减弱闪烁 wired to profile + `fit_ui_scale_with_pref`/`flash_alpha`; old profiles missing the fields load with defaults; 130% captures at 1600×900 / 1280×720 / 1024×768 fit without overlap
- [x] Forecast marks first-appearance enemy kinds with `（新）` (disabled in Endless Tides)
- [x] Tide Mill build mode preview: amber flood tiles + teal tidal sweet spots at the next peak (`--capture tidal`), green hover on sweet spots, sweet-spot placement toast, updated inspector legend
- [x] Core repair hotkey `C` (plus centre-tile button) with error toast; HUD manual and Help list updated
- [x] Tide readability P0: inspector 「下次高潮」 prediction line (safe margin / flooded / mill band / warden state), coral low-tide risk rings (`--capture risk`), conditional buff line (`--capture boss` shows 潮汐共鸣), greyed ability buttons when unavailable, build cards show 「需干燥地块」 outside Low tide
- [x] Peak-prediction invariant test matches live state at `sim.current_peak()` for wardens/raises/mills/Moon Blessing; conditional buff summary unit-tested
- [x] In-Playing RestartRun / PlayAgain / NextChapter reset `GameplayVis` and clear stale boon chips (`boon chips rebuilt count=3 → 0` probe, zero WARN/ERROR)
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
- [x] `powershell -File tools/autoplay_smoke.ps1` passes all 3 chapters on the packaged release client (seed 101; kills 272/269/271, cores 80/78/78)
- [x] Final captures reviewed: menu, chapters, codex, low, peak, boon, boss, victory, defeat, settings, help (focus ring visible; manifest `（新）` shown)
- [x] Tower-defense curve guard: `tools/td_curve_export.py` + `td_curve_check.py --strict` → 0 errors / 0 warnings on all 3 chapters (specs in `docs/analysis/td_curve/`); Crimson wave 6 = 36 crabs
- [x] Performance benchmark: `tools/perf_smoke.ps1` (300 frames × 3) baseline 2.339 ms avg / 2.960 ms p95 → final `boss` 2.078 ms avg / 2.538 ms p95, `low` 2.072 ms avg, `endless` wave-50 peak 2.304 ms avg (see `docs/PERF.md`)
- [x] Second-pass UI write gating / zero-allocation: tutorial visibility query, HUD bars/flash gating, selected card/speed style merged into `update_button_styles`, prompt scratch reuse + hidden early-out, typed `ModalKey`; visuals unchanged in re-captures
- [x] Endless long-run safety: 100-wave generator cap/peak/schedule test (regular ≤120, bosses ≤3) + bot run past wave 50 without soft-lock or entity overflow; `--bench endless` samples wave-50 peak (70 enemies / 14 buildings)

## Repository hygiene

- [x] `docs/CREDITS.md` and `licenses/` complete (Smiley Sans OFL, LXGW WenKai OFL, CC0 notes for original assets/audio)
- [x] `docs/screenshots` contains only the eleven final curated captures (9 core + settings + help)
- [x] `docs/renders` contains 50 four-view previews + 4 contact sheets; `docs/blueprints` has 5 SVG blueprints
- [x] `assets/models/asset_manifest.json` corresponds to the current 50 GLBs
- [x] `.gitignore` excludes `target/`, `dist/`, Python caches; no secrets or machine-specific paths committed
- [x] CHANGELOG updated
- [x] All changes left uncommitted for user review (no git commit executed)
