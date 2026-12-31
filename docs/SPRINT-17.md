# Sprint 17 — «Unicode base y sistema de diseño `.durt`» · FASE-138/139 CONFIRMADAS

**Estado:** plan de Sprint 17 aprobado; FASE-135 (RFC-0014), FASE-136
(RFC-0015), FASE-137 y FASE-138 están confirmadas. FASE-138 se cierra con el
subconjunto de implementación documentado en esta página; el contrato completo
de RFC-0014 se mantiene y sus capacidades pendientes se asignan a FASE-140–143
por replan aprobado el 2026-12-17. La compuerta integral pasó el 2026-12-17.
No hay autorización de tag, release ni publicación.

**Decisión de secuencia:** Sprint 17 cubre `.durt` rico y el camino Unicode base
para escrituras que no requieren shaping complejo; shaping árabe/índico y otras
escrituras complejas se difieren a un Sprint 18, cuyo alcance aún no está
aprobado.

## Por qué se propone

La revisión visual del showcase Portix encontró dos defectos de PDF con fuentes
locales y un límite de producto que hace que la personalización siga pareciendo
una plantilla genérica:

1. La serialización del diccionario `/Font` cerraba el objeto antes de añadir
   los recursos tipográficos locales. Los visores no podían dibujar las páginas.
2. El subset TrueType descartaba los nombres de glifo `post`; con WinAnsi, las
   tildes se extraían como texto pero no se pintaban.
3. El `.durt` actual solo permite paleta, geometría, columnas/regiones y cuatro
   roles de fuente; no define escalas, decoración por componente ni layouts
   editoriales propios.
4. El texto PDF se reduce hoy a WinAnsi: fuera de ese repertorio se sustituye
   silenciosamente por `?`. Un `ToUnicode` correcto no basta para dibujar un
   glifo ni para componer escrituras complejas.

La reparación inmediata de los dos defectos de emisión ya está en el árbol de
trabajo y tiene pruebas dirigidas; no se considera una fase de Sprint 17.

## Objetivo aprobado

Convertir `.durt` en un sistema declarativo de diseño con bastante más control
que los perfiles integrados, manteniendo una intención visual compartida entre
PDF y HTML; y reemplazar el camino PDF WinAnsi por texto Unicode con fallback y
extracción fiel. Sprint 17 cubre mapeo/visualización de caracteres con glifo en
la cadena de fuentes, incluidas escrituras de composición simple; no afirmará
shaping correcto para árabe, índico ni otras escrituras complejas. Ese trabajo
queda explícitamente para un Sprint 18 futuro.

«Unicode» significa conservar todos los escalares Unicode de entrada y no
sustituirlos silenciosamente. La forma visual solo se puede garantizar cuando
la cadena de fuentes aporta los glifos necesarios y el motor de composición
soporta la escritura. Si falta cobertura, el build debe dar un diagnóstico
localizado, no imprimir `?` sin avisar. El RFC fijará explícitamente escrituras,
secuencias combinantes, ligaduras, símbolos y comportamiento para emojis.

## Cinco fases aprobadas

Cada fase termina en un commit aislado con al menos una prueba. Las fases 137 y
138 implementan contratos de RFC ya aprobados; no amplían su gramática por
conveniencia.

| Fase | Entrega | Criterio de aceptación |
|---|---|---|
| **135** | **RFC-0014: `.durt` como sistema de diseño.** Especificar v2, límites/tipos, tokens y estilos reutilizables, selectores semánticos por tipo/label/contexto, precedencia, layout/slots, primitivas vectoriales decorativas, activos y guardas de legibilidad/overflow. | RFC cubre compatibilidad v1, modelo compartido PDF/HTML, seguridad y pruebas; checker verifica contrato y plan. El diseño es CSS-like en control pero declarativo y seguro: no ejecuta CSS/HTML/TeX arbitrarios ni permite que contenido se recorte. |
| **136** | **RFC-0015: texto Unicode base.** Definir fuentes de respaldo, selección de glifo, fuentes Type 0/CID, `/ToUnicode`, extracción y diagnósticos de cobertura. Dejar especificado qué escrituras se admiten sin shaping y registrar shaping complejo como alcance posterior. | RFC fija una matriz comprobable de Latin Extended, griego, cirílico y CJK (según la cobertura real de los fixtures), las reglas de secuencias combinantes, el comportamiento si falta un glifo y los formatos/licencias de fuentes; añade corpus antes de implementar. Árabe/índico se enumeran como pendientes de shaping, no como conformes. |
| **137** | **Motor de texto PDF Unicode base.** Salir de WinAnsi hacia fuentes Type 0/CID y CMaps; resolver cmap formato 12, fuentes de respaldo y texto Unicode que no requiera shaping complejo; preservar extracción. | PDF muestra los casos cubiertos; ninguna cadena se convierte silenciosamente a `?`; `/ToUnicode` reproduce exactamente el texto; falta de glifo produce diagnóstico; escrituras complejas sin shaping dan aviso o error explícito; pruebas en un lector PDF independiente. |
| **138 (alcance replanificado)** | **Núcleo `.durt` v2 compartido.** Parsear/validar el esquema implementado; modelo tipado, tokens, herencia/cascada, selectores semánticos y tipografía/cajas soportadas; adornos vectoriales básicos; placements de portada y los casos de columna/span probados. | Showcase con identidad propia; propiedades del subconjunto aplicadas y probadas en PDF/HTML; entradas inválidas/activos inseguros fallan antes de publicar; regresiones v1 pasan; limitaciones expresadas sin prometer soporte. La matriz completa de RFC-0014 continúa en FASE-140–143. |
| **139** | **Showcase y cierre técnico.** Matriz visual Unicode base, galería `.durt`, documentación, fixtures de regresión y gates. | PDF y HTML se revisan visualmente; corpus cubre Latin Extended, griego, cirílico y CJK con fuentes de prueba apropiadas, y confirma diagnóstico para glifos ausentes/shaping no incluido; `pdfinfo`, extractor Unicode, `qpdf --check` y `mutool info` pasan; determinismo, arnés, `check-all`, Clippy, fmt y `git diff --check` pasan. Cierre técnico no publica una versión. |

## Avance actual

FASE-137 está confirmada en `7fb5fee`. Emite fuentes Type 0/CID con
`Identity-H`, `/ToUnicode` UTF-16BE y `/CIDToGIDMap` explícito; la subset
conserva GID y genera cmap formato 12. La cadena/fallback por rol `.durt` y
pruebas de cobertura CJK están en la suite. D0902 bloquea marks y scripts fuera
del shaping base; D0903 bloquea falta de glifo o encoding base insuficiente sin
publicar artefactos parciales. La matriz visual Unicode de Latin Extended,
griego, cirílico y CJK horizontal se completó en FASE-139.

FASE-138 se confirma con alcance replanificado. El modelo v2 resuelve herencia y
cascada; HTML emite CSS desde valores tipados y atributos `data-durt-*` para
bloques, portada, captions, celdas/filas de tabla, referencias y regiones. PDF
aplica estilo resuelto en títulos/cabeceras, párrafos, listas, bloques
semánticos, matemáticas, figuras, tablas y referencias. Selectores contextuales
y ocurrencias propias para filas/captions se cubren en integración.
Adornos `line`, `rect` y `circle` se emiten en HTML/SVG y PDF; `image` se
rechaza con diagnóstico explícito porque no tiene paridad de renderizado. Las
regiones con roles compartidos también aplican fondo y borde (incluido lado de
borde) en ambos backends; se validan color, lado y unicidad de rol. Para
selectores/placements se rechazan referencias a regiones ausentes y spans que
exceden las columnas declaradas; adornos fuera del tamaño efectivo impuesto por
flags de página se bloquean antes de emitir. La colocación a todo el ancho para
spans que cubren la retícula se enruta en PDF/HTML. También se admite
`column=2` en retículas de dos columnas; slots generales, spans parciales y
selección de otras columnas quedan asignados a FASE-140/141. El preflight de
activos v2 ya resuelve `font.<role>.file` y listas tipadas de fallback, y los
publica para HTML y PDF.

Se añadió el showcase `showcase/portix-os/portix-showcase-v2.durt`, que reúne
tokens, tipografía local, cascada contextual, regiones decoradas y adornos
vectoriales sobre el `.dur` Portix existente. La última generación integrada
está en `showcase/portix-os/output/acceptance-column2/`: PDF de 4 páginas con
2 imágenes y fuente local incrustada, más HTML. La portada combina título, índice,
entradilla y cita; la entradilla y la cita se enrutan a la zona `cover` en ambos
renderizadores. `selector.order` ordena esos componentes dentro de `cover`; el
showcase coloca la cita antes de la entradilla y destaca la cita con 13 pt,
mientras la entradilla usa 11.5 pt y el tono muted. En PDF, los elementos se insertan
antes del relleno elástico del pie para que no desborden a una segunda página.
El test de integración comprueba ese orden y que la portada ocupa una página.

La revisión visual manual del PDF rasterizado con PyMuPDF cubrió portada y las
4 páginas. La portada ya no se corta ni produce una página casi vacía. La figura
`fig:unsafe` ahora usa el ancho completo de la retícula de dos columnas; el
compositor reserva el mismo tramo vertical en ambas columnas y evita que el
contenido posterior se superponga. En HTML se emite `column-span: all` para el
mismo selector. La revisión visual detectó que forzar el aviso de evidencia a
la segunda columna desequilibraba la página 2 del PDF nativo; el showcase ahora
lo deja seguir el flujo natural desde la primera columna. Se prueba el hueco
compartido entre columnas. `column=2` en una retícula de dos columnas también
tiene prueba PDF y atributo/CSS compartido en HTML. Los spans parciales y otras
posiciones de columna todavía fallan con diagnóstico explícito en PDF; los roles
de región distintos de cover/body siguen sin flujo PDF.

FASE-138 queda cerrada con este alcance limitado y trazable: regresiones `.durt`
v1; modelo v2, cascade/selectores, estilos/tokens y adornos vectoriales que el
showcase usa; placements de portada/orden, `column=2` en dos columnas y span de
ancho completo probados en PDF/HTML; y gates globales verdes. No se declara que
el subconjunto implemente toda RFC-0014. Slots/retículas generales y otras
columnas/spans se asignan a FASE-140; paridad visual navegador/PDF a FASE-141;
guardas completas de overflow, colisiones, legibilidad y activos a FASE-142; y
galería, documentación y cierre del lote a FASE-143. La aceptación por fase
registrará limitaciones y no convertirá gates no ejecutados en conformidad.

En la continuación aprobada posterior a FASE-139, FASE-140 quedó cerrada con
placements body por columna general, spans parciales y `order`, con pruebas de
PDF/HTML y rechazo preflight para rangos fuera de retícula. La evidencia
completa está en [`QA-FASE-140-2026-12-17.md`](QA-FASE-140-2026-12-17.md). La
aceptación de FASE-141 **sigue pendiente** según
[`QA-FASE-141-2026-12-17.md`](QA-FASE-141-2026-12-17.md): se inspeccionaron
capturas de pantalla HTML, PDF nativo e impresión Chromium; se corrigió el
overflow horizontal del encabezado HTML y se retiró el placement que dejaba la
primera columna de la página 2 vacía. La página final del PDF nativo conserva
contenido en una sola columna; queda para clasificación formal antes de aceptar
el criterio visual. No asumir que métricas de presencia de texto sustituyen esa
decisión. La fase siguiente autorizada sigue siendo FASE-142, limitada a
guardas editoriales y activos según RFC-0014; no implica conformidad completa
del RFC. FASE-143 permanece abierta. Sin commit de cierre, tag, release ni
publicación.

El 2026-12-17 `bash tools/check-all.sh` terminó en `check-all: OK`: build,
check/test workspace, arnés (31/0), ejemplos (6/6), corpus malformado (14/14),
QA-13 (1.000 párrafos × 3; mediana 0,079 s, máximo 0,081 s), checkers de docs,
contratos, integración y determinismo (34 archivos, 0 fallos). `cargo fmt`,
Clippy workspace con `-D warnings` y `git diff --check` también pasaron. La
matriz de resultados está en
[`QA-FASE-138-2026-12-17.md`](QA-FASE-138-2026-12-17.md). FASE-139 completó la
matriz Unicode y revisión de PDF y Chromium HTML; `qpdf --check`, `mutool info`,
extracción Unicode, D0902/D0903, determinismo y la batería de gates pasaron. La
evidencia está en [`QA-FASE-139-2026-12-17.md`](QA-FASE-139-2026-12-17.md), y el
fixture en `showcase/portix-os/unicode-matrix.*`. No hay autorización de tag,
release ni publicación.

## Decisiones acordadas

1. **Unicode:** Sprint 17 reemplaza WinAnsi por mapeo PDF Unicode base, preserva
   el texto y usa fallback cuando las fuentes aportadas tienen glifos; un glifo
   ausente produce diagnóstico, nunca un `?` silencioso. Se prueban Latin
   Extended, griego, cirílico y CJK. Shaping árabe/índico y otras escrituras
   complejas quedan fuera y requerirán una propuesta de Sprint 18.
2. **Dependencias:** Sprint 17 no incorpora un motor de shaping externo porque
   ese trabajo fue dividido. RFC-0015 fijará la codificación/fallback y el
   comportamiento de combinantes/emoji para el alcance base; no prometerá una
   composición que el motor aún no realiza.
3. **Expresividad:** RFC-0014 define una DSL declarativa CSS-like de alto control:
   estilos nombrados, tokens, selectores semánticos por tipo/label/contexto,
   retículas/slots, adornos y controles tipográficos. No ejecuta CSS/HTML/TeX;
   fuerza flujo de contenido sin recortes y verifica overflow/solapamientos para
   mantener salida profesional y segura.
4. **Promoción:** no cambia la versión ni autoriza tag, release, publicación o
   promoción de Portix/Durero.

## Evidencia del showcase

La generación revisada de PDF y HTML está en
`showcase/portix-os/output/acceptance-column2/`. El PDF tiene 4 páginas (1 de
portada y 3 de cuerpo); la figura del inventario ocupa el ancho de dos columnas.
Se inspeccionó visualmente tras rasterizarlo. Sus cifras
son exclusivamente del árbol Portix `7aa0f75`, medido el 2026-12-16. Incluye una
sección que declara los límites actuales del `.durt` y no presenta ese snapshot
como estado vigente.
