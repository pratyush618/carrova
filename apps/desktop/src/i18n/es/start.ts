/** Home (first run and returning), "Use a file instead", the one-time questions. */
export const start = {
  home: {
    first: {
      title: 'Lleva tu configuración contigo.',
      lede: 'Configuraciones, claves y ajustes del editor, trasladados por tu red o en un archivo cifrado. Las apps se reinstalan, nunca se copian.',
    },
    returning: {
      title: 'Qué bueno verte de nuevo.',
      lede: 'Traslada desde esta computadora, hacia ella o usa un archivo guardado.',
    },
    send: {
      title: 'Enviar desde esta computadora',
      sub: 'Esta tiene la configuración que quieres conservar',
    },
    receive: {
      title: 'Recibir en esta computadora',
      sub: 'Es la nueva, o la que estás configurando',
    },
    hint: 'Empieza aquí en tu computadora anterior',
    useFile: 'Usar un archivo cifrado',
    useFileSub: 'si las computadoras no pueden verse entre sí',
    how: {
      label: 'Cómo funciona un traslado',
      pick: {
        title: 'Elige qué se traslada',
        body: 'Encontramos tus apps y sugerimos qué traer. Las claves quedan desactivadas hasta que digas.',
      },
      pair: {
        title: 'Vincula con un código',
        body: 'Un código corto que escribes en la otra computadora. Nada más que configurar.',
      },
      review: {
        title: 'Revisa y traslada',
        body: 'La computadora nueva muestra cada cambio primero. Todo traslado se puede deshacer.',
      },
    },
    promise: 'No se quita nada de ninguna computadora. Carrova nunca nos envía nada.',
    recent: 'Traslados recientes',
    seeAll: 'Ver todo',
    undo: 'Deshacer',
    undoMove: 'Deshacer: {{move}}',
  },
  reports: {
    title: '¿Enviar informes de errores si Carrova falla?',
    whatsSent: 'Qué se envía',
    body: 'Desactivado salvo que lo actives. Ves cada informe antes de enviarlo: sin nombres de archivo, contenido ni claves. Puedes cambiarlo en Configuración.',
    allow: 'Activar',
    deny: 'No, gracias',
  },
  fileManager: {
    title: '¿Añadir “Enviar con Carrova” a tu gestor de archivos?',
    how: 'Cómo funciona',
    body: 'Haz clic derecho en archivos o carpetas y elige Enviar con Carrova: Carrova se abre con ellos elegidos. Solo para ti; puedes desactivarlo en Configuración.',
    yes: 'Añadir',
    no: 'Ahora no',
    failed: 'No se pudo añadir al gestor de archivos. Inténtalo de nuevo o reinicia Carrova.',
  },
  /** A file-manager send that arrived while another move runs. */
  forwarded: { busy: 'Termina o cancela primero el traslado actual' },
  fileChoose: {
    title: 'Usar un archivo cifrado',
    body: 'Guarda tu configuración en un archivo protegido con una frase de contraseña y ábrelo en la otra computadora.',
    save: { title: 'Guardar en un archivo', sub: 'En la computadora anterior' },
    open: { title: 'Abrir un archivo', sub: 'En la computadora nueva' },
  },
} as const;
