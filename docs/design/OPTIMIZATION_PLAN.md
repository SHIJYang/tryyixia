# Tiny Isle 优化落地记录：半径 5 扩岛 + 可升级提示 / 点击即升级

- Status: **已实施并验证**（2026-12-28）
- Scope: `tiny_isle_core` 地图/潮汐/校验、`tiny_isle_game` 场景/相机/水面/HUD/交互、Sculta 底座、关卡/平衡数据、截图与文档
- Related: [GAMEPLAY.md](GAMEPLAY.md)、[../architecture/OVERVIEW.md](../architecture/OVERVIEW.md)、[../PLAYTEST.md](../PLAYTEST.md)

---

## 0. 原始问题

| 现象 | 根因 | 结果 |
|---|---|---|
| 放置点太少 | `ISLAND_RADIUS = 3` 时全岛 37 格，4 条潮道占 12 格、岛心 1 格，**可建格只有 24 个** | 8 波后段无地补塔/垫高，构筑空间被锁死 |
| 范围太小 | 塔/光环按 3 格小岛调校：鱼叉 1.55–1.75、潮汐炮 2.10–2.35、镇潮灯 1.50–2.00；相机 10.4；底座内径 4.30 | 有效战场小，射程覆盖与塔位容错偏低 |
| 升级入口隐蔽 | 必须先点选建筑，再点右侧面板按钮或按 `U`；资源足够时建筑本体无提示 | 玩家不知道哪座能升，打断节奏 |
| 硬编码蔓延 | `spawn_tile_pos=3.0`、校验 `37/12`、`route_y` 写死 3/2/1 环、`water.wesl` 半径 4.29、`prop_base_diorama` 内径 4.30、相机/道具坐标写死 3.8x | 只改半径会出现地块悬空、潮道断头、水面溢出 |

用户确认将默认半径 4 的方案直接升级为 **半径 5** 实施。

---

## 1. 最终几何（已生效）

| 项目 | 旧值（R=3） | 最终值（R=5） | 说明 |
|---|---|---|---|
| 总地块 | 37 | **91** | `1 + 3R(R+1)`；`tide::total_tiles()` |
| 潮道 | 4 条 × 3 格 = 12 | **4 条 × 5 格 = 20** | 不新增潮道方向；`tide::total_channel_tiles()` |
| 岛心 | 1 | 1 | 1.06 高度，永不淹没 |
| 可建格 | 24 | **70（+192%）** | 91 − 20 − 1；`tide::total_buildable_tiles()` |
| 单条路线长度 | 4.0 | **6.0** | `ROUTE_LENGTH = ISLAND_RADIUS + 1.0`；入口 1 格 + 5 环 + 岛心 |
| 岛屿顶点半径 | 3.577 | **5.577** | 外环地块中心 5.0 + 六边形外接 0.577 |
| 展示底座 | 圆形黄铜围墙（内径 4.30 / 外径 4.60，高墙 1.64） | **无围墙的方形木桌面 13.6×13.6 + 圆形深色树脂海床 R=6.30** | `prop_base_diorama` 重生成：去掉了边界圆形围墙，方形胡桃木桌面 + 四角黄铜钉 + 平放铭牌；水面直接铺在圆形树脂海床上 |
| 水面裁剪半径 | 4.29 | **6.29** | 等于圆形树脂海床半径 6.30 − 0.01（常量沿用历史名 `BASIN_INNER_RADIUS`），经 `WaterUniform.geo` 传入 WESL，不再靠围墙遮挡水面边缘 |
| 水面 plane | 8.8 × 8.8 | **15.0 × 15.0** | 覆盖 6.30 内径 + 余量 |
| 相机（Playing） | 10.4 | **16.2** | 目标 `(0, 0.62, 0.05)`，pitch 0.80 |
| 相机（Attract） | 12.2 | **17.6** | 菜单/章节选择 |
| 缩放 / 平移 | 6.6–14.0 / ±2.2 | **9.5–23.0 / ±3.4** | 滚轮步长 0.55→0.85 |
| 外部道具 | 半径 3.78–3.86 | **5.78–5.86** | 由 `ISLAND_RADIUS` 推导；入口环 `ROUTE_LENGTH - 0.07` |

### 三章 91 格地图（生成器固化到 `assets/data/chapters.ron`）

| 章节 | 种子 | 可建格 0 级 | 1 级 | 2 级 | 3 级 | 合计 |
|---|---|---:|---:|---:|---:|---:|
| 翠汐湾 `emerald_cove` | 1101 | 15 | 35 | 12 | 8 | 70 |
| 赤礁环 `crimson_atoll` | 2207 | 18 | 27 | 16 | 9 | 70 |
| 霜雾屿 `frostveil_isle` | 3319 | 23 | 17 | 22 | 8 | 70 |

- 潮道格按 `k=1..5` 分层：内环 2/3 级、中环 1/2 级、外环 0/1 级；非潮道外环按每章 `bias` 生成 0/1/2 级。
- `gen_tiles` 约束：可建格 0 级 ≥12、1 级 ≥16、2 级 ≥12、3 级 ≥8；`config.rs` 要求 0 级 ≥9，并动态校验 `total_tiles()`、`total_channel_tiles()` 与半径范围。

---

## 2. 范围调整（`assets/data/balance.ron`）

| 建筑 | 参数 | 旧值 Lv1/2/3 | 最终值 Lv1/2/3 |
|---|---|---|---|
| 鱼叉塔 | 射程 | 1.55 / 1.65 / 1.75 | **1.85 / 1.97 / 2.10** |
| 潮汐炮 | 射程 | 2.10 / 2.20 / 2.35 | **2.45 / 2.57 / 2.70** |
| 潮汐炮 | 溅射半径 | 0.65 / 0.72 / 0.80 | **0.72 / 0.80 / 0.88** |
| 镇潮灯 | 光环半径 | 1.50 / 1.75 / 2.00 | **1.85 / 2.10 / 2.35** |

伤害、冷却、造价、升级/垫高/出售成本未改。范围预览圈、机器人评分和 Codex/检查器数值全部从 `balance.ron` 实时读取，无需手改。

---

## 3. 参数化与联动改动（已落地）

| 层 | 文件 | 改动 |
|---|---|---|
| 核心 | `crates/tiny_isle_core/src/tide.rs` | `ISLAND_RADIUS = 5`；`ROUTE_LENGTH = radius + 1.0`；新增 `total_tiles()`、`total_channel_tiles()`、`total_buildable_tiles()` |
| 核心 | `map.rs` | `spawn_tile_pos` 用 `ISLAND_RADIUS`；文档更新为 91 格 |
| 核心 | `config.rs` | 37/12/半径 3 写死校验改为动态常量；低地最低数量 5→9 |
| 数据 | `tools/gen_chapters_ron.py` | `ISLAND_RADIUS=5`；`gen_tiles` 半径 5、潮道 k=1..5、四档数量约束；输出可建格统计 |
| 数据 | `assets/data/chapters.ron` | 重新生成 3 章 91 格 + 新波次 |
| 数据 | `assets/data/balance.ron` | 射程/溅射/光环/严酷难度/描述更新 |
| 测试 | `crates/tiny_isle_core/tests/tide_cycle.rs` | 断言 91 格 / 70 可建 / 20 潮道格 / 常量一致性 |
| 客户端 | `game.rs::route_y` | 删除 3/2/1 环写死表，按 `ISLAND_RADIUS` 动态构建 `[低潮+0.09, 环R…环1, 岛心]` 并在 `[0, ROUTE_LENGTH]` 分段插值 |
| 客户端 | `sync.rs` | 敌人朝向采样上限 `4.0` → `ROUTE_LENGTH` |
| 客户端 | `world.rs` | 水面 plane 用 `WATER_PLANE_SIZE`；相机距离 16.4/17.6/16.2；潮道符文条 1..=5；入口环/海蚀柱/浮标按半径推导 |
| 客户端 | `shaders.rs` + `env.rs` + `assets/shaders/water.wesl` | `WaterUniform` 增加 `geo`（裁剪半径、泡沫内/外径、岛半径）；shader 删除 4.29/4.10 等写死值 |
| 客户端 | `camera.rs`、`flow.rs`、`dev.rs` | 缩放 9.5–23.0、平移 ±3.4；进入对局 16.2；全部截图预设相机 16.0–17.0 |
| Sculta | `tools/gen_sculta_assets.py::prop_base` | 删除 `rim`/`rim_band` 圆形围墙；改为 13.6×13.6 方形木桌面 + R=6.30 圆形海床嵌盘 + 四角黄铜钉 + 平放铭牌；重生成 GLB/四视图/清单 |
| 工具 | `tools/check_assets.py`、`tools/gen_asset_sheets.py` | GLB/清单/字体/音频/shader/许可证校验；四张接触表自动生成 |

`water.wesl` 关键约定：`geo.x = 6.29`（超出即 `discard`）、`geo.y/z = 6.10/6.28`（外缘泡沫带）、`geo.w = 5.0`（内圈浅色泡沫带 `w+0.46..w+0.88`）。

---

## 4. 平衡校准（半径 5 后）

初始直接扩岛 + 加射程的结果：机器人 3 章 × 3 难度 × 5 种子 **全部 100% 通关**，严酷平均核心 76–81%（与标准几乎无差别），失去挑战。校准步骤：

1. 第一轮激进加量（各章 2–4 波也一起加）导致第 3 波崩盘（5 个建筑、2 座塔面对 27+ 敌群），确认**前 4 波不能大改**。
2. 保留前 4 波原曲线，主加上调 **第 5–8 波** 敌群数量与配比（见 `gen_chapters_ron.py` 与 `chapters.ron`）：
   - 翠汐湾：w5 24蟹/6卫/8母/3祭，w6 32/8/10/4，w7 40/11/14/5，w8 36/10/12/4 + 1 Boss。
   - 赤礁环：w5 24/6/8/3，w6 36/8/10/4，w7 36/10/12/5，w8 34/10/12/4 + 2 Boss（w6 于 2026-12-29 压力曲线复核时由 30 调为 36 只潮蟹，见 §9）。
   - 霜雾屿：w5 26/7/9/3，w6 32/8/10/4，w7 38/11/12/5，w8 36/12/12/5 + 2 Boss。
   - 汇总：第 5–8 波总量约 2–3 倍于旧版；生成器 `mix()` 自动把大群拆到 4 条潮道并排进 24 s 涨潮+高潮窗口。
3. 严酷难度从 ×1.18 HP / ×1.06 速度 / ×1.15 开局 / ×1.15 赏金 调整为 **×1.44 HP / ×1.08 速度 / ×1.00 开局 / ×1.10 赏金**（描述同步更新）。试过 ×1.55 以上会断崖式归零，最终取 ×1.44 保留梯度。

### 最终机器人报告（`cargo sim`，5 种子：101/202/303/404/505）

| 章节 | 难度 | 胜场 | 平均核心 | 平均到达波 | 平均漏怪 | 平均用时 |
|---|---|---:|---:|---:|---:|---:|
| 翠汐湾 | 悠闲 | 5/5 | 87.2% | 8.0 | 4.6 | 248 s |
| 翠汐湾 | 标准 | 5/5 | 79.2% | 8.0 | 7.4 | 248 s |
| 翠汐湾 | 严酷 | 4/5 | 60.4% | 7.4 | 34.6 | 228 s |
| 赤礁环 | 悠闲 | 5/5 | 81.2% | 8.0 | 13.8 | 248 s |
| 赤礁环 | 标准 | 5/5 | 81.6% | 8.0 | 24.2 | 248 s |
| 赤礁环 | 严酷 | 3/5 | 47.6% | 6.8 | 38.0 | 208 s |
| 霜雾屿 | 悠闲 | 5/5 | 78.0% | 8.0 | 16.8 | 248 s |
| 霜雾屿 | 标准 | 5/5 | 76.4% | 8.0 | 24.4 | 248 s |
| 霜雾屿 | 严酷 | 2/5 | 25.2% | 6.0 | 39.6 | 180 s |

目标达成：悠闲/标准 100% 稳定通关；严酷胜率 80% / 60% / 40% 逐章递减，平均核心比标准低 16–51 个百分点。

---

## 5. 可升级提示 + 点击即升级（已落地）

### 行为

- **出现条件**：`Sim::check_upgrade(id)` 成功（未满级、资源足够、对局未结束），非自动通关模式。每帧按 `sim.buildings` 重新计算，无缓存延迟。
- **紧凑态**：34×30 金色圆形胶囊 `↑`，位于屋顶上方 0.72–1.50 高度（Shed 0.86 / TideMill 1.32 / Harpoon 0.72 / Mortar 0.76 / Warden 1.50，另加 `raises*0.26`）。
- **展开态**：悬停徽标（`Hovered`）、悬停建筑（`pointer.hovered_tile`）或已选中该建筑时，变为 32 px 高胶囊：`↑ 升级 Lv.N · X木 Y珠`，宽度按字符估算（34–248 px）。
- **点击即升级**：徽标是标准 `ui_widgets::Button` + `ActionButton(UiAction::UpgradeBuilding(id))`，复用全局 `on_activate` 观察者 → `flow.rs` 执行 `Command::UpgradeBuilding`。无需先选中；成功后的扣费、升级 VFX/音效、Lv3 精英模型切换、提示 toast、检查器刷新全部走原有事件链。
- **弹入与提示音**：新出现/新变得可负担的徽标执行 0.22 s ease-out-back 缩放（0→1）；每帧最多播放一次轻量合成提示音（`collect_pearl`，0.20 增益）。
- **避免遮挡与误触**：
  - 徽标层在 HUD 根节点中位于暗角之后、所有 HUD 面板之前 → 视觉与拾取都在面板之下；被面板挡住的徽标仍可通过选中建筑 + 面板按钮 / `U` 升级。
  - 徽标带 `UiBlocker`，点到徽标不会穿透到地块。
  - 所有徽标按锚点 y 排序；若与已放置徽标重叠则下移（每次 `h+4`，最多 8 次；超出视口底部则隐藏）。
  - 弹窗（暂停/设置/帮助/馈赠/结算）、建造模式、`awaiting_boon`、对局结束、自动通关时隐藏；资源不足/满级/建筑被卖时立即 despawn。
  - `update_pointer` 的 `UiBlocker` 查询忽略 `Visibility::Hidden`，隐藏徽标不会拦截图块点击。
- **检查器同步**：右侧选中建筑时升级按钮在可负担时改用 `BtnStyle::UpgradeBadge` 金色高亮；`U` 与 `UpgradeSelected` 保留。

### 实现位置

| 文件 | 内容 |
|---|---|
| `crates/tiny_isle_game/src/ui/prompts.rs` | `UpgradePrompts` 资源、`PromptEntry`、`PromptUiQueries`（SystemParam 合并 6 个查询避免参数超限）、`sync_upgrade_prompts` 系统：收集→清理→屏幕投影/错位→生成→更新 |
| `state.rs` | `UiAction::UpgradeBuilding(u32)` |
| `flow.rs` | 处理 `UpgradeBuilding(id)`，与面板升级共用 `exec_sim` |
| `ui/theme.rs` | `BtnStyle::UpgradeBadge`、`C_ON_GOLD`、按钮文字色 |
| `ui/hud.rs` | `HudRuntime.prompt_layer`；在暗角后创建全屏提示层；检查器按钮高亮；清理 HUD 时重置 `UpgradePrompts` |
| `ui/mod.rs` | `pub mod prompts;` |
| `main.rs` | `init_resource::<UpgradePrompts>()`；`sync_upgrade_prompts` 加入 `GameSet::Ui`，`.after(update_hud_dynamic).before(update_button_styles)` |
| `game.rs` | `update_pointer` 忽略隐藏的 `UiBlocker` |
| `camera.rs` 等 | 无接口变化；徽标每帧读取相机投影 |

---

## 6. 验收清单（已完成）

### 地图与范围

- [x] 每章 `tiles.len() == 91`、`buildable_count() == 70`、潮道格 20、岛心 1；`tide_cycle::balance_and_chapters_are_valid` 覆盖。
- [x] 核心校验/生成器/客户端 `route_y`/水面/底座/外圈道具/相机均从统一常量或数据派生；旧写死值 `37/12/3.82/4.29/10.4/8.8` 已清除（`sync.rs` 朝向采样上限也改为 `ROUTE_LENGTH`）。
- [x] 底座/水面/水 shader 实机截图无穿帮；三生态与终波霜雾屿（0.96 潮线）正常。
- [x] 默认镜头容纳 91 格岛屿，缩放 9.5–23.0，三章截图构图合格。
- [x] 射程/溅射/光环在检查器与 Codex 显示新值。

### 升级提示与点击升级

- [x] 未满级且资源够：屋顶浮出金色 `↑`（截图 `docs/screenshots/gameplay_low.png` 可见 6 个徽标，选中的潮汐炮展开为 `↑ 升级 Lv.3 · 30木 32珠`）。
- [x] 悬停/选中展开，移开恢复；多徽标重叠时自动错位。
- [x] 点击徽标 → `handle_ui_actions` → `Command::UpgradeBuilding`；不穿透地块；成功后徽标更新/消失由每帧同步保证。
- [x] 暂停/帮助/设置/馈赠/结算/建造模式/{autoplay} 隐藏；卖出/重开/退主菜单无残留（HUD 根销毁 + `UpgradePrompts` 重置）。
- [x] 检查器金色高亮与 `U`/面板按钮保留。

### 工程与发布

- [x] `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（27 个测试：23 核心 + 4 客户端）全绿。
- [x] `tools/build_sculta_assets.ps1 -Render` 50/50 成功；`python tools/check_assets.py` 通过（24,730 三角面、50 清单、21 音效）。
- [x] 四张接触表、`prop_base_diorama` 蓝图、`docs/renders/` 全部刷新。
- [x] 9 张最终截图重拍（主菜单、章节选择、图鉴、低潮、高潮、馈赠、Boss、胜利、失败）。
- [x] `tools/package.ps1` 重新打包 `dist/TinyIsle/`；`tools/autoplay_smoke.ps1` 真实发布客户端三章标准全部 PASS（详见 `PLAYTEST.md`）。
- [x] `tools/ci.ps1` 一键门禁通过（见 PLAYTEST / 发布记录）。

---

## 7. 追加（2026-12-29）：窗口自适应与文本提示框紧凑化

- **窗口适配**：`fit_window_to_monitor` 在首帧把初始窗口限制在主显示器逻辑宽 92% / 高 90% 内并居中，最小尺寸 800×450；`update_ui_scale` 每帧把窗口尺寸换算为 Bevy `UiScale`（`fit_ui_scale = max(min(w/1600,h/900), min(w/1360,h/900))`，钳制 0.35–1.75）→ 16:9 与超宽屏由高度驱动（多余宽度留白），4:3/窄屏用 1360 逻辑宽度保底避免 HUD 列重叠。
- **相机 FOV 适配**：`fit_camera_fov` 在宽高比 <16:9 时加宽垂直 FOV（上限 82°），保持 16:9 的水平取景，岛屿不会被横向裁掉。
- **升级徽标重投影**：`sync_upgrade_prompts` 把 `world_to_viewport` 返回的逻辑像素除以 `UiScale` 后再定位 `UiNode`，缩放窗口后徽标仍贴在屋顶上方。
- **文本提示框紧凑化**：左列 392→324 px（资源字号 20→18，教学正文 15.5→12.5，标题 15→13.5），右列 330→286 px（预报标题 20→17、正文 15→12.5；检查器标题 21→17.5、状态 14.5→12.5、按钮 118–146×36 → 130–146×31、页脚 12.5→11.5；手册 14→12），顶部中央潮汐条 580→530 px，右上按钮 46–62×38 → 40–60×34，右下技能按钮 190×46、19 px 保持不变；升级徽标 34×30 → 30×26、展开高度 32→28、字号 13–15.5。
- **后续同批优化（2026-12-29）**：设置新增「窗口模式」+ `F11` 切换「窗口 / 无边框全屏」（`apply_window_mode` 持久化偏好并记住/恢复窗口尺寸；无边框全屏启动不再与 `fit_window_to_monitor` 几何写入冲突）；右上 1×/2×/3× 当前速度高亮；修复建造栏选中高亮被通用按钮样式覆盖（`update_button_styles` 先于 `update_hud_colors`，只覆盖选中项，保留悬停/按下）；馈赠三选一支持数字键 1/2/3（含小键盘）；新增 `settings`/`help` 截图预设与帮助文案。
- **验证**：新增 `--size WxH` 开发参数；以 1600×900、1920×1080、1280×720、1024×768、960×720 五种窗口实拍验证无重叠/裁切；全屏 1920×1080 启动与 `F11` 窗口→全屏→窗口往返经后台窗口消息探针验证（恢复 1600×900 居中）；升级徽标点击通过后台窗口真实 `WM_LBUTTONDOWN/UP` 命中投影位置并触发 `upgrade badge click building=6 ok=true level=2`；新增 2 个客户端单测（UI 缩放与相机 FOV）；再追加无尽回响修复（集齐 15 馈赠后清潮自动 +12 信标 / +24 木 / +12 珠并直接进入下一潮，回归测试覆盖，工作区测试总数 27）；涨潮/高潮/退潮时预报显示「战场：剩余 / 计划」；水面镇潮灯干燥区从 4 个扩到 8 个；11 张 1600×900 截图重拍（9 核心 + settings/help）。

---

## 8. 已知边界

- 徽标投影到 HUD 面板下方的建筑默认被面板遮挡，需选中建筑后用检查器升级或按 `U`（设计上的分层取舍，避免徽标盖住资源/预报面板）。
- 徽标只做 CSS 像素级屏幕空间错位，不做 3D 遮挡剔除（被前景建筑挡住的徽标仍会显示在屋顶上方；俯视沙盘下视觉干扰很小）。
- 徽标 UI 点击已用真实 Win32 鼠标消息验证（后台窗口、不抢前台光标）：读取含 1 座拾木棚的 `run.ron` 后点击屋顶徽标投影点，日志 `upgrade badge click building=6 ok=true level=2`；物理鼠标外设与 3D 前景遮挡剔除仍不在自动化覆盖范围。

---

## 9. 追加（2026-12-29）：仓库技能驱动的 P0–P2 质量/可访问性/性能优化

按仓库内 `.opencode/skills/` 的 9 个游戏/Bevy 技能（`bevy-ecs`、`tower-defense`、`game-ui-ux`、`game-feel`、`game-visuals`、`performance-optimization`、`shader-programming` 等）审阅后，全量实施 P0–P2（Blender 系列技能因资产走 Sculta 管线未运行）。详细数据见 [../PLAYTEST.md](../PLAYTEST.md)、[../PERF.md](../PERF.md)、[../analysis/td_curve/README.md](../analysis/td_curve/README.md)。

### P0 缺陷修复与基础加固

| 项 | 问题 | 落地 |
|---|---|---|
| 镜头震动 | `Settings.camera_shake` 只存储/显示，相机从未读取 | `camera::effective_shake` 在关闭时清零 trauma；开启时按 trauma 附加轻微推镜（`punch`）；单测覆盖 |
| 弹窗返回栈 | 暂停 → 帮助后 `Esc` 关闭直接回到对局而不是暂停；暂停中 `F1` 无效 | `Modal::Help { from_pause }` + `Modal::opened_help/opened_settings/back_target`；`F1` 在 `None/Pause/Help` 间切换；单测 + 发布版 Win32 探针验证 |
| WGSL `smoothstep` | `water.wesl` / `sky.wesl` 存在 `edge0 > edge1` 的反向调用（WGSL 未定义） | 改为 `1.0 - smoothstep(0.0, edge1, …)`；截图对比视觉一致 |
| HUD/提示每帧重建 | 每帧格式化全部 HUD 文本、检查器 `format!` key、徽标 label/Node/UiTransform 全量写入 | 数值 stamp 缓存、`InspectorKey` 元组、徽标 label/宽度缓存与阈值化变更写入、按钮样式颜色变更门控 |
| 音效叠瀑 | `play_sfx` 无节流，Boss 波密集齐射会堆叠音频实体 | 按 id 最小间隔（45–300 ms，结算/音乐提示不限），单测覆盖 |
| 无头 ECS 测试 | UI/焦点逻辑缺乏无头验证 | `MinimalPlugins` + 手动 `ButtonInput` 驱动 `keyboard_focus`，验证模态作用域陷阱、隐藏/禁用过滤、焦点重建保留 |

### P1 塔防曲线与新怪提示

- 新增 `tools/td_curve_export.py`：从 `balance.ron` / `chapters.ron` 直接导出 `td_curve_check.py` 规格（珍珠 = 1.5 木等价、鱼叉塔 L1 参考塔 28g/24 DPS、击杀区 4.5/6.0、效率 0.6、时间排序 `count=1` 顺序群组还原四潮道并行出怪、击杀赏金 + 清潮奖励 + 低潮拾取期望值；开局低潮拾取计入 `start_gold`）。三章导出文件在 `docs/analysis/td_curve/`，`--strict` 均为 **0 errors / 0 warnings**。
- 复核期间：计入开局拾取前霜雾屿被模型误报 8 个 WALL（模型假设第一波前无收入）；计入后全部进带。赤礁环第 6–8 波曾连续低于 0.6 触发 trivial 警告，按技能建议将赤礁环 w6 潮蟹 30→36（生成器 + `chapters.ron`），曲线通过；机器人胜率/平均核心与自动通关结果保持不变（标准 5/5，严酷 80/60/40）。
- 预报新增 `（新）` 标记：战役中首次出现的海怪种类会标注，无尽模式关闭。

### P2 交互/设置/性能/文档

- **键盘焦点与导航**（`ui/focus.rs`）：方向键/WASD 空间移动、`Tab`/`Shift+Tab` 循环、`Enter`/`Space` 经 `UiQueue` 激活、鼠标悬停同步焦点、模态/界面作用域隔离、隐藏祖先/禁用/`FocusSkip` 过滤、`FocusDefault` 默认焦点（开始航程 / 启航 / 图鉴首标签 / 继续对局）、设置重建后按动作保持焦点、暖白描边+悬停底色样式。`FocusInput.consumed` 防止 `gameplay_input` 同帧重复处理按键。发布版 Win32 探针完整走通「主菜单 → 设置 → 字号 3 档循环 → 减弱闪烁开 → 镜头震动关 → 完成 → 章节选择 → 启航 → 暂停 → 帮助 → 暂停 → 继续 → 暂停 → 帮助 → 确认」，日志与 `profile.ron` 持久化一致。
- **设置扩展**：`Settings.ui_scale`（1.0 / 1.15 / 1.30）与 `Settings.reduce_flash`；设置弹窗 9 行（行高 44→40）；旧存档缺字段按默认值反序列化；`fit_ui_scale_with_pref` 以 1230×692 逻辑空间上限封顶用户字号偏好；`flash_alpha` 在减弱闪烁时 ×0.35。1600×900 / 1920×1080 / 1280×720 / 1024×768 及 130% 字号偏好在 1600×900 / 1280×720 / 1024×768 实拍无重叠/裁切。
- **性能基准**：新增 `--bench <scene> <frames> <out.json>`（`dev.rs`，暖机 45 帧，`PresentMode::AutoNoVsync`，输出 avg/p50/p95/p99/max/min）与 `tools/perf_smoke.ps1`，文档 `docs/PERF.md`。1600×900 Boss 场景 300 帧 ×3：2.339 ms → 2.106 ms 平均（−10.0%），p95 2.960 → 2.636 ms（−10.9%），60 FPS 预算余量 >6×。
- **验证**：工作区测试 27 → **41**（核心 23 + 客户端 18）；`tools/ci.ps1`、`tools/package.ps1`（`dist/TinyIsle` 116.2 MB）、`tools/autoplay_smoke.ps1`（三章标准 Victory）、`F11` 往返探针、打包产物从无关工作目录启动截图、11 张 1600×900 截图重拍全部通过。
- **未提交项**：`.opencode/skills/` 为本地安装的第三方技能（来源/提交/许可见 `.opencode/skills/INSTALLED.md`），保持未跟踪、未提交。

---

## 10. 追加（2026-12-29）：二轮打磨 —— UI 写入门控 / 字体子集 / 无尽长局上限

针对首轮验收后仍发现的低风险热点继续优化，全部通过回归验证（详见 `docs/PLAYTEST.md` §P0–P2 第二轮、`docs/PERF.md`）。

### 10.1 UI 写入门控与零分配

| 文件 | 改动 |
|---|---|
| `ui/hud.rs` | 教学面板可见性改为直接 `Query<&mut Visibility>` 比较后写入（不再每帧 `Commands::insert`）；`update_hud_bars` 以 0.01% 阈值缓存 3 个 `Node` 写入；`update_hud_colors` 仅保留闪光层并比较背景色；`Sub`/`ForecastBody` 先比较 stamp 再在缓存未命中时扫描 91 格淹没数 |
| `ui/mod.rs` | 抽纯函数 `button_colors`（禁用 → 选中 → 按下 → 焦点 → 悬停 → 常态）并在 `update_button_styles` 一次算完选中建造卡/速度按钮，移除与 `update_hud_colors` 的每帧双重写入；`sync_modal_ui` 用 typed `ModalKey` 快照替换每帧 `format!`，`ModalCache::invalidate()` 替代字符串 clear；单测覆盖颜色优先级与 key 字段敏感度 |
| `ui/prompts.rs` | 复用 `Local<PromptScratch>` 的 `infos`/`positioned`/`placed`/`stale` 缓冲（移除每帧 `Vec`/`HashSet`/`HashMap` 分配），屏幕位置存入 `BadgeInfo.screen_pos`；弹窗/建造模式/结算隐藏时直接隐藏已有徽标并跳过投影/重叠/标签计算；无建筑且无残留时提前返回 |
| `ui/focus.rs`、`flow.rs` | 焦点移动/激活日志降为 `debug!`（弹窗/设置切换保留 `info!` 作为探针/支持日志） |

效果：`boss` 场景 300 帧 ×3 从 2.106 ms → **2.078 ms avg / 2.538 ms p95**（基线 2.339 / 2.960）；`low` 2.072 ms；视觉截图（低潮/高潮/Boss/设置/帮助/主菜单/图鉴/结算）逐项确认无变化。

### 10.2 字体子集

- 完整 OFL 原字体归档到 `assets_src/fonts/`（不进入 `dist/`）；`tools/subset_fonts.py` 扫描 `crates/**/*.rs` 与 `assets/data/*.ron` 并加上 ASCII/数字/标点/符号安全集，共 725 个用字，写入 `tools/font_glyphs.txt`。
- 子集结果：`SmileySans-Oblique.ttf` 2.51 MB → **165 KB**（715 glyphs）；`LXGWWenKai-Medium.ttf` 24.6 MB → **303 KB**（725 glyphs，100% 覆盖需求字）。运行时字体负载 27.1 MB → **0.47 MB（−98.3%）**。
- `tools/check_assets.py` 校验子集大小、原始字体存在，并在安装 `fonttools` 时校验 LXGW 覆盖全部所需字形；`python tools/subset_fonts.py --check` 通过。11 张截图重新检查无缺字；`dist/TinyIsle` 约 **89.5 MB**（原 116.2 MB）。
- 后续新增界面中文文案时只需 `python tools/subset_fonts.py` 重新生成子集（`pip install fonttools`）。

### 10.3 无尽模式长局稳定性

- `wave.rs` 新增 `ENDLESS_SWARM_CAP = 120`（普通敌群超限时按比例缩放并修剪最大组直到 ≤120）与 `ENDLESS_BOSS_CAP = 3`；无尽波次仍保持高潮线（≤0.99）、HP 缩放（每波 +5% 叠加基础 +6%/波）与首领分裂等压力增长。前 ~50 波普通敌数未触顶，深层无尽从“无限堆数量”转为“有界敌群 + 更高强度”。
- 测试：`endless_waves_scale_and_fit_the_tide_window` 覆盖 100 波（峰值、出怪 ≤23.6 s、普通敌 ≤120、Boss ≤3、每 5 波 1–3 个 Boss）；新增 `endless_long_run_reaches_deep_waves_without_soft_lock`，机器人带核心补血跑到第 51 波（index 50），校验存活峰值 ≤135、无软锁。
- 基准：新增 `--bench endless`（`dev.rs::run_to_endless_peak`，仅开发用核心补血以到达深层场景）；第 50 波高峰场景 70 敌存活 / 14 建筑，发布版 300 帧 ×3：avg **2.304 ms** / p95 **2.815 ms** / p99 **3.682 ms**（60 FPS 预算 13.8%）。
- 回归：`cargo test --workspace` 总数 **44**（核心 24 + 客户端 20）；`tools/ci.ps1`、`tools/autoplay_smoke.ps1`、发布版探针与逐尺寸/字号实拍继续通过。

---

## 11. 追加（2026-12-29）：核心玩法清晰度与局内状态修复

### 11.1 潮汐磨坊甜区预览（核心规则可视化）

- 核心新增：
  - `Sim::fresh_dry_height(kind, elevation)`：新建筑在指定地块高度的干燥高度（基座高脚 `stilt_bonus` + 月神祝祷，不含镇潮灯光环）。
  - `Sim::is_tidal_site_at_peak(elevation)`：`elevation < peak + flood_eps` 且 `fresh_dry_height(TideMill, elevation) > peak + flood_eps`，即基座在下次高潮被淹、磨坊顶部仍露出水面 → 高潮期「潮汐运转」产量翻倍。
  - 集成测试 `tidal_site_preview_matches_peak_mill_band`：第 1 潮峰值 0.22 下 0 级地块（0.12）为甜区、1 级（0.38）不是；第 8 潮峰值 0.84 下 2 级（0.64）为甜区、0 级与 3 级不是；月神祝祷使 `fresh_dry_height(TideMill, 0.12)` = 0.51 并在峰值 0.46 下仍为甜区。
- 客户端表现（`game.rs::update_gameplay_overlays`、`world.rs::OverlayMats`、`ui/hud.rs`）：
  - 淹没预览材质由蓝改为**琥珀色**（贴合既有「琥珀色地块」说明），新增 `OverlayMats.tidal` **青色**材质与 `GameplayVis.tidal_entities/tidal_key` 图层；仅在低潮且 `build_mode == Some(TideMill)` 时生成/更新（波次或建造模式变化才重建），覆盖所有「可建、未占用」的甜区地块。
  - 悬停甜区时放置指示标记按合法/安全显示绿色（不再按「会淹」显示中性色）。
  - 在甜区放下磨坊时弹出 toast「潮汐甜区：下次高潮时进入潮汐运转，产量翻倍」。
  - 建造模式检查器文案更新：「潮汐甜区：地面被淹、脚架干燥 → 产量翻倍。\n青色 = 甜区 · 琥珀色 = 会被淹。」（建造模式检查器会随 `build_mode` 变化自动重建）。
  - 新增开发截图预设 `--capture tidal`（翡翠湾低潮 + 选中潮汐磨坊建造模式）。实拍确认第 1 潮 19 个淹没格呈琥珀色、14 个可建甜区呈青色，卡片 2 金色选中、右侧建造说明完整；常规 `low.png` 同步重拍无回归。

### 11.2 修补信标快捷键与指引

- `gameplay_input`：当信标受损（`core_hp < core_max_hp`）按 `C` 执行 `Command::RepairCore`；非低潮/资源不足由 sim 返回中文错误并 toast + 错误音效；成功走现有 `CoreRepaired` 事件（VFX/音效/检查器刷新）。
- HUD 默认手册面板提示：「点击地块/建筑查看详情 · 低潮点击岛心或按 C 修补信标（15木 8珠） · F1 完整帮助」；帮助弹窗操作列表新增「C：低潮修补信标（也可点击岛心）」；README 操作表同步。

### 11.3 局内重开状态修复

- 问题：`RestartRun`（暂停菜单）/`PlayAgain`/`NextChapter`（结算弹窗）在 `AppState::Playing` 内重开属于 Bevy identity transition，不触发 `OnExit`/`OnEnter`；因此 `start_run` 的 `commands.init_resource::<GameplayVis>()` 不会重置已有资源，HUD 保留时 `boons_seen` 等状态仍是旧值。旧馈赠芯片在全新一局（0 馈赠）时不会被清空，且旧世界实体映射可能残留。
- 修复：`start_run` 改为 `commands.insert_resource(GameplayVis::default())`；`GameplayVis.boons_seen` 改为 `Option<usize>`（默认 `None`），`update_hud_dynamic` 以 `vis.boons_seen != Some(sim.boons.len())` 触发重建并记录 `debug!` 日志。HUD 持久化场景下，新局第一帧必然清理旧芯片并写入空状态。
- 探针验证（debug 版 + 含 3 个馈赠的 `run.ron` 存档）：主菜单继续航程 → 暂停 → ↓ 选择重新开始 → Enter。日志 `boon chips rebuilt count=3 → 0`、`starting run` 再次出现、无 WARN/ERROR；重开后世界/覆盖层/徽标/检查器均按新 `GameSession` 重建。

### 11.4 回归

- 工作区测试 **45**（核心 9 单测 + 16 集成 + 客户端 20）；`tools/ci.ps1` 通过（fmt、clippy `-D warnings`、45 测试、字体子集覆盖、资产校验）。
- 发布版重新打包（`dist/TinyIsle` ~89.5 MB），`tools/autoplay_smoke.ps1` 三章标准 Victory，键盘/设置/弹窗与 F11 探针通过，11 张 1600×900 截图重拍（帮助/低潮等含文案与预览更新），`--bench` 帧时间保持 ~2.0–2.3 ms。

---

## 12. 追加（2026-12-29）：P0 潮汐可读性（核心玩法信息表达）

不改任何数值与规则，只把已有潮汐结算逻辑变成玩家可读的预测与状态提示。

### 12.1 核心预测 API（`sim.rs` + `tide_cycle.rs`）

- 任意水位状态：`dry_height_at_water(b, water)`、`building_state_at_water(b, water)`、`mill_state_at_water(b, water)`。镇潮灯保护只计入「在该水位自身仍干燥」的灯（`warden_aura_active_at_water` / `is_protected_by_warden_at_water`），镇潮灯不保护自己；`building_dry_height` / `warden_aura_active` / `is_protected_by_warden` / `building_state` / `mill_state` 全部委托给对应 `*_at_water(..., self.water)`，行为保持不变。
- 下次高潮预测：`peak_dry_height(b)`、`peak_building_state(b)`、`peak_mill_state(b)`（取 `current_peak()`）。
- 集成测试 `peak_prediction_matches_live_state_for_wardens_raises_and_mills`：覆盖低地镇潮灯峰值失效导致邻塔被淹、2 级高地镇潮灯在 0.30 峰值撑住并救活 0 级友塔、0 级磨坊第 1 潮 Tidal / 第 5 潮 Flooded / 垫高一次后 Tidal、月神祝祷把 0 级棚屋从 Flooded 变 Active，并对所有建筑断言预测状态/高度与把 `sim.water = current_peak()` 后的真实接口逐项相等。

### 12.2 检查器与低潮警示圈

- `build_inspector` 在「垫高 x/2 · 下次高潮线」后新增「下次高潮：…」彩色结论行：普通/棚屋安全（余量 +x.xx）或会被淹；潮汐磨坊 潮汐运转 / 低潮待机（可垫高进入甜区）/ 会被淹；镇潮灯 光环有效 / 会被淹！光环将失效。`InspectorKey` 增加 `wave_index` 及峰值预测状态位；资源不足的「垫高」按钮改用 Ghost 样式。
- `OverlayMats.danger`（珊瑚色 90% 透明）+ `GameplayVis.risk_rings`：`update_gameplay_overlays` 在低潮为 `peak_building_state` 为 Flooded/Swamped 的建筑脚下绘制 `geom.ring` 警示圈（缩放 0.42）；售出、垫高、补灯后自动移除，非低潮/等待馈赠/结算时全部清理。与琥珀色淹没地块、青色磨坊甜区形成三层互补信息。
- 新增 `--capture risk`（第 5 潮峰值 0.54 的展示台），实拍确认选中鱼叉塔脚下珊瑚警示圈 + 右侧红色「下次高潮：会被淹！按 R 垫高或靠镇潮灯」；`--capture low` 中选中潮汐炮显示青色「安全（余量 +0.14）」。

### 12.3 文案修正、技能按钮与条件馈赠提示

- 建造卡状态：非低潮且资源足够时「退潮后可建」→「需干燥地块」（与实际 `check_place` 规则一致：任何潮相可建在当前干燥地块）。
- 号角/迎潮按钮分别加 `HornButton` / `CallTideButton` 标记；`update_button_styles` 结合 `GameSession` 判定不可用（`check_horn().is_err()` / 非低潮/等待馈赠/已结束），复用 `button_colors(..., disabled=true, ...)` 渲染禁用色，仍可点击查看中文错误 toast。
- 顶部中央潮汐面板新增 `HudField::BuffLine`（初始 `Visibility::Hidden`，`update_hud_fields` 查询带 `&mut Visibility`，仅状态变化时切换显示）：`active_buff_summary` 输出生效中的 `潮汐共鸣 +20% 攻速`、`白浪先机 +50% 攻速 2.0s`（0.1s 粒度倒计时）、`背水一战 +30% 塔伤`，用 `buff_line_stamp` 门控；单测 `active_buff_summary_reports_conditional_boons` 覆盖三种条件增益。

### 12.4 验证

- 工作区测试 **47**（核心 26 = 9 单测 + 17 集成；客户端 21）；字体子集重新生成（725 用字，LXGW 725 glyphs / 303.5 KB，Smiley 715 glyphs / 165.1 KB，合计 468.6 KB）。
- `tools/ci.ps1`、发布版自动通关三章、键盘/弹窗/F11 探针、`perf_smoke` 复核；`--capture buff` 确定性实拍确认「潮汐共鸣 +20% 攻速」增益行；11 张 1600×900 最终截图重拍（低潮安全预测、高潮需干燥地块+置灰按钮）。
