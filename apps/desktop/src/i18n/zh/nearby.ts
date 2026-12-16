/** The Nearby page, its visibility pill, and remembered devices. */
export const nearby = {
  title: '附近',
  show: '附近设备显示方式',
  views: { map: '地图', list: '列表' },
  me: '这台电脑',
  map: '附近设备',
  more_other: '+{{count}}',
  // Starts with the chip's visible text, so voice control finds it by what it shows.
  moreAll: '+{{more}}：在列表中显示全部 {{total}} 台设备',
  here: '在附近',
  away: '已知，不在附近',
  status: { known: '已知', new: '新设备，需要配对码', away: '不在附近', linked: '已关联' },
  new: '新',
  lastMove: '上次迁移：{{day}}',
  noMove: '尚无迁移',
  card: {
    lastMove: '上次迁移',
    moves: '共同迁移',
    key: '密钥',
    never: '从未',
  },
  actions: {
    open: '打开',
    sendWithCode: '用配对码发送',
    sendSetup: '发送环境',
    wake: '唤醒',
    forget: '忘记',
  },
  actionFor: '{{action}}：{{name}}',
  empty: {
    title: '正在查找 Carrova 设备',
    body: '请在同一网络的另一台电脑上打开 Carrova。如果一直没有出现，用配对码总能连接。',
    action: '用配对码发送',
  },
  visibility: {
    label: '谁可以看到这台电脑',
    pill: '以 <b>{{name}}</b> 的名称对<b>{{who}}</b>可见',
    pillUnnamed: '对<b>{{who}}</b>可见',
    until: '直到 {{time}}',
    who: { nobody: '无人', known: '已知设备', everyone: '所有人' },
    choices: {
      nobody: { title: '无人', body: '没有人能找到这台电脑。配对码仍然有效。' },
      known: {
        title: '已知设备',
        body: '只有与你迁移过的电脑能找到这台电脑。',
      },
      everyone: {
        title: '所有人，10 分钟',
        body: '此网络上的任何人都能看到你。新设备仍需配对码。',
      },
    },
    settings: { title: '附近设置', body: '已知设备、网络唤醒' },
  },
  wake: {
    sent: '已向 {{name}} 发送唤醒信号。可能需要一分钟才会出现。',
    no_hint: '未保存 {{name}} 的网络地址，因此无法从这里唤醒。',
    failed: '无法唤醒 {{name}}。请重试，或手动启动它。',
  },
  failed: {
    visibility: '无法更改谁可以看到这台电脑。请重试。',
    rename: '无法重命名设备。请重试。',
    forget: '无法忘记设备。请重试。',
    reset: '无法重置这台电脑的身份，未做任何更改。请重试。',
    requests: '无法更改谁可以向你发送迁移。请重试。',
  },
  remembered: '已记住 {{name}}（{{fingerprint}}）',
} as const;
