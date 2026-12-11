/**
 * assets/scripts/core/GameManager.ts
 * 游戏入口脚本：挂载到入口场景的根节点，负责初始化广告管理器。
 *
 * 当前阶段只包含广告接入所需的钩子，塔防/经营玩法留空（TODO）。
 * 等你确认广告逻辑后，再在这些钩子里填充玩法。
 */

import { _decorator, Component, director, instantiate, Node, Prefab } from 'cc';
import { AdManager } from '../ad/AdManager';
import { AD_LIMITS, AD_STORAGE_KEYS } from '../config/AdConfig';
import { RevivePopup } from '../ui/RevivePopup';

const { ccclass, property } = _decorator;

@ccclass('GameManager')
export class GameManager extends Component {
  /** 在编辑器中把 assets/prefabs/RevivePopup 拖到这里 */
  @property(Prefab)
  revivePopupPrefab: Prefab | null = null;

  /** 弹窗挂载的父节点，一般填 Canvas；留空则自动查找 */
  @property(Node)
  canvasNode: Node | null = null;

  /** 本关是否已使用过复活（每关 1 次） */
  private _reviveUsedThisLevel = false;

  onLoad(): void {
    // 广告管理器全局初始化：整个游戏只调用这一次
    AdManager.instance.init();
  }

  // ------------------------------------------------------------------
  // 关卡生命周期钩子（广告逻辑确认后再填充玩法）
  // ------------------------------------------------------------------

  /** 关卡开始：重置本关状态 */
  startLevel(_levelId: number): void {
    this._reviveUsedThisLevel = false;
    // TODO: 消耗体力、加载关卡资源、初始化建造/塔防
  }

  /** 关卡失败：生命值归零时调用，弹出复活弹窗 */
  onLevelFailed(): void {
    if (this._reviveUsedThisLevel) {
      this._showLeaveResult();
      return;
    }

    this._showRevivePopup({
      onRevive: () => {
        // 仅完整看完广告后才会走到这里（AdManager 已严格判断 isEnded === true）
        this._reviveUsedThisLevel = true;
        // TODO: player.revive() —— 原地复活并保留关卡进度
        console.log('[GameManager] 复活成功，恢复关卡进度');
      },
      onLeave: () => {
        this._showLeaveResult();
      },
    });
  }

  /** 关卡成功：结算，并按「每 3 关一次」弹插屏 */
  onLevelSuccess(level: number): void {
    // TODO: 结算金币；结算界面的「双倍金币」按钮调用：
    //       AdManager.instance.showRewarded('double_coin', onDouble, onFail)

    const count = this._getLevelSuccessCount() + 1;
    try {
      wx.setStorageSync(AD_STORAGE_KEYS.LEVEL_SUCCESS_COUNT, count);
    } catch (_err) {
      // 存储不可用时降级为「按 level 判断」，不影响广告展示
    }
    if (count % AD_LIMITS.INTERSTITIAL_EVERY_N_LEVELS === 0) {
      AdManager.instance.showInterstitial(level);
    }
  }

  /** 体力不足：弹出含「看视频领体力」的弹窗 */
  onEnergyInsufficient(): void {
    // TODO: 弹出体力弹窗，按钮调用：
    //       AdManager.instance.showRewarded('energy', onGetEnergy, onFail)
    console.log('[GameManager] 体力不足，待接入体力弹窗');
  }

  // ------------------------------------------------------------------
  // 内部工具
  // ------------------------------------------------------------------

  private _getLevelSuccessCount(): number {
    try {
      return Number(wx.getStorageSync(AD_STORAGE_KEYS.LEVEL_SUCCESS_COUNT)) || 0;
    } catch (_err) {
      return 0;
    }
  }

  /** 动态实例化复活弹窗 Prefab，挂到 Canvas 下，避免跨场景引用导致回调丢失 */
  private _showRevivePopup(callbacks: {
    onRevive?: () => void;
    onLeave?: () => void;
  }): void {
    if (!this.revivePopupPrefab) {
      console.warn('[GameManager] 未配置 revivePopupPrefab，无法弹出复活弹窗');
      callbacks.onLeave?.();
      return;
    }

    const canvas =
      this.canvasNode ||
      director.getScene()?.getChildByName('Canvas') ||
      this.node.parent;
    if (!canvas) {
      console.warn('[GameManager] 找不到 Canvas 节点，无法挂载复活弹窗');
      callbacks.onLeave?.();
      return;
    }

    const popupNode = instantiate(this.revivePopupPrefab);
    canvas.addChild(popupNode);
    const popup = popupNode.getComponent(RevivePopup);
    if (!popup) {
      console.warn('[GameManager] 复活弹窗 Prefab 上缺少 RevivePopup 脚本');
      popupNode.destroy();
      callbacks.onLeave?.();
      return;
    }
    popup.show(callbacks);
  }

  private _showLeaveResult(): void {
    // TODO: 展示失败结算界面（残忍离开）
    console.log('[GameManager] 玩家离开，进入失败结算');
  }
}

// GameManager 使用了 wx.getStorageSync/setStorageSync，此处做临时声明。
// 若已在 types/ 中引入微信小游戏 API 声明，可删除此行。
declare const wx: any;
