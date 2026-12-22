# Sprint 17 — «Unicode base y sistema de diseño `.durt`» · FASE-137 EN CURSO

**Estado:** plan de Sprint 17 aprobado; FASE-135 (RFC-0014) y FASE-136
(RFC-0015) aceptadas y cerradas. FASE-137 implementa Type 0/CID y cobertura PDF
base. No hay autorización de tag, release ni publicación.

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
| **138** | **`.durt` enriquecido en ambos renderizadores.** Parsear/validar v2; aplicar herencia/cascada de estilos, selectores por componente/label/contexto, slots, tipografía, cajas y retículas/regiones en PDF y HTML. | Showcase de aceptación define una identidad propia sin heredar el carácter visual de un perfil; selectores, tokens y adornos dan resultado compartido; overflow/colisiones inválidas se diagnostican; activos inseguros fallan antes de publicar; `.durt` v1 conserva su resultado. |
| **139** | **Showcase y cierre técnico.** Matriz visual Unicode base, galería `.durt`, documentación, fixtures de regresión y gates. | PDF y HTML se revisan visualmente; corpus cubre Latin Extended, griego, cirílico y CJK con fuentes de prueba apropiadas, y confirma diagnóstico para glifos ausentes/shaping no incluido; `pdfinfo`, extractor Unicode, `qpdf --check` y `mutool info` pasan; determinismo, arnés, `check-all`, Clippy, fmt y `git diff --check` pasan. Cierre técnico no publica una versión. |

## Avance actual

FASE-137 ya emite fuentes Type 0/CID con `Identity-H`, `/ToUnicode`
UTF-16BE y `/CIDToGIDMap` explícito para el camino `--ttf`; la subset conserva
GID y genera cmap formato 12. La extracción/rasterización se verificó con
Liberation Sans para Latin Extended, griego y cirílico. D0902 bloquea marks y
scripts fuera del shaping base; D0903 bloquea falta de glifo o encoding base
insuficiente, sin publicar artefactos parciales. Sigue pendiente el fallback
por rol/cadena `.durt` y el corpus multi-fuente/CJK; por ello la fase permanece
en curso.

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

El PDF corregido está en `showcase/portix-os/output/portix-showcase.pdf`.
Sus cifras son exclusivamente del árbol Portix `7aa0f75`, medido el
2026-12-16. Incluye una sección que declara los límites actuales del `.durt` y
no presenta ese snapshot como estado vigente.
