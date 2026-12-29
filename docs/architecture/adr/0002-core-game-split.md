# ADR 0002 — Deterministic core crate separated from the Bevy client

- Status: accepted (2026-12-28)

## Context

The tide rules (flood thresholds, warden auras, milestone states, stranding, boons, boss split) need exhaustive tests and a balance bot. Putting them in Bevy systems would make them slow to test, non-deterministic and hard to tune.

## Decision

- `crates/tiny_isle_core` owns all rules, timers, RNG, level data parsing and save schemas; it has no Bevy or OS dependencies and `#![forbid(unsafe_code)]`.
- Communication is `Command` in / `SimEvent` out. Client-side systems never mutate simulation entities directly.
- Fixed 60 Hz simulation; the client accumulates real time × session speed (1–3×, or 10× in autoplay) and runs up to 16 steps per frame. When a wave is already cleared during a non-low phase, the client applies a 2.4× mop-up boost (purely cosmetic pacing; `Sim` itself is untouched by the boost beyond receiving more elapsed steps sooner).
- `AutoPlayer` lives in core and is reused by both the balance report and the client's `--autoplay` mode.
- Incommensurate or derived visuals (routes, dry status, turret targets, telemetry) are recomputed through read-only helpers on `Sim` instead of being duplicated.

## Consequences

- Core tests run headlessly in milliseconds; 22 tests cover hex math, tide cycle, flooding, warden rules, economy, pickups, boons, snapshots, endless schedule and a full bot-driven 3-chapter standard clear.
- Any rule change is automatically reflected in UI and bot because both call the same methods (`is_building_dry`, `mill_state`, `production_rates`, `check_place`, ...).
- The client can restore a run from `RunSnapshot` at Low tide without reconstructing any Bevy state.
