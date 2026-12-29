# Architecture Overview

## Workspace

```
tiny_isle_core (lib + balance_report bin)   no Bevy, no I/O, deterministic
        ▲ Command / SimEvent
tiny_isle_game (bin tiny_isle)              Bevy 0.20.1 client
```

### `tiny_isle_core`

| Module | Responsibility |
|---|---|
| `hex` | Axial coordinates `(q,r)`, pointy-top layout, world spacing 1.0, `x = q + r/2`, `z = 0.866 r`, `Pos` ops |
| `map` | `IslandMap` built from chapter tiles + 4 radial channels, piecewise route heights |
| `tide` | `TidePhase`, `ISLAND_RADIUS = 5`, elevation constants (`[0.12, 0.38, 0.64, 0.92]`, centre 1.06), `ROUTE_LENGTH = ISLAND_RADIUS + 1.0 = 6.0`, and derived tile counters (`total_tiles() = 91`, `total_channel_tiles() = 20`, `total_buildable_tiles() = 70`) |
| `building` | `Building`, `TargetMode`, `MillState` |
| `enemy` | `Enemy`, `Projectile`, `Pickup` and kinds |
| `wave` | Flatten spawn groups into time-sorted spawns; endless wave generator |
| `boon` | `BoonId` enum and secondary tuning constants |
| `sim` | `GameSim`: `execute(Command) -> Result<Vec<SimEvent>, SimError>`, `step(dt) -> Vec<SimEvent>`, queries and helper contracts (`check_place`, `check_upgrade`, `check_raise`, `check_repair`, `check_horn`, `snapshot`, `from_snapshot`) |
| `save` | `Profile`, `Settings`, `RunSnapshot`, `RunStats`, schema versions and parsers |
| `balance` | `AutoPlayer` (tide-aware bot) + `run_campaign` report driver |
| `config` | Serde RON schemas and semantic validation for `balance.ron` and `chapters.ron` |

**Determinism & invariants**

- All timers are floats in seconds advanced by a fixed `1/60 s` step; the client accumulates real/virtual time and calls `Sim::step` at fixed steps. `AutoPlayer` and the client autoplay mode share the same code.
- RNG is a serializable SplitMix64 (`Rng`) stored in snapshots.
- No pathfinding search is required: each chapter defines four straight radial channels covering rings 5→1 plus the centre; route length 6.0 with a 1.0-tile lead-in from open water. Chapter validation (`config.rs`), the generator (`tools/gen_chapters_ron.py`), the client route profile (`game::route_y`), channel strips/entrance rings, sea stacks/buoy radius, base model and water shader uniform all derive from the same radius constant. Buildings never block enemies, so placement can never soft-lock a wave.
- Placement rules: tile exists, is buildable (not centre / not channel), has no building, is currently dry, and resources suffice.
- Dry-height and warden-protection helpers in `Sim` are the single implementation used by ticking, UI status, bot and tests.
- Events are data-only and cloneable; every `SimEvent` carries the ids/positions needed by the presentation layer.

### `tiny_isle_game`

| File | Responsibility |
|---|---|
| `main.rs` | CLI parsing (`--capture`, `--autoplay`, `--seed`, `--size WxH`), app setup, `fit_window_to_monitor` (initial window fitted to primary monitor, centered), `GameSet` schedule (`Input → Sim → Visual → Ui → Save`) |
| `data.rs` | Embedded `balance.ron` / `chapters.ron`, asset id registry, display names |
| `assets.rs` | One-time loading of fonts, 50 GLB `WorldAsset` scenes, audio, UI textures |
| `state.rs` | `AppState`, `UiAction`, `Modal`, `ScreenState`, `GameSession`, `GameplayVis`, `HudDirty`, `PointerState` |
| `flow.rs` | OnEnter/OnExit transitions and the central `handle_ui_actions` reducer |
| `game.rs` | Simulation stepping (`tick_simulation`), sim event presentation (`handle_sim_events`), run end detection, keyboard/mouse input, pointer raycast + UI capture, overlay/ghost/range/flood previews |
| `sync.rs` | Mirroring buildings, pickups, enemies, health bars, projectiles, water plane; procedural animation of wheels/turrets/barrels |
| `camera.rs` | Damped orbit rig, WASD/zoom/QE, attract orbit, codex spin, `update_camera_fov` / `fit_camera_fov` (keeps horizontal view on narrow windows by widening vertical FOV up to 82°) |
| `env.rs` | Biome palettes and the per-frame atmosphere blend (sky/water/sun/ambient/core light) |
| `shaders.rs` + `assets/shaders/*.wesl` | Custom water and sky materials |
| `vfx.rs` | CPU particle and ring pools (materials created at startup) |
| `audio.rs` | Looping music/ambience sinks with tide-driven crossfade, SFX helper |
| `save_io.rs` | Data directory resolution (`TINY_ISLE_DATA_DIR` override), atomic profile/run writes |
| `dev.rs` | Deterministic capture presets and real-client autoplay monitor |
| `ui/theme.rs` | Colours, button styles, builders (`spawn_text`, `spawn_badge`, `spawn_button_ex`, `spawn_modal_backdrop`) |
| `ui/hud.rs` | HUD spawn (including the prompt layer between vignette and panels), single-query `HudField` text driver, bar/colour drivers, boon chips, tutorial, inspector builder |
| `ui/prompts.rs` | Floating `UpgradePrompts` badges: per-frame affordability set, roof→viewport projection divided by active `UiScale`, compact/expanded pill state, overlap nudging, ease-out-back pop, hidden-state rules and click-to-upgrade buttons |
| `ui/menus.rs` | Main menu, chapter select, codex, pause/settings/help/boon/result modals |
| `ui/mod.rs` | `update_ui_scale` / `fit_ui_scale` (adaptive 1600×900 UI scaling, height-first with 1360 logical width guard), `on_activate` observer, button hover/press styling, screen rebuild, modal cache keyed by state, quality application |

**Frame flow**

1. `fit_window_to_monitor` (one-shot window sizing/centering), `update_ui_scale`, `update_camera_fov` run before `dev_runner`.
2. `dev_runner` (only with CLI flags) may set up a preset or start autoplay; then menu hotkeys, UI action reducer, pointer raycast, camera, gameplay keys/clicks.
3. Sim group: fixed-step stepping (+ bot in autoplay), sim event inbox drained into VFX/audio/banners/toasts/profile side effects, transient timers, run-end detection & profile recording, tutorial progress.
4. Visual group: world rebuild if dirty → sync buildings/pickups/enemies/projectiles → animate parts → damped water height → overlays/ghost/range/flood previews → particles/rings → attract spin → atmosphere → audio mix → quality preset.
5. UI group: rebuild menus/modal if key changed → HUD text/bars/colours/dynamic panels → `sync_upgrade_prompts` (ordered after HUD dynamics and before button styling) → button styling.
6. Save: write profile if dirty.

**Coordinate conventions**

- Sculta is Z-up; glTF export maps `(x, y, z)_sculta → (x, z, -y)_bevy`.
- Tile models: origin at the centre of the top surface, skirt extends 1.2 units down. Placed at `y = tile.elevation`.
- Tabletop geometry (constants retain the historical `BASIN_*` names): `shaders::BASIN_INNER_RADIUS = 6.30` is the radius of the circular dark resin seabed inset on the square `prop_base_diorama` walnut table; water clip radius 6.29, edge foam 6.10–6.28, water plane 15.0×15.0; island radius 5.0 is passed to the shader as `geo.w`. There is no raised perimeter rim.
- Building models: origin at the base centre; placed at `y = elevation + raises*0.26`. Plinth models are 0.26 / 0.52 tall and sit at `y = elevation`.
- Rotating parts: water wheel axle along +X at local `(0.52, 0.52, 0)` from the building base; harpoon head / mortar barrel point along local −Z and sit at `(0, head_height / barrel_height, 0)`.
- Turret yaw is computed so local −Z faces the target; barrels pitch about local X.

**UI picking & input gating**

- All interactive widgets are the 0.20 headless `bevy::ui_widgets::Button` with `Hovered` and our `ActionButton(UiAction)`. A single global observer receives `Activate` and pushes into `UiQueue`.
- World input is suppressed while the cursor lies inside any node tagged `UiBlocker` (panels, buttons, modal backdrops, card nodes). Hit testing uses `ComputedNode::contains_point` with physical cursor coordinates.
- Cursor rays are intersected with the tile-elevation plane iteratively (3 refinements) and mapped back through `Hex::from_pos`.
- Upgrade badges are regular `ui_widgets::Button` nodes carrying `ActionButton(UiAction::UpgradeBuilding(id))`; hidden badges (`Visibility::Hidden` while modals/build mode/off-screen) are ignored by the manual pointer blocker test, so they can never block world clicks while invisible.
- **Water Warden slots**: `WaterUniform` carries eight Warden descriptors (`ward0..ward7`), filled from `Sim::active_wardens().take(8)` in `env.rs`; `water.wesl` calls `ward_ring` for all eight, so five-to-eight active Wardens keep their dry bubbles and golden rings. Gameplay itself has no Warden count cap.
- **Endless Echo**: `Sim::finish_wave` checks `roll_boons(3)`. In endless mode, if the pool is empty (all 15 boons owned) it grants the `boon.rs` constants `ENDLESS_ECHO_WOOD/PEARLS/HEAL`, emits `SimEvent::EndlessEcho`, increments `wave_index`, generates the next endless wave, and calls `begin_low` directly instead of setting `awaiting_boon`. The client turns the event into a banner/toast/heal SFX, and `game.rs` never opens an empty boon modal. `hud.rs` also appends `sim.wave_remaining() / wave_total_spawns()` to the live forecast while a wave is in progress.

**Window adaptation**

- All UI is authored in a 1600×900 design space with edges and centre anchored. `fit_ui_scale(w, h) = max(min(w/1600, h/900), min(w/1360, h/900))` clamped to `[0.35, 1.75]`; `update_ui_scale` writes it into Bevy's `UiScale` every frame. At 16:9 and wider the height drives the scale (extra width becomes breathing room); 4:3 and narrower windows stop shrinking at a 1360-logical-pixel HUD width so text stays legible.
- `fit_window_to_monitor` sizes the initial window to at most 92% of the monitor's logical width / 90% of its logical height (never above 1600×900), centers it, and `WindowResizeConstraints` sets a 800×450 minimum. The window remains freely resizable afterwards.
- The 3D camera keeps the 35° vertical FOV at ≥16:9; below 16:9 `fit_camera_fov` widens it (capped at 82°) so the horizontal framing is preserved. Upgrade badges project through the camera and divide viewport pixels by `UiScale` so they remain aligned to roofs when the window is resized.\n- **Window mode**: `UiAction::ToggleFullscreen` (settings row → 窗口模式, or `F11` through `ui::menu_hotkeys`) flips `profile.settings.fullscreen`; `apply_window_mode` switches the primary window between `WindowMode::Windowed` and `WindowMode::BorderlessFullscreen(MonitorSelection::Primary)`, storing the windowed size and restoring/centering it on exit. The setting is persisted in the profile. `fit_window_to_monitor` skips its one-shot geometry change when the saved preference is fullscreen so borderless startup is not fought by a queued Centered position update.\n- **Modal/hotkey feedback**: settings modal cache key includes `fullscreen`; boon offers can be picked with `1/2/3` in `gameplay_input`; `update_button_styles` now runs before `update_hud_colors` so the active build card and 1×/2×/3× speed button get their selected colors without losing normal hover/pressed styling.

**Persistence**

- `SavePaths::resolve`: `TINY_ISLE_DATA_DIR` → `%APPDATA%\tinyisle\TinyIsle\data` → `./tiny_isle_save`.
- Atomic write = write `.tmp` then rename. Corrupt profiles fall back to defaults; corrupt snapshots are ignored.
- Autosave points: first tick of every Low tide (including run start) and immediately after choosing a boon. Results clear the run snapshot and update records/unlocks.
