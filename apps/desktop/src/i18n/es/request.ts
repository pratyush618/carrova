/** Code-less moves between trusted computers: choosing one, waiting for it, a request arriving here. */
export const request = {
  counts: '{{apps}} · {{size}}',
  countsKeys: '{{apps}} · {{size}} · incluye claves',
  to: {
    next: 'Elige una computadora',
    title: 'Enviar tu configuración a…',
    trusted: 'Sin código',
    linked: 'Enlazado',
    away: 'Ausente',
    send: 'Enviar',
    sendTo: 'Enviar a {{name}}',
    wake: 'Despertar',
    wakeName: 'Despertar {{name}}',
    fresh: 'Necesita un código una vez',
    freshSub: 'Después de este traslado, sin código',
    freshFoot:
      'Enviar sin código solo es una solicitud. No se escribe nada allí hasta que alguien en esa computadora revise y apruebe el plan; las claves igual necesitan su propio sí.',
    useCode: 'Usar un código',
    emptyTitle: 'Aún no confías en ninguna computadora',
    emptyBody:
      'El primer traslado a una computadora necesita un código. Después ambas confían entre sí y puedes enviar sin él.',
    withCode: 'Enviar con un código',
  },
  wait: {
    waiting: 'Esperando a {{name}}',
    waitingBody:
      'Hay una solicitud en su pantalla: {{counts}}. No se envía nada hasta que alguien allí la revise y apruebe.',
    waitingBodyPlain:
      'Hay una solicitud en su pantalla. No se envía nada hasta que alguien allí la revise y apruebe.',
    timeLeft: 'Tiempo para responder',
    left: 'Quedan {{time}} · la solicitud vence a los 2 minutos',
    reviewing: '{{name}} está revisando',
    reviewingBody:
      'Están revisando el plan y eligiendo qué aceptar. El traslado empieza cuando lo aprueben. Puedes cerrar esto; continúa igual.',
    declined: '{{name}} rechazó',
    declinedBody:
      'No se envió nada. Quien está allí rechazó este traslado. Quizá habla con esa persona o envía menos.',
    timeout: 'Sin respuesta de {{name}}',
    timeoutBody:
      'Nadie lo aprobó en 2 minutos, así que la solicitud venció. Las solicitudes no esperan más, para que una vieja no se acepte después. No se envió nada.',
    away: 'No se puede conectar con {{name}}',
    awayBody: 'Se suspendió o salió de esta red antes de responder. No se envió nada.',
    asleep: '¿Suspendida? Despiértala o espera a que alguien la use.',
    network: '¿Misma red? Ambas necesitan la misma red Wi-Fi o cableada.',
    needsCode: '{{name}} ahora pide un código',
    needsCodeBody: 'Ya no acepta traslados de esta computadora sin código. No se envió nada.',
    cancelMove: 'Cancelar traslado',
    changeWhat: 'Cambiar qué se traslada',
    sendAgain: 'Enviar de nuevo',
    tryAgain: 'Reintentar',
    useCode: 'Usar un código',
  },
  card: {
    title: '{{name}} quiere enviarte su configuración',
    sub: '{{counts}} · quedan {{time}}',
    review: 'Revisar',
    decline: 'Rechazar',
    busy: 'Termina primero el traslado actual',
  },
  expired: {
    title: 'Venció una solicitud de traslado de {{name}}',
    body: 'Las solicitudes duran 2 minutos. Nada cambió aquí. Pide que la envíen de nuevo cuando estés en esta computadora.',
    dismiss: 'Descartar',
  },
  missed: {
    title: 'La solicitud de traslado de {{name}} terminó antes de abrir Revisar',
    body: 'Nada cambió aquí. Pide que la envíen de nuevo si aún quieren.',
  },
  device: {
    group: 'Traslada tu configuración',
    what: 'Apps, ajustes y claves',
    whatSub:
      'Sin código: confían entre sí. Cada traslado se revisa en la computadora que lo recibe.',
    sendSetup: 'Enviar configuración',
    requests: 'Solicitudes de envío',
    requestsOn:
      '{{name}} puede enviarte un traslado sin código. Igual lo revisas, y las claves se preguntan.',
    requestsOff: 'Desactivado: {{name}} necesita un código para enviarte un traslado.',
  },
  visibleFoot:
    'Las solicitudes de computadoras de confianza solo llegan si esta computadora es visible para Dispositivos conocidos o Todos. Con Nadie, un traslado necesita código.',
} as const;
