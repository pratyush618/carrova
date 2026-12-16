/** Screen sharing: the viewer, the share bar, the end note and Settings › Screen sharing. */
export const screen = {
  device: {
    view: 'Ver pantalla',
    share: 'Compartir pantalla',
    /** Why both are greyed out (`GreyReason`). */
    greyed: {
      never: 'Nunca en {{name}}',
      needs_update: 'Actualiza Carrova en {{name}} para compartir pantallas',
      cant_share: 'Compartir pantalla aún no está disponible con {{name}}',
    },
  },
  asking: {
    view: 'Esperando a {{name}}. Alguien allí debe permitirlo.',
    share: '{{name}} pregunta a su usuario antes de mostrar tu pantalla.',
    /** A phone's share: after the computer's yes, Android's own prompt (MediaProjection). */
    sharePhone:
      '{{name}} pregunta primero a su usuario. Luego Android te pide empezar a compartir.',
    cancel: 'Cancelar',
  },
  viewer: {
    label: 'Pantalla de {{name}}',
    picture: 'Pantalla de {{name}}, en vivo',
    connecting: 'Conectando…',
    slow: 'Menor calidad · red lenta',
    pausedTitle: '{{name}} está bloqueada',
    pausedBody: 'La imagen vuelve cuando se desbloquee.',
    end: 'Terminar',
  },
  bar: {
    viewing: '{{name}} está viendo esta pantalla',
    paused: 'En pausa mientras esta pantalla está bloqueada',
    stop: 'Detener',
    /** The one-line note as the share starts (`ShareNote`). */
    note: {
      protected: 'Las apps que protegen su contenido se ven en negro para {{name}}.',
      everything_visible: 'Todo en esta pantalla es visible para {{name}}.',
    },
  },
  ended: {
    /** `EndedTitle`. */
    title: {
      stopped_viewing: '{{name}} dejó de ver esta pantalla',
      stopped_showing: '{{name}} dejó de mostrar su pantalla',
    },
    minutes_zero: 'Vista durante menos de un minuto.',
    minutes_one: 'Vista durante {{count}} min.',
    minutes_many: 'Vista durante {{count}} min.',
    minutes_other: 'Vista durante {{count}} min.',
    /** `EndedWhy`. */
    why: {
      stopped: 'No se graba ni se guarda nada.',
      policy: 'Se desactivó compartir pantalla.',
      locked: 'La pantalla se bloqueó.',
      system: 'El sistema terminó la sesión.',
      failed: 'Se perdió la conexión.',
    },
  },
  settings: {
    group: 'Compartir pantalla',
    who: 'Quién puede pedir ver esta pantalla',
    /** `WhoCanAsk` (`no_one` would read as a plural form: `nobody`). */
    whoOptions: { linked: 'Dispositivos enlazados', nobody: 'Nadie' },
    newLinks: 'Dispositivos recién enlazados',
    newLinksSub: 'La página de cada dispositivo puede cambiarlo.',
    bar: 'Barra al compartir',
    barSub: 'Queda encima mientras alguien mira. No se puede ocultar.',
    barState: 'Siempre activa',
    lock: 'Pausar al bloquear',
    lockSub: 'Bloquear esta computadora pausa todo lo compartido hasta que desbloquees.',
    lockState: 'Siempre',
    failed: 'No se pudo cambiar. Inténtalo de nuevo.',
  },
  /** The `screen` setting, as a device's page and Settings offer it (`FeatureState`). */
  states: { ask: 'Preguntar siempre', on: 'Permitir ver siempre', off: 'Nunca' },
} as const;
