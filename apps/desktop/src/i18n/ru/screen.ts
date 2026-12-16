/** Screen sharing: the viewer, the share bar, the end note and Settings › Screen sharing. */
export const screen = {
  device: {
    view: 'Смотреть экран',
    share: 'Показать экран',
    /** Why both are greyed out (`GreyReason`). */
    greyed: {
      never: 'Запрещено на {{name}}',
      needs_update: 'Обновите Carrova на {{name}}, чтобы делиться экраном',
      cant_share: 'Показ экрана с {{name}} пока недоступен',
    },
  },
  asking: {
    view: 'Ожидание {{name}}. Там должны разрешить.',
    share: '{{name}} спросит своего пользователя, прежде чем показать ваш экран.',
    /** A phone's share: after the computer's yes, Android's own prompt (MediaProjection). */
    sharePhone:
      '{{name}} сначала спросит своего пользователя. Затем Android попросит вас начать показ.',
    cancel: 'Отмена',
  },
  viewer: {
    label: 'Экран {{name}}',
    picture: 'Экран {{name}} в реальном времени',
    connecting: 'Подключение…',
    slow: 'Качество снижено · медленная сеть',
    pausedTitle: '{{name}} заблокирован',
    pausedBody: 'Изображение вернётся после разблокировки.',
    end: 'Завершить',
  },
  bar: {
    viewing: '{{name}} смотрит этот экран',
    paused: 'Приостановлено, пока экран заблокирован',
    stop: 'Остановить',
    /** The one-line note as the share starts (`ShareNote`). */
    note: {
      protected: 'Приложения, защищающие содержимое, видны {{name}} чёрными.',
      everything_visible: 'Всё на этом экране видно {{name}}.',
    },
  },
  ended: {
    /** `EndedTitle`. */
    title: {
      stopped_viewing: '{{name}} больше не смотрит этот экран',
      stopped_showing: '{{name}} больше не показывает свой экран',
    },
    minutes_zero: 'Просмотр: меньше минуты.',
    minutes_one: 'Просмотр: {{count}} мин.',
    minutes_few: 'Просмотр: {{count}} мин.',
    minutes_many: 'Просмотр: {{count}} мин.',
    minutes_other: 'Просмотр: {{count}} мин.',
    /** `EndedWhy`. */
    why: {
      stopped: 'Ничего не записывается и не сохраняется.',
      policy: 'Показ экрана выключен.',
      locked: 'Экран заблокирован.',
      system: 'Система завершила показ.',
      failed: 'Соединение прервалось.',
    },
  },
  settings: {
    group: 'Показ экрана',
    who: 'Кто может просить показать этот экран',
    /** `WhoCanAsk` (`no_one` would read as a plural form: `nobody`). */
    whoOptions: { linked: 'Связанные устройства', nobody: 'Никто' },
    newLinks: 'Новые связанные устройства',
    newLinksSub: 'Можно изменить на странице каждого устройства.',
    bar: 'Панель во время показа',
    barSub: 'Остаётся поверх окон, пока кто-то смотрит. Скрыть её нельзя.',
    barState: 'Всегда видна',
    lock: 'Пауза при блокировке',
    lockSub: 'Блокировка компьютера приостанавливает показ до разблокировки.',
    lockState: 'Всегда',
    failed: 'Не удалось изменить. Повторите попытку.',
  },
  /** The `screen` setting, as a device's page and Settings offer it (`FeatureState`). */
  states: { ask: 'Спрашивать каждый раз', on: 'Всегда разрешать просмотр', off: 'Никогда' },
} as const;
