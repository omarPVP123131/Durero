# RFC 0009 — Bloques tipográficos de teorema, lema y definición

- Estado: Implementada · Fecha: 2026-12-15 · Autor: omarPVP123131 · Fase(s): MAT-13
- Versión objetivo: v0.0.7

## Motivación

Los documentos matemáticos necesitan bloques con identidad, numeración y
referencias para teoremas, lemas y definiciones; las etiquetas de sección y
ecuación existentes no expresan ese papel editorial.

## Alcance (y lo que queda fuera)

Añadir marcas de párrafo `[theorem]`, `[lemma]` y `[definition]`, autonumeradas
por tipo dentro de cada sección de nivel 1 y etiquetables con la línea `label`
inmediatamente posterior. PDF, HTML y EPUB muestran el rótulo español y el
mismo número. No se añade ninguna palabra clave reservada; la sintaxis v1.0 se
mantiene congelada.

Fuera: demostración formal, numeración compartida entre tipos, estilos alternos
y theorem environments anidados.

## Diseño

- El marcador solo se reconoce al principio de un párrafo; el texto restante es
  el cuerpo. Los rótulos visibles son `Teorema`, `Lema` y `Definición`.
- Cada tipo mantiene su contador y se reinicia al comenzar `section` (nivel 1).
  Ej.: segundo teorema de la sección 3 → `Teorema 3.2.`; cada etiqueta resuelve
  a ese rótulo completo.
- Una línea `label` puede seguir únicamente a un párrafo marcado; etiqueta
  duplicada o ausente sigue el diagnóstico de referencias ya existente.
- Los renderizadores producen HTML semántico de párrafo y texto negrita; PDF usa
  el mismo prefijo tipográfico que el cuerpo. EPUB conserva id y rótulo.

## Compatibilidad con la v1.0 congelada

No se añaden keywords: son marcadores inline iniciales. Los documentos existentes
no cambian. La característica se publica bajo v1.1 / Durero v0.0.7.

## Alternativas consideradas

- Nuevas palabras clave `theorem … end`: rechazadas porque amplían la gramática
  reservada y obligarían a cambiar su tabla congelada.
- Usar figuras: rechazado, mezcla semánticas y numeradores distintos.

## Plan de pruebas

- Unit: counters separados, reset por sección y mapa de etiquetas.
- Integración: los tres rótulos, refs y reinicio de sección aparecen iguales en
  HTML; el PDF se emite; repetir etiqueta/falta de destino mantiene D0900.

## Criterios de aceptación

- `[theorem]`, `[lemma]`, `[definition]` generan `1.1` independientes en sección
  1 y el contador de cada tipo reinicia en la siguiente sección.
- `label` y `{ref:…}` conservan el mismo rótulo en HTML/PDF/EPUB.
- `cargo test -p durero-doc teoremas_lemmas_definiciones_se_numeran_por_seccion`
  y la integración `teoremas_y_definiciones_numerados` pasan.
