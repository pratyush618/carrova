/** Encrypted file: save and open. */
export const file = {
  lock: {
    title: 'Verrouiller le fichier par une phrase secrète',
    lede: 'Vous la saisirez sur l’autre ordinateur. Carrova ne peut pas la récupérer en cas de perte.',
    passphrase: 'Phrase secrète',
    again: 'Saisissez-la à nouveau',
    strength: {
      weak: 'Trop facile à deviner. Essayez trois ou quatre mots sans rapport.',
      fair: 'Presque. Un mot de plus la renforce beaucoup.',
      good: 'Bien. Un mot de plus la rend excellente.',
      strong: 'Robuste. Quatre mots ou plus, c’est excellent.',
    },
    mismatch: 'Les deux phrases secrètes ne correspondent pas encore.',
    where: 'Enregistrer dans',
    choose: 'Choisir l’emplacement…',
    kdf: 'Protection',
    kdfLevels: {
      standard: {
        label: 'Standard (suggéré)',
        consequence:
          'Utilise 256 Mo de mémoire ; verrouiller et ouvrir prennent environ une seconde.',
      },
      strong: {
        label: 'Renforcée',
        consequence:
          'Utilise 512 Mo de mémoire ; verrouiller et ouvrir prennent 2 à 3 fois plus de temps. Plus difficile à deviner.',
      },
      maximum: {
        label: 'Maximale',
        consequence:
          'Utilise 1 Go de mémoire ; verrouiller et ouvrir prennent 6 à 8 fois plus de temps. L’autre ordinateur doit disposer d’autant de mémoire libre pour l’ouvrir.',
      },
    },
    kdfNote:
      'La phrase secrète est renforcée avec Argon2id à des réglages élevés : la deviner prend très longtemps.',
    save: 'Enregistrer le fichier',
    saving: 'Enregistrement…',
  },
  saved: {
    ring: 'EMBALLÉ · CHIFFRÉ · EMBALLÉ · CHIFFRÉ · ',
    seal: 'Emballé et chiffré',
    title: 'Votre environnement tient dans un fichier.',
    lede: '{{size}}, chiffré. Copiez-le sur l’autre ordinateur comme vous voulez, puis choisissez Ouvrir un fichier.',
    showInFolder: 'Afficher dans le dossier',
  },
  open: {
    title: 'Ouvrir votre fichier Carrova',
    file: 'Fichier',
    fileHint: 'Le fichier .carrova enregistré sur l’autre ordinateur.',
    filePlaceholder: '~/carrova-setup.carrova',
    another: 'Choisir un fichier…',
    opening: 'Ouverture…',
    passphrase: 'Phrase secrète',
    wrong:
      'Cette phrase secrète n’ouvre pas ce fichier. Vérifiez le verrouillage des majuscules et réessayez.',
    open: 'Ouvrir',
  },
} as const;
