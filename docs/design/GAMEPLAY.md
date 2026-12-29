# Tiny Isle · Gameplay Design

This document describes the rules. The single source of truth for numbers is `assets/data/balance.ron` and `assets/data/chapters.ron`.

## 1. Core loop

One tide = one wave. Phases are driven by the simulation clock (`tiny_isle_core/src/sim.rs`).

| Phase | Default duration | What happens |
|---|---|---|
| Low tide | 16 s (first wave 22 s; endless 14 s) | Water at `0.04`. Build on exposed tiles, collect pickups, repair the core, inspect the forecast, optionally call the tide early. |
| Rise | 8 s | Water smoothly rises to the wave peak. Sea creatures enter the four tide channels. |
| Peak | 16 s | Water holds at the peak. Maximum pressure; boss arrives on the final waves. |
| Fall | 7 s | Water drops. Every remaining enemy is *stranded*: speed ×0.55 and loses 6.5% max HP/s. At the end of Fall survivors are washed away and the wave is cleared. |

- **Victory**: survive the last campaign wave (or keep going in Endless).
- **Defeat**: core HP reaches 0.
- **Early tide call**: during Low tide, `CallTideEarly` skips the remaining seconds and grants `floor(remaining / 2)` bonus wood (max 10).

## 2. Map, water and dry height

- **Island geometry**: radius **5** hex steps → **91 tiles** in total. Four radial tide channels occupy 5 tiles each (20 tiles) plus the centre tile, leaving **70 buildable tiles** (the previous radius-3 island had 24). A single channel route runs 6.0 tiles from open water to the core; enemies therefore spend longer under fire and the player has room for a varied defence.
- Tile top elevations: level 0 = 0.12 (浅滩), 1 = 0.38 (滩涂), 2 = 0.64 (台地), 3 = 0.92 (高地), centre = 1.06 (never floods).
- `dry_height(building) = tile_elevation + stilt_bonus + raises*0.26 + ward_bonus(0.26 if protected) + moon_blessing(0.13)`
  - `stilt_bonus`: 0.26 for the Tide Mill, 0 otherwise.
  - `raises`: 0..2, cost 12 wood + 6 pearls (boon `RaiseDiscount` multiplies by 0.7); each raise is an immediate +0.26. Upgrades, raises and selling are allowed even while flooded.
  - `ward_bonus`: +0.26 if at least one **active** Tide Warden (own feet dry, ignoring all auras) covers this building. Wardens never protect themselves or other Wardens. Auras do not stack.
- A building is **dry** iff `water + 0.015 < dry_height`. Flooded buildings produce nothing, towers cannot fire and Wardens stop projecting.
- New buildings may only be placed on buildable tiles that are currently above water (`water + 0.015 < tile_elevation`). Centre and channel tiles are not buildable.
- Tide Mill state:
  - `water + eps < tile_elevation` → **Low** (base output)
  - `tile_elevation + eps < water < dry_height` → **Tidal** (tidal output, multiplied by 1 + `MillSurge`)
  - otherwise → **Flooded**

## 3. Buildings

| Kind | Cost (W/P) | Lv2 / Lv3 upgrades (W/P) | Key rule |
|---|---|---|---|
| `shed` 拾木棚 | 15 / 0 | 12/4 · 18/10 | Wood/s: 1.4 / 2.0 / 2.8 while dry. |
| `tide_mill` 潮汐磨坊 | 22 / 10 | 16/12 · 24/22 | Stilt +0.26. Pearls/s: Low 0.26/0.34/0.45, Tidal 0.62/0.82/1.05. |
| `harpoon` 鱼叉塔 | 16 / 8 | 14/10 · 22/20 | Single target. Lv1/2/3: dmg 12/17/24, range 1.85/1.97/2.10, cooldown 0.50/0.48/0.45 s. |
| `mortar` 潮汐炮 | 24 / 18 | 20/18 · 30/32 | Splash + 50% armour pierce. Lv1/2/3: dmg 30/44/62, range 2.45/2.57/2.70, cooldown 2.40/2.30/2.15 s, splash 0.72/0.80/0.88. |
| `warden` 镇潮灯 | 18 / 24 | 14/24 · 24/42 | Aura 1.85/2.10/2.35 tiles, slow 20/25/30%. Protects other buildings (+0.26) and slows non-immune enemies inside the aura. |

- Selling refunds 60% of all invested wood and pearls.
- Towers have a target priority: Furthest (closest to core), Strongest, Nearest.
- Damage formula: `final = base * (1 - armour * (1 - armour_pierce))`. Harpoon pierce = 0; Mortar pierce = 0.5.

## 4. Enemies

| Kind | HP | Speed | Armour | Core dmg | Bounty | Notes |
|---|---|---|---|---|---|---|
| `spray_crab` 潮蟹 | 24 | 0.78 | 0% | 2 | 1 | Fast swarm |
| `barnacle_brute` 藤壶卫 | 105 | 0.42 | 35% | 8 | 3 | Armoured tank |
| `glimmer_jelly` 幽光水母 | 52 | 0.56 | 0% | 4 | 2 | Immune to all slow (Warden and stranding speed penalty); still takes stranding damage |
| `coral_shaman` 珊瑚祭司 | 78 | 0.48 | 5% | 5 | 4 | Heals other enemies within 1.2 tiles for 14 HP every 3.5 s |
| `abyssal_colossus` 深渊巨螯 | 760 | 0.27 | 20% | 30 | 20 | Boss; splits into 4 Spray Crabs at ≤50% HP; stranding damage ×0.5 |

- Scaling: `hp = base_hp * chapter.enemy_hp_mult * difficulty.enemy_hp_mult * (1 + chapter.wave_hp_growth * wave_index)`; speed × difficulty and chapter speed multipliers; bounty × difficulty bounty multiplier. Endless adds the wave's own `hp_scale`.
- Enemies walk fixed radial channels (four per map, each 5 tiles + centre): route length 6.0. Reaching the core removes the enemy and damages the core.
- Kills award pearls (rounded, multiplied by chapter pearl multiplier, boon `PearlGain`, and difficulty bounty multiplier). Reaching the core awards nothing.

## 5. Economy, pickups and rewards

- Start: 45 wood / 12 pearls (chapter / difficulty multipliers apply). Core 100 HP.
- Each low tide spawns **3 pearl clams** (2–3 pearls each) and **2 driftwood bundles** (8–12 wood) on buildable tiles that the upcoming peak will flood where possible.
- Pickups can be clicked while dry. They are washed away as soon as water covers their tile. Placing a building on a pickup auto-collects it.
- Wave clear reward: 12 wood + 5 pearls (pearls multiplied by the run pearl multiplier).
- Repair core (Low tide only): 15 wood + 8 pearls → +20 HP (capped at max).
- Sell refund: 60%.

## 6. Ebb Horn

- Cost: none. Cooldown 40 s (`EbbEcho` reduces by 25%). Only usable outside Low tide.
- Forces water to the low level for 4.5 s: flooded buildings reactivate immediately, every enemy counts as stranded (speed penalty + strand DoT, with `EbbEcho` adding +50% DoT).
- The water snaps back to the normal tide height when the horn ends.

## 7. Tide boons (15)

| Boon | Effect |
|---|---|
| `pearl_gain` 深海馈赠 | All pearl income +25% |
| `extra_clam` 拾贝人的眼 | +1 pearl clam each low tide |
| `extra_driftwood` 浮木满滩 | +1 driftwood bundle each low tide; each bundle +3 wood |
| `mill_surge` 磨坊潮涌 | Tide Mill tidal output +50% |
| `harpoon_forge` 鱼叉淬火 | Harpoon damage +20%, +30% more vs stranded enemies |
| `mortar_echo` 重炮回响 | Mortar damage +15%, splash radius +20% |
| `warden_range` 月潮加护 | Warden aura radius +0.3 tiles |
| `warden_chill` 寒雾灯芯 | Warden slow +10 percentage points |
| `ebb_echo` 退潮回响 | Horn cooldown -25%, stranding damage +50% |
| `raise_discount` 筑巢本能 | Raise cost -30% |
| `wave_stipend` 潮间带补给 | Each wave starts with +10 wood and +6 pearls |
| `last_stand` 背水一战 | Below 40% core HP: all tower damage +30% |
| `tide_resonance` 潮汐共鸣 | During Peak: tower attack speed +20% |
| `whitecap_tempo` 白浪先机 | First 3 s after Rise begins: tower attack speed +50% |
| `moon_blessing` 月神祝祷 | All buildings +0.13 dry height |

After each non-final wave three unchosen boons are offered; choosing one immediately starts the next low tide. The pool has 15 entries, so 7 picks per run never run out.

- **Endless fallback — Endless Echo (潮汐回响)**: once all 15 boons are owned in Endless Tides, clearing a wave no longer pauses for a boon pick. Instead the run grants an automatic Endless Echo: restore up to **12 core HP**, **+24 wood** and **+12 pearls**, emits an `EndlessEcho` event (banner + toast + heal SFX) and advances straight to the next low tide. This guarantees an endless run can never stall on an empty offer; the 15 boons remain unique and non-stacking.

## 8. Chapters and difficulty

| Chapter | Biome | Peaks (8 waves) | Modifiers |
|---|---|---|---|
| `emerald_cove` 翠汐湾 | emerald | 0.22, 0.30, 0.38, 0.46, 0.54, 0.62, 0.70, 0.84 | Tutorial coast, gentle curve |
| `crimson_atoll` 赤礁环 | crimson | 0.26, 0.34, 0.42, 0.50, 0.58, 0.66, 0.74, 0.88 | Pearl ×1.20, enemy HP ×1.04, two bosses on wave 8 |
| `frostveil_isle` 霜雾屿 | frost | 0.30, 0.38, 0.46, 0.54, 0.62, 0.70, 0.78, 0.96 | Pearl ×1.12, enemy HP ×1.06, speed ×1.04; final wave floods 0.92 tiles; two bosses |

Difficulties:

| Id | Name | Enemy HP | Enemy speed | Start resources | Bounty |
|---|---|---|---|---|---|
| `relaxed` | 悠闲 | ×0.80 | ×1.00 | ×1.20 | ×1.00 |
| `standard` | 标准 | ×1.00 | ×1.00 | ×1.00 | ×1.00 |
| `harsh` | 严酷 | ×1.44 | ×1.08 | ×1.00 | ×1.10 |

- Stars: 3★ core ≥80%, 2★ ≥50%, 1★ >0%.
- Unlocks: clear a chapter to unlock the next; clear Frostveil Isle to unlock Endless Tides.
- Endless: peaks climb by 0.032 per wave (capped 0.99), swarms widen, bosses every fifth wave (extra bosses appear every 15 waves), echoes replace boons after all 15 are collected; best cleared wave is stored per chapter + difficulty.

## 9. Upgrade prompts & one-click upgrades

- Whenever a building is below Lv3 and the player can currently afford its next upgrade (`Sim::check_upgrade`), a compact golden **`↑`** pill floats above the building roof.
- Hovering the badge or the building, or selecting the building, expands it to **`↑ 升级 Lv.N · X木 Y珠`**. The pill pops in with a 0.22 s ease-out-back animation and a soft chime only when the building newly becomes affordable.
- **Clicking the badge upgrades immediately** without selecting the building first. The usual upgrade VFX/SFX, level model change (Lv3 elite model), costs and inspector refresh all apply; the badge then shows the next level's cost or disappears if maxed/unaffordable.
- Badges are hidden while any modal is open, while in build mode (`1`–`5`) or while autoplay runs; they are independent buttons that block world clicks, sit underneath the HUD panels, and nudge downward when two badges would overlap. The inspector's upgrade button is highlighted in the same gold style when affordable, and `U` still works.
- Overlapping badges are resolved by screen-space nudging; a badge whose roof anchor is off-screen or covered by a HUD panel can still be reached by selecting the building and using the inspector or `U`.

## 10. Tutorial and persistence

- Chapter 1 first run shows a four-step checklist: collect a pickup → build 2 buildings → build a tower → enter the first tide. Finishing marks `tutorial_done` (can be hidden in Settings).
- Boon offers can be chosen by clicking a card or pressing `1` / `2` / `3` (numpad included).
- Settings (and `F11`) toggle between windowed mode and borderless fullscreen on the primary monitor; the preference persists in the profile and the previous windowed size is restored on exit from fullscreen.
- Profile (`profile.ron`) stores unlocks, records, endless bests, discovered boons, settings and tutorial flag.
- Run snapshot (`run.ron`) is written atomically at every low-tide start and after each boon choice; deleted on victory/defeat. "Continue" restores Low tide of the saved wave.
