# RFC — proceso de cambio de Durero

La línea vigente del lenguaje `.dur` es **v1.1**, compatible con la base v1.0
(`docs/SPEC.md` §13). La gramática normativa y los contratos existentes quedan
congelados salvo extensiones compatibles aprobadas por RFC. Todo cambio observable
que toque lenguaje, plantillas, diagnósticos o contrato de salida pasa primero
por una RFC (Request for Comments) en esta carpeta. Un cambio incompatible exige
una nueva línea normativa y migración; no se introduce bajo v1.1. Las mejoras
internas que no cambian nada observable (rendimiento, refactor, pruebas) no
necesitan RFC: van en su fase del `docs/ROADMAP.md`.

## Ciclo de vida

| estado | significado |
|---|---|
| **Borrador** | idea escrita; se discute y se puede cambiar sin aviso |
| **En revisión** | alcance y diseño cerrados; se busca objeción |
| **Aceptada** | aprobada para la próxima versión; aún sin código |
| **En implementación** | hay rama/trabajo en curso contra esta RFC |
| **Implementada** | código, pruebas y documentación en el árbol |
| **Rechazada** | se documenta por qué no; queda el registro |

Número `NNNN` correlativo, nunca se reutiliza. Un estado solo avanza; una RFC
implementada no se edita: si hay que cambiarla, se abre otra que la supera.

## Plantilla

```markdown
# RFC NNNN — Título

- Estado: Borrador · Fecha: AAAA-MM-DD · Autor: … · Fase(s): ÁREA-nn, …
- Versión objetivo: v0.x.y

## Motivación
## Alcance (y lo que queda fuera)
## Diseño
## Compatibilidad con la línea v1.1
## Alternativas consideradas
## Plan de pruebas
## Criterios de aceptación
```

## Índice

| # | RFC | Estado | Implementada en |
|---|---|---|---|
| [0001](0001-png-nativo.md) | PNG nativo con `/FlateDecode` (sin ImageMagick) | Implementada | v0.0.2 |
| [0002](0002-guionado.md) | Guionado del español en columnas estrechas | Implementada | v0.0.2 |
| [0003](0003-kerning-anchos.md) | Kerning de pares AFM y anchos exactos | Implementada | v0.0.2 |
| [0004](0004-citas.md) | Citas y bibliografía (`[@clave]` + `references`) | Implementada | v0.0.4 |
| [0005](0005-notas-html.md) | Retorno de notas al pie en HTML | Implementada | v0.0.2 |
| [0006](0006-slides.md) | Plantilla `slides` 16:9 | Borrador | — |
| [0007](0007-pdf-navegable.md) | PDF navegable: bookmarks, enlaces internos, `/Info`, XMP | Implementada (sin XMP) | v0.0.4 |
| [0008](0008-html-autocontenido.md) | HTML autocontenido y EPUB 3 | Implementada (`--embed` y `--epub`) | v0.0.5 |
| [0009](0009-teoremas.md) | Marcadores tipográficos de teorema, lema y definición | Implementada | v0.0.7 |
| [0010](0010-caption-tablas.md) | Caption y fuente en tablas | Implementada | v0.0.7 |
| [0011](0011-tablas-paginacion-decimales.md) | Cabecera paginada y alineación decimal | Implementada | v0.0.7 |
| [0012](0012-plantillas-personalizadas-pdf-html.md) | Plantillas personalizadas para PDF y HTML | Implementada | v0.2.0 |
| [0013](0013-bloques-semanticos.md) | Bloques semánticos `quote`, `note` y `code` | Implementada | v0.3.0 |
| [0014](0014-sistema-de-diseno-durt.md) | `.durt` v2: sistema de diseño declarativo | Aceptada | FASE-135; implementar en FASE-138 |
| [0015](0015-texto-unicode-pdf-base.md) | Texto Unicode y fuentes PDF base | Aceptada | FASE-136; motor en FASE-137 |
