# Paquetes locales de contenido por versión

Etapa 3 del [plan de carga](web-load-plan.md).
Este experimento reutiliza los binarios originales de imágenes, mallas y sonidos del CDN que observó el relay.
La simulación los sigue decodificando.
Los paquetes no contienen todo el mapa ni reemplazan las consultas de Asset Delivery.
El beneficio buscado es reducir la cantidad de pedidos y los bytes de transporte de los archivos agrupados.

## Reproducción

Desde la raíz del repo, usar la misma compilación y el mismo directorio de caché para cada prueba.
Elegir un directorio nuevo para la primera apertura.
El banco crea su propio servidor efímero y reproduce el caché del relay sin pedir datos externos.

```sh
node --test web/tests/world-packs.test.mjs web/tests/relay.test.mjs web/tests/addon.test.mjs
export SIM="$PWD/out/load-lab/parallel" DRAW="$PWD/out/load-lab/draw"
export QUERY='play&workers=auto&covered=stage'
export WORLD_PACKS="$PWD/out/load-lab/packs"
node web/checks/loading/bench.mjs clearview cold-pack
node web/checks/loading/bench.mjs clearview warm-pack 3
unset WORLD_PACKS
```

Al iniciar el servidor de juego habitual, la misma variable absoluta habilita los paquetes sin modificar la consulta de la página.
Para desactivar, sacar la variable y reiniciar el servidor.
El simulador y el render son seleccionables aparte.

- La primera carga de un mundo deja `window.rookLoad.packs.entries` en cero.
  El relay sigue entregando los archivos directamente mientras prepara bloques para la próxima apertura.
- En la segunda carga, `entries` cuenta entradas del índice inicial. `hits` mide pedidos resueltos desde bloques y `misses` los pedidos elegibles que usaron el relay. `failures` cuenta problemas con el índice, los bloques o su integridad. `blocks` y `bytes` son lecturas válidas y bytes completos ya descomprimidos, incluidos los miembros no consumidos.
- En `/relay-stats`, `packs.entries` corresponde a la versión publicada en disco. `writes` cuenta lotes publicados, `pending` lotes pendientes de escritura y `dropped` candidatos que excedieron los límites. `rawBytes` y `storedBytes` acumulan tamaños antes y después de compactar.
  Para estimar volumen de cuerpos entregados sumar `bodyBytes` y `packs.servedBytes`, excluyendo manifiesto, headers, módulos, archivo del mundo y paquetes del cliente.
  Los aciertos aislados no prueban una mejora de latencia.

## Reglas y límites

El SHA-256 de los bytes exactos del mundo y el esquema `rook-cdn-binary-v1` determinan el manifiesto.
El servidor solo sirve bloques referenciados por el mundo activo.
Si el archivo cambia en ejecución, las aperturas nuevas usan el camino directo hasta reiniciar.
Una pestaña conserva el índice que leyó, sin esperar a que aparezcan nuevos bloques.
Cambiar el esquema o la representación requiere otro espacio de nombres.
Un recurso nuevo tiene su propia ruta CDN y vuelve al relay.

Solo se admiten las rutas de contenido de `fts.rbxcdn.com` con segmento de hash, GET asíncrono exitoso sin cuerpo, firma binaria admitida y tamaño hasta 2 MiB.
Se excluyen consultas explícitas de usuario o de otro lugar, APIs, modelos, rangos, credenciales, errores y respuestas sin firma reconocida.
El índice conserva la ruta del contenido sin parámetros, los hashes, el desplazamiento y la longitud.
El servidor no empaqueta encabezados ni enlaces firmados.
Usar únicamente en el laboratorio privado y con un publicador por directorio.

El publicador agrupa por orden de llegada hasta 2 MiB o 600 ms, con un máximo de cuatro lotes en espera y compresión asíncrona de a uno.
Usa gzip nivel 3 cuando achica el bloque.
Las entradas iguales dentro del lote comparten bytes.
Los bloques idénticos entre mundos comparten la misma huella.
Publica el bloque y luego el manifiesto mediante reemplazos atómicos.
Un cierre abrupto puede dejar un bloque huérfano o un temporal.
El directorio tiene una cuota conservadora de 768 MiB, 4096 entradas por mundo y un límite de apertura de 4096 archivos.
No hay recolector automático.
Al agotarse el presupuesto permanece el acceso directo.
Para recuperar espacio retirar cachés descartables con el servidor detenido.

El cliente mantiene hasta ocho bloques en memoria y tres descargas de bloques concurrentes.
Verifica SHA-256 del bloque y del miembro antes de usarlos.
Si el índice tarda más de dos segundos, un bloque supera tres segundos, el contenido es incompatible o una verificación falla, la respuesta directa sigue disponible.
El cliente marca un bloque defectuoso para evitar reintentos repetidos durante la sesión y solicita reconstrucción al volver a recibir ese contenido.

Para llevarlo a una CDN, aislar por permisos y propietario, autenticar el acceso al manifiesto, firmar índices, publicar objetos inmutables por hash y probar retención y rollback entre versiones activas.
Medir ancho de banda sobrante de las páginas de 2 MiB y ajustar grupos por zona o frecuencia.
El servidor local usa políticas de acceso del mismo origen y caché privada, sin publicación externa.
