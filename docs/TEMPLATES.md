# Manual de plantillas

Una plantilla define el perfil visual y de composición, no el significado del
contenido. Puedes elegir un perfil integrado con `template` en `.dur` o cargar
tokens y roles de fuentes desde un `.durt` externo; si omites ambos, se usa
`article`.

```dur
title Informe de ejemplo
author Ana Pérez
date 2026-12-17
template magazine

section Resumen

El contenido y los contratos se verifican igual con cualquier plantilla.
```

Genera los dos formatos habituales y elige opciones de presentación desde la
CLI:

```sh
durero informe.dur --out salida --theme light --page-size A4 --margin 54
```

`--theme` acepta `light` o `dark`; `--page-size` acepta `A4`, `A5` o `B5`;
`--margin` recibe puntos entre 1 y 200. `--check` valida sin emitir archivos.
Los perfiles panorámico (slides) y póster usan geometrías propias; verifica la
salida final al imprimir, exportar o cambiar opciones de página.

## Tokens y fuentes locales

Para cambiar geometría, paleta o roles tipográficos sin editar `.dur`, usa un
`.durt` v1 y cárgalo explícitamente:

```sh
durero informe.dur --template-file marca.durt --out salida
```

Las claves `font.body`, `font.heading`, `font.caption` y `font.mono` admiten
fuentes TrueType locales preflightadas. Cada rol puede añadir
`font.<rol>.fallbacks = "fonts/CJK.ttf; fonts/Symbols.ttf"`; la primera cara
que cubra cada carácter gana, con orden estable. PDF incrusta subsets Unicode
por cara y HTML publica los archivos locales en la pila CSS del mismo rol.
`--ttf` explícito tiene prioridad en PDF. Consulta [`DURT-CLI.md`](DURT-CLI.md)
para límites, permisos de embedding y seguridad; `.durt` no ejecuta CSS ni código.

## Catálogo

### article

Perfil general de una columna para informes, ensayos y documentos breves.
Úsalo como punto de partida cuando no necesites reglas editoriales especializadas.
Es también la plantilla predeterminada.

### magazine

Revista de dos columnas con portada editorial, títulos destacados y estilo de
revista. Útil para informes narrativos y boletines. Las figuras conservan su
rótulo y metadatos; revisa su posición en documentos con muchas imágenes.

### revista (alias)

Nombre en español de `magazine`; produce el mismo perfil. Para documentos nuevos
se recomienda usar el nombre canónico `magazine`.

### apa

Perfil APA: serif, doble espacio y referencias ordenadas alfabéticamente según
las claves bibliográficas. Úsalo en trabajos académicos que deban seguir un
formato cercano a APA; el documento no sustituye una revisión editorial de la
edición normativa requerida por tu institución.

### ieee

Perfil IEEE: serif, dos columnas y citas/referencias numeradas por aparición.
Adecuado para artículos técnicos. Revisa tablas y figuras en la versión final,
especialmente si una figura ocupa mucho espacio.

### book

Perfil de libro de una columna, serif y márgenes generosos. Adecuado para
capítulos largos; organiza el contenido con `section` y `subsection`.

### libro (alias)

Nombre en español de `book`; ambos nombres seleccionan el mismo perfil. Se
recomienda `book` para mantener consistencia con el catálogo de CLI.

### slides

Presentación panorámica 16:9: los encabezados de primer nivel dividen las
diapositivas, una sección por página. Mantén cada sección concisa y valida
que el PDF tenga el número de páginas esperado antes de presentar.

### poster

Alias de `poster-a0`: póster científico en geometría A0. Usa bloques breves,
figuras legibles y tablas reducidas; imprime una prueba para comprobar escala.

### poster-a0

Póster científico A0 (841 × 1189 mm). Es el perfil por defecto para `poster`.
Comprueba orientación y escala en el controlador de impresión.

### poster-a1

Póster científico A1 (594 × 841 mm), con la misma intención editorial que A0 en
un lienzo menor. Reduce el contenido antes que el tamaño de letra si queda
saturado.

### letter

Carta formal de una página o pocas páginas. Incluye título y autor/remitente
según convenga; usa párrafos concisos y comprueba el destinatario en la salida.

### memo

Memorando interno para comunicaciones breves. Mantén asunto y secciones claros;
usa `article` si necesitas un informe general de varias secciones.

## Tabla rápida

| Plantilla | Uso principal | Rasgo distintivo |
|---|---|---|
| `article` | informe general | una columna, predeterminada |
| `magazine` / `revista` | revista o boletín | dos columnas y portada |
| `apa` | trabajo académico | doble espacio y referencias APA |
| `ieee` | artículo técnico | dos columnas y referencias numeradas |
| `book` / `libro` | capítulo | serif y margen generoso |
| `slides` | presentación | 16:9; una sección principal por página |
| `poster` / `poster-a0` | póster grande | A0 |
| `poster-a1` | póster compacto | A1 |
| `letter` | correspondencia | carta formal |
| `memo` | comunicación interna | memorando |

### Recomendaciones comunes

- Cambia solo la plantilla antes de cambiar el contenido: la verificación de
  cálculos y contratos no cambia con el tema visual.
- Compara HTML y PDF; el HTML es útil para revisar estructura y el PDF para
  comprobar paginación y tipografía.
- Usa `durero --help` para ver las opciones disponibles en tu versión y
  `durero pdfinfo archivo.pdf` para inspeccionar páginas y fuentes.
- La plantilla no garantiza conformidad con normas externas de publicación;
  realiza la revisión editorial e impresión de prueba necesaria.
