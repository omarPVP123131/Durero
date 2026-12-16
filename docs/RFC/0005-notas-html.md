# RFC 0005 — Retorno de notas al pie en HTML

- Estado: Implementada · Fecha: 2026-12-16 · Fase(s): OUT-04
- Versión objetivo: v0.0.2

## Motivación

En HTML la nota al pie vive en `<section class="footnotes">` al final, con
`<li id="fn-N">`, y la llamada en el texto es
`<sup class="fnref"><a href="#fn-N" id="fnref-N">[N]</a></sup>`. Falta el camino
de vuelta: el lector salta a la nota y no puede volver sin usar «atrás».

## Diseño

En cada `<li id="fn-N">` se añade al final
`<a class="fnback" href="#fnref-N" aria-label="Volver a la llamada">↩</a>`.
CSS: `.fnback { margin-left: .4em; text-decoration: none; color: #555; }`.

Fuera: notas repetidas (una nota con dos llamadas no existe en `.dur` v1.0),
numeración romana y tooltips.

## Compatibilidad

Solo HTML; el PDF no cambia (allí la nota está en su página). Un test de
integración comprueba `href="#fnref-1"`.
