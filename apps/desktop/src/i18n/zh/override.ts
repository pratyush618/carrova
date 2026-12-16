/** The one override dialog: what happens, what's still safe, a button naming the exact risk. */
export const override = {
  keepSafe: '保持安全',
  unmovable: {
    title: '仍要包含{{item}}？',
    suggestion_other: 'Carrova 建议：重新安装。你会得到一条命令，一次装好全部 {{count}} 个。',
    go: '仍然包含',
  },
  running: {
    title: '在 {{app}} 打开时应用？',
    body: '{{app}} 会在关闭时保存状态。如果 Carrova 替换状态时它仍打开，很可能会覆盖它，导致新旧混杂。',
    safe: '你的其他应用不受影响，撤销仍然有效。',
    go: '在打开时应用',
  },
  space: {
    title: '忽略可用空间检查？',
    body: 'Carrova 会检查空间，以免迁移占满磁盘。如果磁盘仍被占满，其他应用可能无法保存文件。',
    safe: 'Carrova 本身仍然安全：它会暂停并保留已收到的内容。',
    go: '忽略并继续',
  },
  cross_os: {
    title: '仍要带上{{item}}？',
    body: '其配方将它限定在来源系统（{{from}}）。Carrova 会将它恢复到与 {{from}} 上相同的位置，{{to}} 上的应用可能永远不会读取它。',
    safe: '撤销会像其他内容一样删除它。',
    understand: '我了解 {{to}} 上的应用可能不会使用它',
    keep: '不带上',
    go: '仍然带上',
  },
  elsewhere: {
    title: '放到其他位置？',
    body: '请在你的主目录、配置或数据文件夹中选择一个文件夹。Carrova 会拒绝这些位置以外的地方。',
    safe: '应用可能无法在新位置找到它的设置。',
    go: '选择文件夹',
  },
} as const;
