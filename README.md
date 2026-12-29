# 微缩荒岛 · Tiny Isle

> 潮汐攻防沙盘 —— 低潮抢地拾贝，涨潮死守高台。
> 一款用 **Rust + Bevy 0.20** 编写的 Windows 原生 3D 游戏；全部 3D 模型由 **Sculta（纯 Rust 无头建模引擎）** 以代码生成。

![主菜单](docs/screenshots/main_menu.png)

## 核心体验

**潮水同时是地图、时钟、经济与敌人。**

> 低潮抢建拾取 → 涨潮海怪登陆 → 高潮死守（水位淹没低处）→ 退潮残敌搁浅清场 → 三选一潮汐馈赠 → 下一潮。

- **水位即规则**：地块高度 `0.12 / 0.38 / 0.64 / 0.92`，岛心 `1.06`。水位高过建筑「干燥高度」即被淹没——塔停火、磨坊停工、镇潮灯失效，但建筑不会毁坏，水退自动恢复。
- **潮汐磨坊**：自带宽脚 `+0.26`。水位漫过基座但未没顶时进入「潮汐运转」，潮珠产量翻倍；如何在越来越高的高潮线里保住这片甜区，是每局的核心取舍。低潮放置潮汐磨坊时，地图会用**青色**标出当前高潮线下的潮汐甜区、**琥珀色**标出会被淹没的地块；在甜区落成时会弹出提示。
- **镇潮灯**：在周围撑起干燥区（其他建筑 `+0.26` 干燥高度）并减速敌人；自身被淹则失效，且不能被其他镇潮灯保护。
- **垫高**：每次 `+0.26`，最多 2 次，随时可做（哪怕已经泡在水里）；升级/垫高/出售在涨潮时也能执行。
- **潮汐预测与风险提示**：选中建筑时检查器直接给出「下次高潮」结论（安全余量 / 会被淹 / 磨坊潮汐运转 / 镇潮灯是否有效）；低潮时会被淹的建筑脚下显示珊瑚色警示圈（预测会计入垫高、月神祝祷与自身能撑过高潮的镇潮灯保护）。顶部潮汐条在「潮汐共鸣 / 白浪先机 / 背水一战」生效时显示增益行与倒计时；号角 / 迎潮不可用时按钮置灰；非低潮建造卡显示「需干燥地块」。
- **退潮即清场**：退潮阶段残敌搁浅（减速并持续掉血），退潮结束仍未死者被浪卷走，本潮即守住。
- **退潮号角**：冷却 40 秒，强制潮水骤退 4.5 秒，立刻救活被淹建筑并让全体敌人搁浅。
- **潮汐馈赠**：每波退潮后三选一（15 种，不重复），只强化已有规则，不新增系统。
- **一键升级徽标**：建筑未满级且资源足够时，屋顶上方会浮出金色 `↑` 徽标（带弹入动画与提示音）；悬停或选中会展开为「升级 Lv.N · 花费」，**直接点击徽标即可升级**，无需先选中建筑。右侧面板升级按钮同步金色高亮，`U` 快捷键保留。

深度规则与数值见 [docs/design/GAMEPLAY.md](docs/design/GAMEPLAY.md)。

## 截图

| 章节选择 | 潮汐图鉴 |
|---|---|
| ![章节选择](docs/screenshots/chapter_select.png) | ![图鉴](docs/screenshots/codex.png) |
| **低潮：抢建与预报** | **高潮：死守** |
| ![低潮](docs/screenshots/gameplay_low.png) | ![高潮](docs/screenshots/gameplay_peak.png) |
| **潮汐馈赠三选一** | **Boss 大潮** |
| ![馈赠](docs/screenshots/boon_picker.png) | ![Boss](docs/screenshots/gameplay_boss.png) |
| **航程完成** | **信标熄灭** |
| ![胜利](docs/screenshots/victory.png) | ![失败](docs/screenshots/defeat.png) |
| **设置（窗口 / 字号 / 闪烁 / 画质 / 音量）** | **操作与规则** |
| ![设置](docs/screenshots/settings.png) | ![帮助](docs/screenshots/help.png) |

> 截图由内置开发工具在真实客户端渲染：`tiny_isle.exe --capture <preset> <out.png>`。

## 内容量

- **3 章 × 8 潮**：翠汐湾（教学海岸）、赤礁环（双 Boss / 富珠）、霜雾屿（终波高潮线 0.96，连 0.92 高地也会被淹）。
- **半径 5 的 91 格岛屿**：4 条潮道各 5 格（共 20 格）+ 岛心，**70 格可建**（旧版 24 格）；单条海怪路线长 6.0 格。鱼叉塔射程 1.85–2.10、潮汐炮 2.45–2.70（溅射 0.72–0.88）、镇潮灯光环 1.85–2.35，配合 15×15 水面、**无圆形围墙的方形木桌面展示台**与重新校准的波次/严酷难度。
- **5 座可建建筑**：拾木棚、潮汐磨坊、鱼叉塔、潮汐炮、镇潮灯；各 3 级（Lv3 更换精英模型）+ 2 级垫高。
- **5 种海怪**：潮蟹、藤壶卫（35% 护甲）、幽光水母（免疫减速）、珊瑚祭司（治疗周围）、深渊巨螯（Boss，半血分裂 4 只潮蟹）。
- **15 种潮汐馈赠**、3 档难度、通关后解锁**无尽潮汐**：无尽模式集齐 15 种馈赠后，每次清潮自动触发「潮汐回响」（信标 +12、木材 +24、潮珠 +12）并直接进入下一潮，不会卡在空馈赠；涨潮/高潮/退潮时右侧预报实时显示「战场：剩余 / 计划」敌数。后期无尽波次的普通敌群上限 120、Boss 上限 3（继续以血量/高潮线增长压力），保证 50 波以上仍稳定在 12–14% 的 60 FPS 帧预算内。
- **3 套生态**：翡翠草甸 / 赤红珊瑚 / 霜蓝苔原，各自拥有 4 档高度地块、3 种生态装饰、专属水色天空色板。
- **50 个 Sculta 生成的 GLB**：12 地块、9 装饰、6 沙盘/海面道具与拾取物、16 建筑与可动部件、5 海怪、2 弹体。
- **完整客户端体验**：主菜单动态沙盘、章节选择、3D 转台图鉴、教学清单、暂停/设置/帮助、结算与解锁、自动存档与「继续航程」（按 `Esc` 退到主菜单会保留进度）。
- **窗口自适应与紧凑 HUD**：界面以 1600×900 为设计基准随窗口自动缩放（高度优先、窄屏/4:3 按 1360 逻辑宽度保底），初始窗口按主显示器可用区域适配并居中；窄窗口自动加宽相机垂直 FOV 避免岛屿被横向裁切；升级徽标每帧按 UI 缩放重新投影。教学、预报、手册、检查器与升级徽标均已缩小，给沙盘留出更多空间。设置新增「界面字号」（紧凑 / 标准 115% / 大 130%，小窗口/4:3 下按可用逻辑空间自动封顶）与「减弱闪烁」（全屏闪光不透明度 ×0.35），「镜头震动」开关会真正作用于相机抖动与轻微推镜。
- **键盘可玩**：菜单与弹窗支持方向键 / WASD 空间导航、`Tab` / `Shift+Tab` 循环、`Enter` / `Space` 确认，`Esc` 逐级返回（例如 暂停 → 帮助 → 返回暂停）；焦点以暖白描边高亮，鼠标悬停会同步焦点，弹窗重建（如切换设置项）后焦点保持在原选项。
- **显示模式与操作反馈**：设置内或 `F11` 可切换「窗口 / 无边框全屏」，自动记住窗口尺寸与偏好；右上角 1×/2×/3× 速度按钮有高亮当前档位；底部建造栏选中高亮（同时保留悬停/按下反馈）；馈赠三选一支持点击卡牌或数字键 1/2/3 选择；预报会对本章首次登场的新海怪标注 `（新）`。
- **性能**：HUD 文本/进度条/闪光、检查器、升级徽标、弹窗缓存与按钮样式均为按值变更驱动（静止时跳过字符串分配、缓冲重建、文本重排与 UI 脏写，升级徽标复用 scratch 并在弹窗/建造模式下跳过投影），高频战斗音效按 id 节流；发布版 `--bench` 在 1600×900、VSync 关闭下：`boss` 平均 2.08 ms / p95 2.54 ms，`low` 2.07 ms，无尽第 50 波高峰 2.30 ms（60 FPS 预算 16.67 ms 的 12.5% / 13.8%）。详见 [docs/PERF.md](docs/PERF.md)。
- **轻量发布包**：完整 OFL 字体归档在 `assets_src/fonts/`（不随包发布），运行时字体按 725 个实际用字子集化（27.1 MB → 0.47 MB，−98.3%），`dist/TinyIsle` 约 89.5 MB。
- **原创音频**：程序化合成的昼夜双轨 BGM、海浪环境声、21 个音效。

## 操作

| 操作 | 按键 |
|---|---|
| 选择地块 / 建造 / 拾取 | 鼠标左键 |
| 选择建筑（再按取消） | `1`–`5` 或底部建造栏（`Shift` 连续放置） |
| 一键升级（无需先选中） | 点击建筑屋顶上方金色 `↑` 升级徽标（可升级时出现） |
| 选择潮汐馈赠 | 点击卡牌，或按 `1` / `2` / `3` |
| 升级 / 垫高 / 出售 | `U` / `R` / `X`（或右侧面板按钮） |
| 切换目标优先级（最前/最强/最近） | `T` |
| 退潮号角 | `B` |
| 修补信标（低潮且信标受损） | `C`（或点击岛心 → 修补按钮，15 木 8 珠回复 20） |
| 提前迎潮（低潮时） | `Enter`（剩余时间折算奖励木材） |
| 暂停 / 继续 | `Space` 或 `Esc`（暂停时 `Space`/`Enter` 触发当前焦点「继续对局」） |
| 菜单 / 弹窗 / 设置 | 方向键或 `WASD` / `Tab` 选择按钮，`Enter` / `Space` 确认，`Esc` 返回上一层 |
| 调整速度 1× / 2× / 3× | 右上按钮或 `-` / `=` |
| 环绕 / 平移 / 缩放 | 右键拖动（或 `Q`/`E`）/ `WASD` / 滚轮 |
| 取消放置 / 取消选择 | 鼠标右键或 `Esc` |
| 帮助与规则 | `F1`（暂停中打开后 `Esc`/`Enter` 返回暂停） |
| 窗口 / 无边框全屏 | `F11`（或设置 → 窗口模式） |

## 运行与构建

要求：Rust（已验证 1.101.0，edition 2024）、Windows + MSVC 构建工具、支持 Vulkan/DX12 的显卡。

```powershell
# 本机工具链不在 PATH 时先加载（其它机器可跳过）
. .\tools\dev_env.ps1

cargo run -p tiny_isle_game --release                 # 直接运行
powershell -File tools/package.ps1                    # 生成 dist/TinyIsle（exe + assets + licenses）
.\dist\TinyIsle\tiny_isle.exe                         # 独立运行
```

可选数据目录：默认在 `%APPDATA%\tinyisle\TinyIsle\data`；设置环境变量 `TINY_ISLE_DATA_DIR` 可重定向存档。修改界面用字后运行 `python -m pip install fonttools` 与 `python tools/subset_fonts.py` 重新生成字体子集（完整原字体在 `assets_src/fonts/`）。

### 质量门禁

```powershell
powershell -File tools/ci.ps1                         # fmt + clippy -D warnings + tests + asset check
cargo sim                                             # 无头平衡模拟：3 章 × 3 难度 × 5 种子
cargo test --workspace                                # 47 个测试
powershell -File tools/autoplay_smoke.ps1             # 真实客户端自动通关三章（约 1–2 分钟）
powershell -File tools/perf_smoke.ps1                 # 发布版帧时间基准（boss，默认 3×300 帧；-Scene low|endless 可选）
python tools/subset_fonts.py --check                  # 校验字体子集覆盖全部用字（需 pip install fonttools）
powershell -File tools/perf_smoke.ps1 -Scene endless  # 无尽第 50 波高峰帧时间
# 塔防压力曲线检查（需要仓库内 .opencode/skills 的 tower-defense 技能脚本）
python tools/td_curve_export.py
python .opencode/skills/tower-defense/scripts/td_curve_check.py docs/analysis/td_curve/frostveil_isle.json --strict
```

### 开发 / 截图 / 自动通关

```powershell
# 实机截图（preset：menu / chapters / codex / low / peak / boon / victory / defeat / boss / settings / help / tidal / risk / buff）
.\target\release\tiny_isle.exe --capture low docs\screenshots\gameplay_low.png
# 指定窗口尺寸验证自适应布局（WxH，默认 1600x900）
.\target\release\tiny_isle.exe --size 1280x720 --capture low docs\screenshots\gameplay_low_720p.png
# 真实客户端自动游玩整章（内部以 10× 速度驱动同一套 UI / 渲染 / 事件）
.\target\release\tiny_isle.exe --autoplay emerald_cove standard
# 发布版帧时间基准（输出 JSON：avg/p50/p95/p99/max；scene：boss / low / endless）
.\target\release\tiny_isle.exe --size 1600x900 --bench boss 300 bench.json
# 重新生成运行时字体子集（源码/数据新增用字后运行）
python tools/subset_fonts.py
```

## 目录结构

```
crates/tiny_isle_core/     纯 Rust 模拟核心（零 Bevy 依赖，可无头测试）
  src/{tide,building,enemy,wave,boon,pickup,sim,save,balance,...}
  src/bin/balance_report.rs   平衡机器人报告
  tests/                      潮汐循环/淹没/经济/馈赠/存档/全章平衡/无尽
crates/tiny_isle_game/     Bevy 0.20 客户端
  src/{game,flow,sync,camera,env,world,vfx,audio,dev,state,data,...}
  src/ui/{hud,menus,prompts,focus,theme,mod}.rs   升级徽标在 prompts.rs；键盘焦点在 focus.rs
assets/
  models/{tiles,decor,props,buildings,enemies,projectiles}/ 50 GLB + asset_manifest.json
  data/{balance.ron,chapters.ron}   唯一数值/关卡事实来源（编译期嵌入）
  shaders/{water.wesl,sky.wesl}    自定义 WESL 水面与天空
  fonts/                        运行时字体子集（~0.47 MB，由 subset_fonts.py 生成）
  audio/ textures/ ui/
assets_src/
  fonts/                        完整 OFL 原始字体（仅用于重新生成子集，不进入 dist）
  README.md
sculta/
  lib/prelude.sculta              共享建模宏
  assets/{tiles,decor,props,buildings,enemies,projectiles}/*.sculta
  previews/bld_tide_mill*.sculta  仅渲染用展示图源（完整磨坊+水车，不导出 GLB）
tools/                       资产生成（Sculta/关卡/音频/UI贴图/接触表/字体子集）/ 校验 / 打包 / CI / 自动通关 / 性能基准 / 压力曲线导出
docs/                        设计、架构、ADR、四视图、蓝图、截图、试玩报告、性能报告、曲线分析（analysis/td_curve）、CREDITS
licenses/                    字体 OFL 原文
```

## 工程与设计说明

- 架构总览：[docs/architecture/OVERVIEW.md](docs/architecture/OVERVIEW.md) · ADR：[0001 Bevy 0.20](docs/architecture/adr/0001-bevy-020.md)、[0002 核心/表现分离](docs/architecture/adr/0002-core-game-split.md)、[0003 Sculta 资产管线](docs/architecture/adr/0003-sculta-pipeline.md)
- 玩法规则与数值：[docs/design/GAMEPLAY.md](docs/design/GAMEPLAY.md)
- 美术方向：[docs/design/ART_DIRECTION.md](docs/design/ART_DIRECTION.md)
- 试玩与平衡记录：[docs/PLAYTEST.md](docs/PLAYTEST.md)
- 性能基准与优化记录：[docs/PERF.md](docs/PERF.md) · 塔防压力曲线分析：[docs/analysis/td_curve/README.md](docs/analysis/td_curve/README.md)
- 扩岛、升级徽标与技能优化落地记录：[docs/design/OPTIMIZATION_PLAN.md](docs/design/OPTIMIZATION_PLAN.md)
- 许可与来源：[docs/CREDITS.md](docs/CREDITS.md) · [CHANGELOG.md](CHANGELOG.md) · [CONTRIBUTING.md](CONTRIBUTING.md)

## 许可与来源

- 代码：MIT OR Apache-2.0。
- 3D 模型与贴图/音频：本项目原创，由 `sculta/` 脚本、`tools/gen_audio.py`、`tools/gen_ui_textures.py` 生成（CC0）。
- 字体：得意黑 Smiley Sans（OFL 1.1）、霞鹜文楷 LXGW WenKai（OFL 1.1），许可原文见 `licenses/`。
- 详见 [docs/CREDITS.md](docs/CREDITS.md)。
