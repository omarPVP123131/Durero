# RFC 0006 — Plantilla `slides` 16:9

- Estado: Borrador (para v1.1) · Fecha: 2026-12-16 · Fase(s): PLA-07

## Motivación

La familia editorial cubre `article`, `magazine`, `apa`, `ieee`, `book`. Falta
presentación: una plantilla de diapositivas 960×540 pt (16:9) donde cada
`section` de nivel 1 es una diapositiva: título a 28 pt, cuerpo 16 pt, hasta 6
líneas; una figura ocupa la diapositiva si el `width` es ≥ 0,8.

## Diseño

- `Template::Slides`; `params()` con geometría 960×540, sin folio de página
  sino «n / total» discreto abajo a la derecha; acento de la paleta.
- Sin corte entre columnas: una página = una sección; `subsection` va como
  subtítulo. Las listas se ajustan a 16 pt.
- HTML: `body.template-slides` con CSS de secciones como diapositivas.

## Compatibilidad

Añadir una plantilla a la lista cerrada de §1/§12 es cambio de lenguaje: v1.1.
