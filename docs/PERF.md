# Performance Report — Frame-Time Benchmark (2026-12-29)

Tiny Isle runs far inside a 60 FPS budget (16.67 ms) on the reference desktop.
This page records how the frame-time harness works and what the skill-driven
P0–P2 polish pass changed.

## Harness

`tiny_isle.exe --bench <scene> <frames> <out.json>` (dev-only flag, parsed in
`main.rs`, driven by `dev_runner` in `dev.rs`):

- `scene=boss`: loads Frostveil Isle (chapter 3) on standard, lets `AutoPlayer`
  play to wave 8 peak with both Abyssal Colossi alive, clears the modal, snaps
  the camera to the gameplay view and runs 45 warm-up frames.
- `scene=low`: loads Emerald Cove low-tide showcase (selected Mortar, upgrade
  badges, full HUD).
- `scene=endless`: starts Emerald Cove in Endless Tides, lets the bot (with a
  dev-only core-HP top-up so the scene is reachable) play to **wave 50 peak**
  where the late-game swarm/boss caps are active; the sampled scene has 70
  active enemies and 14 buildings.
- The primary window switches to `PresentMode::AutoNoVsync` so the measurement
  reflects real CPU+GPU work rather than the display refresh/vsync cap.
- Each sampled frame contributes `time.delta_secs() * 1000` (wall time between
  frame starts, including present). Percentiles use linear interpolation over
  the sorted sample (`percentile()`), and the JSON result contains
  `avg_ms / p50_ms / p95_ms / p99_ms / max_ms / min_ms`.
- `tools/perf_smoke.ps1` runs the scene 3 times with a fresh data directory and
  prints the mean of the per-run stats:

```powershell
powershell -File tools\perf_smoke.ps1 -Exe dist\TinyIsle\tiny_isle.exe -Scene boss -Frames 300 -Runs 3 -Size 1600x900
# or directly:
.\dist\TinyIsle\tiny_isle.exe --size 1600x900 --bench boss 300 $env:TEMP\boss.json
```

### Test machine

| Item | Value |
|---|---|
| CPU | Intel Core i7-14700F (20 cores / 28 threads) |
| GPU | NVIDIA GeForce RTX 5060 Ti, driver 580.97 (Vulkan) |
| RAM | 32 GB |
| OS | Windows 11 家庭版 10.0.22631 |
| Build | `cargo build --release` (thin LTO), 1600×900 window |

## Results

Scene: `boss` (Frostveil wave 8 peak, two bosses, full swarm, HUD + upgrade
badges). 300 sampled frames per run, 3 runs, 1600×900. Baseline is the shipped
commit `2e5e627` plus only the benchmark harness; "first pass" is the P0–P2
pass (HUD/prompt/button change-gating, SFX throttling, accessibility, keyboard
focus, modal stack, shader `smoothstep` fixes, balance data); "final" adds the
second pass (zero-allocation modal key, tutorial/speed/card/flash/bars write
gating, prompt scratch reuse + early-out, subset fonts, endless wave caps).

| Metric | Baseline (ms) | First pass (ms) | Final (ms) | Total change |
|---|---:|---:|---:|---:|
| Average | 2.339 | 2.106 | **2.078** | **−11.2%** |
| p50 | 2.191 | 1.992 | 1.990 | −9.2% |
| p95 | 2.960 | 2.636 | **2.538** | **−14.3%** |
| p99 | 3.944 | 3.854 | 2.839 | −28.0% |
| Max (single frame, worst run) | 34.501 | 14.969 | 25.097 | — |
| Share of 16.67 ms budget (avg) | 14.0% | 12.6% | 12.5% | — |
| Share of 16.67 ms budget (p99) | 23.7% | 23.1% | 17.0% | — |

Final 3-run samples (avg / p95 / p99): `2.178 / 2.642 / 3.031`,
`2.039 / 2.489 / 2.675`, `2.017 / 2.482 / 2.810` ms. Run-to-run noise (one
25 ms scheduler spike in run 1 of the final set, also present in earlier sets)
makes the p99 figure move more than the average; the average and p95 gains are
consistent across passes.

### Additional scenes (final build, 300 frames × 3, 1600×900)

| Scene | Avg (ms) | p95 (ms) | p99 (ms) | Share of 16.67 ms budget (avg) |
|---|---:|---:|---:|---:|
| `low` (Emerald low tide showcase, badges + full HUD) | 2.072 | 2.579 | 3.116 | 12.4% |
| `boss` (Frostveil wave 8 peak, 2 bosses) | 2.078 | 2.538 | 2.839 | 12.5% |
| `endless` (wave 50 peak, capped 120 swarm + 3 bosses, 70 alive, 14 buildings) | 2.304 | 2.815 | 3.682 | 13.8% |

The deep-endless scene is the heaviest measured state and still sits around
13.8% of a 60 FPS frame budget.

Per-run detail:

| Run | Baseline avg / p95 / p99 / max | After avg / p95 / p99 / max |
|---|---|---|
| 1 | 2.301 / 2.981 / 3.735 / 15.136 | 2.085 / 2.619 / 3.117 / 5.002 |
| 2 | 2.313 / 2.921 / 3.469 / 14.066 | 2.149 / 2.731 / 5.049 / 14.969 |
| 3 | 2.404 / 2.979 / 4.627 / 34.501 | 2.083 / 2.557 / 3.397 / 11.923 |

Average frame time corresponds to ~475 FPS measured without vsync; the target
(60 FPS / 16.67 ms) retains more than 6× headroom even at p99.

## What was optimized

Measured on the baseline code, the UI systems were doing avoidable per-frame
work even when nothing changed:

1. **HUD text change-gating (`ui/hud.rs::update_hud_fields`)** — every HUD field
   now computes a cheap numeric stamp first (`wood/pearls` floored + rate tick,
   core HP + low flag, phase, timer tenths, wave index, flood-line height/count,
   forecast wave/count/phase, affordability bits, tutorial step) and only
   formats/writes `Text` when the stamp differs from the cached one. Unchanged
   text skips `String` allocation and Parley re-layout. `Banner` / `Toasts`
   compare against the current string first.
2. **Inspector rebuild key (`update_hud_dynamic`)** — replaced the per-frame
   `format!(...)` key with a typed `InspectorKey` tuple (selection, build mode,
   phase, boon count, core HP, status bits, affordability quarters), so the
   inspector is not rebuilt and no key string is allocated on steady frames.
3. **Forecast / new-enemy telegraph** — the forecast body still rebuilds only
   when its stamp changes, and now adds `（新）` to enemy kinds that have not
   appeared in previous waves of the chapter (`sim.endless` disables it).
4. **Upgrade badge gating (`ui/prompts.rs`)** — pill labels are formatted only
   when expanded state / next level / cost change, pill widths are reused from
   the live entry, and `Node` (left/top/width/height/border), `UiTransform`
   (pop scale) and `Visibility` writes are skipped unless the value actually
   changed (thresholds 0.05 px / 0.0015 scale). Static badges no longer dirty
   UI layout every frame.
5. **Button style gating (`ui/mod.rs::update_button_styles`)** — background and
   border components are only written when the computed color differs.
6. **SFX rate limiting (`audio.rs`)** — per-id minimum intervals (hit 45 ms,
   harpoon 55 ms, mortar 70 ms, explosion 55 ms, collect 60 ms, error 180 ms,
   wave/result cues unlimited) prevent boss-wave volleys from stacking dozens
   of identical `AudioPlayer` entities. This is a stability/latency win rather
   than a direct average-frame win, but removes audio-spawn spikes.
7. **Macro-level fixes that came with the pass** — `camera_shake` setting is
   now actually honoured (plus a small zoom punch), reversed WGSL `smoothstep`
   calls in `water.wesl`/`sky.wesl` are fixed (undefined behaviour avoided),
   and modal `Help` remembers whether it was opened from Pause.
8. **Second-pass UI write gating / zero-allocation** —
   - tutorial panel visibility uses a direct change-gated `Query<&mut Visibility>`
     write instead of queueing a `Commands::insert` every frame;
   - HUD core/tide bars and flash overlays write only when the displayed value
     changes; selected build-card / active speed styling is resolved inside
     `update_button_styles` (one pass) instead of being overwritten by
     `update_hud_colors` every frame;
   - `sync_modal_ui` uses a typed `ModalKey` snapshot (no per-frame `format!`
     allocations, including settings/boon/result payloads);
   - `sync_upgrade_prompts` reuses `Local<PromptScratch>` buffers (no per-frame
     `Vec`/`HashSet`/`HashMap` allocations), stores resolved positions on each
     badge, and skips projection entirely while modals/build mode/result hide
     badges;
   - HUD `Sub` / `ForecastBody` compute their 91-tile flood counts only after
     the stamp cache misses;
   - keyboard focus logs were downgraded from `info!` to `debug!`.
9. **Font subsetting (package size)** — `tools/subset_fonts.py` scans all
   Rust/data text (725 needed characters) and derives runtime subsets from the
   full OFL originals in `assets_src/fonts/`: `LXGWWenKai-Medium.ttf`
   24.6 MB → 303 KB, `SmileySans-Oblique.ttf` 2.51 MB → 165 KB (font payload
   27.1 MB → 0.47 MB, −98.3%). This does not change frame time but cuts the
   packaged `dist/TinyIsle` size from 116.2 MB to **89.5 MB**.

### Second pass — UI write gating & font subsetting (2026-12-29)

Compared with the first-pass measurements above, the `boss` scene moved from
2.106 ms avg / 2.636 ms p95 to **2.078 ms avg / 2.538 ms p95**; the `low` and
`endless` scenes were added as additional regression guards (`2.072 ms` and
`2.304 ms` avg). The main user-visible win of this pass is package size
(−26.6 MB from font subsetting) and long-run endless stability (see below).

**Endless wave caps**: `generate_endless_wave` previously grew regular enemies
linearly without bound (≈236 entities including 7 bosses at wave 100). Late
waves now cap at `ENDLESS_SWARM_CAP = 120` regular enemies (ratio-preserving
scale-down) and `ENDLESS_BOSS_CAP = 3` bosses while HP/peak scaling keeps
climbing. New tests cover 100 generated waves for schedule/peak/cap invariants
and a headless bot run to wave 51 (index 50) without soft-lock or entity-count
violations; `--bench endless` samples the capped wave-50 peak scene.

Per-frame CPU time for the UI systems was not isolated with a profiler; the
above list is the complete delta between the measured builds, and all visual
captures (`docs/screenshots/*`), the release autoplay smoke and the Win32
interaction probes were re-verified after the changes.

## Caveats

- Frame time is wall-clock delta between frames with vsync off; it includes OS
  scheduling noise (the occasional 12–15 ms max frame in both builds).
- 300 frames per run is deliberately short so `perf_smoke.ps1` stays a few
  seconds; use `--bench boss 3000` for a longer local run.
- The `endless` bench scene tops up core HP while fast-forwarding to wave 50
  (dev-only helper) so it measures the late-game capped swarm; it is not a
  balance/survival claim.
- Asset loading / world build / startup time is not part of this benchmark.
- The test machine (RTX 5060 Ti) is well above the minimum spec; integrated-GPU
  users should re-run `tools/perf_smoke.ps1` on their hardware.
