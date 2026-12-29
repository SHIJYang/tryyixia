# Contributing to Tiny Isle

## Ground rules

- Rust edition 2024, toolchain verified on 1.101.0; run `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings` before sending changes.
- Keep the simulation deterministic: `crates/tiny_isle_core` must not depend on Bevy, wall clocks, files or global state. Randomness goes through `tiny_isle_core::Rng`.
- Gameplay values belong in `assets/data/balance.ron` or `assets/data/chapters.ron`; chapters are regenerated with `python tools/gen_chapters_ron.py` and validated by tests.
- Presentation code lives in `crates/tiny_isle_game`. UI code never mutates `Sim` directly: it enqueues `UiAction`s or `Command`s; results come back as `SimEvent`s.
- No `unsafe` in either crate (`#![forbid(unsafe_code)]`).

## Asset workflow

1. Edit the generators (`tools/gen_sculta_assets.py`, `tools/gen_chapters_ron.py`, `tools/gen_audio.py`) rather than generated files directly.
2. Rebuild assets with `powershell -ExecutionPolicy Bypass -File tools/build_sculta_assets.ps1 -Render`, then run `python tools/check_assets.py`.
3. Third-party resources are only allowed under OFL / CC0 / MIT / Apache-2.0. Add source URL, author, license and date to `docs/CREDITS.md` and keep the license text in `licenses/`.

## Commit style

Conventional Commits (`feat(core): ...`, `fix(ui): ...`, `art(sculta): ...`, `test: ...`, `docs: ...`). Keep one logical change per commit; do not commit `target/` or `dist/`.

## Quality gate

```powershell
. .\tools\dev_env.ps1      # on this machine; CI installs Rust itself
powershell -File tools/ci.ps1
powershell -File tools/autoplay_smoke.ps1   # needs a built release binary
```
