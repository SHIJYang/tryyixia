# ADR 0003 — Sculta-Pipe generated asset library

- Status: accepted (2026-12-28)

## Context

Tiny Isle's art direction is a cohesive toy-diorama set: 4 elevation tiles × 3 biomes, biome decor, a brass-bound tabletop base, 5 buildings with animated parts and elite variants, 5 sea creatures, pickups and projectiles. Hand-modeling or binary DCC files would be opaque to review and hard to keep consistent.

## Decision

- Every 3D asset is authored in **Sculta-Pipe** (`sculta/assets/**/*.sculta`) and generated from shared Python templates (`tools/gen_sculta_assets.py`) with a single palette table and a shared `sculta/lib/prelude.sculta`.
- `tools/build_sculta_assets.ps1` prepends the prelude, runs `sculta eval --strict --critique --profile visual --scene`, exports GLB into `assets/models/<category>/`, renders four views into `docs/renders/`, and writes `assets/models/asset_manifest.json` (bytes + critique warning counts). Render-only showcase sources in `sculta/previews/` are evaluated without export when `-Render` is set (e.g. the complete Tide Mill with its attached wheel for the four-view preview).
- Assets are assembled from touching primitives (no fragile grazing booleans): tile cliff/band/rim/cap/inner stack; building parts share a base convention but leave animated parts as separate GLBs (wheel, harpoon head, mortar barrel, plinths) so Bevy can rotate/recoil them.
- A colour-lift curve (`_boost`) is applied inside the generator's `mat()` helper because Sculta previews show raw linear factors much brighter than tonemapped PBR in-engine.
- Sculta GLBs are committed so the game runs without Node/Sculta. CI optionally rebuilds them with pinned `sculta-3d@0.5.1` to verify reproducibility.

## Consequences

- 50 GLBs, all manifold (`WT=ok NM=0 B=0`) and strict-exported. Intentional decorative overlaps inside a single asset (e.g., wheel spokes meeting the hub, coral branches entering trunks, layered armor) appear as `PART_INTERSECTION` critique notices in the manifest; they are non-blocking and documented in the art direction notes.
- Pivots and axes are known precisely: Sculta `(x,y,z)` becomes Bevy `(x,z,-y)`, so model parts are positioned and oriented procedurally without per-asset metadata.
- Regenerating everything takes ~30 s; editing thousands of lines by hand is avoided by keeping geometry generators parameterised.
