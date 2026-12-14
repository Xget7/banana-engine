# Carga web y versiones de mundos

Anexo al [plan cerrado](web-load-plan.md).
La ampliación del 14 de diciembre incorpora ejecución asíncrona, distribución de recursos, compactación y futura edición con IA.
Las decisiones de diseño a futuro se distinguen de los resultados experimentales.
El contrato de aceptación sigue siendo el original.

## Qué puede ejecutarse fuera del ciclo del juego

```mermaid
flowchart LR
  W[RBXL] --> H[Huella del mundo]
  H --> M{Manifiesto válido}
  M -->|sí| P[Bloques por hash]
  M -->|no| R[Relay local]
  P --> V{Integridad y versión}
  V -->|fallo| R
  V -->|ok| Q[Cola acotada]
  R --> Q
  R -. candidatos reutilizables .-> B[Compresión diferida]
  B --> S[Publicación atómica]
  S -. próxima carga .-> M
  Q --> D[Decodificadores]
  Q --> F[Respaldo serie]
  D --> A[Aplicación en el paso del juego]
  F --> A
  A --> T[Delta MessagePack]
  T --> G[WebGPU]
  G --> L[Progreso y frame]
  L -. presión .-> Q
  I[Foco y visibilidad] --> Q
  X[DSL futura] -. revisión esperada .-> C[Validar y confirmar]
  C -. nueva revisión .-> W
```

La rama directa tiene que poder terminar por sí sola.
Cada sesión fija su versión al arrancar.
Un paquete nuevo se ofrece en la próxima apertura.
Si el jugador cambia de mundo, los resultados pendientes del anterior se descartan.
Una futura transición sin recargar deberá propagar un identificador de sesión y generación a todas las colas.

| Operación | Ventaja de hacerla asíncrona | Costo y protección |
| --- | --- | --- |
| Pedidos de contenido | Solapar red, caché y simulación | Limitar concurrencia y reintentos. Unir solicitudes iguales. Evitar que una respuesta lenta bloquee todas las demás. |
| Conversión de imágenes y mallas | Usar varios núcleos sin pausar Luau | Cada worker tiene memoria y arranque propios. Transferir buffers, limitar bytes y validar equivalencia. Una caída vuelve al decodificador local. |
| Aplicación de resultados | Conservar un dueño del estado y del orden de los scripts | Las terminaciones pueden llegar desordenadas. Mantener tickets, prioridades y límites por paso. No esperar a todos los workers desde el render. |
| Envío a GPU | Solapar preparación y ejecución del dispositivo | Una cola excesiva eleva latencia y memoria. Muestrear finalización en el banco sin bloquear cada frame. |
| Compactación | El primer jugador entra sin esperar el empaquetado | Compite por disco y CPU. Diferir, limitar concurrencia, publicar al final y admitir fallos sin perder el camino directo. |

## Presupuesto de recursos

El objetivo es reducir la espera y la latencia de entrada con la misma calidad.
Una GPU ocupada al 100 % puede estar procesando frames atrasados.
Medir tiempos hasta contenido resuelto y frame estable, no premiar ocupación sin trabajo útil.

- Reservar capacidad para el navegador, el juego y la preparación de comandos.
  Usar la concurrencia visible al navegador como techo orientativo.
  El navegador y el SO deciden qué núcleo ejecuta cada worker.
- Distinguir foco de visibilidad.
  Una pestaña visible sin foco todavía se dibuja.
  Una oculta puede suspender sus frames y no debe acumular trabajo ilimitado.
  Al volver, respetar el tope de recuperación de pasos de la simulación.
- Medir por separado bytes comprimidos, entradas en vuelo, memoria temporal de decodificación, resultados esperando ser aplicados, copias WASM y texturas residentes.
  Un límite a la entrada no acota el tamaño de salida de una imagen.
  Para producción, calcular dimensiones y tamaño máximo antes de decodificar, reservar crédito de salida y liberar al consumir.
- Propuesta de ajuste posterior para WebGPU.
  Si el tiempo de envío CPU es bajo pero la cola se atrasa, recortar subidas por frame y priorizar contenido próximo.
  Si el paso de juego domina, recortar trabajo de CPU por lote.
  Antes de cambiar resolución, LOD o efectos, medir GPU con timestamps cuando estén disponibles y verificar imágenes de control.
  Mantener la calidad actual en este ensayo.

## Formato por frontera

| Frontera | Decisión | Alternativa y costo |
| --- | --- | --- |
| Mundo editable | Conservar RBXL como original y hash de sus bytes como identidad exacta | Un cambio de serialización puede dar otra huella aun con escena equivalente. Reutilizar recursos por su propia huella. |
| Manifiesto | JSON pequeño, esquema versionado, índices de bloques y longitudes verificables | Un índice binario reduce parseo en catálogos grandes. Requiere migración y herramientas para inspeccionarlo. |
| Transporte | Agrupar por localidad y frecuencia de uso. Medir bytes y CPU al comprimir datos que ya vienen en PNG, JPEG o contenedores comprimidos. | Gzip favorece interoperabilidad. Brotli de alta calidad corresponde a compilación diferida. Evaluar Zstd solo si ahorra tiempo total contando arranque del decodificador. Evitar recomprimir cuando aumenta el tamaño. |
| Worker a escena | Conservar el contrato de [MessagePack](../web/wire.rs) y transferir buffers. | Tablas binarias contiguas para geometría evitarían recorrer números individuales. Requieren alinear, definir endianess y validar límites. |
| GPU futura | Elegir variantes según capacidades y mantener alternativa RGBA. Versionar formato, mipmaps, color y revisión del decodificador. | KTX2 puede transportar texturas comprimidas. Una variante que exige transcodificación sigue consumiendo CPU. Validar píxeles y orientación antes de promoverla. |

## Versiones y futuro contrato de IA

La [sesión del kernel](zero-inference.md) ya conoce revisión esperada, preview, commit y undo.
La revisión lógica de edición, la huella de un archivo exportado y la versión de un recurso externo son tres identidades distintas.
Una URL mutable no es una versión.

1. Dar a la IA un contexto de claves estables y el vecindario necesario.
   Para una operación nueva, incluir mundo, revisión base, ID idempotente, tipo y claves afectadas.
   Los IDs durables todavía necesitan persistencia a través de renombres.
2. Traducir la DSL a operaciones tipadas.
   Validar referencias, geometría y rutas antes de confirmar.
   Descartar respuestas obsoletas, incluso si un worker terminó después de deshacer una edición.
   La IA no escribe manifiestos ni elige rutas del disco.
3. Confirmar contra la revisión esperada.
   Una recoloración local cambia el delta de escena y la futura huella del mundo.
   Reutilizar mallas y texturas idénticas.
   Cambiar una textura invalida sus dependientes y su variante, sin reconstruir cada recurso.
   Repetir la operación con el mismo ID debe devolver la misma revisión.
4. Al exportar, conservar un manifiesto por versión y referenciar bloques compartidos.
   Una futura CDN puede servir bloques inmutables autorizados.
   Revalidar el puntero al manifiesto, separar ámbitos privados y públicos y retirar bloques sin referencias solo después de que expiren sesiones y plazos de rollback.

Pruebas para esa integración futura: dos ediciones sobre la misma base producen una sola confirmación, repetir un ID no duplica objetos, cambiar solo el color reutiliza todos los bloques de geometría, y una decodificación de la revisión anterior nunca reaparece tras undo.
La DSL no se conecta al jugador en esta entrega.
