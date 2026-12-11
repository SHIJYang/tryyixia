# 微缩荒岛（微信小游戏 · Cocos Creator 3.7+）

当前阶段：**仅完成广告脚本框架**，尚未填充塔防/经营玩法。等你确认广告逻辑后再继续。

## 已生成的文件

```
assets/
├── scripts/
│   ├── config/AdConfig.ts     # 广告位 ID 占位符 + 频次参数（唯一维护处）
│   ├── ad/AdManager.ts        # 激励视频全局单例 / 插屏 / Banner 框架
│   ├── core/GameManager.ts    # 入口脚本：onLoad 初始化 AdManager，含玩法钩子
│   └── ui/RevivePopup.ts      # 复活弹窗 Prefab 脚本框架
├── scenes/                    # 待在编辑器中创建入口场景
└── prefabs/                   # 待在编辑器中创建 RevivePopup.prefab
package.json                   # Cocos Creator 项目标识（creator 3.7.0）
tsconfig.json                  # 由编辑器 temp/ 配置扩展
project.config.json            # AppID 已改为测试 AppID wx6ac3f5090a6b99c5
game.json                      # 竖屏配置（portrait）
```

旧的原生 JS 模板文件（`game.js`、`js/`、`images/`、`audio/` 等）**未删除**，保留作为参考。
Cocos 项目只识别 `assets/` + `package.json`，这些文件不影响构建；确认新工程无误后可自行清理。

## 在 Cocos Creator 编辑器中还需做的 3 件事

脚本已经写好，但 `.scene` / `.prefab` 必须由编辑器生成（含 UUID 与 .meta 文件），无法手写：

1. **创建入口场景** `assets/scenes/Main.scene`
   - 根节点挂 `GameManager` 脚本。
   - 场景中保留一个 `Canvas` 节点（`GameManager` 会查找它来挂载弹窗）。

2. **创建复活弹窗 Prefab** `assets/prefabs/RevivePopup.prefab`
   - 根节点挂 `RevivePopup` 脚本。
   - 根节点下放两个按钮，分别拖到脚本的 `reviveButtonNode`（看视频复活）和 `leaveButtonNode`（残忍离开）。
   - 回到 `Main.scene`，把该 Prefab 拖到 `GameManager.revivePopupPrefab`。

3. **构建发布**
   - 菜单：`项目 → 构建发布`，发布平台选 **微信小游戏**。
   - AppID：暂用测试 AppID `wx6ac3f5090a6b99c5`；上线前替换。
   - 设备方向：**Portrait（竖屏）**。
   - 产物目录：`build/wechatgame/`，应包含 `game.json`、`project.config.json`、`game.js`。
   - **包体检查**：主包 ≤ 4MB。若超出，在构建面板配置「资源服务器地址」，把大图/音频分离后走网络加载。

## 广告逻辑确认清单（请重点核对）

| 约束 | 实现位置 | 说明 |
|---|---|---|
| 激励视频全局单例 | `AdManager.init()` | 只调用一次 `wx.createRewardedVideoAd`，三场景复用 |
| 按场景区分奖励 | `showRewarded(scene, ...)` 的 `currentScene` | `revive` / `double_coin` / `energy` |
| 严格奖励判定 | `onClose` 中 `res.isEnded === true` | 中途关闭只走 `onFail('user_closed')` |
| ID 集中管理 | `AdConfig.ts` 的 `AD_UNITS` | 全部为 `adUnit-xxxxxxxx` 占位符 |
| 失败不阻塞 | `_failPending()` → toast + `onFail` | load/show 失败均兜底，玩法可继续 |
| 频次控制 | `AdConfig.AD_LIMITS` | 复活 5 次/日、体力 3 次/日、插屏每 3 关、Banner 距底 ≥100px |

补充：`wx.reportAnalytics` 相关调用已在 `_report()` 中注释，需先在微信公众平台后台配置事件名与参数后取消注释。

## 验收方式

1. 微信开发者工具导入 `build/wechatgame/`，开启「模拟广告」。
2. 触发关卡失败 → 点击「看视频复活」→ 确认 `onClose({ isEnded: true })` 执行并打印 `[GameManager] 复活成功`。
3. 模拟中途关闭 → 确认不发奖励、弹窗保留、可重试。
4. 断网点击广告按钮 → 确认出现 toast、无崩溃、后续操作正常。
5. 真机调试：未开通流量主时可拉取微信官方测试广告（测试广告位 ID 需在后台申请，勿随意编造）。

## 下一步（待你确认后）

- 体力系统（`wx.setStorageSync('lastEnergyRecoverTime', ...)` + `onShow` 差分恢复）。
- 关卡失败/成功结算界面、双倍金币按钮、体力弹窗。
- 微缩文明建造 + 轻量塔防核心玩法。
