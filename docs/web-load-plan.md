# Carga de mundos web · plan cerrado v1

Punto de partida local 0b227e8, 14 de diciembre.
Ejecutar en orden, un agente por etapa en el mismo checkout.
El coordinador revisa el diff, reproduce las pruebas y resuelve fallos antes del relevo.
Conservar este contrato y escribir resultados aparte.
No publicar, guardar en Roblox ni cambiar credenciales.
Mantener un solo servidor de juego, el runtime compartido y el add-on opcional.

## 1. Instrumentación y pantalla

Contar trabajos únicos de Rook aceptados, terminados y fallidos.
Separar tiempo de resolución, conversión y espera de I/O, pasos, envío y dibujo CPU.
Separar primer envío a WebGPU, fin de actividad y retirada de pantalla.
El modo predeterminado espera el conjunto inicial solicitado por el motor, incluida la actividad encadenada.
Exigir cola vacía estable y un frame posterior.
Un mundo sin trabajos debe abrir.
Un error debe quedar visible.
Ningún temporizador puede declarar éxito.
Probar cola tardía, reactivación, fallos, cero y transición única.
Registrar línea base sin aceleración con el mismo criterio de preparación.
Compilar el host antes del relevo.

## 2. Trabajo paralelo y foco

Usar workers reales para conversión de contenido costosa fuera de la simulación.
Mantener la autoridad de escena y el dispositivo WebGPU, sin duplicar juego por worker.
Presupuestar por núcleos disponibles, memoria y presión de frames.
Con foco y visibilidad habilitar capacidad alta con límites y freno por saturación.
Al perder foco reducir trabajo y al volver recuperarlo.
Evitar trabajo inútil y limitar bytes y tareas pendientes.
Exigir equivalencia de resultados con el camino serie, fallback ante fallo o ausencia de workers, dos workers distintos con trabajo solapado en la prueba, prueba de pérdida y retorno del foco y compilación.
Mantener modo serie como control.

## 3. Reutilización por versión

Implementar camino local de carga directa en frío y construcción diferida de paquetes comprimidos reutilizables.
Vincular manifest a los bytes del mundo, revisión de formatos y representación de contenido.
Objetos inmutables por hash, deduplicación, escritura atómica, aislamiento de versiones y fallback directo para fallo, contenido nuevo o incompatible.
No empaquetar secretos, respuestas personales o errores.
Validar con fixtures dos versiones, repetición idéntica, corrupción, concurrencia y arranque sin paquete.
Dejar explícitos política de actualización, límites y paso futuro a CDN.

## 4. Integración y decisión

Ejecutar pruebas de regresión y comparar el mismo mundo pequeño y BananaEngine bajo condiciones iguales.
Separar caché de relay y paquete.
Registrar artefactos, hardware, modo, primer frame, listo, volumen, fallos, cola, trabajadores, frame p95 y evidencia de dibujo.
Verificar que el progreso no adelanta a la cola y que se preservan los objetos.
Criterio de promoción para BananaEngine con relay caliente, mediana de tres corridas por modo, reducción de al menos 20 % hasta listo contra control, sin nuevas pérdidas ni regresión superior al 10 % en p95 estable.
No confundir tiempos CPU con GPU.
Sin evidencia suficiente dejar la aceleración experimental seleccionable y documentar qué faltó.
Cerrar con instrucciones reproducibles y rollback.
