/** The one override dialog: what happens, what's still safe, a button naming the exact risk. */
export const override = {
  keepSafe: 'Mantenerlo seguro',
  unmovable: {
    title: '¿Incluir {{item}} de todos modos?',
    suggestion_one: 'Sugerencia de Carrova: reinstálala. Tendrás un comando para hacerlo.',
    suggestion_many:
      'Sugerencia de Carrova: reinstálalas. Tendrás un comando que instala las {{count}}.',
    suggestion_other:
      'Sugerencia de Carrova: reinstálalas. Tendrás un comando que instala las {{count}}.',
    go: 'Incluir de todos modos',
  },
  running: {
    title: '¿Aplicar con {{app}} abierta?',
    body: '{{app}} guarda su estado al cerrarse. Si está abierta mientras Carrova reemplaza ese estado, probablemente lo sobrescriba y deje una mezcla de lo viejo y lo nuevo.',
    safe: 'Tus otras apps no se ven afectadas y Deshacer sigue funcionando.',
    go: 'Aplicar con la app abierta',
  },
  space: {
    title: '¿Omitir la comprobación de espacio libre?',
    body: 'Carrova comprueba el espacio para que un traslado no llene tu disco. Si el disco se llena igual, otras apps podrían no poder guardar archivos.',
    safe: 'Carrova sigue a salvo: se pausa y conserva lo que llegó.',
    go: 'Omitir y continuar',
  },
  cross_os: {
    title: '¿Traer {{item}} de todos modos?',
    body: 'Su receta lo mantiene en el sistema de origen ({{from}}). Carrova lo restauraría en el mismo lugar que en {{from}}, y puede que las apps de {{to}} nunca lo lean.',
    safe: 'Deshacer lo quita como todo lo demás.',
    understand: 'Entiendo que las apps de {{to}} quizá no lo usen',
    keep: 'Dejarlo',
    go: 'Traer de todos modos',
  },
  elsewhere: {
    title: '¿Ponerlo en otro lugar?',
    body: 'Elige una carpeta dentro de tu carpeta personal, de configuración o de datos. Carrova rechaza cualquier lugar fuera de ellas.',
    safe: 'Puede que la app no encuentre su configuración en el nuevo lugar.',
    go: 'Elegir una carpeta',
  },
} as const;
