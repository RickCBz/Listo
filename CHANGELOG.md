# Cambios

Lo que cambió en cada versión de Listo. Cada sección es el texto del release en GitHub: el workflow de releases la copia de aquí y falla si falta la de la versión que se publica.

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
