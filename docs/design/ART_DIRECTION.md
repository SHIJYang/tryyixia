# Tiny Isle · Art Direction

## Fantasy

A hand-crafted tabletop diorama: a tiny island resting on an open square walnut display table on a cartographer's desk, with its tide pool poured directly onto the tabletop — **no circular perimeter wall**. Everything is chunky, toy-like and readable from a 40–50° high-angle camera.

- **Materials**: painted wood, cream plaster, weathered stone, warm brass, teal slate, coral red and bioluminescent cyan/amber accents.
- **Silhouette first**: buildings read as a shed roof, a mill with a visible water wheel, a lantern post, a mortar shell or a harpoon bow at a glance.
- **Proportion**: hex spacing = 1.0 world unit; building footprints stay within `r ≤ 0.43` so the 0.50 tile inradius keeps a clean walkable rim; buildings are ~0.6–1.2 units tall, the core ~1.1, the boss ~1.0 wide.

## Three biomes

| Biome | Tiles | Decor | Water (day → night) | Sky (day/dusk/night) |
|---|---|---|---|---|
| Emerald Cove | emerald meadow, sandstone rim, cyan tide pools | round broadleaf trees, yellow flowers, mossy boulders | turquoise → deep teal | warm blue + peach horizon → violet dusk → indigo stars |
| Crimson Atoll | coral-red turf, basalt rim | coral trees with glowing bulbs, anemones | teal → indigo | dusty blue + coral horizon → magenta dusk → plum night |
| Frostveil Isle | frost moss, pale slate, snow caps | snow-striped pines, frost shrubs, ice shards | steel blue → deep cyan | pale blue → lilac dusk → navy aurora night |

Tide-driven lighting: low water = warm day; rise = golden dusk; peak = moonlit night; fall = back toward dawn. Emissive windows, lantern orbs, campfires, projectiles and bioluminescent creatures bloom at night; the central campfire light strengthens as it darkens.

## Sculta pipeline

- `sculta/lib/prelude.sculta` defines hexagon prisms and bottom-aligned boxes/cylinders/cones.
- `tools/gen_sculta_assets.py` emits 50 `.sculta` scripts from shared palettes and templates. A colour-lift curve in `mat()` compensates for Sculta preview's linear display base colours so PBR rendering keeps the toy palette readable in-engine.
- Every asset is exported with `--strict --critique --profile visual --scene`. Watertightness (`WT=ok NM=0 B=0`) is enforced; intentional multi-part contacts inside decorative assemblies (spokes meeting hubs, coral branches entering trunks, armor plates) may appear as `PART_INTERSECTION` lint info in `docs/renders` notes but never affect manifoldness or export.
- Preview renders live in `docs/renders/`; `tools/gen_asset_sheets.py` builds contact sheets `_contact_*.png` for tiles, environment, buildings and creatures; dimensioned blueprints live in `docs/blueprints/`.

## In-engine rendering choices

- **Water (`assets/shaders/water.wesl`)**: a single 15.0×15.0 plane whose geometry (clip radius 6.29, edge foam band, island radius 5.0) is fed via the `geo` uniform, discarding outside the circular resin inset so the water reads as a round pool on the square walnut tabletop. Soft swell colour fields, analytic ripple normal for glints, sparse foam ribbons, edge foam, `AlphaMode::Blend`, and up to eight Warden dry holes with golden ring glow. Height is damped toward the simulated water level. Shadows disabled.
- **Sky (`assets/shaders/sky.wesl`)**: inward-facing dome with a virtual-elevation remap so the downward-looking diorama camera still gets a painted zenith→horizon gradient behind the table. Four-octave value-noise cloud streaks, warm sun halo, moon disc and twinkling stars driven by the night factor. Shadows disabled (the dome encloses the scene and would otherwise black out the sun).
- **Lighting**: one shadow-casting directional sun/moon light (3 cascades, 26 m range), cool/warm `GlobalAmbientLight`, one warm point light above the core. HDR camera, Tony McMapface tonemapping, natural bloom (intensity adjusted by quality preset).
- **VFX**: pooled-free CPU particles (small emissive spheres) + expanding textured rings — construction dust, upgrade gold bursts, mortar explosions, shells, wash-away splashes, heals, core damage flash, horn shockwaves, floating health bars.

## UI design language

Deep navy translucent panels (`#0B151C` at ~90%), cream body text, brass headings, seafoam positive/active states, coral danger/warnings. Titles use Smiley Sans Oblique, body and numbers use LXGW WenKai Medium. Rounded 11–16 px panels with 1.5 px warm borders. HUD layout: resources + boons + tutorial on the left, tide gauge top-centre, forecast + inspector on the right, build bar bottom-centre, abilities bottom-right. Vignette overlay ties the 3D render to the UI.

**Compact, responsive HUD**: the HUD is authored in a 1600×900 design space but `update_ui_scale` rescales it to the live window (height-first, with a 1360-logical-pixel width guard on narrow/4:3 screens), and the initial window fits the primary monitor. Text-heavy helper boxes are deliberately compact so the diorama dominates: left column 324 px (resources, boon chips, tutorial body 12.5 px), right column 286 px (forecast, inspector, tide manual 12–17.5 px), top-centre tide gauge 530 px, top-right buttons 40–60×34 px. On narrow aspect ratios the 3D camera widens its vertical FOV (up to 82°) to preserve the 16:9 horizontal view. A `--size WxH` dev flag lets QA capture any window size.

**Upgrade badges**: affordable upgrades are surfaced directly in the 3D scene as warm gold pills (`#F4BE5D`) with dark ink text and a cream border. Compact state is a 30×26 pill-like `↑` (15.5 px); on hover/selection it expands into a 28 px high pill (13 px, max 220 px wide) showing the next level and cost. Badges are projected through the camera, divided by the active `UiScale` so they stay glued to roofs at any window size, sit above the diorama but below the HUD panels, pop in with a short ease-out-back scale and share the inspector's gold highlight so the "can upgrade" signal is consistent across world and UI.
