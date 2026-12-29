# Changelog

All notable changes to Tiny Isle are documented here (Keep a Changelog format).

## [Unreleased]

### Added

- **Radius-5 island**: 91 tiles total, 4 radial channels × 5 tiles (20), **70 buildable tiles** (up from 24); route length 6.0; generator, validator, client route profile, channel strips, entrance rings, outer props, camera framing and the Sculta diorama base all derive from `ISLAND_RADIUS` / `ROUTE_LENGTH`.
- **Floating upgrade badges** (`ui/prompts.rs`): compact golden `↑` pills appear above every building whose next upgrade is affordable; hovering the building/badge or selecting the building expands them to `↑ 升级 Lv.N · X木 Y珠`; **clicking the badge upgrades immediately** without selecting first. Includes ease-out-back pop-in, soft chime on newly affordable, overlap nudging, modal/build-mode/autoplay hiding and hidden-blocker filtering.
- `UiAction::UpgradeBuilding(u32)`, `BtnStyle::UpgradeBadge`, HUD prompt layer, gold-highlighted inspector upgrade button; new tools `tools/gen_asset_sheets.py`, `tools/check_assets.py`, `tools/ci.ps1`, `tools/package.ps1`, `tools/autoplay_smoke.ps1`, `tools/gen_ui_textures.py`.
- **Endless Echo (无尽回响)**: once all 15 boons are owned in Endless Tides, wave clears no longer pause on an empty boon offer (which previously soft-locked the run). The sim grants +12 core HP (capped), +24 wood and +12 pearls, emits `SimEvent::EndlessEcho` (banner/toast/heal SFX), advances the wave index, generates the next endless wave and starts the next low tide immediately. New regression test `endless_echo_prevents_soft_lock_after_all_boons_are_owned`.
- **Battlefield telemetry**: during Rise/Peak/Fall the right-hand forecast adds `战场：剩余 X / 计划 Y` from `wave_remaining()` / `wave_total_spawns()`, updating live as enemies spawn, die, leak or are washed away.
- **Warden visuals x8**: `WaterUniform` and `water.wesl` now shade up to 8 active Warden dry bubbles / golden rings (was 4), matching gameplay where Warden count is uncapped; `env.rs` fills `ward0..ward7`.
- **Window mode**: `F11` or 设置 → 窗口模式 toggles borderless fullscreen (`WindowMode::BorderlessFullscreen(Primary)`) and windowed mode; the preferred mode persists in the profile and `apply_window_mode` remembers/restores the windowed size and re-centers on exit. Settings modal row added, `sync_modal_ui` key includes `fullscreen`, Help/Settings capture presets added.
- **Combat/UI QoL**: boon picker supports mouse or `1/2/3` (incl. numpad); active speed button (1×/2×/3×) highlighted; tutorial tip mentions roof `↑` one-click upgrades and `B` for the Ebb Horn; inspector starts at y=262 to leave room for the extra battlefield line; dev-only diagnostics for build mode/placement/badge upgrade clicks.
- **Adaptive window & UI scaling**: `fit_window_to_monitor` sizes/centers the initial window on the primary monitor; `update_ui_scale` scales the 1600×900 UI layout from the live window size (`fit_ui_scale`, 1360 logical width guard for narrow/4:3 screens); upgrade badges divide camera viewport coordinates by the active `UiScale`; `update_camera_fov` widens the vertical FOV up to 82° on narrow aspect ratios so the island is not cropped; new `--size WxH` dev flag; unit tests for both scale helpers (4 client tests total).

### Changed

- Range buffs across all levels: Harpoon 1.85/1.97/2.10; Mortar 2.45/2.57/2.70 with splash 0.72/0.80/0.88; Warden aura 1.85/2.10/2.35.
- **Compact HUD**: smaller text hint boxes — left resources 324 px wide (was 392), tutorial 324 px with 12.5 px body (was 392 / 15.5), forecast/inspector/manual 286 px wide (was 330) with 12–17.5 px type, top-right controls 40–60×34, bottom-right abilities 190×46, banner title 38 px; upgrade badges shrunk to 30×26 compact / 28 px expanded pills (max 220 px) at 13–15.5 px.
- Open tabletop: the round brass perimeter wall was removed. `prop_base_diorama` is now a low square walnut display table (13.6×13.6, brass corner studs and flat nameplate) with a circular 6.30-radius dark resin seabed inset; the water plane (clip radius 6.29, 15.0×15.0) sits directly on it. Playing camera 16.2 (zoom 9.5–23.0, pan ±3.4), attract camera 17.6.
- Rebalanced for the larger battlefield: waves 5–8 on all chapters field substantially larger mixed swarms (e.g. chapter 1 wave 7: 40 crabs / 11 brutes / 14 jellies / 5 shamans); harsh is now ×1.44 enemy HP, ×1.08 speed, ×1.00 starting resources, ×1.10 bounty.
- Geometry docs, art direction, architecture overview, README, screenshots, Sculta base render, contact sheets and blueprint regenerated.

### Removed

- The tall circular brass rim wall around the diorama edge (previously `rim` / `rim_band` in `prop_base_diorama`).

### Fixed

- Enemy facing direction sampled the route at a hard-coded `4.0` instead of `ROUTE_LENGTH`.
- Invisible hidden UI blockers no longer intercept world clicks.
- Selected build-bar card highlight was overwritten by generic button styling each frame; button styles now run first and HUD selection colors only override the active build card / speed button, preserving hover and pressed feedback.
- **Tide Mill Codex showcase**: the water wheel was a sibling `AttractIdle` entity, so the model turntable rotated the hull/axle away while the wheel stayed at a fixed world offset, making it look detached in the Codex. The body and wheel now share one rotating pivot as children (wheel local `(0.52, 0.52, 0)`), keeping the wheel keyed to the axle while the showcase spins. Render-only previews (`sculta/previews/bld_tide_mill*.sculta`) now draw the complete mill with its wheel for `docs/renders`; README/contact sheet/codex screenshot updated.
- `fit_window_to_monitor` could fight the borderless-fullscreen transition on startup (leaving an off-center monitor-sized window); it now skips geometry changes when the saved profile requests fullscreen.

## [0.1.0] - 2026-12-28

### Added

- **Tide-core gameplay**: one continuous tide loop (low → rise → peak → fall) drives construction, production, flooding, enemy assault and stranding cleanup.
- **Five buildings** (Driftwood Shed, Tide Mill, Harpoon Tower, Conch Mortar, Tide Warden) with 3 levels, 2 foundation raises, selling, target priorities and tide-native rules (stilt bonus, tidal double output, dry-zone aura).
- **Five sea creatures** (Spray Crab, Barnacle Brute, Glimmer Jelly, Coral Shaman, Abyssal Colossus boss with half-health split).
- **15 tide boons** offered three-at-a-time after every non-final wave.
- **Ebb Horn** active ability, low-tide pearl/driftwood pickups, early tide call bonus, core repair.
- **3 chapters × 8 waves** across Emerald Cove, Crimson Atoll and Frostveil Isle; 3 difficulties; endless tide mode after clearing the final chapter.
- **Bevy 0.20 client**: custom WESL water (tide level, warden dry bubbles, shimmering foam) and sky dome (painted gradients, clouds, sun/moon, stars), day/dusk/night lighting driven by water height, 3D diorama UI, chapter select, 3D codex, tutorial, pause/settings/help, result screens, autosave/continue.
- **Sculta asset library**: 50 GLBs generated from committed Sculta-Pipe sources (tiles, decor, diorama base, pickups, buildings with animated parts, enemies, projectiles), plus four-view previews and manifest.
- **Original audio**: synthesized day/night soundtracks, ocean ambience and 21 procedural SFX (CC0, generated by `tools/gen_audio.py`).
- **Engineering**: workspace split core/client, 20+ automated tests, balance bot (`cargo sim`), screenshot/autoplay dev harness, CI workflow, packaging script.
