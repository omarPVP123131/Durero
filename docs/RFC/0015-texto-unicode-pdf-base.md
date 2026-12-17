# RFC 0015 — Texto Unicode y fuentes PDF base

- Estado: Aceptada · Fecha: 2026-12-17 · Autor: mantenedor · Fase(s): 136, 137, 139
- Versión objetivo: v0.2.0

## Motivación

El texto `.dur` es UTF-8, pero el emisor PDF convierte cada carácter a un byte
WinAnsi y sustituye silenciosamente lo que no cabe por `?`. El soporte TTF
actual también necesita más que `ToUnicode`: el visor debe poder resolver el
código del glifo y el subset debe conservar el mapa entre carácter y outline.
El resultado observado en Portix fue doble: el PDF anterior no se podía abrir
por un diccionario de recursos mal formado, y letras latinas acentuadas se
extraían como Unicode pero aparecían como glifos ausentes.

Esta RFC define una ruta Unicode PDF de base, fallback entre fuentes TrueType
locales y diagnósticos explícitos. Es un paso fundacional, no una promesa de
shaping universal. El usuario aprobó dividir las escrituras que requieren bidi,
ligaduras o posicionamiento complejo para un Sprint 18 futuro.

## Alcance

Incluye:

- Conservar escalares Unicode del documento durante parseo, composición y
  extracción de texto. No normalizar ni transliterar silenciosamente el
  contenido.
- Emitir texto PDF con fuentes Type 0/CID, encoding `Identity-H`, CMap
  `/ToUnicode` UTF-16BE y tabla `/CIDToGIDMap` explícita para fuentes TrueType
  subseteadas.
- Mapear un CID por carácter fuente y fuente seleccionada, no reutilizar un CID
  si eso haría ambiguo el mapeo inverso de `/ToUnicode`.
- Seleccionar el primer archivo de una cadena de fuentes cuyo cmap contenga el
  carácter y el outline permitido por RFC-0012; si ninguno lo contiene, emitir
  diagnóstico con línea, código Unicode y sugerencia de agregar un fallback.
- Aplicar archivos de fuentes locales declarados en `.durt` v2 por rol. La
  primera fuente del rol sigue siendo `font.<role>.file`; la lista ordenada
  `font.<role>.fallback` añade candidatos locales, no sobrescribe el primero.
- Probar Latin Extended (incluidas mayúsculas/minúsculas precompuestas), griego,
  cirílico y CJK horizontal con fuentes de test que tengan cobertura real; probar
  además símbolos Unicode del corpus definido por esta RFC.
- Mantener extracción exacta, determinismo, subset seguro y compatibilidad con
  bookmarks, enlaces, tablas, ecuaciones, captions y fuentes por rol.

## Fuera de alcance explícito

La primera entrega rechaza con error y no emite un documento que represente mal
la secuencia si encuentra:

- Escrituras que necesitan shaping contextual o bidireccional en esta versión:
  árabe, persa, urdu, hebreo RTL, índicas y equivalentes. Se difieren a Sprint 18
  con su propio RFC, motor y corpus.
- Secuencias cuya apariencia requiere positioning/shaping avanzado: marcas
  combinantes no posicionables por métricas simples, ligaduras contextuales,
  emoji ZWJ/flags/variantes, texto vertical CJK o features OpenType no
  implementadas. El texto Unicode se conserva en diagnósticos y nunca se cambia
  silenciosamente por `?`; el comportamiento exacto se fija abajo.
- Fuentes sin cobertura o glyph ID válido, TTF variable, TTC/OTC, color/bitmap,
  CFF/CFF2 y formatos que RFC-0012 ya excluye. Ningún estándar obliga a una
  fuente concreta a contener todo Unicode.
- Modificar la gramática `.dur`, el número de keywords o permitir normalización
  automática del texto.

HTML conserva su texto UTF-8 y usa el stack CSS local declarado. La semántica PDF
es el foco de esta RFC; ambas salidas siguen el mismo contrato de cobertura y no
se publica un set parcial si el build completo requiere un carácter no
representable.

## Contrato Unicode

### Texto de entrada y cobertura

- El parser entrega la secuencia de puntos de código tal como aparece en el
  fuente UTF-8. No elimina marcas, no convierte «a + acento» en `á`, no aplica
  transliteración y no sustituye silenciosamente caracteres.
- Un carácter se considera visualizable en el alcance base si la cadena de
  fuentes del rol contiene un cmap→GID válido y el carácter no requiere una
  operación de shaping fuera de alcance. «Unicode soportado» no significa que
  una fuente vacía pueda dibujar todos los caracteres existentes.
- Si falta el glyph, el build falla con `D0903` en el span del carácter e informa
  `U+XXXX`, nombre si está disponible, rol afectado y clave `.durt` para
  corregir. No genera una caja vacía ni `?`.
- Si existe el glyph pero la secuencia requiere shaping excluido, el build falla
  con `D0902` e indica «secuencia Unicode requiere shaping no disponible» y el
  sprint/funcionalidad que falta. No hace fallback a una forma visual conocida
  como incorrecta.
- Las formas precompuestas del repertorio Latin Extended, griego/cirílico simple
  y CJK horizontal se prueban cuando el fixture de font contiene el carácter.
  Las secuencias combinantes se preservan para extracción; si el subset actual no
  puede posicionar correctamente los marks, fallan con `D0902` hasta Sprint 18.

### Fuentes de respaldo

- Cada rol PDF (cuerpo, títulos, captions, mono) tiene una fuente primaria y
  cero o más fallbacks locales ordenados. Solo se usa una fuente si `cmap`
  devuelve un GID menor que `maxp.numGlyphs`, el outline se puede subsetear y el
  embedding está permitido por `OS/2.fsType`.
- Una fallback se elige por carácter, pero un run contiguo conserva la misma
  fuente mientras haya cobertura. Los límites de run no separan una secuencia
  que RFC clasifique como shaping complejo; se diagnostica en vez de dividirla.
- Rutas, symlinks, bytes máximos, tablas y licencias siguen RFC-0012/0014. No se
  descargan fonts automáticamente ni se busca en rutas globales del sistema.
- PDF registra recursos con nombres y orden deterministas por rol y archivo; los
  subsets solo incluyen glyphs requeridos y los componentes compuestos.

## Serialización PDF propuesta

- Por rol/fuente se crea un Type 0 `/Encoding /Identity-H` con un
  `/CIDFontType2` descendiente y `/CIDToGIDMap` stream propio. Cada CID de 16 bits
  se asocia al GID de la fuente fuente usada. Los CIDs no se confunden con
  Unicode ni con bytes WinAnsi.
- El generador asigna CIDs deterministas por pares de carácter/segmento de fuente
  en orden estable del documento. Límite máximo 65.535 CIDs por recurso; si una
  fuente excede el límite, el documento se divide entre recursos/subsets sin
  cambiar el texto extraído.
- El CMap `/ToUnicode` asigna CID→secuencia UTF-16BE del carácter original. Un escalar
  suplementario usa su par surrogate completo; no se emite una secuencia Unicode
  mal formada. El mapa se puede invertir para `copy/paste` y extracción.
- `/W` y `/DW` del CIDFont usan anchos del GID seleccionado escalados a 1000 em;
  los operadores de texto se componen con esos mismos avances. No se emiten bytes
  WinAnsi para los runs Unicode.
- Caracteres latinos del set WinAnsi que no requieren fallback pueden seguir
  usando el perfil estándar mientras se valide equivalencia exacta; el camino
  Type 0 es la referencia y ambos caminos deben extraer/renderizar igual. Un
  perfil no mezcla recursos con encoding ambiguo dentro de una sola cadena.
- La selección de subset y los diccionarios de página/recursos reciben tests que
  impiden el cierre prematuro de `<< >>` detectado en el showcase. Cada recurso
  de fuente debe estar referenciado desde una página y cada página debe ser
  parseable por un lector independiente.

## Diagnósticos

- `D0902`: la secuencia requiere shaping/posicionamiento Unicode excluido por la
  versión actual. Build termina con estado de documento inválido y no publica
  PDF/HTML parciales.
- `D0903`: no hay glifo en ninguna fuente del rol. El mensaje incluye el código
  del carácter y las claves fallback probadas, sin volcar contenido sensible de
  otros archivos.
- Mensajes estables y ubicación exacta en `.dur`/`.durt`; no se exponen rutas
  absolutas de assets fuera de la raíz. Códigos se agregan al catálogo
  `docs/DIAGNOSTICS.md` y al contrato JSON/LSP si estos canales los presentan.

## Compatibilidad y seguridad

- `.dur` UTF-8 y AST se mantienen; no hay cambio en marcas ni delimitadores.
- Texto con WinAnsi debe conservar la misma apariencia y bytes cuando sea
  compatible; la extracción Unicode corrige texto ya soportado, nunca cambia
  valores interpolados.
- Documentos que antes reemplazaban fuera-de-WinAnsi con `?` ahora fallan con
  `D0902`/`D0903` hasta configurar fuentes o shaping; este cambio intencional no
  se puede disfrazar como éxito silencioso.
- `.durt` v1 conserva su conducta y recibe solo fonts primarias; fallback local
  se habilita en v2. Sin `.durt`, se usa el repertorio PDF estándar y un glifo
  fuera de cobertura genera diagnóstico.
- Cada fuente se preflighta antes de componer: sfnt, contornos `glyf/loca`, cmap,
  tablas/bounds y permiso de embedding. CIDs, offsets, conteos y longitudes se
  validan antes de escribir; datos corruptos no pueden crear offsets fuera de
  rango, panics ni PDF parcialmente publicado.
- No se añade dependencia externa en FASE-137; shaping completo se evalúa
  separadamente para Sprint 18. Cualquier cambio de dependencias futuras exige
  revisar MSRV, licencia, auditoría, build offline y lockfile.

## Alternativas consideradas

- **Seguir convirtiendo a WinAnsi y reemplazar con `?`:** pierde contenido sin
  aviso y hace que el PDF mienta sobre el texto.
- **Incrustar TTF como fuente simple de un byte:** conserva solo una codificación
  limitada y depende de glifos/nombres PostScript; no resuelve puntos Unicode
  suplementarios ni múltiples repertorios por fallback.
- **Poner un único TTF en todo el texto:** una fuente puede carecer de CJK,
  griego o símbolos y no satisface fallback por rol.
- **Normalizar entrada a NFC:** requiere tablas Unicode externas, puede cambiar
  el texto verificable y no arregla shaping/RTL; se conserva la secuencia.
- **Introducir HarfBuzz/otro motor dentro de esta fase:** añade alcance,
  dependencias, licencias y scripting RTL que se separaron expresamente para
  Sprint 18.

## Plan de pruebas

- `subset`: CID→GID, glyph simple y compuesto, codepoint BMP/suplementario,
  U+0000/rechazados, mapa ToUnicode exacto, UTF-16 surrogate pair y máximos de
  CID; subset determinista.
- Fuentes: primary con Latin + fallback con Greek/Cyrillic/CJK; carácter
  presente en primary gana; falta en todos → D0903; cmap truncado/GID fuera de
  rango/tabla corrupta/embedding prohibido rechaza antes de emitir.
- Texto: pruebas exactas con `á`, `ñ`, `¿`, Latin Extended precompuesto, griego,
  cirílico, Hiragana/Katakana, han horizontal, U+1F642 si fuente monocroma lo
  cubre y un codepoint fuera de las fuentes. Extracción devuelve la cadena UTF-8
  original y fonts renderizan el glifo, no un cuadrado vacío.
- Secuencias complejas: Arabic RTL, devanagari conjunct, marks sin ancla y emoji
  ZWJ → D0902 hasta Sprint 18; no se los declara conformes en fixture positive.
- PDF: `pdfinfo --tounicode`, extractor Unicode, qpdf y MuPDF; comprobar MediaBox,
  `/Type0`, `/CIDFontType2`, CIDToGIDMap, `/ToUnicode`, ranges y no syntax errors.
  PDF repetido con mismos inputs es idéntico.
- Fallback: cadena de 1–4 fonts locales, roles múltiples, orden determinista,
  recursos por fuente sin duplicar los bytes de una font; fallback inválido es
  error de preflight y mantiene rollback.
- Regresión: assets `.durt` v1 y documentos ASCII se mantienen; showcase Portix
  pasa MuPDF visual/text extraction para cada acento; no hay páginas blancas.

## Criterios de aceptación

- El PDF soporta Unicode por CID con `/ToUnicode` correcto y fuente con glyph,
  preservando exactamente la secuencia fuente en extracción.
- Fallback local por rol puede cubrir Latin Extended, griego, cirílico y CJK
  horizontal de los fixtures; no reemplaza silenciosamente un carácter.
- Glifo ausente y shaping no implementado producen D0903/D0902 localizados y
  bloquean publicación de un set parcial.
- PDF Portix corregido y corpus Unicode pasan un lector PDF independiente y las
  pruebas de texto visualmente muestran los acentos.
- No se añade dependencia nueva; shaping complejo queda explícitamente separado
  para Sprint 18.
