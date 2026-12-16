/** Home (first run and returning), "Use a file instead", the one-time questions. */
export const start = {
  home: {
    first: {
      title: '把你的环境一起带走。',
      lede: '配置、密钥和编辑器设置，通过网络或加密文件迁移。应用会重新安装，绝不复制。',
    },
    returning: {
      title: '欢迎回来。',
      lede: '从这台电脑迁出、迁入，或使用已保存的文件。',
    },
    send: { title: '从这台电脑发送', sub: '这台电脑有你想保留的环境' },
    receive: {
      title: '在这台电脑上接收',
      sub: '这是新电脑，或正在设置的电脑',
    },
    hint: '请在旧电脑上从这里开始',
    useFile: '改用加密文件',
    useFileSub: '适用于两台电脑互相找不到时',
    how: {
      label: '迁移如何进行',
      pick: {
        title: '选择要迁移的内容',
        body: '我们会找到你的应用并推荐要带的内容。密钥默认关闭，直到你同意。',
      },
      pair: {
        title: '用配对码配对',
        body: '在另一台电脑上输入一个简短的配对码，无需其他设置。',
      },
      review: {
        title: '先确认，再迁移',
        body: '新电脑会先显示每项更改。每次迁移都可以撤销。',
      },
    },
    promise: '两台电脑上的任何内容都不会被删除。Carrova 从不向我们发送任何数据。',
    recent: '最近的迁移',
    seeAll: '查看全部',
    undo: '撤销',
    undoMove: '撤销：{{move}}',
  },
  reports: {
    title: 'Carrova 崩溃时发送错误报告？',
    whatsSent: '发送内容',
    body: '默认关闭，除非你开启。每份报告发送前你都会看到：不含文件名、内容或密钥。可在设置中更改。',
    allow: '开启',
    deny: '不用了',
  },
  fileManager: {
    title: '将“用 Carrova 发送”添加到文件管理器？',
    how: '工作方式',
    body: '右键点击文件或文件夹并选择“用 Carrova 发送”，Carrova 会打开并选好它们。仅对你生效，可在设置中关闭。',
    yes: '添加',
    no: '暂不',
    failed: '无法添加到文件管理器。请重试，或重启 Carrova。',
  },
  /** A file-manager send that arrived while another move runs. */
  forwarded: { busy: '请先完成或取消当前迁移' },
  fileChoose: {
    title: '使用加密文件',
    body: '将你的环境保存到一个受密码保护的文件中，然后在另一台电脑上打开。',
    save: { title: '保存到文件', sub: '在旧电脑上' },
    open: { title: '打开文件', sub: '在新电脑上' },
  },
} as const;
