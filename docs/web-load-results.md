# BananaEngine · Decisión de carga web

**Mantener la aceleración como experimento.**
En Chrome la mediana hasta retirar la pantalla bajó de 54,4 a 29,2 s.
La variante rápida terminó con entre 6 y 8 trabajos fallidos adicionales al abrir.
La identidad de todos los objetos quedó sin verificar.
Se conserva el camino serie por defecto.

La señal de carga y la advertencia sí se habilitan.
El criterio cuenta los trabajos solicitados por Rook después de agrupar tickets.
Un trabajo puede generar varias solicitudes HTTP.
Espera 30 pasos de simulación con la cola vacía y sin nuevas solicitudes, más otro envío del render.
Si más tarde un script pide recursos, los contadores siguen activos sin reabrir la pantalla.
Tras 15 s desde el primer frame se puede entrar voluntariamente con contenido parcial.
Eso no marca el juego como listo.
Un fallo o cancelación deja visible una advertencia.

## Evidencia del 14 de diciembre de 2026

[Plan fijado antes de implementar](web-load-plan.md) · [Diseño asíncrono y futura DSL](web-load-design.md) · [Paquetes y versiones](web-world-packs.md)

Un agente a la vez, sobre la misma copia de trabajo.
Primero se instrumentó el cargador y se reprodujo la apertura en Chrome.
El segundo agente implementó la conversión paralela.
Se exigió equivalencia de bytes y solapamiento real antes de iniciar el tercero, que implementó los bloques.
Se verificó la segunda apertura pequeña y el aislamiento por mundo antes de la revisión independiente.
La revisión detectó que el arranque síncrono podía agotar el plazo del índice.
Tras corregirlo, las tres aperturas medidas consumieron bloques sin fallos de integridad.

| Corrida de BananaEngine | Primer frame (s) | Retirada (s) | Cola GPU completada (s) | Fallos al abrir | P95 posterior (ms) | Cuerpos de datos (MB) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Control 1 | 8,83 | 54,36 | 55,80 | 126 | 567,8 | 597,6 |
| Control 2 | 7,99 | 48,42 | 49,34 | 126 | 669,7 | 596,6 |
| Control 3 | 8,21 | 54,67 | 55,91 | 126 | 560,2 | 597,6 |
| Experimento 1 | 8,61 | 29,19 | 29,40 | 134 | 367,5 | 532,8 |
| Experimento 2 | 7,57 | 26,66 | 26,81 | 134 | 556,6 | 533,4 |
| Experimento 3 | 8,84 | 29,30 | 29,53 | 132 | 543,8 | 541,1 |

- Mac con 12 CPU lógicas y 24 GiB.
  Chrome 158 headless, foco emulado y comprobado, canvas 1280 × 813.
  Mundo local con add-on.
  Perfiles nuevos.
  Mismos binarios de simulación y dibujo.
  El escalado dinámico existente siguió activo.
  El SO puede programar trabajo ajeno.
  No se controlaron temperatura ni batería.
- El banco obliga al relay a usar su caché sin refrescarla.
  Los pedidos sin copia reciben un error local.
  Hubo entre 762 y 779 ausencias por corrida.
  Son pruebas en condiciones de caché incompleta.
  Una apertura previa con acceso a red tardó 267,6 s y reenvió 2198 pedidos.
  Se excluyó del cálculo junto con una corrida interrumpida por presión de memoria.
  No extrapolar la mejora al primer usuario en Internet.
- Tiempo desde navegación.
  La pantalla se retira tras enviar la escena.
  El banco registra aparte la resolución de `onSubmittedWorkDone()` para el trabajo enviado hasta ese momento.
  El P95 cubre los intervalos entre entregas de frames entre 2 y 16 s después de esa señal. Los recursos dinámicos pueden seguir llegando.
  Ni el envío ni la promesa miden el instante físico en pantalla.
- Los MB son bytes decimales de cuerpos del relay y bloques servidos hasta el final, sin manifiesto, cabeceras, mapa, módulos ni paquetes de instalación.
  En el experimento, el índice inicial fue creciendo de 1699 a 1746 entradas.
  Hubo 1642, 1669 y 1671 aciertos al abrir.
  Las respuestas de Asset Delivery siguen usando el relay.
- La mediana de tiempo de dibujo en CPU acumulado hasta abrir pasó de 16,44 a 2,88 s.
  El trabajo de conversión y consumo en el hilo del juego pasó de 4,14 a 1,46 s.
  El tiempo en los workers transcurre en paralelo.
  Las sumas no se restan directamente al reloj total.
- Las seis corridas terminaron con 1970 mallas y 1899 luces.
  Las piezas variaron entre 167841 y 169249 incluso con el mismo archivo.
  La cámara de inicio mostró cielo, suelo, personajes y vegetación en ambas variantes.
  La coincidencia visual de esa cámara no prueba equivalencia de todo el mapa.
- El control registró un mínimo de 3035 trabajos exitosos al abrir frente a 3034 del experimento.
  El P95 mediano mejoró 4,2 % y sigue siendo alto.
  Se cumplieron los objetivos temporales y fallaron los de conservación.
  El control de activación devuelve código 1 de forma deliberada.
- Pruebas exploratorias de una sola corrida con el mismo relay, sin paquetes.
  Aplicar todos los cambios y omitir dibujos tapados dio 34,94 s y 122 fallos.
  Sumar workers dio 30,94 s y 134 fallos.
  El aumento de fallos aparece también sin paquetes.
  Para promover hay que comparar claves y causas de los trabajos, fijar paso y cámara y comparar inventarios antes de atribuir faltantes a un subsistema.
- En el mundo pequeño, una apertura de control dio 3,99 s y la variante con paquetes 3,53 s.
  Ambas tuvieron 223 trabajos, 2 fallos, 3148 piezas, 63 mallas y 20 luces.
  Es una prueba funcional.
  El índice pequeño agrupó 116 respuestas en 10 bloques, sin volver a escribirlos en la segunda apertura.

## Ejecución y reversión

Desde la raíz del repositorio.
El banco usa una instalación local de Chrome para Mac, paquetes de Rook, los dos mundos privados y el caché del laboratorio.
Los builds usan Emscripten y wasm-bindgen.
No ejecutar compilaciones mientras se mide.

```sh
web/build.sh out/load-lab/parallel
bash web/graphics-check.sh ../out/load-lab/draw-new
export SIM="$PWD/out/load-lab/parallel" DRAW="$PWD/out/load-lab/draw-new"
node --test web/tests/*.test.mjs
node web/checks/loading/focus.mjs
env -u ROBLOX_OPEN_CLOUD_API_KEY node web/check.mjs
unset WORLD_PACKS QUERY
node web/checks/loading/bench.mjs small replay
node web/checks/loading/bench.mjs clearview replay 3
QUERY='play&covered=stage' node web/checks/loading/bench.mjs clearview covered
QUERY='play&covered=stage&workers=auto' node web/checks/loading/bench.mjs clearview workers
export QUERY='play&workers=auto&covered=stage'
export WORLD_PACKS="$PWD/out/load-lab/new-packs"
node web/checks/loading/bench.mjs small capture
node web/checks/loading/bench.mjs small full
node web/checks/loading/bench.mjs clearview capture
node web/checks/loading/bench.mjs clearview full 3
node web/checks/loading/gate.mjs replay full
```

Cada ensayo escribe JSON y muestras de rendimiento en `out/load-lab` y la captura en `out/tab`.
Elegir carpetas nuevas para el renderer y los paquetes si se repite la preparación.
Los comandos con la misma etiqueta reemplazan mediciones anteriores.
La verificación de foco exige que Chrome informe recursos para al menos dos workers.

Para jugar con la configuración predeterminada, quitar las variables `SIM`, `DRAW`, `WORLD_PACKS` y `RELAY_REPLAY`, arrancar `player/start-city.sh` y abrir `/?play` sobre el puerto 4173.
Para el experimento completo, iniciar el mismo servidor con `WORLD_PACKS="$PWD/out/load-lab/packs"` y abrir `/?play&workers=auto&covered=stage`.
Volver al arranque normal desactiva las tres opciones.
Un rollback de código debe restituir juntos los archivos fuente y sus binarios compatibles.
La compilación anterior carece de los contadores de carga.

## Validación de la instalación

Pasaron 79 pruebas Node sin omisiones y 27 casos del jugador instalado.
Las pruebas de guardado usan un servidor simulado.
La prueba de cámara usó la alternativa disponible cuando Chrome headless rechaza el bloqueo del puntero.
El laboratorio pequeño registró 60 FPS en el ensayo de rendimiento.
En BananaEngine permanecen tirones largos.

- `node web/checks/loading/focus.mjs` verificó 6 plazas con foco, 1 sin foco y 6 al volver.
  Hubo trabajo solapado en Chrome y 0 caídas de workers.
  Las pruebas de Node validaron en paralelo y en serie los mismos bytes para imágenes GUI, texturas y mallas, y probaron el respaldo ante una entrada inválida.
- `node web/checks/loading/partial.mjs` ejercita el acceso voluntario mientras hay una cola activa.
  Requiere que el mapa tarde más de 15 s desde el primer frame.
- Límites actuales por tarea delegada de 4 KiB a 4 MiB de entrada y 16 MiB de salida transferida.
  Las tareas fuera de límites usan el camino serie.
  El límite no cubre la memoria temporal interna del codec.
  Con foco, el máximo es de 6 workers y deja al menos 2 CPU lógicas libres del pool.
  Una máquina con 2 CPU lógicas usa el camino serie.
  Cuatro frames de más de 40 ms bajan la concurrencia.
  Un periodo de frames cortos la recupera.
  Los workers inactivos se liberan tras 30 s.
- La opción de dibujo cubierto mantiene la primera presentación, aplica cada delta y presenta de nuevo al agotarse un presupuesto de 200 ms o 16 MiB de paquetes.
  La espera de cola vacía y la vista abierta usan el render completo.

En la prueba de entrada parcial, Chrome abrió el mundo con 1270 trabajos pendientes a los 22,73 s.
La cola se estabilizó a los 45,89 s y la advertencia mostró los 124 fallos de esa corrida.
El estado intermedio no adelantó la señal de finalización.
