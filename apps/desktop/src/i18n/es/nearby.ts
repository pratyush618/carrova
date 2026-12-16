/** The Nearby page, its visibility pill, and remembered devices. */
export const nearby = {
  title: 'Cerca',
  show: 'Mostrar dispositivos cercanos como',
  views: { map: 'Mapa', list: 'Lista' },
  me: 'Esta computadora',
  map: 'Dispositivos cercanos',
  more_one: '+{{count}} más',
  more_many: '+{{count}} más',
  more_other: '+{{count}} más',
  // Starts with the chip's visible text, so voice control finds it by what it shows.
  moreAll: '+{{more}} más: mostrar los {{total}} dispositivos en la lista',
  here: 'Aquí ahora',
  away: 'Conocidos, no presentes',
  status: {
    known: 'Conocido',
    new: 'Nuevo, necesita un código',
    away: 'Ausente',
    linked: 'Enlazado',
  },
  new: 'Nuevo',
  lastMove: 'último traslado {{day}}',
  noMove: 'aún sin traslados',
  card: {
    lastMove: 'Último traslado',
    moves: 'Traslados juntos',
    key: 'Clave',
    never: 'Nunca',
  },
  actions: {
    open: 'Abrir',
    sendWithCode: 'Enviar con código',
    sendSetup: 'Enviar configuración',
    wake: 'Despertar',
    forget: 'Olvidar',
  },
  actionFor: '{{action}}: {{name}}',
  empty: {
    title: 'Buscando dispositivos con Carrova',
    body: 'Abre Carrova en la otra computadora, en la misma red. Si nunca aparece, un código siempre funciona.',
    action: 'Enviar con un código',
  },
  visibility: {
    label: 'Quién puede ver esta computadora',
    pill: 'Visible para <b>{{who}}</b> como <b>{{name}}</b>',
    pillUnnamed: 'Visible para <b>{{who}}</b>',
    until: 'hasta las {{time}}',
    who: { nobody: 'nadie', known: 'dispositivos conocidos', everyone: 'todos' },
    choices: {
      nobody: {
        title: 'Nadie',
        body: 'Nadie puede encontrar esta computadora. Los códigos siguen funcionando.',
      },
      known: {
        title: 'Dispositivos conocidos',
        body: 'Solo las computadoras con las que hiciste traslados pueden encontrarla.',
      },
      everyone: {
        title: 'Todos durante 10 minutos',
        body: 'Cualquiera en esta red puede verte. Los dispositivos nuevos igual necesitan un código.',
      },
    },
    settings: { title: 'Configuración de Cerca', body: 'Dispositivos conocidos, Wake-on-LAN' },
  },
  wake: {
    sent: 'Señal enviada a {{name}}. Puede tardar un minuto en aparecer.',
    no_hint:
      'No hay una dirección de red guardada para {{name}}, así que no se puede despertar desde aquí.',
    failed: 'No se pudo despertar {{name}}. Inténtalo de nuevo o enciéndelo a mano.',
  },
  failed: {
    visibility: 'No se pudo cambiar quién puede ver esta computadora. Inténtalo de nuevo.',
    rename: 'No se pudo renombrar el dispositivo. Inténtalo de nuevo.',
    forget: 'No se pudo olvidar el dispositivo. Inténtalo de nuevo.',
    reset:
      'No se pudo restablecer la identidad de esta computadora. Nada cambió. Inténtalo de nuevo.',
    requests: 'No se pudo cambiar quién puede enviarte traslados. Inténtalo de nuevo.',
  },
  remembered: 'Se recordó {{name}} ({{fingerprint}})',
} as const;
