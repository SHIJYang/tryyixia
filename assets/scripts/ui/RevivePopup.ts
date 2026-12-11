/**
 * assets/scripts/ui/RevivePopup.ts
 * 复活弹窗 Prefab 的脚本框架。
 *
 * 搭建方式（在 Cocos Creator 编辑器中）：
 *  1. 新建 Prefab：根节点挂本脚本，命名 RevivePopup。
 *  2. 根节点下放两个按钮节点，分别拖到下方的 reviveButtonNode / leaveButtonNode。
 *  3. 把 Prefab 保存到 assets/prefabs/RevivePopup.prefab，
 *     并拖到 GameManager 的 revivePopupPrefab 属性上。
 *
 * 当前只处理广告按钮的调用链，不含塔防玩法。
 * 等你确认广告逻辑后，再补充 UI 动效、倒计时等细节。
 */

import { _decorator, Component, Node } from 'cc';
import { AdManager } from '../ad/AdManager';

const { ccclass, property } = _decorator;

export interface IRevivePopupCallbacks {
  /** 完整看完广告后触发 */
  onRevive?: () => void;
  /** 点击「残忍离开」触发 */
  onLeave?: () => void;
}

@ccclass('RevivePopup')
export class RevivePopup extends Component {
  /** 「看视频复活」按钮节点 */
  @property(Node)
  reviveButtonNode: Node | null = null;

  /** 「残忍离开」按钮节点 */
  @property(Node)
  leaveButtonNode: Node | null = null;

  private _callbacks: IRevivePopupCallbacks = {};
  /** 广告播放期间锁住按钮，防止连点 */
  private _busy = false;

  onLoad(): void {
    this.reviveButtonNode?.on(Node.EventType.TOUCH_END, this._onReviveClick, this);
    this.leaveButtonNode?.on(Node.EventType.TOUCH_END, this._onLeaveClick, this);
    this.node.active = false;
  }

  onDestroy(): void {
    this.reviveButtonNode?.off(Node.EventType.TOUCH_END, this._onReviveClick, this);
    this.leaveButtonNode?.off(Node.EventType.TOUCH_END, this._onLeaveClick, this);
  }

  /** 由 GameManager 实例化后调用 */
  show(callbacks: IRevivePopupCallbacks = {}): void {
    this._callbacks = callbacks;
    this._busy = false;
    this.node.active = true;
  }

  hide(): void {
    this.node.active = false;
    this._callbacks = {};
    this._busy = false;
  }

  // ------------------------------------------------------------------
  // 按钮事件
  // ------------------------------------------------------------------

  private _onReviveClick(): void {
    if (this._busy) return;
    this._busy = true;

    AdManager.instance.showRewarded(
      'revive',
      () => {
        // 只有 res.isEnded === true 才会走到这里
        const onRevive = this._callbacks.onRevive;
        this.hide();
        onRevive?.();
      },
      () => {
        // 加载失败 / 中途关闭：不发奖励，弹窗保留，允许玩家重试。
        // 兜底 toast 已由 AdManager 处理，这里不阻塞任何操作。
        this._busy = false;
      }
    );
  }

  private _onLeaveClick(): void {
    if (this._busy) return;
    const onLeave = this._callbacks.onLeave;
    this.hide();
    onLeave?.();
  }
}
