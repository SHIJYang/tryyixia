# Playtest & Balance Report

Date: 2026-12-29 · Build: `tiny_isle 0.1.0` (radius-5 + upgrade-badge + P0–P2 quality/accessibility/perf pass), debug + release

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

> **P1 curve-check note (2026-12-29):** the tower-defense skill's `td_curve_check.py` guard (see §6) flagged a trivial late-game streak on Crimson Atoll after the new pickups-inclusive income model. Crimson wave 6 now fields 6 extra Spray Crabs (30 → 36 in `tools/gen_chapters_ron.py`). The table above is the post-change bot report — identical wins, average cores, waves, leaks and times (the extra crabs are cleaned up without changing outcomes), and the strict curve check now reports 0 errors / 0 warnings on all three chapters.

### Radius-5 tuning history

1. **Before radius 5 (radius-3 build)**: early economy tuning shifted upgrade/tower costs toward pearls, reduced crimson waves 4–5, and softened harsh to ×1.18 HP / ×1.06 speed / ×1.15 start / ×1.15 bounty; bot then cleared relaxed/standard 100% and harsh 100/80/100%.
2. **First radius-5 pass** (70 buildable tiles, route 6.0, +18% ranges): bot cleared all 9 groups at 100% with harsh core margins only 76–81% — the larger island made standard and harsh too similar and removed late-game pressure.
3. **Aggressive early+late wave increase**: raising waves 1–4 as well made the bot collapse at wave 3–4 (three buildings and two low-level towers could not stop 27+ enemies); those early changes were reverted.
4. **Final calibration**: keep waves 1–4 at the original learning curve, double/triple mixed swarm sizes in waves 5–8 (see `tools/gen_chapters_ron.py`), and set harsh to ×1.44 HP / ×1.08 speed / ×1.00 start / ×1.10 bounty. Intermediate ×1.55+ harsh broke the bot completely (0–2 wins), so ×1.44 was chosen as the steep-but-fair point.

Ranges were raised once and kept: Harpoon 1.85/1.97/2.10, Mortar 2.45/2.57/2.70 (splash 0.72/0.80/0.88), Warden aura 1.85/2.10/2.35. Damage, cooldowns and costs are unchanged. `chapters.ron` now holds 91 tiles per chapter with buildable level mixes 15/35/12/8, 18/27/16/9 and 23/17/22/8 (levels 0/1/2/3).

## 2. Real-client autoplay (`--autoplay`)

The client has its own autoplay monitor (`crates/tiny_isle_game/src/dev.rs`): it starts a normal run in the Bevy app with a fixed seed (`--seed 101` in the smoke script), drives `AutoPlayer` at 10× speed through the real `tick_simulation`, event presentation, VFX/audio systems and render pipeline, and exits with `AUTOPLAY_RESULT ...` after the result is recorded. Final run with the packaged release binary `dist/TinyIsle/tiny_isle.exe` via `tools/autoplay_smoke.ps1`:

```
[PASS] emerald_cove (23.5s)   outcome=Victory wave=8 core=80 boons=7 kills=272 leaks=7  seconds=249.2
[PASS] crimson_atoll (23.5s)  outcome=Victory wave=8 core=78 boons=7 kills=269 leaks=20 seconds=249.2
[PASS] frostveil_isle (23.5s) outcome=Victory wave=8 core=78 boons=7 kills=271 leaks=26 seconds=249.2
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
- **Settings/Help screenshots (refreshed 2026-12-29):** `docs/screenshots/settings.png` shows 9 rows (总音量 … 教学提示, including 界面字号 and 减弱闪烁) with the keyboard focus ring on the first row; rows fit at 1600×900 and 1024×768 (and with the 130% preference at 1600×900 / capped at 1024×768). `docs/screenshots/help.png` shows the updated operations list including menu/dialog keyboard navigation, badge click, F11 and boon keys 1/2/3.

**Earlier real-desktop interaction checks on the 37-tile build (controls and UI wiring unchanged in this revision):**

- Main menu → 开始航程 → chapter select → 启航·8潮 loads gameplay with fresh Low tide, 45 wood / 12 pearls / 100 core.
- Number key `1` enters build mode; hovering an exposed tile shows a ghost and clicking places a shed, deducting 15 wood and selecting it; clicking an empty tile shows terrain level, elevation, water level and next-peak safety.
- Tide advances automatically; enemies walk channels, flood low tiles, retreat strands survivors, wave clear opens the three-card boon picker, picking a boon starts the next Low tide and adds a chip under resources.
- `Esc` pauses, `Space`/`Esc` resumes, F1 help opens/closes, autosave `run.ron` restores via 继续航程, and settings persist.
- **Upgrade-badge click path (verified on the packaged release build)**: badges are `ui_widgets::Button` + `ActionButton(UiAction::UpgradeBuilding(id))` nodes observed by the global `on_activate` observer, so a click pushes the action into `UiAction::UpgradeBuilding(id)` and runs `exec_sim(Command::UpgradeBuilding { id })` (same path as the inspector button and `U`). End-to-end check without stealing the user's cursor: a prepared Low-tide `run.ron` containing a Shed at tile `(0,2)` was loaded via a Win32 `WM_LBUTTONDOWN/UP` click on 继续航程; after the compact roof badge appeared, a posted mouse click at its projected screen position (797, 516) produced the log line `upgrade badge click building=6 ok=true level=2`, confirming real UI picking → action queue → command execution. Appearance, expanded/hidden states and layout are also verified at five window sizes by real-renderer captures.

**Additional controls polish:** clicking 设置 → 窗口模式 toggles the same `UiAction::ToggleFullscreen` as `F11`; the settings modal rebuild key includes `fullscreen` so its label updates immediately. Boon modal subtitle/cards advertise `1/2/3`; `gameplay_input` maps Digit/Numpad 1–3 to `ChooseBoon` while the Boon modal is open. `update_hud_colors` runs after `update_button_styles`, so the active 1×/2×/3× speed pill and selected build card get selected styling while other buttons keep hover/press feedback.

### P0–P2 quality, accessibility & performance pass (2026-12-29, debug + packaged release)

- **Modal return stack**: `Modal::Help { from_pause }` now mirrors Settings; Pause → Help → `Esc`/Enter returns to Pause instead of resuming the game, while F1 Help opened during play still closes back to play. Verified on the packaged release via a background Win32 `PostMessage` probe: `Pause → Help { from_pause: true } → Pause (close) → None (resume)` and `Pause → F1 Help → Enter on focused 知道了 → Pause (close)` (no warnings/errors in log).
- **Keyboard focus/navigation** (`ui/focus.rs`): modals and non-gameplay screens support arrow keys / WASD spatial navigation, `Tab` / `Shift+Tab` wrap cycling, `Enter` / `Space` activation through the normal `UiQueue`, mouse-hover focus sync, scope trapping (HUD buttons never leak into menus/modals), hidden-ancestor/disabled filtering, `FocusDefault` targets (main menu 开始航程, chapter select 启航, first codex tab, Pause 继续对局), `FocusSkip` for the no-save Continue slot and locked Endless, and action-based focus retention when a Settings toggle rebuilds the modal. Focus is drawn as a warm near-white border + hover fill. The same Win32 probe on the packaged release drove: menu Down×2 → Settings, 5 rows down to 界面字号, Enter cycles `1.15 → 1.30 → 1.00` (focus stays on the row), toggle 减弱闪烁 → `true`, toggle 镜头震动 → `false`, Done closes; then Enter → ChapterSelect, Enter → Playing. Profile persisted `ui_scale:1.0, reduce_flash:true, camera_shake:false`.
- **Settings additions**: 9 rows (界面字号 紧凑 / 标准 115% / 大 130%, 减弱闪烁 开/关), row height 44→40 so the modal still fits at 1600×900 and 1024×768; modal cache key includes both new fields; duck-typed old profiles without the new fields deserialize with defaults (`1.0` / `false`). `fit_ui_scale_with_pref` caps the preference to the free logical room (≥1230×692 HUD guard): verified by captures at 1600×900 (1.30), 1280×720 (1.30 effective, tight but no overlap), 1024×768 (capped to ~1.106× base, no overlap), plus Settings at 1024×768 / 1920×1080 and normal layouts at 1920×1080 / 1280×720 / 1024×768.
- **Camera shake & reduce flash**: `camera_shake` is now actually read by `update_camera_rig` (`effective_shake` zeroes trauma when off) and adds a small zoom punch scaled by trauma; 减弱闪烁 multiplies overlay flash alpha by 0.35 (`flash_alpha`). Both have unit tests.
- **SFX throttle**: per-id minimum intervals (hit/harpoon/mortar/explosion/collect/UI/error; big cues unlimited) prevent stacked audio entities in boss volleys; unit-tested.
- **Shader correctness**: reversed `smoothstep(edge1 > edge0)` calls fixed in `water.wesl` (Warden dry-band glow → `1.0 - smoothstep(0.0, 0.14, abs(...))`) and `sky.wesl` (nadir mix → `1.0 - smoothstep(0.0, 0.22, v)`); before/after captures show identical water/sky look.
- **HUD/prompt optimisation** (change-gated formatting and UI writes): benchmarked with the new release `--bench boss` harness — 300 frames × 3 runs at 1600×900, `PresentMode::AutoNoVsync`: baseline 2.339 ms avg / 2.960 ms p95 / 3.944 ms p99; after 2.106 ms avg (−10.0%) / 2.636 ms p95 (−10.9%) / 3.854 ms p99. Full method and caveats in `docs/PERF.md`; `tools/perf_smoke.ps1` wraps the harness.
- **First-appearance telegraph**: the forecast marks enemy kinds not seen in earlier waves of the chapter with `（新）` (e.g. `潮蟹 ×6（新）` in `gameplay_low.png`); disabled in Endless Tides.
- **Final captures & package checks**: all 11 `docs/screenshots/` images recaptured from the packaged release at 1600×900; the packaged exe launched from `%TEMP%\opencode` renders correctly (asset paths relative to exe); release F11 probe still toggles `(1600×900 window) → (0,0)–(1920,1080) borderless → restored 1600×900` and persists `fullscreen:true/false`.

### 第二轮打磨（2026-12-29）：UI 写入门控 / 字体子集 / 无尽长局

- **UI 写入门控与零分配**：
  - `update_hud_dynamic` 的教学面板可见性改为直接 `Query<&mut Visibility>` 比较写入，不再每帧 `Commands::insert`；`update_hud_bars` 缓存 3 个进度条数值（阈值 0.01%），静止时不写 `Node`；`update_hud_colors` 只保留闪光层并比较颜色后写入；选中的建造卡/速度按钮在 `update_button_styles` 一次算完（纯函数 `button_colors` + 单测），消除原先每帧被两个系统来回覆盖的双重写入。
  - `sync_modal_ui` 改用 typed `ModalKey` 快照（`ModalCache::invalidate()`），不再每帧 `format!`；`sync_upgrade_prompts` 复用 `Local<PromptScratch>`（`Vec`/暂存 `Rect` 列表，移除 `HashSet`/`HashMap`），弹窗/建造模式/结算时直接隐藏并跳过投影，无建筑时提前返回；`update_hud_fields` 的 `Sub`/`ForecastBody` 先比 stamp 再扫 91 格淹没数；焦点移动日志降为 `debug!`。
  - 视觉回归：低潮/高潮/Boss 截图与上一轮一致（速度按钮金色高亮、教学面板在霜雾屿正确隐藏、徽标/预报正常）。
- **无尽模式长局**：`wave.rs` 增加 `ENDLESS_SWARM_CAP = 120`（超限按比例缩放并修剪）与 `ENDLESS_BOSS_CAP = 3`；普通波次峰值/出怪时间与 50 波前中期不变，深层无尽继续靠 HP/高潮线/首领增长。测试从 30 波扩到 **100 波生成不变量**（峰值、出怪 ≤23.6 s、普通敌 ≤120、Boss ≤3、每 5 波出 Boss），新增 **无尽长局机器人跑到第 51 波（index 50）** 无软锁且峰值存活 ≤135；新增 `--bench endless` 采样第 50 波高峰（70 敌存活 / 14 建筑），发布版 300 帧 ×3：**avg 2.304 ms / p95 2.815 ms / p99 3.682 ms**。
- **字体子集（包体优化）**：完整 OFL 字体移至 `assets_src/fonts/`（不进入 dist）；`tools/subset_fonts.py` 从 Rust 源码 + `assets/data/*.ron` 收集 725 个用字（清单 `tools/font_glyphs.txt`），生成子集：`SmileySans-Oblique.ttf` 2.51 MB → **165 KB**（715 glyphs），`LXGWWenKai-Medium.ttf` 24.6 MB → **303 KB**（725 glyphs，覆盖全部需求字），运行时字体总负载 **27.1 MB → 0.47 MB（−98.3%）**。`python tools/subset_fonts.py --check` 与 `tools/check_assets.py`（含 fontTools 覆盖校验与原始字体存在校验）通过；11 张截图重新确认无缺字/方块，`dist/TinyIsle` 从 116.2 MB 降到约 **89.5 MB**。
- **发布版回归**：第二轮 UI 门控后的 `boss` 场景 300 帧 ×3 进一步降至 **2.078 ms avg / 2.538 ms p95 / 2.839 ms p99**（基线 2.339 / 2.960 / 3.944），`low` 场景 2.072 ms；发布版键盘/焦点/弹窗探针与自动通关冒烟继续通过。

### 第三轮（2026-12-29）：核心玩法清晰度与状态修复

- **潮汐磨坊甜区预览**：新增核心查询 `Sim::fresh_dry_height(kind, elevation)` 与 `Sim::is_tidal_site_at_peak(elevation)`（计入基座高脚 +0.26 与月神祝祷 +0.13，判定「基座会被高潮淹没、但磨坊顶部保持干燥」）。低潮放置潮汐磨坊时，`update_gameplay_overlays` 在地图上用**青色**覆盖可建空地的甜区、**琥珀色**覆盖下次高潮会被淹的地块（`OverlayMats.tidal` 新材质，淹没预览由蓝改琥珀以匹配既有文案）；悬停甜区显示可放置的绿色标记，在甜区落成弹出「潮汐甜区：下次高潮时进入潮汐运转，产量翻倍」提示；建造模式检查器说明青色/琥珀色图例。新增 `tidal_site_preview_matches_peak_mill_band` 集成测试（第 1/8 潮峰值、月神祝祷加成）；新增开发截图预设 `--capture tidal` 并实拍确认第 1 潮峰值 0.22 下 14 个可建甜区青色高亮、19 个淹没格琥珀色。低潮常规截图同步重拍，无布局/可读性回归。
- **修补信标快捷键与指引**：`gameplay_input` 新增 `C` 键（信标受损时执行 `Command::RepairCore`，非低潮/资源不足走错误 toast）；HUD 默认手册面板与帮助弹窗操作列表新增修补说明（`C` 或点击岛心，15木 8珠回复 20），README 操作表同步；帮助截图重拍确认排版仍完整。
- **局内重开状态修复**：`RestartRun` / `PlayAgain` / `NextChapter` 在 `AppState::Playing` 内是 identity transition（Bevy 不触发 `OnEnter`），此前 HUD 保留而 `GameplayVis` 未重置、旧馈赠图标可能残留。现在 `start_run` 总是 `insert_resource(GameplayVis::default())`，且 `boons_seen` 改为 `Option<usize>`（`None` 初始即触发一次芯片清理）。用后台 Win32 键盘探针在含 3 个馈赠的存档上验证：继续航程 → Space 暂停 → ↓ 选择「重新开始」→ Enter；调试日志 `boon chips rebuilt count=3 → 0`、`starting run ...` 再次出现、无 WARN/ERROR，重开后旧馈赠芯片/世界实体/覆盖层全部刷新。

### 第四轮（2026-12-29）：P0 潮汐可读性

- **核心预测 API**：`Sim::dry_height_at_water / building_state_at_water / mill_state_at_water` 统一按任意水位（含「在该水位保持干燥的镇潮灯」保护）计算状态；现有实时接口改为 `self.water` 包装，另加 `peak_dry_height / peak_building_state / peak_mill_state` 预测下次高潮。新增集成测试 `peak_prediction_matches_live_state_for_wardens_raises_and_mills`：低地镇潮灯在峰值被淹 → 光环失效、友邻被判淹；相邻 2 级高地镇潮灯撑过峰值 → 保护生效；0 级磨坊第 1 潮 Tidal、第 5 潮 Flooded、垫高 1 次后 Tidal；月神祝祷让 0 级棚屋在 0.22 峰值由 Flooded 变 Active；并对所有建筑断言预测状态/高度与把 `sim.water` 设为峰值后的真实结果逐项一致。
- **检查器**：建筑信息新增「下次高潮」结论行（安全余量 / 会被淹！按 R 垫高或靠镇潮灯 / 潮汐运转 / 低潮待机 / 光环有效/将失效），并将 `wave_index` 与峰值预测位纳入 `InspectorKey`；检查器「垫高」按钮资源不足时改 Ghost 样式。
- **低潮风险警示圈**：`OverlayMats.danger` 珊瑚色材质 + `GameplayVis.risk_rings`；低潮时仅为 `peak_building_state` 为 Flooded/Swamped 的建筑在脚下显示珊瑚色圆环，售出/垫高/补灯/离开低潮立即移除。截图 `--capture risk`（第 5 潮峰值 0.54 展示台）可见选中鱼叉塔的珊瑚警示圈与红色结论行；`--capture low` 中选中潮汐炮显示「安全（余量 +0.14）」，无风险圈的展示台保持干净。
- **文案/按钮/增益提示**：非低潮建造卡文案从误导性的「退潮后可建」改为「需干燥地块」（实际规则是任意潮相可建在当前干燥地块）；号角/迎潮按钮在不可用时以禁用色置灰（仍可点击查看中文原因）；顶部潮汐条新增 `HudField::BuffLine`（带 `Visibility` 切换与 stamp 缓存），在 `潮汐共鸣 / 白浪先机（含 0.1s 倒计时）/ 背水一战` 生效时显示增益行。`--capture buff`（确定性设置 3 个条件馈赠并推进到高潮）实拍确认「潮汐共鸣 +20% 攻速」增益行，`--capture peak` 可见建造卡「需干燥地块」与置灰的号角/迎潮按钮；单测 `active_buff_summary_reports_conditional_boons` 覆盖三种条件增益。
- **验证**：工作区测试 47；字体子集更新为 725 用字（LXGW 725 glyphs / Smiley 715 glyphs）；`tools/ci.ps1` 通过；11 张 1600×900 截图重拍。

## 4. Automated checks

- `cargo test --workspace`: **47 tests pass** — 9 core unit tests, 17 core integration tests (config/map validity, tide phases, flooding + horn, mill tidal band + tidal-site preview across peaks/Moon Blessing + **next-peak prediction invariant across wardens/raises/mills/Moon Blessing**, warden rules, economy, pickups, boons, snapshots, endless schedule/caps over 100 waves, endless smoke run, **deep endless run past wave 50 without soft-lock/entity overflow**, **endless echo after all 15 boons prevents soft-lock**, full 3-chapter bot standard clear) and 21 client tests (badge pill width/pop curve, UI scale base + preference guard, camera FOV, camera-shake gate, SFX throttle intervals/timing, benchmark percentile interpolation, modal return-stack helpers, HUD stamp-cache/inspector-key/reduce-flash helpers + **conditional buff summary**, button colour precedence, typed modal-key equality, headless `MinimalPlugins` keyboard-focus ECS test with modal scope trap, focus retention across modal rebuild).
- Sculta: 50/50 GLBs exported with `--strict` (WT=ok NM=0 B=0); `python tools/check_assets.py` passes: 50 GLBs, 24,730 triangles, 50 manifest entries, 21 SFX, subset fonts (LXGW 725/725 needed glyphs) + source originals, fonts/audio/shaders/licenses present.
- `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` pass.
- `tools/build_sculta_assets.ps1 -Render` rebuilt all 50 GLBs, four-view previews and `asset_manifest.json`; `tools/gen_asset_sheets.py` rebuilt four contact sheets; `prop_base_diorama.svg` blueprint regenerated.
- `tools/package.ps1` produced `dist/TinyIsle/` (~89.5 MB after font subsetting): release exe + `assets/` (runtime subsets) + `licenses/` + README/CREDITS.
- `tools/ci.ps1` passes end to end (fmt, clippy, all 47 tests, font subset coverage, asset validation).

## 5. Known limitations

- **Upgrade badges**: badges are projected in screen space below HUD panels, so a building whose roof lies under the left/right/top/bottom panels shows its badge under that panel (use selection + inspector/U instead). There is no 3D occlusion test against foreground buildings. Real UI click activation is verified by posted Win32 mouse messages (§3); physical mouse-input device tests were not automated.
- **Window adaptation**: the window is freely resizable down to 800×450. On very large 4K/high-DPI displays UI scale is capped at 1.75; on narrow portrait windows the 1360-logical-width guard keeps the HUD from overlapping, so HUD text becomes small. Initial window fit runs once against the primary monitor; multi-monitor drag does not re-fit the initial window. Resize duration of the live window was validated through the `--size` launch path, not by dragging the title-bar edge under OS automation.
- **Art**: deliberate cosmetic overlaps inside multi-part Sculta assemblies show as `PART_INTERSECTION` critique notices; exports remain strict-manifold. The base/scene uses pastel high-key lighting; there is no SSAO or depth-of-field.
- **Enemy damage feedback**: shown as HUD toasts/summary lines and hit VFX rather than per-hit floating 3D numbers.
- **Audio**: original procedural synthesis (no voice acting). ICU4X complex-script segmentation errors seen during earlier profiling are resolved by enabling Bevy's `complex_script_segmentation` feature.
- **Settings**: includes windowed/borderless-fullscreen mode (`F11`), quality preset (bloom intensity + shadow toggle), audio buses, 界面字号 (紧凑 / 标准 115% / 大 130%, capped by available logical HUD room on small/4:3 windows), 减弱闪烁 (0.35× overlay flashes), camera shake (actually gates rig trauma + zoom punch) and tutorial hints. Exclusive fullscreen with custom refresh/resolution selection is not exposed (borderless fullscreen is used instead).
- **Localization**: Simplified Chinese only (strings centralised in UI builders and `data.rs` display helpers).
- **Legacy files**: the old Cocos/JS files from earlier commits remain deleted in the working tree and are not referenced.
- **Keyboard focus / input probes**: focus handling was exercised with background Win32 `PostMessage` key events (no foreground focus stealing) on the packaged release; physical keyboard hardware and IME composition were not automated. Spatial focus uses `UiGlobalTransform` centres (no explicit grid graph), so Tab is the deterministic linear order and arrow keys are best-effort spatial moves.

## 6. Tower-defense curve check (standard difficulty)

Tool: `.opencode/skills/tower-defense/scripts/td_curve_check.py` driven by the repo-local `tools/td_curve_export.py` (exports `docs/analysis/td_curve/<chapter>.json` from `balance.ron`/`chapters.ron`). Full model assumptions and history are in [`docs/analysis/td_curve/README.md`](analysis/td_curve/README.md).

| Chapter | Start gold | Wave pressures (1→8) | Early / late mean | `--strict` |
|---|---:|---|---:|---|
| 翠汐湾 `emerald_cove` | 94.25 | 0.39, 0.30, 0.33, 0.41, 0.68, 0.62, 0.52, 0.54 | 0.36 / 0.59 | 0 errors / 0 warnings |
| 赤礁环 `crimson_atoll` | 96.50 | 0.45, 0.51, 0.61, 0.38, 0.63, 0.60, 0.51, 0.58 | 0.49 / 0.58 | 0 errors / 0 warnings |
| 霜雾屿 `frostveil_isle` | 111.60 | 0.75, 0.73, 0.51, 0.48, 0.62, 0.55, 0.52, 0.65 | 0.62 / 0.59 | 0 errors / 0 warnings |

Model summary: Harpoon L1 reference tower (28 gold-equivalent for 24 DPS at 1 pearl = 1.5 wood), kill zone 4.5 of 6.0 route tiles, efficiency 0.6, real parallel spawn schedule flattened into sequential `count=1` groups, bounties + clear reward + expected low-tide pickups counted (including the opening low tide in `start_gold`), passive economy/boons/upgrades/Mortar/Warden ignored. The only data change it prompted was Crimson wave 6 +6 Spray Crabs (see §1 note); all three chapter exports are committed under `docs/analysis/td_curve/`.

## 7. Performance benchmark snapshot

Release `--bench boss 300` (Frostveil wave-8 peak, full swarm + 2 bosses, 1600×900, `AutoNoVsync`, 3 runs): baseline 2.339 ms avg / 2.960 ms p95 / 3.944 ms p99 → first P0–P2 pass 2.106 / 2.636 / 3.854 → second pass (UI write gating + fonts + endless caps) **2.078 ms avg (−11.2%) / 2.538 ms p95 (−14.3%) / 2.839 ms p99**. Additional final scenes: `low` 2.072 ms avg / 2.579 ms p95; `endless` wave-50 peak (70 alive enemies, 14 buildings) 2.304 ms avg / 2.815 ms p95 / 3.682 ms p99. Full method, hardware and caveats: [`docs/PERF.md`](PERF.md).
