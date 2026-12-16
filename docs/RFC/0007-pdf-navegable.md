# RFC 0007 — PDF navegable: bookmarks, enlaces internos, `/Info`, XMP

- Estado: Borrador · Fecha: 2026-12-16 · Fase(s): PDF-05…08, PDF-14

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
