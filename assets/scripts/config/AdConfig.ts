/**
 * assets/scripts/config/AdConfig.ts
 * 广告位 ID 与频次配置中心（唯一维护处）
 *
 * TODO: 开通流量主后，在微信公众平台后台创建广告位，
 *       把下面的 adUnit-xxxxxxxx 占位符替换为真实 adUnitId。
 */

/** 广告位 ID：开发阶段统一占位，不要在其他文件里硬编码 */
export const AD_UNITS = {
  /** 激励视频：全局单例，revive / double_coin / energy 三个场景共用 */
  REWARDED: 'adUnit-xxxxxxxx',
  /** 插屏：每 3 关弹出一次 */
  INTERSTITIAL: 'adUnit-xxxxxxxx',
  /** Banner：主菜单底部常驻 */
  BANNER: 'adUnit-xxxxxxxx',
} as const;

/** 频次控制参数（对应 PRD 触发矩阵） */
export const AD_LIMITS = {
  /** 每关复活次数上限 */
  REVIVE_PER_LEVEL: 1,
  /** 每日「看视频复活」次数上限 */
  REVIVE_PER_DAY: 5,
  /** 每日「免费体力」次数上限 */
  ENERGY_PER_DAY: 3,
  /** 每 N 关弹一次插屏 */
  INTERSTITIAL_EVERY_N_LEVELS: 3,
  /** Banner 距屏幕底部的最小间距（px），避免遮挡核心按钮 */
  BANNER_BOTTOM_MARGIN: 100,
} as const;

/** 本地存储键：统一前缀，便于清理和排查 */
export const AD_STORAGE_KEYS = {
  DAILY_COUNT_PREFIX: 'ad_daily_count_',
  /** 关卡成功计数，用于「每 3 关一次插屏」 */
  LEVEL_SUCCESS_COUNT: 'ad_level_success_count',
  /** 体力恢复时间戳（玩法层使用，广告层暂不读写） */
  LAST_ENERGY_RECOVER_TIME: 'lastEnergyRecoverTime',
} as const;
