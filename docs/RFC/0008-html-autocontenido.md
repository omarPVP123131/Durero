# RFC 0008 — HTML autocontenido (`--embed`) y EPUB 3

- Estado: **Parcialmente implementada** (`--embed`, OUT-05) en v0.0.4 · Fecha: 2026-12-16

## Motivación

El HTML actual referencia la figura con `src` relativo: al enviarlo por correo
se rompe. Y `book` + HTML es casi un EPUB: falta el contenedor `mimetype`,
`META-INF/container.xml`, el OPF y el NCX/nav.

## Diseño

- `--embed`: las figuras van como `data:image/png;base64,…` (base64 propio, 40
  líneas); el documento queda en un solo archivo.
- `durero libro.dur --epub`: zip (deflate «stored» o propio zlib) con
  `OEBPS/content.opf`, `nav.xhtml`, un XHTML por sección, portada como imagen.

## Implementación (v0.0.4)

`--embed` (OUT-05): `durero-cli` sustituye `src` de cada figura por
`data:image/<mime>;base64,…` (base64 propio sin dependencias; la ruta se resuelve relativa al
`.dur`). Prueba: `embed_convierte_figuras_en_data_uri`. Pendiente: `--epub` (OUT-06).
