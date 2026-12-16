/** Home (first run and returning), "Use a file instead", the one-time questions. */
export const start = {
  home: {
    first: {
      title: 'Emportez votre environnement avec vous.',
      lede: 'Configurations, clés et réglages d’éditeur, transférés via votre réseau ou dans un fichier chiffré. Les applications sont réinstallées, jamais copiées.',
    },
    returning: {
      title: 'Ravi de vous revoir.',
      lede: 'Transférez depuis cet ordinateur, vers lui, ou utilisez un fichier enregistré.',
    },
    send: { title: 'Envoyer depuis cet ordinateur', sub: 'Celui-ci a l’environnement à conserver' },
    receive: {
      title: 'Recevoir sur cet ordinateur',
      sub: 'C’est le nouveau, ou celui que vous configurez',
    },
    hint: 'Commencez ici sur votre ancien ordinateur',
    useFile: 'Utiliser plutôt un fichier chiffré',
    useFileSub: 'si les ordinateurs ne se voient pas',
    how: {
      label: 'Comment fonctionne un transfert',
      pick: {
        title: 'Choisissez quoi transférer',
        body: 'Nous trouvons vos applications et suggérons quoi importer. Les clés restent exclues sauf avis contraire.',
      },
      pair: {
        title: 'Associez avec un code',
        body: 'Un code court, saisi sur l’autre ordinateur. Rien d’autre à configurer.',
      },
      review: {
        title: 'Vérifiez, puis transférez',
        body: 'Le nouvel ordinateur affiche d’abord chaque modification. Tout transfert peut être annulé.',
      },
    },
    promise: 'Rien n’est supprimé sur aucun des ordinateurs. Carrova ne nous envoie jamais rien.',
    recent: 'Transferts récents',
    seeAll: 'Tout voir',
    undo: 'Annuler',
    undoMove: 'Annuler : {{move}}',
  },
  reports: {
    title: 'Envoyer des rapports d’erreur si Carrova plante ?',
    whatsSent: 'Ce qui est envoyé',
    body: 'Désactivé sauf si vous l’activez. Vous voyez chaque rapport avant son envoi : ni noms de fichiers, ni contenus, ni clés. Modifiable dans les Paramètres.',
    allow: 'Activer',
    deny: 'Non merci',
  },
  fileManager: {
    title: 'Ajouter « Envoyer avec Carrova » au gestionnaire de fichiers ?',
    how: 'Fonctionnement',
    body: 'Faites un clic droit sur des fichiers ou dossiers et choisissez Envoyer avec Carrova : Carrova s’ouvre avec ceux-ci sélectionnés. Pour vous seul ; désactivable dans les Paramètres.',
    yes: 'Ajouter',
    no: 'Pas maintenant',
    failed: 'Impossible de l’ajouter au gestionnaire de fichiers. Réessayez ou redémarrez Carrova.',
  },
  /** A file-manager send that arrived while another move runs. */
  forwarded: { busy: 'Terminez ou annulez d’abord le transfert en cours' },
  fileChoose: {
    title: 'Utiliser un fichier chiffré',
    body: 'Enregistrez votre environnement dans un fichier protégé par une phrase secrète, puis ouvrez-le sur l’autre ordinateur.',
    save: { title: 'Enregistrer dans un fichier', sub: 'Sur l’ancien ordinateur' },
    open: { title: 'Ouvrir un fichier', sub: 'Sur le nouvel ordinateur' },
  },
} as const;
