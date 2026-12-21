# RFC 0012 — Plantillas personalizadas para PDF y HTML

- Estado: Borrador · Fecha: 2026-12-17 · Autor: mantenedor · Fase(s): PLA-24
- Versión objetivo: v0.2.0

## Motivación

Durero ofrece perfiles editoriales integrados y opciones limitadas de tema,
geometría y margen. Hoy no existe un contrato para que una persona defina una
identidad visual reutilizable que se aplique de forma coherente al PDF y al
HTML. La guía de diseño lo declara expresamente y el roadmap registra esta
necesidad como PLA-24.

La capacidad debe conservar el principio del proyecto: verificar el documento
antes de emitirlo y producir salidas semánticamente coherentes, sin ejecutar
código arbitrario del archivo de estilo.

## Alcance (y lo que queda fuera)

### Dentro

- Definir una plantilla declarativa, versionada y cargable desde un archivo
  externo al documento `.dur`.
- Aplicarla a las salidas PDF y HTML usando el mismo conjunto de tokens y reglas
  de precedencia.
- Permitir plantillas declarativas propias para PDF y HTML: geometría y
  márgenes; paleta; tipografía y escala; espaciado; títulos, encabezados y pies;
  párrafos, listas, tablas, figuras, captions y notas; además de composición con
  portadas, regiones, columnas y reglas de flujo entre páginas.
- Permitir fuentes TTF/OTF del usuario cuando pasen validación y puedan
  incrustarse en PDF y exponerse en HTML con una política de activos segura.
- Conservar las plantillas integradas como perfiles base y opción de respaldo.
- Rechazar campos desconocidos, duplicados, inválidos o fuera de rango con un
  diagnóstico localizado; no emitir archivos parciales si la plantilla falla.
- Documentar y probar el mismo caso personalizado tanto en PDF como en HTML.

### Fuera

- Código ejecutable, macros, plugins, JavaScript o plantillas HTML arbitrarias.
  Las estructuras de diseño se limitan a primitivas declarativas permitidas y
  validadas; el archivo no implementa lógica de programación.
- Cambios a la gramática `.dur` v1.1 o una sintaxis de estilos incrustada en sus
  fuentes. La carga se propone desde la CLI para no cambiar el lenguaje.
- Prometer igualdad de bytes o maquetación entre PDF y HTML; se comparte la
  intención visual y los tokens, no los motores de composición.
- EPUB en esta primera entrega; se puede añadir después usando el mismo contrato.

## Diseño propuesto

### Archivo y carga

- Usar un archivo aparte con extensión `.durt` (Durero Template), no `.dur`,
  para que no se confunda con una fuente del lenguaje.
- `.durt` v1 usa registros de una línea `clave = valor`, UTF-8, con comentarios
  `#` fuera de cadenas. No admite secciones implícitas, interpolación, referencias
  a variables, expresiones, escapes distintos de `\\` y `\"`, ni continuación
  de línea. Las claves son ASCII, sensibles a mayúsculas y pertenecen a un
  esquema cerrado; claves desconocidas o repetidas son errores.
- La primera asignación obligatoria es `durt_version = 1`. Valores admitidos:
  cadenas entre comillas dobles, booleanos `true|false`, números decimales
  finitos y listas de números entre corchetes. No se admiten `null`, objetos,
  anchors, tags, macros ni valores ejecutables.
- Ejemplo inicial del contrato (los campos de layout se afinan en las secciones
  siguientes):

  ```text
  durt_version = 1
  extends = "article"
  page.width_pt = 595.28
  page.height_pt = 841.89
  page.margin_pt = [48, 48, 52, 52]
  palette.ink = "#1A1A1A"
  palette.accent = "#2676C9"
  layout.body.columns = 2
  layout.body.gap_pt = 20
  layout.flow = "continuous"
  font.body = "fonts/Body.ttf"
  ```

- El orden de asignaciones no cambia la semántica, excepto que el encabezado
  `durt_version` debe aparecer primero. No se permiten claves repetidas ni
  valores separados por comas fuera de listas. El parser reporta nombre de
  archivo y número de línea; valida el documento completo antes de aplicar
  cualquier token o crear salidas.
- Cargarlo explícitamente con `durero documento.dur --template-file marca.durt`.
  La ruta se resuelve desde el directorio de trabajo; mensajes y errores
  identifican el archivo de plantilla. No se busca ni carga contenido implícito.
- El archivo puede extender un perfil base (`article`, `magazine`, `apa`,
  `ieee`, `book`, `slides`, `poster-a0`, `poster-a1`, `letter` o `memo`) o
  declarar un layout propio usando primitivas admitidas. Si no se indica archivo,
  las salidas y defaults actuales permanecen sin cambios.
- El modelo de layout declara maestros de página, regiones de portada/cabecera/
  cuerpo/pie, columnas y reglas de flujo para los elementos semánticos `.dur`.
  Los mismos conceptos deben mapearse a composición PDF y a estructura/CSS HTML;
  no se permite ejecutar lógica ni insertar marcado arbitrario.
- Roles de fuente (cuerpo, títulos, captions y monoespaciada) pueden apuntar a
  archivos `.ttf`/`.otf` relativos al `.durt`, sujetos al contrato de contornos
  siguiente. Se valida el contenido binario, no solo la extensión.

### Contornos de fuente admitidos

- El lector/subset actual de PDF requiere las tablas `head`, `hhea`, `hmtx`,
  `maxp`, `cmap`, `loca` y `glyf`; acepta sfnt `0x00010000` o `true`. Por tanto,
  el contrato inicial admite **TrueType outlines**. La extensión `.ttf` es la
  forma recomendada; un archivo con extensión `.otf` se acepta únicamente si su
  firma y tablas corresponden a ese mismo formato TrueType con `glyf/loca` y
  pasa las mismas validaciones. La extensión por sí sola no habilita el archivo.
- OpenType con firma `OTTO` y contornos CFF (`CFF `) o CFF2 no está soportado:
  no se convierte ni se interpreta como TrueType y se rechaza con diagnóstico
  que identifique formato/tabla no compatible. Tampoco se declaran soportadas
  fuentes variables, colecciones TTC/OTC, color, bitmap-only ni outlines
  variables hasta contar con lector, subsetter y fixtures específicos.
- Antes de incrustar un subset PDF se valida `OS/2.fsType`: se rechaza embedding
  restringido (`0x0002`), bitmap-only (`0x0200`) y no-subsetting (`0x0100`), ya que
  Durero produce subset TrueType. La falta de `OS/2` o una tabla truncada produce
  error, no una suposición permisiva. La persona usuaria debe tener derecho a
  redistribuir cada fuente; los bits de `fsType` no reemplazan la licencia.
- HTML solo referencia un activo local validado dentro del paquete de salida;
  no usa URL externa ni `data:` para fuentes. Se registra su ruta relativa y se
  copia junto al HTML; la licencia de la fuente debe acompañar el activo cuando
  lo exija. En PDF el subset permitido se incrusta en el documento.
- Cada archivo fuente queda sujeto al límite de 8 MiB, a verificación de límites
  de todas las tablas y a una lista de Unicode usada por el subset. Cualquier
  formato/capacidad no enumerada se rechaza claramente, nunca se degrada en
  silencio.

### Límites y resolución segura

- Límite `.durt`: 64 KiB en UTF-8, 512 líneas físicas, 1.024 bytes por línea,
  256 asignaciones únicas, 64 bytes por clave y 256 bytes por valor de texto.
  Se rechaza UTF-8 inválido, NUL, BOM no permitido, línea duplicada o cualquier
  límite excedido antes de construir el modelo.
- Límites numéricos iniciales: ancho/alto de página entre 72 y 14.400 pt;
  márgenes no negativos y suma menor que el tamaño de página; 1–8 columnas;
  separación de columnas entre 0 y 144 pt; hasta 32 regiones declaradas. Los
  números deben ser finitos; NaN, infinitos, desbordamiento y valores fuera de
  rango son error. El esquema puede reducir límites por campo, nunca ampliarlos
  por un valor aportado por el archivo.
- Hasta 16 activos declarados, 8 MiB por fuente y 32 MiB acumulados por
  plantilla. Solo se aceptan archivos regulares. La raíz de activos es el
  directorio canónico que contiene el `.durt`: se rechazan rutas absolutas,
  prefijos de unidad, URL/esquemas, segmentos `..` que salgan de la raíz y
  symlinks cuyo destino canónico quede fuera de ella. Los separadores se
  normalizan según la plataforma antes de comprobar contención.
- Ninguna clave puede insertar CSS, HTML, JavaScript, comandos de shell o una
  ruta de salida. Los valores de color, alineación, región, columna y flujo son
  tokens tipados/enumerados; los backends generan el CSS/estructura a partir del
  modelo validado. No hay red, evaluación, macro, plugin ni escritura de archivos
  indicada por la plantilla.
- La CLI lee y valida el `.durt` y todos sus activos antes de crear el directorio
  de salida. Un error de sintaxis, rango, formato, licencia o ruta termina con
  diagnóstico ligado al archivo/línea y no deja PDF/HTML parciales. La escritura
  de resultados usa staging y publicación final solo tras éxito.

### Precedencia y renderizado

Para cada propiedad, la precedencia es:

1. Perfil base elegido por `template …` en `.dur`; si no está declarado, el
   perfil integrado por defecto. Si `.durt` contiene `extends`, ese valor define
   el perfil base de la plantilla cargada y prevalece sobre el perfil del
   documento; si se omite, conserva el perfil del documento.
2. Tokens declarados por `.durt`, que solo reemplazan las propiedades que
   aparecen en el archivo. Los valores ausentes se heredan del perfil base.
3. Flags explícitos de CLI: `--page-size` reemplaza ancho/alto, `--margin`
   reemplaza los cuatro márgenes y `--theme` selecciona la paleta incorporada
   light/dark, sustituyendo los tokens de paleta personalizados. Un default
   implícito de CLI no borra una personalización; la implementación debe
   distinguir flag escrito de valor por defecto.

El contrato de paridad inicial es:

| Token `.durt` | PDF | HTML |
|---|---|---|
| `page.width_pt`, `page.height_pt`, `page.margin_pt` | MediaBox y caja de composición | regla `@page` en puntos |
| `palette.ink`, `palette.accent` y paleta declarada | colores de texto, filetes y acentos | propiedades CSS `color`, `background-color`, `border-color` |
| roles/tamaños/escala tipográfica | fuente y tamaño del compositor; widths y leading comprobables | `@font-face` local y propiedades tipográficas CSS |
| regiones/columnas/gap/flujo | regiones de maestro y compositor multipágina | contenedores semánticos, CSS de columnas y reglas de salto de página |

El modelo validado es la única entrada compartida a ambos renderizadores. Un
valor no puede tener semántica distinta según el backend. Si una propiedad no
puede representarse con el mismo sentido en PDF y HTML, se rechaza antes de
emitir ambos formatos; no se ignora ni se aplica un fallback silencioso. Las
excepciones futuras requieren declarar el nombre, alcance y efecto del fallback
en el esquema y en la documentación.

El contrato cubre composición declarativa y tokens de presentación, pero no
plantillas de marcado ni código. Las fuentes se resuelven únicamente dentro del
árbol permitido del archivo `.durt`, con límites de tamaño y formatos explícitos;
la implementación debe demostrar incrustación/subconjunto en PDF y disponibilidad
local en HTML antes de declarar cualquier formato soportado.

## Compatibilidad

- La sintaxis `.dur` v1.1 no cambia: el estilo es un archivo externo seleccionado
  por CLI, no una nueva keyword.
- La CLI suma una opción. Sin `--template-file`, el comportamiento previo debe
  conservarse, incluyendo bytes deterministas cuando corresponda.
- El formato `.durt` obtiene su propio número de esquema y política de
  compatibilidad; una versión futura de Durero debe validar explícitamente las
  versiones que entiende.
- La capacidad se propone para `v0.2.0`: `docs/VERSIONING.md` reserva los parches
  `0.1.x` para correcciones compatibles, no para una nueva superficie pública.
- La plantilla es entrada no confiable: el parser limita tamaño, profundidad,
  cantidades y rangos numéricos; no lee rutas fuera de las permitidas ni ejecuta
  contenido. La salida falla antes de escribir artefactos si la validación falla.

## Alternativas consideradas

- **CSS solo para HTML:** no satisface la salida PDF y permitiría divergencia
  entre formatos.
- **Opciones dentro de `.dur`:** sería cómodo por documento, pero amplía el
  lenguaje congelado y mezcla contenido con presentación.
- **Plantillas HTML/PDF arbitrarias o scripts:** ofrecen libertad máxima, pero
  duplican contratos, complican la seguridad y rompen la verificación uniforme.
- **Solo más flags CLI:** sirve para ajustes puntuales, no para definir y
  reutilizar una identidad visual amplia.
- **Depender de un formato de terceros sin evaluar:** simplifica el parser, pero
  puede introducir dependencias de runtime o romper el build offline sin crates.io;
  decidirlo requiere evidencia de MSRV, licencia, seguridad y build reproducible.

## Plan de pruebas

- **Parser/modelo:** fixtures válidos por esquema; `.durt` vacío/truncado, UTF-8
  inválido, BOM/NUL, sintaxis rota, clave desconocida/duplicada, versión futura,
  escape inválido, tipo incorrecto, NaN/infinito, valores fuera de rango y cada
  límite cuantitativo. Cada fallo indica archivo/línea/clave y no entra en panic.
- **Resolución de activos:** rutas relativas válidas, absolutas, traversal con
  `..`, prefijo de unidad, URL, symlink interno/externo, archivo ausente,
  directorio en lugar de archivo, exceso por archivo y exceso acumulado; pruebas
  con separadores POSIX y Windows.
- **Fuentes:** TTF TrueType válido; `.otf` con tablas `glyf/loca` válido en cuanto
  exista fixture real con licencia compatible; `OTTO`/CFF, CFF2, TTC/OTC,
  variable, tabla requerida truncada, `fsType` restringido/no-subsetting,
  cmap inválido y fuente >8 MiB deben rechazarse. PDF valida subset y ToUnicode;
  HTML verifica que `@font-face` apunte a un activo local copiado y sin red.
- **Compatibilidad:** los fixtures existentes sin `.durt` conservan hash/salida
  determinista; matriz explícita de herencia base → `.durt` → flags escritos, y
  comprobación de que los defaults implícitos no borran tokens.
- **PDF/HTML:** el mismo fixture genera portada, regiones, columnas y flujo de
  varias páginas; verificar MediaBox, regiones, saltos, DOM semántico y CSS
  generado. Un token compartido debe tener una aserción por backend.
- **Atomicidad:** plantilla o activo inválido no crea directorio/artefactos; un
  error de emisión no expone archivos parciales y conserva los destinos previos.
- **Determinismo:** dos compilaciones con mismo `.dur`, `.durt` y activos dan
  idénticos bytes en el mismo target, incluidos archivos copiados y orden de
  activos.
- **Integración:** `check-all`, cobertura ≥80 %, formato, Clippy, docs, qpdf/
  MuPDF, build offline, MSRV y stable en CI; builds/smoke tests nativos Linux
  x86_64, Windows x86_64, macOS Intel y Apple Silicon.

## Criterios de aceptación

- Un ejemplo documentado crea un layout propio, lo aplica a un mismo `.dur` y
  produce ambas salidas con portada, regiones/columnas y flujo de varias páginas.
- PDF y HTML reflejan la misma intención de composición y estilo para todas las
  propiedades declaradas como compartidas.
- Una fuente TTF y una fuente `.otf` con contornos TrueType (`glyf/loca`) se
  validan y usan en ambos formatos; una OTF CFF/CFF2 se rechaza con diagnóstico
  específico. Los fixtures reales deben tener licencia compatible.
- Sin archivo personalizado, las plantillas integradas conservan su
  comportamiento; un archivo inválido no produce salida parcial.
- Se documentan sintaxis, límites, precedencia, errores, instalación de activos
  (si se aceptan fuentes externas) y migración.
- CI valida fixtures de plantilla en Linux, Windows y macOS y mantiene build
  offline reproducible según la política del proyecto.

## Decisiones propuestas por Sprint 10 (pendientes de aprobación)

1. `.durt` v1 es el formato declarativo de registros `clave = valor`; el parser
   se implementa sin dependencias de terceros para conservar MSRV y build offline.
2. El layout usa rectángulos `[x, y, ancho, alto]` en puntos con claves
   `region.<id>.rect_pt` y un rol enumerado `region.<id>.role`. Identificadores
   cumplen `[a-z][a-z0-9_-]{0,31}`; las regiones deben quedar dentro de la página
   y no solaparse. `cover` se usa solo en la primera página; `header` y `footer`
   se repiten en páginas de contenido; `body` fluye en orden de lectura y puede
   tener 1–8 columnas. El flujo parte bloques semánticos en orden, de arriba
   abajo y de izquierda a derecha; una sección puede solicitar salto de página,
   pero no se permiten coordenadas por bloque ni código de layout.
3. Se admiten archivos con contornos TrueType `glyf/loca`, tanto TTF como OTF
   solo cuando el contenido real usa ese contorno. OTF CFF/CFF2, colecciones y
   fuentes variables se rechazan en la primera versión del formato.
4. HTML copia las fuentes permitidas a un subdirectorio local determinista y las
   referencia mediante CSS generado; nunca hace fetch a red. PDF incrusta subset
   solo si el permiso de embedding y subsetting es compatible.
5. Los archivos de plantilla y activos son entradas no confiables; los límites
   de tamaño, claves, rutas, fuentes y salida atómica descritos en esta RFC son
   requisitos, no optimizaciones opcionales.

Estas decisiones siguen siendo propuestas mientras RFC-0012 esté en borrador.
La revisión del usuario debe aprobar o corregirlas antes de que Sprint 11
implemente el parser; la implementación no debe interpretarse como aprobación
implícita del contrato.
