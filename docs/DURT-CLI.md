# Plantillas `.durt` desde la CLI

`--template-file` carga y valida un archivo `.durt` v1. La geometría, los
márgenes y la paleta tipados se aplican a las salidas PDF y HTML. Las fuentes
locales declaradas se prevalidan, pero todavía no se consumen por los
renderizadores; su validación binaria/subconjunto PDF y disponibilidad como
activos HTML corresponden a Sprint 15.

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
la declara, se conserva el perfil del documento. Los campos omitidos heredan
las métricas y la paleta de ese perfil.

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

Ejemplo:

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

## Preflight, seguridad y errores

La ruta del `.durt` se resuelve desde el directorio de trabajo actual. Las rutas
de `font.*` se resuelven desde el directorio canónico que contiene el `.durt`;
los separadores `/` y `\\` se normalizan. Los activos deben quedar dentro de esa
raíz y se rechazan symlinks que resuelven fuera.

La CLI lee el `.durt` con un máximo de 64 KiB, exige UTF-8 y aplica el esquema,
los rangos y diagnósticos localizados de `durero-template`. Antes de
parsear/sintetizar/verificar el `.dur` o crear el destino, resuelve los activos
locales declarados. Solo admite rutas relativas locales `.ttf`/`.otf`, archivos
regulares, hasta 8 MiB por activo y hasta 32 MiB acumulados. Activos repetidos
se leen una sola vez. No sigue referencias a URLs ni permite traversal fuera de
la raíz.

Un `.durt` o activo inválido devuelve error y conserva los artefactos previos;
no deja HTML/PDF nuevos ni crea el directorio de salida. `--check` ejecuta el
mismo preflight completo y no crea el destino. Los destinos HTML y PDF se
preparan en staging antes de publicarse; ante errores de preparación se restaura
el contenido anterior.

**Límite deliberado:** el preflight no inspecciona firmas/tablas de fuentes,
`OS/2.fsType`, licencia, symlinks internos tras la carga ni permiso de
embedding. Solo verifica ruta local, tipo de archivo y límites de lectura; no
garantiza que una fuente sea válida o utilizable.
