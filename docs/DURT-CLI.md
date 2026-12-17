# Plantillas `.durt` desde la CLI

`--template-file` carga y valida archivos `.durt` v1 y el subconjunto
implementado de v2. La geometría, márgenes, paleta y roles tipográficos se
proyectan a PDF y HTML. Las fuentes locales se prevalidan antes de componer: PDF
las incrusta como subconjuntos TrueType con `ToUnicode`; HTML copia los bytes
validados junto al archivo y genera `@font-face` con URL relativa local.

## Estado de `.durt` v2

La implementación v2 tiene soporte compartido probado para tokens,
herencia/cascada, selectores semánticos, estilos tipográficos y de caja,
adornos vectoriales `line`, `rect` y `circle`, placements de portada y casos de
body descritos abajo. No es todavía una implementación completa de RFC-0014.

FASE-140 queda cerrada en su criterio aprobado: se admiten `column=N` en
retículas de varias columnas y spans parciales contiguos; PDF ajusta el ancho al
tramo y conserva el flujo debajo del bloque, mientras HTML emite los mismos
`data-durt-column`/`data-durt-column-span` y CSS tipado para el ancho y offset.
Las colocaciones body que declaran `order` se emiten después del flujo body no
ordenado, en orden ascendente estable (el índice de fuente desempata); la
portada conserva su carril y orden previo. Los rangos que exceden la retícula
fallan antes de emitir archivos, y el flujo PDF del span prueba el salto de
página sin solapamiento. La salida HTML se valida por su contrato estructural;
la revisión visual real de navegador queda para FASE-141.

Siguen pendientes el flujo PDF de otros roles de región, la paridad visual
validada en navegador, la matriz completa de overflow/colisiones y legibilidad,
accesibilidad y adornos de imagen local, asignados a FASE-141–143 según el plan.
Las propiedades o placements sin soporte se rechazan explícitamente cuando
corresponde; no se debe inferir soporte por la mera aceptación de una clave en
un esquema. Consulte la [RFC-0014](RFC/0014-sistema-de-diseno-durt.md) y el plan
de fases para el alcance detallado.

## Uso

```sh
durero informe.dur --template-file marca.durt --out salida
# Comprueba documento, plantilla y activos sin emitir archivos ni crear el destino
durero check informe.dur --template-file marca.durt --out salida
```

`--template-file` es opcional. Sin la opción se conserva el comportamiento de
las plantillas integradas. No cambia la fuente `.dur`, no activa una carga
implícita y no se combina con `--epub`.

## Perfil, tokens y flags

La precedencia de composición es: perfil integrado, tokens presentes en `.durt`
y, finalmente, flags de CLI escritos explícitamente. Si `.durt` declara
`extends`, ese perfil prevalece sobre la directiva `template` del `.dur`; si no
la declara, se conserva el perfil del documento. Los campos omitidos conservan
el comportamiento del perfil y renderizador correspondiente.

Tokens compartidos actualmente aplicados en PDF y HTML:

| Token | Efecto |
|---|---|
| `page.width_pt`, `page.height_pt` | Ancho y alto en puntos; un campo omitido conserva el valor del perfil base. |
| `page.margin_pt` | Lista de cuatro puntos en orden superior, derecho, inferior, izquierdo. |
| `palette.ink` | Color principal de texto. |
| `palette.accent` | Títulos, enlaces y acentos de figuras. |
| `palette.background` | Fondo de página. |
| `palette.soft` | Texto secundario, como autoría y pies de figura. |
| `palette.rule` | Filetes y bordes. |
| `layout.body.columns` | Número de columnas del cuerpo (1–8); si una región body declara sus columnas, ese valor la refina. |
| `layout.body.gap_pt` | Separación entre columnas del cuerpo, en puntos (0–144). |
| `layout.flow` | `continuous` mantiene el flujo; `section-break` fuerza saltos antes de las secciones siguientes (no antes de la primera). |
| `region.<id>.rect_pt` + `.role` | Rectángulo `[x, y, ancho, alto]` en puntos, con origen superior izquierdo; roles `cover`, `header`, `body`, `footer`. Las regiones deben estar completas, dentro de página y sin solaparse. |
| `region.<id>.columns` / `.gap_pt` | Overrides de columnas/separación permitidos solo en la región `body`. |

Las regiones se renderizan con páginas maestras nombradas en HTML y geometría
PDF compartida. `cover` separa una portada; `header` reserva la cabecera con el
título y folio; `footer` coloca el folio. La región `body` limita la caja de
composición y puede afinar sus columnas. Si la geometría de una región no cabe
en el tamaño efectivo del perfil más flags, la compilación falla antes de emitir
salidas.

Ejemplo de tokens de estilo:

```text
durt_version = 1
extends = "article"
page.width_pt = 500
page.height_pt = 700
page.margin_pt = [25, 30, 35, 40]
palette.ink = "#123456"
palette.accent = "#abcdef"
palette.background = "#fafbfc"
palette.soft = "#667788"
palette.rule = "#99aabb"
```

`--page-size A4|A5|B5` sustituye ancho y alto del `.durt`; `--margin <pt>`
sustituye los cuatro márgenes. Si se escribe `--theme light|dark`, la paleta
integrada del tema sustituye los colores del `.durt`. Un valor por defecto
implícito de la CLI no elimina tokens. El CSS solo se genera desde valores
validados y tipados: `.durt` no admite reglas CSS, HTML ni código arbitrario.

## Roles tipográficos locales

Las cuatro claves aceptan rutas relativas `.ttf` o `.otf`; el contenido real
debe ser una fuente sfnt TrueType compatible con contornos `glyf/loca`.

| Clave | Uso |
|---|---|
| `font.body` | Texto de cuerpo. |
| `font.heading` | Títulos, encabezados y encabezados de referencias. |
| `font.caption` | Captions de figuras y tablas. |
| `font.mono` | Fragmentos de código (`...`) en línea. |

Ejemplo completo:

```text
durt_version = 1
extends = "article"
font.body = "fonts/Body.ttf"
font.body.fallbacks = "fonts/CJK.ttf; fonts/Symbols.ttf"
font.heading = "fonts/Heading.ttf"
font.caption = "fonts/Caption.otf"
font.mono = "fonts/Mono.ttf"
```

Cada rol admite opcionalmente `font.<rol>.fallbacks`, una cadena de hasta ocho
rutas `.ttf`/`.otf` separadas por punto y coma, en el orden de preferencia. La
fuente primaria del rol es obligatoria cuando se declaran fallbacks. Para cada
carácter se elige la primera fuente con glifo; no se normaliza texto ni se hace
shaping complejo. PDF crea recursos Type 0 y mapas `ToUnicode` por cada cara
usada y conserva `ActualText`; si ninguna cara cubre un carácter, falla con
`D0903` en vez de sustituirlo. Marcas que exigen posicionamiento avanzado
siguen fallando con `D0902`.

Las rutas se resuelven desde el directorio del `.durt`, no desde el `.dur` ni
el directorio de salida. PDF crea un subset independiente por cada rol activo,
con su propio `ToUnicode`. La opción explícita `--ttf <fuente.ttf>` conserva
prioridad en PDF y usa esa fuente para todo el texto; los activos declarados en
`.durt` se siguen validando y HTML conserva sus roles locales.

HTML publica los bytes originales validados en `fonts/` como
`durero-font-body.ttf`, `durero-font-heading.ttf`, `durero-font-caption.ttf` y
`durero-font-mono.ttf` según los roles presentes; las caras de fallback se
publican como `durero-font-<rol>-fallback-<n>.ttf` y se añaden a la pila CSS en
el mismo orden. El CSS solo referencia esas rutas locales relativas; no emite
URL de red ni fuentes `data:`. Los nombres se derivan del rol y no exponen la
ruta fuente original.

## Preflight, seguridad y errores

La ruta del `.durt` se resuelve desde el directorio de trabajo actual. Las rutas
de `font.*` se resuelven desde el directorio canónico que contiene el `.durt`;
los separadores `/` y `\\` se normalizan. Los activos deben quedar dentro de esa
raíz y se rechazan symlinks que resuelven fuera.

La CLI lee el `.durt` con un máximo de 64 KiB, exige UTF-8 y aplica el esquema,
los rangos y diagnósticos localizados de `durero-template`. Antes de
parsear/sintetizar/verificar el `.dur` o crear el destino, resuelve los activos
locales declarados. Solo admite rutas relativas locales, archivos regulares,
hasta 8 MiB por activo y hasta 32 MiB acumulados. Activos repetidos se leen una
sola vez. No sigue referencias a URLs ni permite traversal fuera de la raíz.

El preflight analiza la firma y los límites de tablas SFNT, `cmap`, `name`,
`loca/glyf`, métricas y `OS/2.fsType`. Se aceptan firmas `0x00010000` o `true`
con contornos TrueType. Se rechazan OpenType CFF/CFF2, colecciones TTC/OTC,
fuentes variables, color, bitmap-only, tablas corruptas y permisos de embedding
restringido, no-subsetting o bitmap-only. La licencia/derecho de redistribución
sigue siendo responsabilidad de quien aporta la fuente; los bits `fsType` no
sustituyen esa revisión.

Un `.durt`, activo o `--ttf` explícito inválido devuelve error y no publica HTML,
PDF ni fuentes. `--check` ejecuta el mismo preflight completo sin emitir
artefactos. HTML, PDF y fuentes locales se preparan juntos en staging antes de
publicarse; se rechazan nombres inválidos o repetidos y, ante un error de
publicación parcial, se restaura el conjunto previo.

Ver también el [contrato RFC-0012](RFC/0012-plantillas-personalizadas-pdf-html.md),
el [manual de plantillas](TEMPLATES.md) y la [guía de diseño](TEMPLATE-DESIGN.md).
