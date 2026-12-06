/** Screen sharing: the viewer, the share bar, the end note and Settings › Screen sharing. */
export const screen = {
  device: {
    view: 'View screen',
    share: 'Share screen',
    /** Why both are greyed out (`GreyReason`). */
    greyed: {
      never: 'Never on {{name}}',
      needs_update: 'Update Carrova on {{name}} to share screens',
      cant_share: "Screen sharing isn't available with {{name}} yet",
    },
  },
  asking: {
    view: 'Waiting for {{name}}. Someone there needs to allow it.',
    share: '{{name}} asks its user before it shows your screen.',
    /** A phone's share: after the computer's yes, Android's own prompt (MediaProjection). */
    sharePhone: '{{name}} asks its user first. Then Android asks you to start sharing.',
    cancel: 'Cancel',
  },
  viewer: {
    label: "{{name}}'s screen",
    picture: "{{name}}'s screen, live",
    connecting: 'Connecting…',
    slow: 'Lower quality · slow network',
    pausedTitle: '{{name}} is locked',
    pausedBody: 'The picture comes back when it is unlocked.',
    end: 'End',
  },
  bar: {
    viewing: '{{name}} is viewing this screen',
    paused: 'Paused while this screen is locked',
    stop: 'Stop',
    /** The one-line note as the share starts (`ShareNote`). */
    note: {
      protected: 'Apps that protect their content show black to {{name}}.',
      everything_visible: 'Everything on this screen is visible to {{name}}.',
    },
  },
  ended: {
    /** `EndedTitle`. */
    title: {
      stopped_viewing: '{{name}} stopped viewing this screen',
      stopped_showing: '{{name}} stopped showing its screen',
    },
    minutes_zero: 'Watched for less than a minute.',
    minutes_one: 'Watched for {{count}} min.',
    minutes_other: 'Watched for {{count}} min.',
    /** `EndedWhy`. */
    why: {
      stopped: 'Nothing is recorded or kept.',
      policy: 'Screen sharing was turned off.',
      locked: 'The screen locked.',
      system: 'The system ended the share.',
      failed: 'The connection broke.',
    },
  },
  settings: {
    group: 'Screen sharing',
    who: 'Who can ask to see this screen',
    /** `WhoCanAsk` (`no_one` would read as a plural form: `nobody`). */
    whoOptions: { linked: 'Linked devices', nobody: 'No one' },
    newLinks: 'Newly linked devices',
    newLinksSub: "Each device's page can change it.",
    bar: 'Bar while shared',
    barSub: 'Stays on top while anyone watches. It cannot be hidden.',
    barState: 'Always on',
    lock: 'Pause while locked',
    lockSub: 'Locking this computer pauses every share until you unlock.',
    lockState: 'Always',
    failed: "Couldn't change that. Try again.",
  },
  /** The `screen` setting, as a device's page and Settings offer it (`FeatureState`). */
  states: { ask: 'Ask every time', on: 'Always allow viewing', off: 'Never' },
} as const;
