# Third-party Agent Skills (repository-local)

Installed: 2026-12-29
Location: `.opencode/skills/` (project-local, OpenCode discovers each `<name>/SKILL.md`)

All skills were shallow-cloned from GitHub, pinned at the commits below, statically scanned
(SKILL.md frontmatter, scripts for network/credential/destructive patterns; no suspicious
network or secret access was found), and copied without running any third-party installer.
License texts are kept in `_licenses/`.

## Sources

| Source repo | Commit | License | Skills installed |
|---|---|---|---|
| https://github.com/gamedev-skills/awesome-gamedev-agent-skills | `07bce98d05ba2a91b191a1e5fc543d9ea53dc6d1` | Apache-2.0 | `bevy-ecs`, `tower-defense`, `game-visuals`, `create-game-assets`, `shader-programming`, `procedural-gen`, `game-ui-ux`, `game-feel`, `performance-optimization` |
| https://github.com/EL4CTEO/blender-skills | `d26a1324ab74b5e1b952b1f7d5e776231d3aae8e` | MIT | `blender-core`, `blender-hardsurface-modeling`, `blender-retopology-uv`, `blender-texture-baking`, `blender-export-pipelines`, `blender-game-optimization`, `blender-stylized-npr` |
| https://github.com/majidmanzarpour/blender-game-skills | `f5a1a73aad4a75911185df76dcafd60b1a506c6d` | MIT | `blender-image-to-3d` |
| https://github.com/sunarya-thito/game-3d-modelling-skill | `8608af0bb4f369508dcae962ba574c017de712b7` | MIT | `game-3d-modelling-skill` (whole repo minus `.git`) |

## Skill map

### 3D modeling / Blender
- `blender-image-to-3d` — reference images → gated Blender modeling/asset pipeline.
- `game-3d-modelling-skill` — provider-neutral Blender Python modeling, surfacing, rigging,
  animation, validation, GLB export and engine handoff.
- `blender-core` — headless/MCP `bpy` operation and geometry-script conventions.
- `blender-hardsurface-modeling` — hard-surface props, machines and architecture.
- `blender-retopology-uv` — retopology and UV packing.
- `blender-texture-baking` — Cycles texture baking.
- `blender-export-pipelines` — GLB/FBX/USD export and re-import checks.
- `blender-game-optimization` — triangle/draw-call/texture budgets, LODs, collision proxies.
- `blender-stylized-npr` — stylized / cel shading, outlines, toon bands.

### 3D game development (Bevy / design)
- `bevy-ecs` — Bevy 0.20 ECS, systems, schedules, states, observers and headless tests.
- `tower-defense` — wave pacing, targeting, counter design, economy and wave-curve checker.
- `game-visuals` — lighting, materials, particles and rendering look.
- `create-game-assets` — art direction, asset sourcing/generation QA, provenance/licence records.
- `shader-programming` — shader techniques and GLSL/HLSL equivalents.
- `procedural-gen` — seeded generation, noise, layouts.
- `game-ui-ux` — HUD/menu flow, readability, scaling.
- `game-feel` — screen shake, hit-stop, easing, squash/stretch, knockback.
- `performance-optimization` — CPU/GPU profiling and frame-time fixes.

## Notes
- Blender is not installed on this machine at install time. The Blender skills require
  Blender 4.2+ (`blender-image-to-3d`), 4.2.5 LTS (`game-3d-modelling-skill` regression
  target), or 5.2/5.3 (`EL4CTEO/blender-skills`).
- The 9 game-development skills above work without Blender.
- License texts: `_licenses/awesome-gamedev-LICENSE.txt` (Apache-2.0 with `NOTICE`),
  `_licenses/EL4CTEO-blender-skills-LICENSE.txt`, `_licenses/majidmanzarpour-blender-game-skills-LICENSE.txt`,
  `_licenses/sunarya-thito-game-3d-modelling-skill-LICENSE.txt` (all MIT).
- `.opencode/` is tracked in the repository for project-local auto-discovery; the
  original license files are kept alongside in `_licenses/`.
