# RFC 0008 — HTML autocontenido (`--embed`) y EPUB 3

- Estado: Borrador · Fecha: 2026-12-16 · Fase(s): OUT-05, OUT-06

## Motivación

El HTML actual referencia la figura con `src` relativo: al enviarlo por correo
se rompe. Y `book` + HTML es casi un EPUB: falta el contenedor `mimetype`,
`META-INF/container.xml`, el OPF y el NCX/nav.

## Diseño

- `--embed`: las figuras van como `data:image/png;base64,…` (base64 propio, 40
  líneas); el documento queda en un solo archivo.
- `durero libro.dur --epub`: zip (deflate «stored» o propio zlib) con
  `OEBPS/content.opf`, `nav.xhtml`, un XHTML por sección, portada como imagen.
