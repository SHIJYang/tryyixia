# Playtest & Balance Report

Date: 2026-12-28 · Build: `tiny_isle 0.1.0` (radius-5 + upgrade-badge revision), debug + release

## 1. Automated balance report (`cargo sim`)

`tiny_isle_core::balance::AutoPlayer` is a greedy tide-aware bot: it collects every pickup, shops at low tide, calls the tide early for the wood bonus, raises buildings that the next peak would flood, places the second shed/mill from wave 3, adds a warden from wave 1 and a second from wave 5, upgrades in priority order (mill → mortar → harpoon → warden → shed), and uses the Ebb Horn at peak when a tower is flooded or the boss nears the core. Boon priority: PearlGain > MillSurge > WardenRange > RaiseDiscount > MortarEcho > HarpoonForge > TideResonance > WardenChill > WaveStipend > MoonBlessing > EbbEcho > WhitecapTempo > LastStand > ExtraClam > ExtraDriftwood.

5 seeds per chapter/difficulty (`101, 202, 303, 404, 505`) on the radius-5 (91-tile / 70-buildable) maps:

| Chapter | Difficulty | Wins | Win % | Avg core HP % | Avg wave reached | Avg leaks | Avg time |
|---|---|---:|---:|---:|---:|---:|---:|
| 翠汐湾 emerald_cove | 悠闲 relaxed | 5/5 | 100% | 87.2 | 8.0 | 4.6 | 248 s |
| 翠汐湾 | 标准 standard | 5/5 | 100% | 79.2 | 8.0 | 7.4 | 248 s |
| 翠汐湾 | 严酷 harsh | 4/5 | 80% | 60.4 | 7.4 | 34.6 | 228 s |
| 赤礁环 crimson_atoll | 悠闲 | 5/5 | 100% | 81.2 | 8.0 | 13.8 | 248 s |
| 赤礁环 | 标准 | 5/5 | 100% | 81.6 | 8.0 | 24.2 | 248 s |
| 赤礁环 | 严酷 | 3/5 | 60% | 47.6 | 6.8 | 38.0 | 208 s |
| 霜雾屿 frostveil_isle | 悠闲 | 5/5 | 100% | 78.0 | 8.0 | 16.8 | 248 s |
| 霜雾屿 | 标准 | 5/5 | 100% | 76.4 | 8.0 | 24.4 | 248 s |
| 霜雾屿 | 严酷 | 2/5 | 40% | 25.2 | 6.0 | 39.6 | 180 s |

Design target: the bot should clear relaxed & standard reliably so a thoughtful human can as well; harsh should be noticeably tighter and get progressively harder across chapters. This holds: relaxed/standard are 5/5 on every chapter, while harsh is 80% / 60% / 40% with average cores 16–51 points below standard.

### Radius-5 tuning history

1. **Before radius 5 (radius-3 build)**: early economy tuning shifted upgrade/tower costs toward pearls, reduced crimson waves 4–5, and softened harsh to ×1.18 HP / ×1.06 speed / ×1.15 start / ×1.15 bounty; bot then cleared relaxed/standard 100% and harsh 100/80/100%.
2. **First radius-5 pass** (70 buildable tiles, route 6.0, +18% ranges): bot cleared all 9 groups at 100% with harsh core margins only 76–81% — the larger island made standard and harsh too similar and removed late-game pressure.
3. **Aggressive early+late wave increase**: raising waves 1–4 as well made the bot collapse at wave 3–4 (three buildings and two low-level towers could not stop 27+ enemies); those early changes were reverted.
4. **Final calibration**: keep waves 1–4 at the original learning curve, double/triple mixed swarm sizes in waves 5–8 (see `tools/gen_chapters_ron.py`), and set harsh to ×1.44 HP / ×1.08 speed / ×1.00 start / ×1.10 bounty. Intermediate ×1.55+ harsh broke the bot completely (0–2 wins), so ×1.44 was chosen as the steep-but-fair point.

Ranges were raised once and kept: Harpoon 1.85/1.97/2.10, Mortar 2.45/2.57/2.70 (splash 0.72/0.80/0.88), Warden aura 1.85/2.10/2.35. Damage, cooldowns and costs are unchanged. `chapters.ron` now holds 91 tiles per chapter with buildable level mixes 15/35/12/8, 18/27/16/9 and 23/17/22/8 (levels 0/1/2/3).

## 2. Real-client autoplay (`--autoplay`)

The client has its own autoplay monitor (`crates/tiny_isle_game/src/dev.rs`): it starts a normal run in the Bevy app with a fixed seed (`--seed 101` in the smoke script), drives `AutoPlayer` at 10× speed through the real `tick_simulation`, event presentation, VFX/audio systems and render pipeline, and exits with `AUTOPLAY_RESULT ...` after the result is recorded. Final run with the packaged release binary `dist/TinyIsle/tiny_isle.exe` via `tools/autoplay_smoke.ps1`:

```
[PASS] emerald_cove (24.2s)   outcome=Victory wave=8 core=80 boons=7 kills=272 leaks=7  seconds=249.2
[PASS] crimson_atoll (23.4s)  outcome=Victory wave=8 core=78 boons=7 kills=263 leaks=20 seconds=249.2
[PASS] frostveil_isle (23.2s) outcome=Victory wave=8 core=78 boons=7 kills=271 leaks=26 seconds=249.2
autoplay smoke OK
```

The fixed seed keeps runs comparable (real-time 10× frame pacing can vary the exact kill count by a few units); earlier random-seed runs also passed all three chapters (cores 80/74/84).

The packaged exe was also launched from an unrelated working directory (`%TEMP%\opencode`) with `--capture menu`, exiting 0 after rendering the 1600×900 frame, confirming assets resolve relative to the executable.

## 3. Functional verification

**Current build (radius 5, open tabletop, adaptive UI) — real renderer captures (`--capture ...` on the debug executable):**

- All nine presets complete at 1600×900: `main_menu`, `chapter_select`, `codex`, `gameplay_low`, `gameplay_peak`, `boon_picker`, `gameplay_boss`, `victory`, `defeat` (files in `docs/screenshots/`).
- `gameplay_low.png` shows the 91-tile island on the open square walnut tabletop (no circular perimeter wall), 70 buildable tiles, six affordable-building badges, the selected Mortar's expanded 28 px badge `↑ 升级 Lv.3 · 30木 32珠`, compact 30×26 `↑` pills on the other buildings, range overlay, the compact HUD (resources/boons/tutorial column 324 px, forecast/inspector/manual column 286 px, tide gauge 530 px) and the golden-highlighted inspector upgrade button.
- Compact HUD checks: resource panel no longer collides with the boon-chip panel (7 boons wrap into 2–3 chip rows ending above the tutorial at y=204); the tutorial body is 12.5 px (was 15.5); the inspector shrinks from 330→286 px and all status/stat lines from 14–14.5→12–12.5 px; action buttons stay inside the 268 px content width; top-right buttons are 40×34 / 60×34 and no longer wrap.
- `gameplay_peak.png` / `gameplay_boss.png` show rising water, Warden dry bubbles, wave-8 swarm forecast (36 crabs / 12 brutes / 12 jellies / 5 shamans / 2 bosses on Frostveil) and hidden badges during the result/boon modals.
- `boon_picker.png`, `victory.png` and `defeat.png` confirm modals cover the island while world/HUD remain stable.
- `chapter_select.png` shows Crimson Atoll on the square tabletop with the circular tide pool; `codex.png` shows the 3D elite Tide Mill turntable with its water wheel attached to the axle while the body rotates (shared pivot).

**Window adaptation matrix (debug build, `--size WxH --capture ...`):**

| Window | UI scale | Result |
|---|---:|---|
| 1600×900 | 1.000 | Reference layout; final screenshots |
| 1920×1080 | 1.200 | HUD enlarges, top-right buttons single-line, six badges stay glued to roofs |
| 1280×720 | 0.800 | Menu, low-tide showcase, boss wave all fit without clipping or overlap |
| 1024×768 (4:3) | 0.753 | Height-first scale with 1360 logical width guard; HUD columns fit, no wrap; wider camera FOV keeps whole island horizontal framing |
| 960×720 (4:3) | 0.706 | Same; panels anchored to corners/centre, extra vertical space shows more tabletop |

- `fit_ui_scale`, `fit_camera_fov`, prompt pill width and pop-curve helpers have unit tests.
- **Fullscreen / F11 verification (Win32 probes on the packaged release build `dist/TinyIsle/tiny_isle.exe`):** with a profile containing `fullscreen: true`, the game starts borderless fullscreen (`GetWindowRect = (0,0)–(1920,1080)`, client 1920×1080) and `--capture menu` produces a 1920×1080 frame at UI scale 1.2. With a bordered 1600×900 window, posting `F11` to the background window switches to (0,0)–(1920,1080) and persists `fullscreen:true`; posting `F11` again restores the centered 1600×900 window (160,90)–(1776,1029) and persists `fullscreen:false`.
- **Settings/Help screenshots:** `docs/screenshots/settings.png` shows the new 窗口模式 row (7 rows fit at 1600×900 and 1024×768); `docs/screenshots/help.png` shows the updated operations list (badge click, F11, boon keys 1/2/3).

**Earlier real-desktop interaction checks on the 37-tile build (controls and UI wiring unchanged in this revision):**

- Main menu → 开始航程 → chapter select → 启航·8潮 loads gameplay with fresh Low tide, 45 wood / 12 pearls / 100 core.
- Number key `1` enters build mode; hovering an exposed tile shows a ghost and clicking places a shed, deducting 15 wood and selecting it; clicking an empty tile shows terrain level, elevation, water level and next-peak safety.
- Tide advances automatically; enemies walk channels, flood low tiles, retreat strands survivors, wave clear opens the three-card boon picker, picking a boon starts the next Low tide and adds a chip under resources.
- `Esc` pauses, `Space`/`Esc` resumes, F1 help opens/closes, autosave `run.ron` restores via 继续航程, and settings persist.
- **Upgrade-badge click path (verified on the packaged release build)**: badges are `ui_widgets::Button` + `ActionButton(UiAction::UpgradeBuilding(id))` nodes observed by the global `on_activate` observer, so a click pushes the action into `UiAction::UpgradeBuilding(id)` and runs `exec_sim(Command::UpgradeBuilding { id })` (same path as the inspector button and `U`). End-to-end check without stealing the user's cursor: a prepared Low-tide `run.ron` containing a Shed at tile `(0,2)` was loaded via a Win32 `WM_LBUTTONDOWN/UP` click on 继续航程; after the compact roof badge appeared, a posted mouse click at its projected screen position (797, 516) produced the log line `upgrade badge click building=6 ok=true level=2`, confirming real UI picking → action queue → command execution. Appearance, expanded/hidden states and layout are also verified at five window sizes by real-renderer captures.

**Additional controls polish:** clicking 设置 → 窗口模式 toggles the same `UiAction::ToggleFullscreen` as `F11`; the settings modal rebuild key includes `fullscreen` so its label updates immediately. Boon modal subtitle/cards advertise `1/2/3`; `gameplay_input` maps Digit/Numpad 1–3 to `ChooseBoon` while the Boon modal is open. `update_hud_colors` runs after `update_button_styles`, so the active 1×/2×/3× speed pill and selected build card get selected styling while other buttons keep hover/press feedback.

## 4. Automated checks

- `cargo test --workspace`: 27 tests pass — 9 core unit tests, 14 core integration tests (config/map validity, tide phases, flooding + horn, mill tidal band, warden rules, economy, pickups, boons, snapshots, endless schedule, endless smoke run, **endless echo after all 15 boons prevents soft-lock**, full 3-chapter bot standard clear) and 4 client unit tests (badge pill width bounds, pop-animation curve endpoints, UI scale at common window sizes, camera FOV horizontal-view preservation).
- Sculta: 50/50 GLBs exported with `--strict` (WT=ok NM=0 B=0); `python tools/check_assets.py` passes: 50 GLBs, 24,730 triangles, 50 manifest entries, 21 SFX, fonts/audio/shaders/licenses present.
- `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` pass.
- `tools/build_sculta_assets.ps1 -Render` rebuilt all 50 GLBs, four-view previews and `asset_manifest.json`; `tools/gen_asset_sheets.py` rebuilt four contact sheets; `prop_base_diorama.svg` blueprint regenerated.
- `tools/package.ps1` produced `dist/TinyIsle/` (116.1 MB): release exe + `assets/` + `licenses/` + README/CREDITS.

## 5. Known limitations

- **Upgrade badges**: badges are projected in screen space below HUD panels, so a building whose roof lies under the left/right/top/bottom panels shows its badge under that panel (use selection + inspector/U instead). There is no 3D occlusion test against foreground buildings. Real UI click activation is verified by posted Win32 mouse messages (§3); physical mouse-input device tests were not automated.
- **Window adaptation**: the window is freely resizable down to 800×450. On very large 4K/high-DPI displays UI scale is capped at 1.75; on narrow portrait windows the 1360-logical-width guard keeps the HUD from overlapping, so HUD text becomes small. Initial window fit runs once against the primary monitor; multi-monitor drag does not re-fit the initial window. Resize duration of the live window was validated through the `--size` launch path, not by dragging the title-bar edge under OS automation.
- **Art**: deliberate cosmetic overlaps inside multi-part Sculta assemblies show as `PART_INTERSECTION` critique notices; exports remain strict-manifold. The base/scene uses pastel high-key lighting; there is no SSAO or depth-of-field.
- **Enemy damage feedback**: shown as HUD toasts/summary lines and hit VFX rather than per-hit floating 3D numbers.
- **Audio**: original procedural synthesis (no voice acting). ICU4X complex-script segmentation errors seen during earlier profiling are resolved by enabling Bevy's `complex_script_segmentation` feature.
- **Settings**: includes windowed/borderless-fullscreen mode (`F11`), quality preset (bloom intensity + shadow toggle), audio buses, camera shake and tutorial hints. Exclusive fullscreen with custom refresh/resolution selection is not exposed (borderless fullscreen is used instead).
- **Localization**: Simplified Chinese only (strings centralised in UI builders and `data.rs` display helpers).
- **Legacy files**: the old Cocos/JS files from earlier commits remain deleted in the working tree and are not referenced.
