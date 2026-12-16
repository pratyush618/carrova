/** The Nearby page, its visibility pill, and remembered devices. */
export const nearby = {
  title: 'À proximité',
  show: 'Afficher les appareils à proximité en',
  views: { map: 'Carte', list: 'Liste' },
  me: 'Cet ordinateur',
  map: 'Appareils à proximité',
  more_one: '+{{count}} autre',
  more_many: '+{{count}} autres',
  more_other: '+{{count}} autres',
  // Starts with the chip's visible text, so voice control finds it by what it shows.
  moreAll: '+{{more}} autres : afficher les {{total}} appareils dans la liste',
  here: 'Présents',
  away: 'Connus, absents',
  status: { known: 'Connu', new: 'Nouveau, code requis', away: 'Absent', linked: 'Lié' },
  new: 'Nouveau',
  lastMove: 'dernier transfert {{day}}',
  noMove: 'aucun transfert',
  card: {
    lastMove: 'Dernier transfert',
    moves: 'Transferts ensemble',
    key: 'Clé',
    never: 'Jamais',
  },
  actions: {
    open: 'Ouvrir',
    sendWithCode: 'Envoyer avec un code',
    sendSetup: 'Envoyer l’environnement',
    wake: 'Réveiller',
    forget: 'Oublier',
  },
  actionFor: '{{action}} : {{name}}',
  empty: {
    title: 'Recherche d’appareils Carrova',
    body: 'Ouvrez Carrova sur l’autre ordinateur, sur le même réseau. S’il n’apparaît pas, un code fonctionne toujours.',
    action: 'Envoyer avec un code',
  },
  visibility: {
    label: 'Qui peut voir cet ordinateur',
    pill: 'Visible par <b>{{who}}</b> sous le nom <b>{{name}}</b>',
    pillUnnamed: 'Visible par <b>{{who}}</b>',
    until: 'jusqu’à {{time}}',
    who: { nobody: 'personne', known: 'les appareils connus', everyone: 'tout le monde' },
    choices: {
      nobody: {
        title: 'Personne',
        body: 'Personne ne peut trouver cet ordinateur. Les codes fonctionnent toujours.',
      },
      known: {
        title: 'Appareils connus',
        body: 'Seuls les ordinateurs avec lesquels vous avez fait un transfert peuvent le trouver.',
      },
      everyone: {
        title: 'Tout le monde pendant 10 minutes',
        body: 'Tout le monde sur ce réseau peut vous voir. Les nouveaux appareils ont toujours besoin d’un code.',
      },
    },
    settings: { title: 'Paramètres de proximité', body: 'Appareils connus, Wake-on-LAN' },
  },
  wake: {
    sent: 'Signal de réveil envoyé à {{name}}. Il peut mettre une minute à apparaître.',
    no_hint: 'Aucune adresse réseau enregistrée pour {{name}} : impossible de le réveiller d’ici.',
    failed: 'Impossible de réveiller {{name}}. Réessayez ou allumez-le manuellement.',
  },
  failed: {
    visibility: 'Impossible de modifier qui peut voir cet ordinateur. Réessayez.',
    rename: 'Impossible de renommer l’appareil. Réessayez.',
    forget: 'Impossible d’oublier l’appareil. Réessayez.',
    reset: 'Impossible de réinitialiser l’identité de cet ordinateur. Rien n’a changé. Réessayez.',
    requests: 'Impossible de modifier qui peut vous envoyer des transferts. Réessayez.',
  },
  remembered: '{{name}} mémorisé ({{fingerprint}})',
} as const;
