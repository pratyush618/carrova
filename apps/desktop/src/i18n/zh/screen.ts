/** Screen sharing: the viewer, the share bar, the end note and Settings › Screen sharing. */
export const screen = {
  device: {
    view: '查看屏幕',
    share: '共享屏幕',
    /** Why both are greyed out (`GreyReason`). */
    greyed: {
      never: '在 {{name}} 上已设为从不',
      needs_update: '请在 {{name}} 上更新 Carrova 以共享屏幕',
      cant_share: '暂时无法与 {{name}} 共享屏幕',
    },
  },
  asking: {
    view: '正在等待 {{name}}，需要那边有人允许。',
    share: '{{name}} 会先询问其用户，再显示你的屏幕。',
    /** A phone's share: after the computer's yes, Android's own prompt (MediaProjection). */
    sharePhone: '{{name}} 会先询问其用户，然后 Android 会请你开始共享。',
    cancel: '取消',
  },
  viewer: {
    label: '{{name}} 的屏幕',
    picture: '{{name}} 的屏幕，实时',
    connecting: '正在连接…',
    slow: '画质较低 · 网络较慢',
    pausedTitle: '{{name}} 已锁定',
    pausedBody: '解锁后画面会恢复。',
    end: '结束',
  },
  bar: {
    viewing: '{{name}} 正在查看此屏幕',
    paused: '此屏幕锁定期间已暂停',
    stop: '停止',
    /** The one-line note as the share starts (`ShareNote`). */
    note: {
      protected: '受保护内容的应用在 {{name}} 上显示为黑色。',
      everything_visible: '此屏幕上的所有内容对 {{name}} 均可见。',
    },
  },
  ended: {
    /** `EndedTitle`. */
    title: {
      stopped_viewing: '{{name}} 已停止查看此屏幕',
      stopped_showing: '{{name}} 已停止展示其屏幕',
    },
    minutes_zero: '观看不到一分钟。',
    minutes_other: '观看了 {{count}} 分钟。',
    /** `EndedWhy`. */
    why: {
      stopped: '不会录制或保留任何内容。',
      policy: '屏幕共享已关闭。',
      locked: '屏幕已锁定。',
      system: '系统结束了共享。',
      failed: '连接已断开。',
    },
  },
  settings: {
    group: '屏幕共享',
    who: '谁可以请求查看此屏幕',
    /** `WhoCanAsk` (`no_one` would read as a plural form: `nobody`). */
    whoOptions: { linked: '已关联设备', nobody: '无人' },
    newLinks: '新关联的设备',
    newLinksSub: '可在每台设备的页面上更改。',
    bar: '共享时的提示栏',
    barSub: '有人观看时始终置顶，无法隐藏。',
    barState: '始终开启',
    lock: '锁定时暂停',
    lockSub: '锁定这台电脑会暂停所有共享，直到你解锁。',
    lockState: '始终',
    failed: '无法更改。请重试。',
  },
  /** The `screen` setting, as a device's page and Settings offer it (`FeatureState`). */
  states: { ask: '每次询问', on: '始终允许查看', off: '从不' },
} as const;
