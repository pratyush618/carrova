/** Encrypted file: save and open. */
export const file = {
  lock: {
    title: 'Protege el archivo con una frase de contraseña',
    lede: 'La escribirás en la otra computadora. Carrova no puede recuperarla si la pierdes.',
    passphrase: 'Frase de contraseña',
    again: 'Escríbela de nuevo',
    strength: {
      weak: 'Muy fácil de adivinar. Prueba con tres o cuatro palabras sin relación.',
      fair: 'Vas bien. Otra palabra la hace mucho más fuerte.',
      good: 'Buena. Una palabra más la hace excelente.',
      strong: 'Fuerte. Cuatro palabras o más es excelente.',
    },
    mismatch: 'Las dos frases de contraseña aún no coinciden.',
    where: 'Guardar en',
    choose: 'Elegir dónde…',
    kdf: 'Protección',
    kdfLevels: {
      standard: {
        label: 'Estándar (sugerida)',
        consequence: 'Usa 256 MB de memoria; proteger y abrir tarda cerca de un segundo.',
      },
      strong: {
        label: 'Fuerte',
        consequence:
          'Usa 512 MB de memoria; proteger y abrir tarda de 2 a 3 veces más. Más difícil de adivinar.',
      },
      maximum: {
        label: 'Máxima',
        consequence:
          'Usa 1 GB de memoria; proteger y abrir tarda de 6 a 8 veces más. La otra computadora necesita esa memoria libre para abrirlo.',
      },
    },
    kdfNote:
      'La frase se refuerza con Argon2id en ajustes fuertes, así que adivinarla lleva muchísimo tiempo.',
    save: 'Guardar archivo',
    saving: 'Guardando…',
  },
  saved: {
    ring: 'EMPAQUETADO · CIFRADO · EMPAQUETADO · CIFRADO · ',
    seal: 'Empaquetado y cifrado',
    title: 'Tu configuración está en un solo archivo.',
    lede: '{{size}}, cifrado. Cópialo a la otra computadora como quieras y elige Abrir un archivo allí.',
    showInFolder: 'Mostrar en la carpeta',
  },
  open: {
    title: 'Abre tu archivo de Carrova',
    file: 'Archivo',
    fileHint: 'El archivo .carrova guardado en la otra computadora.',
    filePlaceholder: '~/carrova-setup.carrova',
    another: 'Elegir un archivo…',
    opening: 'Abriendo…',
    passphrase: 'Frase de contraseña',
    wrong: 'Esa frase de contraseña no abre este archivo. Revisa Bloq Mayús e inténtalo de nuevo.',
    open: 'Abrir',
  },
} as const;
