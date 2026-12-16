# RFC 0007 — PDF navegable: bookmarks, enlaces internos, `/Info`, XMP

- Estado: **Implementada** en v0.0.4 (PDF-05, PDF-06, PDF-07, PDF-14) · Fecha: 2026-12-16

## Motivación

El PDF de v0.0.1 es de imprenta: plano. Quien lo lee en pantalla no tiene
árbol de secciones, ni puede pulsar un `{ref}` o un `[texto](url)`, ni ve
título/autor en el gestor de documentos (`/Info` va sin campos).

## Diseño

- `/Outlines` con una entrada por encabezado `/Dest [page /Fit]` (las páginas
  ya se conocen tras paginar).
- `/Annots` `/Subtype /Link` con `/Rect` y `/Dest [page /XYZ x y]` para `{ref}`
  y `/URI` para enlaces externos; el `Annots` es un objeto por página.
- `/Info << /Title … /Author … /CreationDate … /Producer (Durero …) >>` y
  `/Metadata` XMP (determinista: sin fecha de sistema si el `.dur` trae `date`).
- Dos pasadas: la paginación ya da la página de cada `label`.

## Compatibilidad

Solo PDF; no cambia `.dur`. Determinismo: fechas tomadas del documento.

## Implementación (v0.0.4)

`durero-pdf::emit` escribe en dos pasadas: la paginación devuelve `AnchorPos{page,col,y}`
por ancla (label, `sec-<n>`, ecuación, figura, `ref-clave`); luego se emiten
anotaciones `/Subtype /Link` con `/A <</S /URI /URI (…)>>` o `/Dest [N 0 R /XYZ 0 top null]`,
`/Outlines` (raíz + un nudo por entrada del índice, `/Parent /Next /Prev /First /Last /Count`,
`/Dest [N 0 R /XYZ col min(y+10,H) null]`), objeto `/Info` (`/Producer (Durero X (Ábada rc.1))`,
`/Title`, `/Author`, `/CreationDate D:AAAAMMDD000000Z` de `doc.meta.date`) y catálogo con
`/Outlines` y `/PageMode /UseOutlines`. Pendiente del RFC: `/Metadata` XMP y `/Subject`/`/Keywords`.
