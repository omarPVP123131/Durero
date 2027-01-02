# RFC 0014 — `.durt` v2: sistema de diseño declarativo

- Estado: Aceptada · Fecha: 2026-12-17 · Autor: mantenedor · Fase(s): 135, 138, 140–143
- Versión objetivo: v0.2.0
- Implementación escalonada: enmienda de secuencia aprobada el 2026-12-17 (ver sección final); el contrato objetivo no se reduce.

## Motivación

`.durt` v1 permite elegir una paleta, dimensiones, columnas/regiones y cuatro
archivos de fuente. No permite expresar escala tipográfica, ritmo, decoración
por componente ni una composición editorial propia. Por eso una plantilla
personalizada todavía hereda la mayor parte de su carácter de un perfil
integrado (`article`, `magazine`, etc.) y varias portadas terminan pareciéndose.

La prueba Portix mostró además que la existencia de claves tipadas no basta:
PDF y HTML deben aplicar cada propiedad que aceptan, y el PDF debe seguir siendo
válido cuando una plantilla declara fuentes locales. Esta RFC amplía el formato
externo de diseño sin cambiar la sintaxis `.dur` ni permitir ejecutar CSS, HTML,
TeX o código aportado por el documento.

## Alcance y objetivos

`.durt` v2 debe permitir componer una identidad editorial propia mediante un
modelo declarativo y validable, con intención visual compartida por PDF y HTML:

- Tipografía: archivos por rol y peso/estilo, tamaños por componente, leading,
  tracking, alineación, color y escala/jerarquía tipográfica.
- Tokens reutilizables de color y medida, con referencias estáticas entre ellos;
  estilos nombrados reutilizables, herencia explícita de estilos y cascada
  determinista.
- Selectores declarativos cerrados para componentes semánticos, niveles de
  encabezado, labels ya definidos en `.dur`, contexto de sección y ocurrencia;
  permiten aplicar estilos o placement a una figura/tabla concreta sin editar
  el contenido. La sintaxis de selector no acepta CSS arbitrario.
- Tratamiento por componente semántico: títulos, párrafos, listas, citas, notas,
  código, tablas/cabeceras/captions, figuras/captions, notas al pie, referencias,
  ecuaciones, enlaces, cabeceras y pies.
- Caja visual por componente: fondo, filetes, lados de borde, grosor, radio,
  relleno y márgenes; sin depender solo del color para comunicar significado.
- Página y composición: dimensiones/márgenes, regiones con nombre, portadas,
  cabeceras/pies repetidos, flujo continuo o por sección, columnas/gutters,
  retículas declarativas, spans y colocación de componentes en slots/regiones.
  Los selectores de label/contexto resuelven estilos por instancia; el texto
  sigue en flujo para no provocar solapamientos/recortes arbitrarios.
- Primitivas vectoriales decorativas seguras para filetes, cajas, círculos,
  motivos y marcos; capas ordenadas, rellenos sólidos y activos locales. No son
  un lenguaje de paths, filtro, script ni contenido ejecutable.
- Activos locales permitidos (fuentes e imágenes decorativas) con la política de
  rutas, formatos, licencias, límites y publicación segura ya establecida.
- Un solo modelo validado que los renderizadores PDF y HTML consuman; propiedades
  compartidas no se ignoran ni cambian de significado silenciosamente.

La meta es que la dirección de arte de una plantilla propia no dependa de uno de
los perfiles integrados. No se promete que dos motores produzcan saltos de línea
idénticos ni que `.durt` ejecute cada API de CSS/LaTeX.

## Fuera de alcance

- CSS, HTML, SVG, TeX, JavaScript, macros, expresiones, plugins o cualquier código
  ejecutable/incrustado. No hay URL de red ni lectura de rutas fuera de la raíz.
- Cambios a `.dur` v1.1, marcas inline nuevas, clases CSS asignables por autor,
  o instrucciones imperativas en el documento.
- Un motor HTML/CSS genérico completo o equivalencia byte a byte entre PDF y HTML.
- Media queries, scripts de navegador, fuentes de color, OpenType CFF/CFF2 y
  tipografía variable en la primera entrega, salvo RFC posterior.
- Shaping Unicode complejo. El texto Unicode se define por RFC-0015; árabe,
  índico y otras escrituras que necesiten shaping no quedan cubiertas por esta
  RFC y no deben declararse soportadas porque el esquema de estilos se amplíe.

## Compatibilidad y versionado

1. `durt_version = 1` conserva exactamente el contrato existente de RFC-0012 y
   `docs/DURT-CLI.md`; no se reinterpretan claves ni cambian silenciosamente los
   PDF/HTML de usuarios v1.
2. `durt_version = 2` selecciona el nuevo esquema cerrado. El lector debe poder
   validar la versión y dar diagnóstico claro para versiones desconocidas.
3. Los archivos v1 siguen funcionando con una versión nueva del binario. Un
   conversor automático v1→v2 no forma parte de la primera implementación; las
   claves compatibles se documentan, pero el usuario opta por v2 de forma
   explícita.
4. El mismo archivo v2 y el mismo `.dur` se aplican a PDF y HTML en una corrida.
   La ausencia de `.durt` conserva el comportamiento previo.
5. `--page-size`, `--margin` y `--theme` conservan la precedencia ya documentada
   para flags escritos explícitamente. Los defaults implícitos no borran tokens.

## Sintaxis propuesta

El encabezado continúa siendo `clave = valor`, UTF-8 y comentarios `#`. Las
claves son ASCII, sensibles a mayúsculas y pertenecen a un esquema cerrado.
`durt_version = 2` es la primera asignación. Se admiten cadenas, booleanos,
números finitos, listas homogéneas escalares y referencias estáticas a tokens;
no se admiten expresiones, concatenación, condicionales ni evaluación.

```text
durt_version = 2
extends = "magazine"

# Tokens reutilizables: un token se declara una vez y se referencia como $clave.
token.color.ink = "#132238"
token.color.paper = "#F4F1E8"
token.color.coral = "#E85D3F"
token.color.muted = "#64748B"
token.space.unit_pt = 4

page.width_pt = 595.28
page.height_pt = 841.89
page.margin_pt = [44, 42, 50, 42]

font.body.file = "fonts/LiberationSans-Regular.ttf"
font.heading.file = "fonts/Display.ttf"
font.mono.file = "fonts/Mono.ttf"

style.body.size_pt = 10.5
style.body.leading_ratio = 1.42
style.body.color = "$token.color.ink"
style.title.size_pt = 34
style.title.weight = 700
style.title.tracking_pt = -0.3
style.title.color = "$token.color.ink"
style.note.background = "$token.color.paper"
style.note.border_color = "$token.color.coral"
style.note.border_width_pt = 2
style.note.padding_pt = [10, 12, 10, 12]
style.figure-caption.size_pt = 8.5
style.figure-caption.color = "$token.color.muted"

layout.body.mode = "columns"
layout.body.columns = 2
layout.body.gap_pt = 20
layout.flow = "continuous"
region.cover.rect_pt = [42, 44, 511, 730]
region.cover.role = "cover"
region.body.rect_pt = [42, 46, 511, 742]
region.body.role = "body"
region.header.rect_pt = [42, 18, 511, 18]
region.header.role = "header"
region.footer.rect_pt = [42, 807, 511, 17]
region.footer.role = "footer"

# Ubicación de componentes semánticos en las regiones nombradas.
placement.title.region = "cover"
placement.byline.region = "cover"
placement.toc.region = "cover"
placement.body.region = "body"

# Estilo con nombre + selector de un componente identificado por label del .dur.
style.hero-figure.size_pt = 11
style.hero-figure.background = "$token.color.paper"
style.hero-figure.border_color = "$token.color.coral"
style.hero-figure.border_width_pt = 1
selector.unsafe-chart.component = "figure"
selector.unsafe-chart.label = "fig:unsafe"
selector.unsafe-chart.style = "hero-figure"
selector.unsafe-chart.region = "body"
selector.unsafe-chart.column = 1
selector.unsafe-chart.column_span = 2

# Motivo vectorial estático, en una capa de fondo.
ornament.cover-bar.kind = "rect"
ornament.cover-bar.rect_pt = [42, 44, 180, 5]
ornament.cover-bar.fill = "$token.color.coral"
ornament.cover-bar.layer = "background"
```

El ejemplo fija la forma del esquema, no una obligación de copiar esos valores.
Los valores elegidos y los rangos exactos se congelan en la tabla de esquema de
la implementación y en `docs/DURT-CLI.md` antes de declarar la RFC implementada.

## Modelo tipado

### Límites propuestos para v2

- Archivo UTF-8 hasta 256 KiB, 2.048 líneas físicas, 2.048 bytes por línea y
  4.096 asignaciones únicas; claves ASCII hasta 128 bytes. Los valores textuales
  tienen límite 512 bytes y siguen siendo tokens, no código.
- Hasta 64 regiones, 256 selectores, 32 adornos, 256 referencias a tokens con
  profundidad máxima 8, y 128 nodos de layout con profundidad máxima 8. Un ciclo
  o exceso de nodos falla antes de componer.
- Hasta 32 assets locales, 8 MiB por archivo y 32 MiB acumulados; se conservan
  las reglas canónicas/symlink y tipos de archivo de RFC-0012.
- Tamaño de página 72–14.400 pt; tamaño de fuente 4–144 pt; peso en
  `{100, 200, …, 900}`; leading ratio 0,8–3,0; tracking −5–20 pt; columnas de
  región 1–24 y gap 0–144 pt. Las cajas tienen ancho/alto positivos y deben
  caber en su página; fondos y colores de la primera versión son opacos.
- Cada propiedad numérica tiene unidades tipadas en su nombre, límites y
  diagnóstico de rango. La implementación puede rechazar un valor más
  restrictivo si el backend no puede representarlo sin desbordar; no puede
  aceptarlo y luego ignorarlo.

### Identificadores y valores

- Categorías de claves: `durt_version`, `extends`, `token.*`, `page.*`,
  `font.<role>.*`, `style.<name>.*`, `selector.<name>.*`, `ornament.<name>.*`,
  `placement.<component>.*`, `layout.<region>.*`, `layout.flow` y
  `region.<id>.*`.
- `<role>`, `<component>` y `<id>` siguen una gramática ASCII corta y límites
  explícitos. Los componentes de la primera versión quedan enumerados en el
  manual; una clave como `style.arbitrary-selector.*` se rechaza, no crea una
  regla dinámica.
- Listas de cuatro medidas usan el orden superior, derecho, inferior, izquierdo.
  Las listas tipadas no aceptan elementos de tipo mixto. Números NaN, infinitos,
  desbordados o fuera de rango se rechazan.
- Una referencia `$token.path` solo apunta a un token declarado. Referencias
  inexistentes, ciclos, tipos incompatibles y referencias a claves no-token dan
  error localizado antes de componer. No hay sustitución de variables dentro de
  rutas de activos.
- Una clave no se puede repetir. El orden de claves no cambia el resultado,
  salvo que `durt_version` deba ir primero.

### Componentes, estilos nombrados y selectores

La primera implementación define roles semánticos estables y una gramática de
selectores cerrada, no reglas CSS arbitrarias. `style.<component>.*` declara el
estilo base del componente. Otros `style.<name>.*` son estilos reutilizables que
solo se aplican mediante `selector.<name>.style`. Un estilo puede extender otro
estilo nombrado; ciclos o más de ocho niveles de herencia son error.

El conjunto mínimo de componentes base que debe cubrirse es:

`page`, `body`, `title`, `byline`, `h1`, `h2`, `h3`, `h4`, `paragraph`, `list`,
`quote`, `note`, `code`, `table`, `table-head`, `table-row`, `table-caption`,
`figure`, `figure-caption`, `footnote`, `reference`, `link`, `math`, `header`,
`footer`, `rule`, `toc`, `cover`.

Cada componente puede declarar solo las propiedades admitidas para él. Por
ejemplo, `weight` se aplica a texto, `background` a caja/región, `columns` a
layout y `fit` a imagen. Propiedad no válida para componente = error, no
propiedad sin efecto.

Los selectores pueden combinar hasta cuatro predicados enumerados:

- `component`: componente anterior;
- `label`: etiqueta exacta declarada en `.dur` (no regex ni búsqueda de texto);
- `heading_level`: entero 1–6;
- `within`: tipo de sección contenedora o label exacto de sección;
- `occurrence`: `first`, `last`, `odd`, `even` o índice positivo del componente.

Además pueden asignar `style`, `region`, `order`, `column`, `column_span` y una
prioridad explícita `0..999`. La cascada por propiedad se resuelve como:
componente base → herencia de estilo → selector menos específico → selector más
específico → prioridad. Empates con valores distintos en la misma propiedad
son error; no dependen del orden del archivo. Referencias de estilos forman un
DAG con máximo ocho niveles; ciclos son error localizado.

### Tipografía y fuentes

- Roles iniciales: `body`, `heading`, `caption`, `mono`; cualquier rol adicional
  requiere declarar consumidores en los renderizadores.
- Propiedades: `file`, `weight`, `style`, `size_pt`, `leading_ratio`,
  `tracking_pt`, `optical_scale`, `color`, `align`, `indent_pt`,
  `hanging_indent_pt`, `space_before_pt` y `space_after_pt`, con rangos que se
  publican en la referencia de esquema.
- `weight` usa valores discretos declarados; no se sintetiza una variante si el
  PDF no puede representarla de modo estable. Fuentes locales se validan por el
  contrato de RFC-0012 y por RFC-0015 para la codificación Unicode.
- Tamaños/leading son puntos o razones tipadas, no cadenas CSS. Los valores que
  necesitan unidades llevan sufijo en el nombre de clave.
- `tracking_pt` (opcional, −5…20 pt; defecto `0`) se aplica en PDF a la
  medición, composición y emisión de texto, y en HTML se proyecta como
  `letter-spacing` en puntos. Omitirlo conserva el espaciado previo.
- `optical_scale` (opcional, 0.8…1.2; defecto `1`) multiplica el tamaño final
  de `title` y de titulares H1–H4 en PDF. Permite una corrección óptica
  explícita por estilo; omitirlo conserva exactamente el tamaño definido.
- `hanging_indent_pt` (opcional, 0…144 pt) aplica sangría francesa a párrafos
  con `label` cuando un selector de estilo coincide: primera línea al margen y
  continuaciones desplazadas. En HTML se proyecta con `padding-left` y
  `text-indent` negativo.

### Cajas, figuras y tablas

- Caja: `color`, `background`, `border_color`, `border_width_pt`, `border_side`,
  `radius_pt`, `padding_pt`, `margin_pt` y `align`. Solo se ofrece opacidad si
  PDF, HTML y el perfil PDF/A soportan la misma semántica; por omisión no se
  introduce transparencia.
- Figura: `width` relativo o medida declarada, `fit` (`contain|cover`),
  alineación, espacio previo/posterior y tratamiento de caption. El recorte debe
  ser determinista y no deformar la imagen.
- Tabla: estilo de caption, cabecera/cuerpo, alineación, filetes y relleno de
  celda. Las reglas de paginación y semántica existentes siguen vigentes; el
  estilo no puede ocultar filas, alterar valores ni quitar el encabezado
  repetido que corresponda.
- Componentes semánticos conservan etiquetas/estructura actuales; un fondo o
  color no reemplaza su rol semántico ni es la única señal de estado.

### Layout y regiones

- Modos mínimos: `flow`, `columns`, `grid`, `stack` y `overlay` para organizar
  regiones de página y adornos estáticos. Cada modo tiene un esquema de hijos,
  posiciones y límites; no acepta una lista de instrucciones ejecutables.
- Las regiones tipadas conservan `[x, y, ancho, alto]`, origen superior
  izquierdo, páginas maestras y roles. Pueden declarar columnas/gutter, fondo,
  borde, orden de apilado y reglas de flujo cuando el modo lo permita.
- Los elementos del `.dur` conservan semántica y orden de fuente, pero un
  `selector` puede dirigir una instancia identificada por `label` a una región,
  celda o capa y aplicar un estilo nombrado. `placement.<component>.region`
  proporciona el destino base por tipo; un selector de label lo refina. No se
  añade sintaxis de estilo al `.dur`, ni se selecciona por número de línea o por
  coincidencia arbitraria de texto.
- Para `overlay`, se permiten adornos declarativos acotados (`ornament.<id>`):
  línea, rectángulo, círculo e imagen local, con rectángulo, color/relleno,
  trazo, ajuste y capa. Máximo 32 adornos por plantilla. No se permiten paths
  arbitrarios, filtros, scripts, enlaces de red ni coordenadas no finitas.
- Las regiones `cover` y `body` pertenecen a maestros de página distintos; sus
  rectángulos pueden ocupar la misma coordenada porque no existen en la misma
  página. Regiones en un mismo maestro no se solapan salvo que el modo declare
  un overlay explícito.
- Solapamientos intencionales deben ser explícitos y verificables; el validador
  rechaza regiones fuera de página, solapamientos no declarados y áreas vacías.
  Los límites de cantidad, profundidad y nodos evitan consumo ilimitado.

## Semántica PDF/HTML y seguridad

- Ambos backends consumen un solo `DesignModel` validado. Un campo definido como
  compartido debe tener una aserción de PDF y otra de HTML, incluidas geometría,
  token resuelto, componente y fallback.
- PDF aplica geometría, color, tipografía, caja y primitivas compatibles con el
  compositor. HTML genera CSS desde el modelo, sin CSS en bruto de la plantilla.
  Las medidas conservan unidades; no se reinterpretan como píxeles ni dependen
  del viewport.
- Los detalles de ajuste de párrafo y corte de página pueden diferir porque los
  motores son distintos. La paridad es semántica/de intención, no identidad de
  saltos. El manual declara por propiedad las tolerancias y las excepciones.
- Assets: rutas relativas dentro de la raíz canónica `.durt`, solo archivos
  regulares, mismos límites de cantidad/tamaño acumulado de RFC-0012, formatos
  enumerados, sin symlinks hacia fuera ni URL. HTML copia los assets con nombres
  locales deterministas; PDF incrusta o rasteriza según el formato admitido.
- El esquema no puede generar texto PDF/HTML sin escapar, comandos, solicitudes
  de red, directorios de salida ni reglas CSS/HTML arbitrarias. Errores de
  validación ocurren antes de publicar cualquier salida; staging/rollback de
  RFC-0012 se conserva.
- PDF determinista: orden de tokens/assets, subset y objetos no dependen del
  orden del filesystem ni del reloj. Licencia y derechos de redistribución de
  fuentes/figuras siguen siendo responsabilidad del aportante.

### Guardas de calidad editorial

- Un selector desconocido, una propiedad sin consumidor, una región imposible o
  contenido que se recortaría/ocultaría produce diagnóstico; el renderer nunca
  descarta texto para satisfacer una composición.
- Contenido en flujo no puede solaparse con otro componente de contenido. Solo
  los adornos vectoriales/de imagen pueden superponerse en capas explícitas.
- Tamaños menores de 8 pt en texto de lectura y combinaciones de contraste
  débiles generan advertencias de diseño con el valor medido. Son advertencias,
  no certificaciones WCAG ni barreras a una edición deliberada; el informe debe
  indicar cómo corregirlas.
- Figuras informativas conservan `alt`; encabezados, tablas, notas y enlaces
  conservan su semántica accesible aunque cambie el aspecto visual.
- Las pruebas de aceptación verifican apariencia a tamaño real en PDF y HTML,
  overflow cero y que una persona pueda leer texto, labels y captions en el
  medio de salida previsto.

## Precedencia

Para una propiedad concreta:

1. Perfil base integrado elegido por `extends` o por el `.dur` si se omite.
2. Valor del token explícito de `.durt` v2; ausencia = herencia, no reset.
3. Flag explícito de CLI que sustituya esa propiedad, según contrato de RFC-0012.

Las referencias de tokens se resuelven antes de aplicar precedencia de flags.
Una propiedad desconocida, sin implementación en ambos backends o de tipo
incorrecto causa error; jamás se ignora silenciosamente.

## Enmienda de secuencia de implementación — 2026-12-17

Por decisión de replanificación aprobada por el usuario, esta RFC conserva su
alcance normativo completo como contrato objetivo, pero su implementación se
acepta de forma escalonada. Esta enmienda no declara que lo no implementado sea
conforme ni cambia silenciosamente la semántica de `.durt` v2.

FASE-138 queda confirmada con el subconjunto que está efectivamente probado en
PDF y HTML: parser/modelo tipado v2; tokens, herencia/cascada y selectores
semánticos soportados; estilos tipográficos y de caja con consumidor en ambos
renderizadores; adornos vectoriales `line`, `rect` y `circle`; placements de
portada/orden cubiertos por showcase; `column=2` en la retícula de dos columnas
y span de ancho completo para la figura del caso de aceptación. Se preserva la
compatibilidad v1. Los adornos `image` y placements no implementados se
rechazan con diagnóstico, no se interpretan como soporte.

El trabajo restante se asigna a cuatro fases de diseño independientes que
comienzan después del cierre documental de FASE-139:

| Fase | Criterio pendiente de RFC-0014 |
|---|---|
| 140 | Slots, retículas generales, orden/selección de columnas y spans parciales en un modelo compartido PDF/HTML; overflow/colisión estructural explícita. |
| 141 | Verificación de intención visual PDF/HTML mediante navegador real, tolerancias publicadas y capturas reproducibles. |
| 142 | Guardas completas de overflow/colisiones, legibilidad/contraste, accesibilidad y activos/adornos de imagen local con preflight seguro. |
| 143 | Galería de diseños y documentación de capacidades sincronizada con el esquema; suite de cierre con gates completos. |

FASE-140 queda aceptada el 2026-12-17 para su criterio de slots/retículas:
columnas generales y spans parciales se enrutan en PDF y se expresan desde el
mismo modelo en HTML; las colocaciones body con `order` forman un carril posterior
al flujo body no ordenado, ascendente y estable (índice de fuente como desempate);
rangos fuera de la retícula fallan antes de generar artefactos. El detalle y los
límites de la prueba están en `docs/QA-FASE-140-2026-12-17.md`. La comparación visual de HTML
con navegador real y tolerancias sigue asignada a FASE-141; las guardas editoriales
completas y la galería siguen asignadas a FASE-142/143.

La aceptación de FASE-138 se respalda con `docs/SPRINT-17.md`,
`docs/QA-FASE-138-2026-12-17.md`, las pruebas dirigidas y `check-all: OK` del
2026-12-17. Esta matriz no sustituye la inspección visual en navegador, que
queda explícitamente para FASE-141. No hay autorización de tag, release ni
publicación.

## Alternativas consideradas

- **Seguir añadiendo claves a `.durt` v1:** obliga a cambiar un esquema cuya
  primera generación ya se documentó como cerrado y complica compatibilidad.
- **Permitir CSS bruto:** daría mucho control en HTML pero no en el compositor
  PDF y dejaría una superficie de escape/ejecución difícil de auditar.
- **Estilos como clases en `.dur`:** mezcla contenido y presentación, cambia la
  gramática congelada y hace que el documento dependa del tema concreto.
- **Plantilla como código o macro:** permitiría cualquier cálculo, pero abandona
  el parser cerrado, determinismo y revisión de seguridad.
- **Limitar todo a perfiles integrados:** conserva consistencia, pero no permite
  identidades editoriales propias ni responde a la evidencia del showcase.

## Plan de pruebas

- Golden fixtures para v1 y v2; v1 sin cambios de salida. Corpus v2 con temas,
  tokens y referencias, tipos incompatibles, tokens ausentes, ciclos, valores
  inválidos, límites de nodos/profundidad, layouts con y sin solapamientos,
  regiones repetidas y fallback de perfiles/flags.
- Una fixture Portix usa una composición que no se parece al perfil `magazine`:
  portada propia, retícula, escala tipográfica, títulos, párrafos, notas, tablas,
  figuras y cornisas definidas por tokens v2. El mismo `.dur` se compone en PDF y
  HTML.
- PDF: inspeccionar MediaBox, contenido/posiciones de componentes, colores,
  anchos de fuente, imágenes, recursos y propiedades de página con MuPDF/qpdf;
  sin errores de diccionario ni glifos vacíos para la muestra de cobertura.
- HTML: inspeccionar DOM semántico, CSS generado local, roles de fuente/assets,
  medidas, regiones y ausencia de CSS/JS/URL inyectados.
- Paridad: para cada clave compartida, aserción en `DesignModel`, PDF y HTML;
  propiedad sin backend = error de compilación y prueba negativa.
- Seguridad: traversal, symlink externo, activos corruptos/tamaño excesivo, CSS
  o HTML como cadenas, links/URLs, ciclos de tokens y profundidades máximas.
- Gates: test por crate, integración CLI, ejemplos, corpus/arnés, determinismo,
  `check-all`, fmt, Clippy, build offline, MSRV/stable, `qpdf --check` y
  `mutool info`. La galería solo contiene PDFs/HTML inspeccionados visualmente.

## Criterios de aceptación

1. Un `.durt` v2 de ejemplo define una identidad editorial propia sin depender de
   la tipografía, color ni caja del perfil integrado, y se usa sin cambiar el
   `.dur`.
2. El esquema puede controlar la lista de componentes, tipografía, ritmo,
   adornos, retícula/regiones, cabeceras, pies y activos descrita en esta RFC.
3. PDF y HTML usan el mismo modelo validado y reflejan cada token compartido; no
   existe propiedad aceptada que un renderer ignore.
4. `.durt` v1 mantiene su contrato y sus fixtures; sin plantilla, salidas
   previas conservan su comportamiento.
5. Claves/valores no admitidos, activos inseguros y layouts inviables fallan con
   diagnóstico localizado antes de escribir salidas parciales.
6. El showcase de aceptación y galería pasan revisión visual explícita. La
   RFC-0014 no afirma cobertura Unicode: esa garantía pertenece a RFC-0015.
