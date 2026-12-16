/** Screen sharing: the viewer, the share bar, the end note and Settings › Screen sharing. */
export const screen = {
  device: {
    view: 'Voir l’écran',
    share: 'Partager l’écran',
    /** Why both are greyed out (`GreyReason`). */
    greyed: {
      never: 'Jamais sur {{name}}',
      needs_update: 'Mettez à jour Carrova sur {{name}} pour partager l’écran',
      cant_share: 'Le partage d’écran n’est pas encore disponible avec {{name}}',
    },
  },
  asking: {
    view: 'En attente de {{name}}. Quelqu’un là-bas doit l’autoriser.',
    share: '{{name}} demande à son utilisateur avant d’afficher votre écran.',
    /** A phone's share: after the computer's yes, Android's own prompt (MediaProjection). */
    sharePhone:
      '{{name}} demande d’abord à son utilisateur. Puis Android vous demande de lancer le partage.',
    cancel: 'Annuler',
  },
  viewer: {
    label: 'Écran de {{name}}',
    picture: 'Écran de {{name}}, en direct',
    connecting: 'Connexion…',
    slow: 'Qualité réduite · réseau lent',
    pausedTitle: '{{name}} est verrouillé',
    pausedBody: 'L’image revient au déverrouillage.',
    end: 'Terminer',
  },
  bar: {
    viewing: '{{name}} voit cet écran',
    paused: 'En pause tant que cet écran est verrouillé',
    stop: 'Arrêter',
    /** The one-line note as the share starts (`ShareNote`). */
    note: {
      protected: 'Les applications qui protègent leur contenu apparaissent en noir pour {{name}}.',
      everything_visible: 'Tout ce qui est sur cet écran est visible par {{name}}.',
    },
  },
  ended: {
    /** `EndedTitle`. */
    title: {
      stopped_viewing: '{{name}} ne voit plus cet écran',
      stopped_showing: '{{name}} ne partage plus son écran',
    },
    minutes_zero: 'Regardé moins d’une minute.',
    minutes_one: 'Regardé pendant {{count}} min.',
    minutes_many: 'Regardé pendant {{count}} min.',
    minutes_other: 'Regardé pendant {{count}} min.',
    /** `EndedWhy`. */
    why: {
      stopped: 'Rien n’est enregistré ni conservé.',
      policy: 'Le partage d’écran a été désactivé.',
      locked: 'L’écran s’est verrouillé.',
      system: 'Le système a mis fin au partage.',
      failed: 'La connexion a été interrompue.',
    },
  },
  settings: {
    group: 'Partage d’écran',
    who: 'Qui peut demander à voir cet écran',
    /** `WhoCanAsk` (`no_one` would read as a plural form: `nobody`). */
    whoOptions: { linked: 'Appareils liés', nobody: 'Personne' },
    newLinks: 'Appareils nouvellement liés',
    newLinksSub: 'Modifiable sur la page de chaque appareil.',
    bar: 'Barre pendant le partage',
    barSub: 'Reste au premier plan tant que quelqu’un regarde. Impossible de la masquer.',
    barState: 'Toujours activée',
    lock: 'Pause au verrouillage',
    lockSub: 'Verrouiller cet ordinateur met tout partage en pause jusqu’au déverrouillage.',
    lockState: 'Toujours',
    failed: 'Impossible de modifier ce réglage. Réessayez.',
  },
  /** The `screen` setting, as a device's page and Settings offer it (`FeatureState`). */
  states: { ask: 'Demander à chaque fois', on: 'Toujours autoriser', off: 'Jamais' },
} as const;
