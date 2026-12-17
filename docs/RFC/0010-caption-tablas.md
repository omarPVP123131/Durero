# RFC 0010 — Caption y fuente en tablas

- Estado: Implementada · Fecha: 2026-12-15 · Autor: omarPVP123131 · Fase(s): TAB-05
- Versión objetivo: v0.0.7

## Motivación

Las tablas requieren rótulos y atribución de fuente comparables a los de figuras,
con contador propio para que sus referencias visuales no dependan de figuras.

## Alcance (y lo que queda fuera)

Dentro: claves `caption Texto` y `source Texto` dentro de `table … end`, previas
a la fila de encabezado. Cada tabla obtiene número ordinal propio; HTML/EPUB
emiten `<caption>` semántico y fuente debajo; PDF compone los mismos elementos.

Fuera: etiquetas/ref a tablas, estilos APA/IEEE particulares, nota con símbolos,
paginación/repetición de encabezados (TAB-07 se mantiene independiente).

## Diseño

- Las líneas `caption`/`source` son metadatos del bloque; se parsean con el parser
  inline existente (interpolaciones, citas y referencias incluidas).
- El contador de tabla es independiente y monotónico; el rótulo visible es
  `Tabla N.`. Las figuras siguen con `Figura N.` sin cambios.
- `source` se muestra como `Fuente: …` bajo la tabla.
- No se añaden keywords ni se modifica la lista congelada de 14 palabras clave.

## Compatibilidad con la v1.0 congelada

Se amplía la gramática interna de `table` existente sin palabras clave nuevas;
los documentos previos mantienen el mismo render. RFC-0010 forma parte de v1.1.

## Alternativas consideradas

- Reutilizar `figure`: rechazado, cambia semántica y hace confluir los contadores.
- Rótulo impreso dentro de la primera fila: rechazado, no accesible y rompe tablas.

## Plan de pruebas

- Unit parser: caption/source presentes y `Tabla 1.` independiente de la figura 1.
- Integración: HTML `<caption>` + fuente + PDF/EPUB emitidos; verificar salida sin
  metadatos sigue siendo compatible.

## Criterios de aceptación

- `caption` produce `Tabla N.`; `source` se imprime como pie debajo.
- Contador de tablas independiente del de figuras, semántica en HTML/EPUB, PDF
  emitido; unit e integración verdes.
