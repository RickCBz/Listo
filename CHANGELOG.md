# Cambios

Lo que cambió en cada versión de Listo. Cada sección es el texto del release en GitHub: el workflow de releases la copia de aquí y falla si falta la de la versión que se publica.

## [0.1.8] - 2026-12-23

### Arreglado
- En Opciones, «Descargar» abre la página de Coach en su dirección definitiva: la de la versión anterior dejó de funcionar.

## [0.1.7] - 2026-12-23

### Cambiado
- L Coach ahora se llama Coach: «Vincular con Coach» funciona con el nombre nuevo y también con L Coach, si todavía no lo actualizaste.
- En Opciones, «Descargar» abre la página nueva de Coach.

## [0.1.6] - 2026-12-14

### Agregado
- En Campeones, arrastra un campeón a otra posición de su lista para cambiar el orden de picks o bans, sin borrarlo y volver a ponerlo. Con el teclado, selecciónalo y usa ← y →.

## [0.1.5] - 2026-12-13

### Cambiado
- En Opciones, la tarjeta de Coach le habla al que recién empieza: «¿Eres nuevo en LoL?» y prueba Coach.

### Arreglado
- El instalador descargado muestra el ícono de Listo en vez del genérico.

## [0.1.4] - 2026-12-13

### Agregado
- En Opciones, «¿Ya probaste Coach?» con un botón «Descargar» que abre su página.
- «Vincular con Coach» (apagado al inicio): con Coach abierto, Listo elige y banea lo que te recomienda Coach con tu Champion pool. Si Coach no está abierto o su recomendación ya no se puede, usa tus listas. Tu elección manual siempre gana.

## [0.1.3] - 2026-12-13

### Arreglado
- Si tu primera opción ya estaba baneada o la había elegido otro jugador, Listo seguía intentándola y no elegía a nadie. Ahora la salta y elige la siguiente de tu lista. También cambia el campeón que tenías marcado si otro lo bloquea antes de tu turno.

## [0.1.2] - 2026-12-08

### Agregado
- Listo habla español, inglés y portugués: la ventana, el menú de la bandeja, los estados y el mensaje del chat. El idioma se elige en Opciones; la primera vez se usa el de Windows.
- Los nombres de los campeones aparecen en el idioma elegido.
- La ventana tiene tres tamaños (pequeña, mediana y grande). La primera vez se elige según tu pantalla, y siempre se abre centrada.
- Preparación para compilar en macOS y Linux (Linux con Wine o Lutris, a modo de prueba). Los instaladores publicados siguen siendo solo para Windows.

### Arreglado
- Si LoL se cerraba de golpe y dejaba su archivo de conexión, Listo intentaba conectarse a un cliente que ya no existía. Ahora lo ignora hasta que el cliente vuelve a abrir.

## [0.1.1] - 2026-12-08

### Arreglado
- Si Listo ya estaba abierto cuando se iniciaba LoL, se conectaba mientras el cliente todavía cargaba y se quedaba sin recibir avisos: no aceptaba la partida ni elegía campeón hasta reiniciarlo. Ahora espera a que el cliente termine de cargar.
- Una llamada al cliente que no respondía podía dejar a Listo detenido. Ahora cada llamada tiene un límite de 10 segundos.

## [0.1.0] - 2026-12-06

Primera versión.

### Agregado
- Acepta la partida en cuanto aparece.
- Banea y elige según tu rol, con hasta 3 opciones por rol y una lista «Todos» de respaldo. Marca el campeón al instante y lo bloquea cuando quedan 5 segundos; si lo cambias a mano, respeta tu elección. Nunca banea lo que marcó un compañero.
- Aplica las runas recomendadas por Riot, solo en la página de runas llamada «Listo».
- Mensaje opcional en el chat de la selección de campeón.
- Icono en la bandeja con pausa, inicio con Windows y botón de actualización en la ventana.
