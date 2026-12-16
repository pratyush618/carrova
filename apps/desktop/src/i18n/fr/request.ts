/** Code-less moves between trusted computers: choosing one, waiting for it, a request arriving here. */
export const request = {
  counts: '{{apps}} · {{size}}',
  countsKeys: '{{apps}} · {{size}} · clés incluses',
  to: {
    next: 'Choisir un ordinateur',
    title: 'Envoyer votre environnement à…',
    trusted: 'Aucun code requis',
    linked: 'Lié',
    away: 'Absent',
    send: 'Envoyer',
    sendTo: 'Envoyer à {{name}}',
    wake: 'Réveiller',
    wakeName: 'Réveiller {{name}}',
    fresh: 'Code requis une fois',
    freshSub: 'Plus de code après ce transfert',
    freshFoot:
      'Envoyer sans code ne fait que demander. Rien n’est écrit là-bas tant que quelqu’un n’a pas vérifié et approuvé le plan ; les clés demandent toujours leur propre accord.',
    useCode: 'Utiliser un code',
    emptyTitle: 'Aucun ordinateur de confiance',
    emptyBody:
      'Le premier transfert vers un ordinateur nécessite un code. Ensuite, les deux se font confiance et vous pouvez envoyer sans code.',
    withCode: 'Envoyer avec un code',
  },
  wait: {
    waiting: 'En attente de {{name}}',
    waitingBody:
      'Une demande s’affiche sur son écran : {{counts}}. Rien n’est envoyé tant que quelqu’un là-bas ne l’a pas vérifiée et approuvée.',
    waitingBodyPlain:
      'Une demande s’affiche sur son écran. Rien n’est envoyé tant que quelqu’un là-bas ne l’a pas vérifiée et approuvée.',
    timeLeft: 'Temps restant pour répondre',
    left: '{{time}} restant · la demande expire après 2 minutes',
    reviewing: '{{name}} vérifie',
    reviewingBody:
      'L’autre personne parcourt le plan et choisit quoi accepter. Le transfert démarre à son approbation. Vous pouvez fermer ceci, il continue.',
    declined: '{{name}} a refusé',
    declinedBody:
      'Rien n’a été envoyé. La personne sur place a refusé ce transfert. Renseignez-vous auprès d’elle, ou envoyez moins.',
    timeout: 'Pas de réponse de {{name}}',
    timeoutBody:
      'Personne n’a approuvé dans les 2 minutes, la demande a donc expiré. Les demandes n’attendent pas plus, une ancienne ne peut donc pas être acceptée plus tard. Rien n’a été envoyé.',
    away: 'Impossible de joindre {{name}}',
    awayBody:
      'Il s’est mis en veille ou a quitté ce réseau avant de répondre. Rien n’a été envoyé.',
    asleep: 'En veille ? Réveillez-le, ou attendez que quelqu’un soit devant.',
    network: 'Même réseau ? Les deux doivent être sur le même Wi-Fi ou réseau filaire.',
    needsCode: '{{name}} exige maintenant un code',
    needsCodeBody:
      'Il n’accepte plus de transfert de cet ordinateur sans code. Rien n’a été envoyé.',
    cancelMove: 'Annuler le transfert',
    changeWhat: 'Modifier le contenu',
    sendAgain: 'Renvoyer',
    tryAgain: 'Réessayer',
    useCode: 'Utiliser un code',
  },
  card: {
    title: '{{name}} veut vous envoyer son environnement',
    sub: '{{counts}} · {{time}} restant',
    review: 'Vérifier',
    decline: 'Refuser',
    busy: 'Terminez d’abord le transfert en cours',
  },
  expired: {
    title: 'Une demande de transfert de {{name}} a expiré',
    body: 'Les demandes durent 2 minutes. Rien n’a changé ici. Demandez un nouvel envoi quand vous êtes devant cet ordinateur.',
    dismiss: 'Ignorer',
  },
  missed: {
    title: 'La demande de transfert de {{name}} a pris fin avant l’ouverture de la vérification',
    body: 'Rien n’a changé ici. Demandez un nouvel envoi si besoin.',
  },
  device: {
    group: 'Transférer votre environnement',
    what: 'Applications, réglages et clés',
    whatSub:
      'Aucun code requis : vous vous faites confiance. Chaque transfert est vérifié sur l’ordinateur qui le reçoit.',
    sendSetup: 'Envoyer l’environnement',
    requests: 'Demandes d’envoi',
    requestsOn:
      '{{name}} peut vous envoyer un transfert sans code. Vous le vérifiez toujours, et les clés demandent toujours.',
    requestsOff: 'Désactivé : {{name}} a besoin d’un code pour vous envoyer un transfert.',
  },
  visibleFoot:
    'Les demandes de transfert des ordinateurs de confiance n’arrivent que si cet ordinateur est visible par les appareils connus ou par tout le monde. Avec Personne, un transfert nécessite un code.',
} as const;
