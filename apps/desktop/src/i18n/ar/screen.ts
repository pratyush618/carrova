/** Screen sharing: the viewer, the share bar, the end note and Settings › Screen sharing. */
export const screen = {
  device: {
    view: 'عرض الشاشة',
    share: 'مشاركة الشاشة',
    /** Why both are greyed out (`GreyReason`). */
    greyed: {
      never: 'أبدًا على {{name}}',
      needs_update: 'حدّث Carrova على {{name}} لمشاركة الشاشات',
      cant_share: 'مشاركة الشاشة غير متاحة مع {{name}} بعد',
    },
  },
  asking: {
    view: 'بانتظار {{name}}. يجب أن يسمح بها أحد هناك.',
    share: 'يسأل {{name}} مستخدمه قبل عرض شاشتك.',
    /** A phone's share: after the computer's yes, Android's own prompt (MediaProjection). */
    sharePhone: 'يسأل {{name}} مستخدمه أولًا. ثم يطلب منك Android بدء المشاركة.',
    cancel: 'إلغاء',
  },
  viewer: {
    label: 'شاشة {{name}}',
    picture: 'شاشة {{name}}، مباشرة',
    connecting: 'جارٍ الاتصال…',
    slow: 'جودة أقل · شبكة بطيئة',
    pausedTitle: '{{name}} مقفل',
    pausedBody: 'تعود الصورة عند فتح القفل.',
    end: 'إنهاء',
  },
  bar: {
    viewing: '{{name}} يشاهد هذه الشاشة',
    paused: 'متوقف مؤقتًا أثناء قفل هذه الشاشة',
    stop: 'إيقاف',
    /** The one-line note as the share starts (`ShareNote`). */
    note: {
      protected: 'التطبيقات التي تحمي محتواها تظهر سوداء لـ {{name}}.',
      everything_visible: 'كل ما على هذه الشاشة مرئي لـ {{name}}.',
    },
  },
  ended: {
    /** `EndedTitle`. */
    title: {
      stopped_viewing: 'توقف {{name}} عن مشاهدة هذه الشاشة',
      stopped_showing: 'توقف {{name}} عن عرض شاشته',
    },
    minutes_zero: 'شوهدت لأقل من دقيقة.',
    minutes_one: 'شوهدت لمدة دقيقة.',
    minutes_two: 'شوهدت لمدة دقيقتين.',
    minutes_few: 'شوهدت لمدة {{count}} دقائق.',
    minutes_many: 'شوهدت لمدة {{count}} دقيقة.',
    minutes_other: 'شوهدت لمدة {{count}} دقيقة.',
    /** `EndedWhy`. */
    why: {
      stopped: 'لا يُسجّل شيء ولا يُحفظ.',
      policy: 'أُوقفت مشاركة الشاشة.',
      locked: 'قُفلت الشاشة.',
      system: 'أنهى النظام المشاركة.',
      failed: 'انقطع الاتصال.',
    },
  },
  settings: {
    group: 'مشاركة الشاشة',
    who: 'من يمكنه طلب رؤية هذه الشاشة',
    /** `WhoCanAsk` (`no_one` would read as a plural form: `nobody`). */
    whoOptions: { linked: 'الأجهزة المرتبطة', nobody: 'لا أحد' },
    newLinks: 'الأجهزة المرتبطة حديثًا',
    newLinksSub: 'يمكن تغيير ذلك من صفحة كل جهاز.',
    bar: 'الشريط أثناء المشاركة',
    barSub: 'يبقى في المقدمة ما دام أحد يشاهد. لا يمكن إخفاؤه.',
    barState: 'مفعّل دائمًا',
    lock: 'الإيقاف المؤقت عند القفل',
    lockSub: 'قفل هذا الحاسوب يوقف كل مشاركة مؤقتًا حتى تفتح القفل.',
    lockState: 'دائمًا',
    failed: 'تعذّر تغيير ذلك. حاول مجددًا.',
  },
  /** The `screen` setting, as a device's page and Settings offer it (`FeatureState`). */
  states: { ask: 'السؤال في كل مرة', on: 'السماح بالعرض دائمًا', off: 'أبدًا' },
} as const;
