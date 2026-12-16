/** The one override dialog: what happens, what's still safe, a button naming the exact risk. */
export const override = {
  keepSafe: 'Rester prudent',
  unmovable: {
    title: 'Inclure {{item}} quand même ?',
    suggestion_one: 'Suggestion de Carrova : réinstallez-la. Vous aurez une commande pour cela.',
    suggestion_many:
      'Suggestion de Carrova : réinstallez-les. Vous aurez une commande pour les {{count}}.',
    suggestion_other:
      'Suggestion de Carrova : réinstallez-les. Vous aurez une commande pour les {{count}}.',
    go: 'Inclure quand même',
  },
  running: {
    title: 'Appliquer pendant que {{app}} est ouvert ?',
    body: '{{app}} enregistre son état à la fermeture. S’il est ouvert pendant que Carrova remplace cet état, il l’écrasera probablement, mêlant ancien et nouveau.',
    safe: 'Vos autres applications ne sont pas concernées, et l’annulation reste possible.',
    go: 'Appliquer malgré tout',
  },
  space: {
    title: 'Ignorer la vérification de l’espace libre ?',
    body: 'Carrova vérifie l’espace pour qu’un transfert ne remplisse pas votre disque. S’il se remplit quand même, d’autres applications pourraient ne plus enregistrer leurs fichiers.',
    safe: 'Carrova reste sûr : il se met en pause et conserve ce qui est arrivé.',
    go: 'Ignorer et continuer',
  },
  cross_os: {
    title: 'Importer {{item}} quand même ?',
    body: 'Sa recette le réserve au système d’origine ({{from}}). Carrova le restaurerait au même emplacement que sur {{from}}, et les applications sous {{to}} pourraient ne jamais le lire.',
    safe: 'L’annulation le supprime comme tout le reste.',
    understand: 'Je comprends que les applications sous {{to}} pourraient ne pas l’utiliser',
    keep: 'Le laisser',
    go: 'Importer quand même',
  },
  elsewhere: {
    title: 'Placer ceci ailleurs ?',
    body: 'Choisissez un dossier dans votre dossier personnel, de configuration ou de données. Carrova refuse tout emplacement en dehors.',
    safe: 'L’application risque de ne pas trouver ses réglages au nouvel emplacement.',
    go: 'Choisir un dossier',
  },
} as const;
