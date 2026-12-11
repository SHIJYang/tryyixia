/**
 * assets/scripts/ad/AdManager.ts
 * 微信小游戏广告管理器（Cocos Creator 3.7+ / TypeScript）
 *
 * 对应 PRD 关键约束：
 *  1. 激励视频是全局单例：revive / double_coin / energy 三个场景复用同一个
 *     wx.createRewardedVideoAd 实例，通过 currentScene 区分奖励逻辑。
 *  2. onClose 中必须严格判断 res.isEnded === true 才发放奖励。
 *  3. 广告位 ID 集中在 AdConfig.ts，当前为 adUnit-xxxxxxxx 占位符。
 *  4. 加载/展示失败不阻塞游戏流程：showToast 兜底并回调 onFail。
 */

import { AD_LIMITS, AD_STORAGE_KEYS, AD_UNITS } from '../config/AdConfig';

// 微信小游戏环境全局存在 wx；若已在 types/ 中引入小游戏 API 声明，可删除此行。
declare const wx: any;

/** 激励视频使用场景 */
export type RewardScene = 'revive' | 'double_coin' | 'energy';

/** 广告失败原因，便于玩法层区分处理 */
export type AdFailReason =
  | 'not_initialized'
  | 'load_failed'
  | 'show_failed'
  | 'user_closed'
  | 'daily_limit'
  | 'busy';

type RewardSuccess = () => void;
type RewardFail = (reason: AdFailReason) => void;

interface IPendingReward {
  scene: RewardScene;
  onSuccess: RewardSuccess;
  onFail: RewardFail;
}

export class AdManager {
  private static _instance: AdManager | null = null;

  private rewardedAd: any = null;
  private interstitialAd: any = null;
  private bannerAd: any = null;

  private isRewardedLoaded = false;
  /** 防止连点导致重入；仅 onClose 或失败兜底时复位 */
  private isShowing = false;
  private currentScene: RewardScene = 'revive';
  private pending: IPendingReward | null = null;

  static get instance(): AdManager {
    if (!AdManager._instance) {
      AdManager._instance = new AdManager();
    }
    return AdManager._instance;
  }

  /** 仅在游戏入口 GameManager.onLoad() 中调用一次 */
  init(): void {
    if (this.rewardedAd) {
      console.warn('[Ad] 重复调用 init()，已忽略');
      return;
    }
    if (typeof wx === 'undefined') {
      console.warn('[Ad] 当前不在微信小游戏环境，广告不可用（编辑器预览属正常现象）');
      return;
    }

    // ---- 激励视频：全局单例，三个场景共用同一实例 ----
    this.rewardedAd = wx.createRewardedVideoAd({ adUnitId: AD_UNITS.REWARDED });
    this.rewardedAd.onLoad(() => {
      this.isRewardedLoaded = true;
      console.log('[Ad] 激励视频加载完成');
    });
    this.rewardedAd.onError((err: any) => {
      this.isRewardedLoaded = false;
      console.error('[Ad] 激励视频加载失败', err);
    });
    this.rewardedAd.onClose((res: any) => {
      // 关键约束：isEnded 必须严格等于 true，中途关闭不发放奖励
      const isEnded = !!(res && res.isEnded === true);
      this.isShowing = false;
      if (isEnded) {
        this._onRewardSuccess();
      } else {
        this._onRewardFail('user_closed');
      }
    });

    // ---- 插屏广告（基础库版本过低时降级为不可用，不影响激励视频） ----
    try {
      if (typeof wx.createInterstitialAd === 'function') {
        this.interstitialAd = wx.createInterstitialAd({ adUnitId: AD_UNITS.INTERSTITIAL });
      }
    } catch (err) {
      console.warn('[Ad] 插屏初始化失败', err);
    }

    // Banner 延迟到 showBanner() 时创建，避免主界面/画布尚未就绪。
    console.log('[Ad] AdManager 初始化完成');
  }

  get isInitialized(): boolean {
    return this.rewardedAd !== null;
  }

  /**
   * 播放激励视频。三个奖励场景共用同一个实例，靠 scene 区分奖励逻辑。
   * @param scene  revive 复活 / double_coin 双倍金币 / energy 免费体力
   */
  showRewarded(scene: RewardScene, onSuccess: RewardSuccess, onFail: RewardFail): void {
    if (!this.rewardedAd) {
      this._report('ad_reward_show', { scene, result: 'not_initialized' });
      onFail?.('not_initialized');
      return;
    }
    if (this.isShowing) {
      onFail?.('busy');
      return;
    }
    if (!this._checkDailyLimit(scene)) {
      this._toast('今日次数已用完，明天再来吧');
      onFail?.('daily_limit');
      return;
    }

    this.currentScene = scene;
    this.pending = { scene, onSuccess, onFail };
    this.isShowing = true;
    this._report('ad_reward_show', { scene });

    const tryShow = () => {
      try {
        const promise = this.rewardedAd.show();
        if (promise && typeof promise.catch === 'function') {
          promise.catch(() => this._reloadAndShow());
        }
      } catch (_err) {
        this._reloadAndShow();
      }
    };

    if (!this.isRewardedLoaded) {
      // 未预加载：先 load 再 show
      try {
        const promise = this.rewardedAd.load();
        if (promise && typeof promise.then === 'function') {
          promise.then(tryShow).catch(() => this._failPending('load_failed'));
        }
      } catch (_err) {
        this._failPending('load_failed');
      }
    } else {
      tryShow();
    }
  }

  /** show 失败后重新拉取一次，仍失败则走兜底，不阻塞玩法 */
  private _reloadAndShow(): void {
    try {
      const promise = this.rewardedAd.load();
      if (promise && typeof promise.then === 'function') {
        promise
          .then(() => {
            try {
              const p = this.rewardedAd.show();
              if (p && typeof p.catch === 'function') {
                p.catch(() => this._failPending('show_failed'));
              }
            } catch (_err) {
              this._failPending('show_failed');
            }
          })
          .catch(() => this._failPending('show_failed'));
      }
    } catch (_err) {
      this._failPending('show_failed');
    }
  }

  /** 插屏：由调用方决定是否达到「每 3 关」条件，上报放在展示前 */
  showInterstitial(level = 0): void {
    if (!this.interstitialAd) {
      console.warn('[Ad] 插屏未初始化');
      return;
    }
    this._report('ad_interstitial_show', { level });
    try {
      const promise = this.interstitialAd.show();
      if (promise && typeof promise.catch === 'function') {
        promise.catch((err: any) => console.warn('[Ad] 插屏展示失败', err));
      }
    } catch (err) {
      console.warn('[Ad] 插屏展示失败', err);
    }
  }

  /** Banner：主菜单底部常驻，距底部 ≥ 100px */
  showBanner(): void {
    if (typeof wx === 'undefined' || typeof wx.createBannerAd !== 'function') {
      return;
    }
    if (this.bannerAd) {
      this.bannerAd.show();
      return;
    }
    const sys = wx.getSystemInfoSync();
    const adHeight = 90;
    const top = sys.windowHeight - adHeight - AD_LIMITS.BANNER_BOTTOM_MARGIN;
    this.bannerAd = wx.createBannerAd({
      adUnitId: AD_UNITS.BANNER,
      style: { left: 0, top, width: sys.windowWidth, height: adHeight },
    });
    this.bannerAd.onResize((size: any) => {
      this.bannerAd.style.top = sys.windowHeight - size.height - AD_LIMITS.BANNER_BOTTOM_MARGIN;
      this.bannerAd.style.width = size.width;
    });
    this.bannerAd.onError((err: any) => console.warn('[Ad] Banner 错误', err));
    try {
      const promise = this.bannerAd.show();
      if (promise && typeof promise.catch === 'function') {
        promise.catch((err: any) => console.warn('[Ad] Banner 展示失败', err));
      }
    } catch (err) {
      console.warn('[Ad] Banner 展示失败', err);
    }
  }

  hideBanner(): void {
    this.bannerAd?.hide?.();
  }

  // ------------------------------------------------------------------
  // 内部：奖励结算与兜底
  // ------------------------------------------------------------------

  private _onRewardSuccess(): void {
    const scene = this.currentScene;
    this._incDailyCount(scene);
    this._report('ad_reward_complete', { scene });
    const reward = this.pending;
    this.pending = null;
    reward?.onSuccess?.();
  }

  private _onRewardFail(reason: AdFailReason): void {
    this._report('ad_reward_close', { scene: this.currentScene, reason });
    if (reason === 'load_failed' || reason === 'show_failed') {
      this._toast('广告暂时不可用，请稍后再试');
    }
    const reward = this.pending;
    this.pending = null;
    reward?.onFail?.(reason);
  }

  /** 失败兜底统一入口：复位重入锁 + 回调 onFail，绝不阻塞玩法 */
  private _failPending(reason: AdFailReason): void {
    this.isShowing = false;
    this._onRewardFail(reason);
  }

  // ------------------------------------------------------------------
  // 内部：频次控制
  // ------------------------------------------------------------------

  private _dailyLimit(scene: RewardScene): number {
    if (scene === 'revive') return AD_LIMITS.REVIVE_PER_DAY;
    if (scene === 'energy') return AD_LIMITS.ENERGY_PER_DAY;
    return Number.POSITIVE_INFINITY; // double_coin 每次结算一次，不设每日上限
  }

  private _checkDailyLimit(scene: RewardScene): boolean {
    return this._getDailyCount(scene) < this._dailyLimit(scene);
  }

  private _dailyKey(scene: RewardScene): string {
    const d = new Date();
    const date = `${d.getFullYear()}-${d.getMonth() + 1}-${d.getDate()}`;
    return `${AD_STORAGE_KEYS.DAILY_COUNT_PREFIX}${scene}_${date}`;
  }

  private _getDailyCount(scene: RewardScene): number {
    try {
      return Number(wx.getStorageSync(this._dailyKey(scene))) || 0;
    } catch (_err) {
      return 0;
    }
  }

  private _incDailyCount(scene: RewardScene): void {
    if (!Number.isFinite(this._dailyLimit(scene))) return;
    try {
      wx.setStorageSync(this._dailyKey(scene), this._getDailyCount(scene) + 1);
    } catch (err) {
      console.warn('[Ad] 写入每日次数失败', err);
    }
  }

  // ------------------------------------------------------------------
  // 内部：提示与埋点
  // ------------------------------------------------------------------

  private _toast(msg: string): void {
    try {
      wx.showToast({ title: msg, icon: 'none' });
    } catch (_err) {
      console.warn('[Ad]', msg);
    }
  }

  private _report(event: string, params: Record<string, unknown>): void {
    // TODO: 上线前在微信公众平台后台配置自定义事件名与参数，然后取消下一行注释。
    // wx.reportAnalytics(event, params);
    console.log(`[Analytics] ${event}`, params);
  }

  /** 仅用于编辑器/测试清理，正式游戏不调用 */
  destroy(): void {
    try {
      this.rewardedAd?.destroy?.();
      this.interstitialAd?.destroy?.();
      this.bannerAd?.destroy?.();
    } catch (err) {
      console.warn('[Ad] 销毁广告实例失败', err);
    }
    this.rewardedAd = null;
    this.interstitialAd = null;
    this.bannerAd = null;
    this.isRewardedLoaded = false;
    this.isShowing = false;
    this.pending = null;
  }
}
