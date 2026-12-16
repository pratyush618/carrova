/** Encrypted file: save and open. */
export const file = {
  lock: {
    title: '用密码加密文件',
    lede: '你需要在另一台电脑上输入它。如果遗失，Carrova 无法找回。',
    passphrase: '密码',
    again: '再次输入',
    strength: {
      weak: '太容易被猜到。试试三四个不相关的词。',
      fair: '差不多了。再加一个词会强很多。',
      good: '不错。再加一个词就很好了。',
      strong: '很强。四个词或以上就很好。',
    },
    mismatch: '两次输入的密码不一致。',
    where: '保存到',
    choose: '选择位置…',
    kdf: '保护强度',
    kdfLevels: {
      standard: {
        label: '标准（推荐）',
        consequence: '使用 256 MB 内存；加密和打开约需一秒。',
      },
      strong: {
        label: '强',
        consequence: '使用 512 MB 内存；加密和打开耗时为 2–3 倍。更难被猜到。',
      },
      maximum: {
        label: '最强',
        consequence:
          '使用 1 GB 内存；加密和打开耗时为 6–8 倍。另一台电脑需要有这么多可用内存才能打开。',
      },
    },
    kdfNote: '密码经 Argon2id 以高强度设置拉伸，因此猜出它需要非常长的时间。',
    save: '保存文件',
    saving: '正在保存…',
  },
  saved: {
    ring: '已打包 · 已加密 · 已打包 · 已加密 · ',
    seal: '已打包并加密',
    title: '你的环境已保存在一个文件中。',
    lede: '{{size}}，已加密。用任意方式把它复制到另一台电脑，然后在那里选择“打开文件”。',
    showInFolder: '在文件夹中显示',
  },
  open: {
    title: '打开你的 Carrova 文件',
    file: '文件',
    fileHint: '在另一台电脑上保存的 .carrova 文件。',
    filePlaceholder: '~/carrova-setup.carrova',
    another: '选择文件…',
    opening: '正在打开…',
    passphrase: '密码',
    wrong: '该密码无法打开此文件。请检查大写锁定后重试。',
    open: '打开',
  },
} as const;
