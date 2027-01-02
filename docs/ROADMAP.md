# Durero — roadmap maestro

> **Estado base**: `v0.1.0` autorizada para promoción; los gates del contrato pasan en CI #35/#36. El commit de cierre y el tag requieren sus propios gates verdes; el workflow adjuntará fuentes/checksum y publicará GitHub Release automáticamente solo al pasar. `.dur` permanece v1.1 (v1.0 congelada + RFC-0004).
> **Sprints y criterios de aceptación**: `docs/SPRINTS.md`. Sprint 9 cerró su alcance técnico; ver `docs/SPRINT-9.md` y el estado condicional de la promoción.
> **Objetivo**: de prototipo sólido a proyecto maduro y funcional — compilador de
> documentos verificables con calidad de producción, tipografía de oficio y un
> ecosistema alrededor.
>
> Cada fase tiene ID estable (`ÁREA-nn`), estado y criterio de cierre. Las fases
> que tocan el lenguaje `.dur` o las plantillas pasan por un RFC en `docs/RFC/`
> (ver `docs/RFC/README.md`) porque la v1.0 está congelada.
>
> **Leyenda**: `hecho` = ya en v0.0.1 · `en curso` = RFC abierto y trabajando ·
> `pendiente` = por hacer · `congelado` = fuera hasta v1.x explícita.

## Resumen por área

| Área | Prefijo | Fases | Hechas | Parciales | RFC |
|---|---|---:|---:|---:|---|
| Ingeniería y calidad | ING | 24 | 24 | 0 | — |
| Lenguaje `.dur` | LEN | 30 | 14 | 1 | — |
| Verificación y contratos | VER | 24 | 23 | 0 | — |
| Tipografía y composición | TIP | 36 | 25 | 0 | 0002, 0003 |
| Plantillas y sistemas de diseño | PLA | 24 | 12 | 1 | — |
| Matemática | MAT | 20 | 10 | 0 | 0009 |
| Tablas y datos | TAB | 18 | 7 | 0 | 0010, 0011 |
| Figuras e imágenes | FIG | 16 | 5 | 0 | 0001 |
| Citas y bibliografía | BIB | 16 | 5 | 0 | 0004 |
| PDF profesional y accesibilidad | PDF | 22 | 12 | 0 | 0007 |
| Rendimiento | REN | 14 | 6 | 0 | 0001 |
| Otros formatos de salida | OUT | 16 | 7 | 0 | 0005, 0008 |
| Herramientas | HER | 24 | 19 | 0 | — |
| Ecosistema y extensiones | ECO | 14 | 4 | 0 | — |
| QA (fuzz, benchmarks, cobertura) | QA | 16 | 10 | 0 | — |
| Documentación | DOC | 15 | 15 | 0 | — |
| Gobernanza y versionado | GOB | 12 | 11 | 0 | — |
| **Total** | | **341** | **209** | **2** | |

---

## M0 · Ingeniería y calidad (ING) — 24 fases

| ID | Fase | Estado / cierre |
|---|---|---|
| ING-01 | Workspace Cargo de 6 crates sin dependencias crates.io | hecho |
| ING-02 | `cargo check --workspace` sin avisos | hecho |
| ING-03 | `cargo test -p durero-cli` (27 tests de integración) | hecho |
| ING-04 | Arnés de conformidad `conformance/conformance.sh` (25 casos + 4 ejemplos) | hecho |
| ING-05 | CHANGELOG desde v0.1 | hecho |
| ING-06 | Tarball de release reproducible (`git archive`) | hecho |
| ING-07 | CI en GitHub Actions: fmt + clippy + check + test + arnés | hecho (Sprint 4; sin fmt/clippy en sandbox) |
| ING-08 | `cargo fmt --check` en verde y formateo del árbol | hecho (Sprint 7, validado en CI) |
| ING-09 | `cargo clippy -- -D warnings` en verde | hecho (Sprint 7, workspace y todos los targets) |
| ING-10 | Pruebas unitarias dentro de cada crate (`#[cfg(test)]`) | hecho (Sprint 1, v0.0.3) |
| ING-11 | `cargo deny` / auditoría de licencias y avisos de seguridad | hecho (Sprint 7, advisories/licencias/fuentes; aclaración Ábada con hashes) |
| ING-12 | Perfil de release con LTO y `strip`; binario < 5 MB | hecho (Sprint 6, 2.62 MB) |
| ING-13 | Publicación de releases: tarball reproducible, checksum y GitHub Release tras CI verde | hecho (Sprint 7/8; workflow `ci.yml`, release v0.0.10) |
| ING-14 | `rust-toolchain.toml` fijando la versión de Rust | hecho (Sprint 7, Rust 1.85.1 con rustfmt/Clippy) |
| ING-15 | Matriz de versiones de Rust soportadas (MSRV) | hecho (Sprint 7, Rust 1.85.1 y stable; metadata MSRV comprobada) |
| ING-16 | Cobertura de líneas con `llvm-cov` ≥ 80 % | hecho (Sprint 6, 87.50 %) |
| ING-17 | `cargo doc` limpio y publicado (docs.rs o similar) | hecho (Sprint 9; cargo doc y Pages pasan en CI #35/#36, permisos mínimos) |
| ING-18 | Tiempo de compilación en frío < 2 min (medir y trocear) | hecho (Sprint 9; tres builds aislados pasan el gate en CI #35/#36) |
| ING-19 | Script `tools/check-all.sh` = check+test+arnés+ejemplos | hecho (Sprint 1, v0.0.3) |
| ING-20 | Pre-commit hook local (o `tools/hooks/`) | hecho (`tools/hooks/pre-commit`; instalación documentada) |
| ING-21 | Versión única leída de `Cargo.toml` y expuesta en `--version` | hecho (Sprint 1, v0.0.3) |
| ING-22 | Eliminar `target/` del flujo de trabajo; builds en `CARGO_TARGET_DIR` | hecho (CI #35/#36, smoke personalizado) |
| ING-23 | Registro de decisiones de arquitectura (`docs/adr/`) | hecho (Sprint 9; checker de ADR y D-0006) |
| ING-24 | Política de compatibilidad semántica (SemVer documentado) | hecho (Sprint 6, `docs/VERSIONING.md`) |

## M1 · Lenguaje `.dur` (LEN) — 30 fases

| ID | Fase | Estado / cierre |
|---|---|---|
| LEN-01 | 14 palabras clave de línea congeladas | hecho |
| LEN-02 | 8 marcas en línea (`**`, `*`, `` ` ``, `[]()`, `{}`, `{ref:}`, `$…$`, `[^]`) | hecho |
| LEN-03 | Bloques `calc`, `assert`, `math`, `table`, `figure` | hecho |
| LEN-04 | `template article|magazine|apa|ieee|book` | hecho |
| LEN-05 | `label` en encabezados, ecuaciones y figuras + `{ref:}` | hecho |
| LEN-06 | `import` de stdlib y de módulo hermano `.aba` | hecho |
| LEN-07 | Diagnósticos con línea (`D0900`, `D0111`, `D0210`…) | hecho |
| LEN-08 | Gramática EBNF v1.0 (`grammar.ebnf`) | hecho |
| LEN-09 | Especificación v1.0 congelada (`docs/SPEC.md`) | hecho |
| LEN-10 | Continuaciones en listas y párrafos | hecho |
| LEN-11 | Comentarios `%` y `%%` | hecho |
| LEN-12 | Numerales `1.`/`*`/`-` de lista con sangría | pendiente |
| LEN-13 | Escapes uniformes en todo el texto (`\*`, `\{`, `\\`) | pendiente |
| LEN-14 | Columna real en `Span` (hoy siempre 1) | pendiente |
| LEN-15 | Errores de sintaxis con subrayado y sugerencias («¿quisiste decir `section`?») | hecho (Sprint 1, v0.0.3) |
| LEN-16 | Bloque `quote`/cita en bloque | hecho (RFC-0013, Sprint 16) |
| LEN-17 | Bloque `note`/aviso (callout) con estilos en PDF/HTML | hecho (RFC-0013, Sprint 16) |
| LEN-18 | Bloque `code` con resaltado básico y lenguaje | parcial (Sprint 16: código literal por lenguaje; resaltado sigue pendiente) |
| LEN-19 | `columns`/`span` de bloque en dos columnas | pendiente |
| LEN-20 | `title`/`author` múltiples y afiliación | pendiente |
| LEN-21 | Metadatos: `keywords`, `abstract`, `license` | pendiente |
| LEN-22 | Inclusiones: `include ruta.dur` con resolución relativa | pendiente |
| LEN-23 | Variables de documento `let nombre = …` | pendiente |
| LEN-24 | `calc` con múltiples bloques compartiendo ámbito | pendiente |
| LEN-25 | Formato de interpolación: `{x:2}`, `{x:,}`, alineación | pendiente |
| LEN-26 | Localización de palabras clave de plantilla (i18n del propio doc) | pendiente |
| LEN-27 | Verificación de sintaxis con `durero check` (sin emitir) | pendiente |
| LEN-28 | Modo estricto vs permisivo (`--strict`) | pendiente |
| LEN-29 | Formateador canónico del `.dur` | pendiente |
| LEN-30 | Parser incremental para editor | pendiente |

## M2 · Verificación y contratos (VER) — 24 fases

| ID | Fase | Estado / cierre |
|---|---|---|
| VER-01 | Pipeline `.dur` → Ábada → oráculo → contratos | hecho |
| VER-02 | Contratos con nombre (`assert nombre: expr`) | hecho |
| VER-03 | `D0210` por nombre, sin emitir nada | hecho |
| VER-04 | Re-mapeo `E0xxx` de Ábada a línea del `.dur` | hecho |
| VER-05 | Interpolaciones verificadas (`{valor}`) | hecho |
| VER-06 | Ábada aislada por puerto; ejecutable oficial `--json`/`--exec` | hecho |
| VER-07 | Determinismo byte a byte del PDF | hecho |
| VER-08 | `0 transcripciones a mano` reportado por el binario | hecho |
| VER-09 | Re-mapeo de errores del `import` de usuario al fichero `.aba` | hecho (span y ruta original, sin exponer workdir) |
| VER-10 | Re-mapeo con **columna** y fragmento resaltado | hecho (línea, columna y caret en `.dur`/`.aba`) |
| VER-11 | Contratos sobre valores formateados (p. ej. `{x:2}`) | pendiente |
| VER-12 | Contratos de tipo de forma: `assert tipo: x : Decimal<14,2>` | hecho (escala verificada contra el shape `esc(s=…)` de Ábada; precisión/unidades/cotas no están en el protocolo) |
| VER-13 | Contratos de rango documentados en el PDF como nota técnica | hecho (alias Decimal con `where` aceptados por Ábada se resumen al final del PDF; no se agregan al HTML) |
| VER-14 | Salida `--json` con valores, contratos y spans | hecho (valores interpolados y contratos booleanos/de forma; spans de origen en base 1, schema v1 aditivo) |
| VER-15 | Tiempo por capa (parse/synth/verify/pdf) en `--json` | hecho (`parse`, `synth`, `verify`, `total` siempre en compile/check; `html`, `pdf`, `epub` solo si se ejecutan) |
| VER-16 | Múltiples contratos en bloque con `assert … end` | hecho (cabeceras `nombre:`, expresiones multilínea y spans por contrato) |
| VER-17 | Diagnóstico con código estable exportable (tabla de códigos) | hecho (`durero diagnostics --format json`, catálogo v1 de códigos D/W y E fijados; sincronizado con `DIAGNOSTICS.md` en CI) |
| VER-18 | Modo `--trace-valores` que vuelca el oráculo | hecho (traza a stderr en modo humano; `oracle_values` aditivo en JSON v1; conserva valores aun si falla un `assert`) |
| VER-19 | Verificación de `{ref}`: referencias rotas → error | hecho (D0900 con span de origen en todos los bloques con texto en línea, incluidas cabeceras/captions de figura) |
| VER-20 | Verificación de etiquetas duplicadas | hecho (Sprint 1, v0.0.3) |
| VER-21 | Comprobación de figuras: aviso si falta el archivo | hecho (Sprint 1, v0.0.3) |
| VER-22 | `assert` sobre cadenas (texto) con predicados `len()`, `contiene()` | hecho (literales con escapes; longitud en puntos de código Unicode y búsqueda de subcadena sensible a mayúsculas; argumentos dinámicos producen `D0120`) |
| VER-23 | Verificación de totales en tablas (`row_sum`/`col_sum`) | hecho (automático: encabezado `Total` valida sumas horizontales; fila final `Total` valida sumas verticales; decimales exactos, fallos `D0122`/`D0212`) |
| VER-24 | Informe de verificación embebido en el PDF (apéndice opcional) | hecho (`--informe-verificacion`; empieza en página nueva, incluye contratos booleanos/de tipo y sumas de tabla aprobados; solo PDF, opt-in) |

## M3 · Tipografía y composición (TIP) — 36 fases

| ID | Fase | Estado / cierre |
|---|---|---|
| TIP-01 | Medición AFM de las 9 fuentes base | hecho |
| TIP-02 | Anchos reales de `—`, `–`, comillas tipográficas | hecho |
| TIP-03 | Justificación con water-fill | hecho |
| TIP-04 | Paginación con reserva de notas al pie por punto fijo | hecho |
| TIP-05 | Capitulares en magazine y book | hecho |
| TIP-06 | Cornisas y folio «n / total» | hecho |
| TIP-07 | Filetes de sección y motivos de revista | hecho |
| TIP-08 | Kerning de pares AFM en `seg_w` y en `break_lines` | hecho (RFC-0003, v0.0.2) |
| TIP-09 | Guionado español por reglas (silabeador; sin diccionario) | hecho (RFC-0002, v0.0.2) |
| TIP-10 | Guionado solo en columnas estrechas (< 330 pt) y con justificación | hecho (RFC-0002, v0.0.2) |
| TIP-11 | Control de líneas viudas/huérfanas | hecho (v0.0.4; línea final huérfana) |
| TIP-12 | Versalitas reales por escalado 0,78 em | hecho (magazine/IEEE: minúsculas convertidas a mayúsculas al 78 %; mayúsculas originales mantienen tamaño completo) |
| TIP-13 | Ligaduras `fi`/`fl` en fuentes Times/Helvetica | hecho (PDF: glifos AFM `/fi`/`/fl`, avances por variante, encoding Differences y ToUnicode que preserva la extracción) |
| TIP-14 | Microtipografía: protrusión de puntuación al margen | hecho (el signo final sobresale proporcionalmente en líneas justificadas, sin alterar el texto ni la extracción) |
| TIP-15 | Tracking/`letter-spacing` opcional por estilo | hecho (PDF y HTML; `tracking_pt`, defecto 0) |
| TIP-16 | Radiografía de línea: contar huérfanos, ríos y huecos (métrica) | hecho (v0.0.4; `--typography-report`) |
| TIP-17 | Escalado óptico de titulares (óptica de display) | hecho (`optical_scale`, opcional por estilo; 0.8–1.2 en PDF) |
| TIP-18 | Alineación óptica de comillas y guiones | hecho (comillas/rayas cuelgan de los márgenes sin alterar el texto extraído; guion de partición excluido) |
| TIP-19 | `break_lines` con penalización dinámica (Knuth–Plass simplificado) | hecho (DP de saltos por palabra con coste cúbico al justificar y cuadrático en ragged; se conserva guionado de columnas estrechas) |
| TIP-20 | Folio alterno (par/impar) en book | hecho (folio impar al margen exterior derecho y par al izquierdo; footer_region explícito conserva su centrado) |
| TIP-21 | Encabezados corrientes por sección (`\markboth`-like) | hecho (book: capítulo en páginas pares y sección actual en impares; sin folio duplicado en la cornisa) |
| TIP-22 | Sangría francesa en párrafos etiquetados | hecho (`hanging_indent_pt`, etiquetado por selector; PDF y CSS HTML) |
| TIP-23 | Control de `widow`/`orphan` en listas y notas | pendiente |
| TIP-24 | Ángulos de las comillas latinas «» configurables | pendiente |
| TIP-25 | Números voladitos (oldstyle) simulados por escala | pendiente |
| TIP-26 | Alineación de `decimal` point en columnas numéricas | pendiente |
| TIP-27 | Espaciado de doble puntuación (`.,`) y de rayas | pendiente |
| TIP-28 | Escalado de capitular por líneas cubiertas (2/3 líneas) | pendiente |
| TIP-29 | Ajuste de la última línea de párrafo (mínimo 2 caracteres) | pendiente |
| TIP-30 | Tabla de anchos AFM exacta para las 8 fuentes de texto | hecho (RFC-0003, v0.0.2) |
| TIP-31 | Gestión de fuentes: elección por plantilla y por documento | pendiente |
| TIP-32 | Soporte de fuentes Type1 externas (`.pfb` + `.afm`) | pendiente |
| TIP-33 | Soporte de fuentes TrueType subseteadas (`.ttf`) | hecho (Sprint 3) |
| TIP-34 | Incrustación de fuentes y mapa ToUnicode | hecho (Sprint 3, `--ttf`) |
| TIP-35 | Comprobaciones tipográficas: dobles espacios, `...` → `…` | pendiente |
| TIP-36 | Informe de «salud tipográfica» por documento | pendiente |

## M4 · Plantillas y sistemas de diseño (PLA) — 24 fases

| ID | Fase | Estado / cierre |
|---|---|---|
| PLA-01 | Plantilla `article` | hecho |
| PLA-02 | Plantilla `magazine` (portada + 2 col + capitulares) | hecho |
| PLA-03 | Plantilla `apa` | hecho |
| PLA-04 | Plantilla `ieee` | hecho |
| PLA-05 | Plantilla `book` (portadilla + índice) | hecho |
| PLA-06 | Hoja de estilos HTML por plantilla | hecho |
| PLA-07 | `slides` 16:9 | hecho (Sprint 5, fase 48) |
| PLA-08 | `poster` A0/A1 | hecho (Sprint 5, fase 49) |
| PLA-09 | `letter`/`memo` | hecho (Sprint 5, fase 50) |
| PLA-10 | `tufte` (margen ancho para notas) | pendiente |
| PLA-11 | `cv`/currículum | pendiente |
| PLA-12 | `informe-anual` con portada y secciones | pendiente |
| PLA-13 | Paleta y acento por plantilla y por tema (`theme`) | hecho (Sprint 5, fase 51) |
| PLA-14 | Variables de plantilla (`#`-opciones de documento) | pendiente |
| PLA-15 | Geometría A5/B5 y `--page-size` | hecho (Sprint 5, fase 52) |
| PLA-16 | Márgenes configurables (`--margin`) | hecho (Sprint 5, fase 53) |
| PLA-17 | Página de créditos/colofón en book | pendiente |
| PLA-18 | Índice analítico (`index` + `[palabra]`) | pendiente |
| PLA-19 | Tabla de contenido automática en PDF (book ya en HTML) | pendiente |
| PLA-20 | CSS print de respaldo por plantilla | pendiente |
| PLA-21 | Galería de plantillas (`docs/templates/`) con PDF de muestra | pendiente |
| PLA-22 | Compatibilidad LaTeX: mapear `\documentclass` y entornos básicos | pendiente |
| PLA-23 | Derivación de plantilla desde un `.dur` (diseño inverso) | pendiente |
| PLA-24 | Plantillas cargables PDF + HTML, layouts propios y fuentes TTF/OTF (`.durt`) | RFC-0012 Borrador para v0.2.0 |

## M5 · Matemática (MAT) — 20 fases

| ID | Fase | Estado / cierre |
|---|---|---|
| MAT-01 | Subconjunto TeX: fracciones, raíces, sub/sup, operadores | hecho |
| MAT-02 | `\frac`, `\sqrt`, `\sum`, `\int`, `\lim` | hecho |
| MAT-03 | Ecuaciones numeradas y `label` + `{ref}` | hecho |
| MAT-04 | Notación decimal `Decimal` con `\text{}` | hecho |
| MAT-05 | Fuente Symbol + Helvetica/Times en `mathset` | hecho |
| MAT-06 | `aligned` y matrices (`bmatrix`, `pmatrix`) | hecho (Sprint 5, fase 54) |
| MAT-07 | Numeración por secciones `(2.1)` | hecho (Sprint 5, fase 55) |
| MAT-08 | Límites reales en `\sum`/`\int` (encima/debajo) | pendiente |
| MAT-09 | `\left`/`\right` con delimitadores escalados | hecho (Sprint 5, fase 56) |
| MAT-10 | `\text{}` con la fuente del cuerpo | pendiente |
| MAT-11 | Negritas matemáticas (`\mathbf`) y vectores | pendiente |
| MAT-12 | Espaciado fino (`\,`, `\quad`, `\hspace`) | pendiente |
| MAT-13 | Teoremas/lemas/definiciones numerados | hecho (Sprint 5, fase 57; RFC-0009) |
| MAT-14 | Referencias a ecuaciones en el texto ya resueltas (`(1)`) | hecho |
| MAT-15 | Gráficas de funciones desde Ábada (SVG nativo) | pendiente |
| MAT-16 | Matrices numéricas interpoladas desde `calc` | pendiente |
| MAT-17 | Integrales/sumas con llave sobre argumentos | pendiente |
| MAT-18 | Accesibilidad matemática: MathML en HTML | pendiente |
| MAT-19 | Compatibilidad con `unicode-math` simplificada | pendiente |
| MAT-20 | Hipervínculo de ecuación a su número | pendiente |

## M6 · Tablas y datos (TAB) — 18 fases

| ID | Fase | Estado / cierre |
|---|---|---|
| TAB-01 | Tabla básica con alineaciones por columna | hecho |
| TAB-02 | Water-fill de anchos de columna | hecho |
| TAB-03 | Filetes por plantilla | hecho |
| TAB-04 | Interpolación de cifras y `{ref}` en celdas | hecho |
| TAB-05 | `Tabla N.` con caption y pie (`source`) | hecho (Sprint 5, fase 58; RFC-0010) |
| TAB-06 | Tabla a doble columna (`span`) | pendiente |
| TAB-07 | Cabecera repetida al partir tabla entre páginas | hecho (Sprint 5, fase 59; RFC-0011) |
| TAB-08 | `table` con filas de totales/franjas (`footer`) | pendiente |
| TAB-09 | Tablas desde matriz Ábada (`Matrix`) | pendiente |
| TAB-10 | Orden y filtro declarativos en `table` | pendiente |
| TAB-11 | Números alineados al punto decimal | hecho (Sprint 5, fase 59; RFC-0011) |
| TAB-12 | Celdas combinadas (`colspan`/`rowspan`) | pendiente |
| TAB-13 | Tablas en HTML y en PDF con igual semántica (`<thead>`/`<tbody>`) | pendiente |
| TAB-14 | Nota de tabla con símbolos (`*`, `†`) | pendiente |
| TAB-15 | Estilo APA de tabla (líneas arriba/abajo y bajo cabecera) | pendiente |
| TAB-16 | Estilo IEEE de tabla (filetes finos, título en versalitas) | pendiente |
| TAB-17 | Rendimiento de tablas de 1000 filas (paginación) | pendiente |
| TAB-18 | Verificación: totales de fila/columna como contrato | pendiente |

## M7 · Figuras e imágenes (FIG) — 16 fases

| ID | Fase | Estado / cierre |
|---|---|---|
| FIG-01 | JPEG incrustado `/DCTDecode` | hecho |
| FIG-02 | PNG/SVG vía ImageMagick | hecho |
| FIG-03 | `width` 0,1–1,0, `alt`, `source`, `caption` | hecho |
| FIG-04 | Numeración «Figura N.» / «Fig. N.» | hecho |
| FIG-05 | **PNG nativo con `/FlateDecode` + predictor PNG, sin ImageMagick** | hecho (RFC-0001, v0.0.2) |
| FIG-06 | `figure` con dos imágenes / rejilla | pendiente |
| FIG-07 | Síntesis vectorial mínima (rectas/áreas) → SVG | pendiente |
| FIG-08 | SVG vectorial incrustado en PDF (subset mínimo de paths) | pendiente |
| FIG-09 | `figure` flotante (float a la columna siguiente) | pendiente |
| FIG-10 | Pie de figura con fuente y numeración de tabla cruzada | pendiente |
| FIG-11 | Imagen con transparencia (α) sobre fondo | pendiente |
| FIG-12 | Escalado de alta densidad (`3×`) para impresión | pendiente |
| FIG-13 | Aviso si falta el archivo o la extensión no es soportada | pendiente |
| FIG-14 | Deduplicación de imágenes repetidas | pendiente |
| FIG-15 | Caché de conversiones (`~/.cache/durero`) | pendiente |
| FIG-16 | Figuras con ancho de columna e hipervínculo a la fuente | pendiente |

## M8 · Citas y bibliografía (BIB) — 16 fases

| ID | Fase | Estado / cierre |
|---|---|---|
| BIB-01 | Citas escritas a mano en el párrafo | hecho |
| BIB-02 | `[@clave]` con bloque `references … end` | hecho (v0.0.4) |
| BIB-03 | Estilo APA author-year en el texto | hecho (v0.0.4) |
| BIB-04 | Estilo IEEE numérico `[3]` | hecho (v0.0.4) |
| BIB-05 | Formato BibTeX como entrada (`refs.bib`) | pendiente |
| BIB-06 | Orden alfabético o de aparición | pendiente |
| BIB-07 | Referencia a secciones, figuras, tablas y ecuaciones unificada | pendiente |
| BIB-08 | `{ref:sec:x}` en prosa devuelve número o nombre | pendiente |
| BIB-09 | Etiquetas duplicadas y citas huérfanas → error | hecho (v0.0.4; `D0901`) |
| BIB-10 | Bibliografía en HTML `<section class="references">` | pendiente |
| BIB-11 | Notas al pie con cita completa (estilo Chicago simplificado) | pendiente |
| BIB-12 | Cita de páginas `[@clave, p. 3]` | pendiente |
| BIB-13 | Campos de entrada: autor, año, título, editorial, DOI, URL | pendiente |
| BIB-14 | Enlaces DOI/URL clicables en el PDF | pendiente |
| BIB-15 | Resolución de DOIs con caché local (opcional) | pendiente |
| BIB-16 | Importación desde RIS/JSON | pendiente |

## M9 · PDF profesional y accesibilidad (PDF) — 22 fases

| ID | Fase | Estado / cierre |
|---|---|---|
| PDF-01 | Emisor PDF propio sin dependencias | hecho |
| PDF-02 | Determinismo y compatibilidad con visores | hecho |
| PDF-03 | Fuentes PDF base con WinAnsi; Courier fijo para bloques `code` (RFC-0013) | hecho |
| PDF-04 | Compresión Flate de streams de contenido (zlib propio) | hecho (Sprint 3, PDF-04a/b) |
| PDF-05 | Hipervínculos internos (anclas, `{ref}` clicables) | hecho (v0.0.4) |
| PDF-06 | Outlines/bookmarks (árbol de secciones) | hecho (v0.0.4) |
| PDF-07 | `/Info` con Title/Author/Date/Subject/Keywords | hecho (v0.0.4; sin Subject/Keywords) |
| PDF-08 | XMP metadata | hecho (Sprint 3) |
| PDF-09 | Tagged PDF (estructura lógica para lectura) | hecho (Sprint 3, PDF-09a/b) |
| PDF-10 | PDF/A-2b (sintaxis, fuentes incrustadas, sin transparencias) | hecho (Sprint 3, OutputIntent+ID) |
| PDF-11 | PDF/UA y orden de lectura | pendiente |
| PDF-12 | `ToUnicode` CMaps para copiar texto `—`/`–` correcto | hecho (Sprint 3) |
| PDF-13 | `CIDFont`/`Type0` para charset ampliado (opcional) | pendiente |
| PDF-14 | Enlaces externos (`Annots /Link /URI`) | hecho (v0.0.4) |
| PDF-15 | Fusión de PDFs (portada externa, anexos) | pendiente |
| PDF-16 | Comprobación del PDF contra `qpdf --check`/`pdfinfo` | pendiente |
| PDF-17 | Firma digital (dominio: firmas documentales) | pendiente |
| PDF-18 | Anotaciones de comentario y marcas de revisión | pendiente |
| PDF-19 | Formularios PDF simples (`AcroForm`) | pendiente |
| PDF-20 | Optimizador de comandos (merge de texto continuo) | pendiente |
| PDF-21 | Visor de depuración: `--pdfmap` con coordenadas | pendiente |
| PDF-22 | Preservación de metadatos en el HTML (espejo) | pendiente |

## M10 · Rendimiento (REN) — 14 fases

| ID | Fase | Estado / cierre |
|---|---|---|
| REN-01 | Medición base (debug): 8–11 ms doc común, 232 ms revista con PNG | hecho |
| REN-02 | Medición JPG directo: 10–13 ms (cuello = ImageMagick) | hecho |
| REN-03 | PNG nativo elimina `magick` del camino caliente (232 ms → 11 ms) | hecho (RFC-0001, v0.0.2) |
| REN-04 | Banco de benchmarks (`cargo bench` o arnés cronometrado) | hecho (Sprint 6, 5 rondas por ejemplo) |
| REN-05 | Medición en `--release` con LTO | hecho (Sprint 6, reporte como artefacto CI) |
| REN-06 | Perfilado: presupuesto por fase y cotas máximas | pendiente |
| REN-07 | Compresión Flate de streams reduce tamaño PDF | hecho (Sprint 3; revista 144121→102291 B, −29 %) |
| REN-08 | Caché de imagen → reutilizar XObject entre figuras iguales | pendiente |
| REN-09 | Memoria pico < 64 MB en documentos de 100 páginas | pendiente |
| REN-10 | Tiempo < 100 ms por página en documentos de 100 páginas | pendiente |
| REN-11 | Paralelismo en el arnés (casos independientes) | pendiente |
| REN-12 | Regresión de rendimiento en CI (umbral ±10 %) | pendiente |
| REN-13 | Migración de `Vec<String>` a write directo (evitar allocs) | pendiente |
| REN-14 | Perfil de usuario: 300 pág. en menos de 2 s en release | pendiente |

## M11 · Otros formatos de salida (OUT) — 16 fases

| ID | Fase | Estado / cierre |
|---|---|---|
| OUT-01 | HTML por plantilla con CSS embebido | hecho |
| OUT-02 | Notas al pie en `<section class="footnotes">` | hecho |
| OUT-03 | Índice de figuras/tablas en HTML (`<figure>`, `figcaption`) | hecho |
| OUT-04 | Retorno de nota `#fn-N` → `#fnref-N` en HTML | hecho (RFC-0005, v0.0.2) |
| OUT-05 | HTML autocontenido (`--embed` con data URI) | hecho (v0.0.4) |
| OUT-06 | EPUB 3 desde bovalid/magazine | hecho (Sprint 3, OUT-06a/b) |
| OUT-07 | Markdown de paso (round-trip) | pendiente |
| OUT-08 | LaTeX generado (para comparar fidelidad) | pendiente |
| OUT-09 | Docx (OOXML) básico | pendiente |
| OUT-10 | Man page o documentación CLI exportable | pendiente |
| OUT-11 | JSON AST (`--ast`) para herramientas | pendiente |
| OUT-12 | Salida `--check` sin emitir artefactos | hecho (Sprint 1, v0.0.3) |
| OUT-13 | Impresión directa (PS) | pendiente |
| OUT-14 | Sitemap/índice para sitio estático (`--site`) | pendiente |
| OUT-15 | RSS/Atom para changelog | pendiente |
| OUT-16 | Salida `--watch` que recompile a demanda | pendiente |

## M12 · Herramientas (HER) — 24 fases

| ID | Fase | Estado / cierre |
|---|---|---|
| HER-01 | CLI `durero <doc.dur> --out <dir>` | hecho |
| HER-02 | Códigos de salida y diagnósticos legibles | hecho |
| HER-03 | `durero check` (solo verificar) | hecho (Sprint 4) |
| HER-04 | `durero fmt` (formateador) | hecho (Sprint 4) |
| HER-05 | `durero watch` (recompilación al guardar) | hecho (Sprint 4) |
| HER-06 | `durero init` (proyecto nuevo con plantilla) | hecho (Sprint 4) |
| HER-07 | `durero new figure` (generar gráfica de ejemplo) | pendiente |
| HER-08 | `durero stats` (palabras, páginas, figuras, contratos) | hecho (Sprint 1, v0.0.3) |
| HER-09 | `durero diff` (comparativa entre dos PDFs por texto extraído) | pendiente |
| HER-10 | `durero pdfinfo` (páginas, fuentes, imágenes, tamaño) | hecho (Sprint 1, v0.0.3) |
| HER-11 | `durero serve` (servidor local con recarga) | hecho (Sprint 8; loopback, recompilación y smoke de acceso restringido integrados en `check-all`) |
| HER-12 | LSP: autocompletado de palabras clave | hecho (Sprint 4) |
| HER-13 | LSP: diagnóstico en línea | hecho (Sprint 4) |
| HER-14 | LSP: ir a la definición de etiqueta (`{ref:}`) | hecho (Sprint 4) |
| HER-15 | LSP: formato al guardar | hecho (Sprint 4) |
| HER-16 | Extensión de VS Code (sintaxis + LSP) | hecho (Sprint 8; extensión empaquetada localmente con LSP y smoke test en `check-all`) |
| HER-17 | Syntax highlighting TextMate (`.tmLanguage`) | hecho (Sprint 4) |
| HER-18 | Gramática Tree-sitter | hecho (Sprint 4) |
| HER-19 | Plugin de pandoc (lector `.dur` → AST) | pendiente |
| HER-20 | Filtro de formato en `pre-commit` | hecho (Sprint 4) |
| HER-21 | `durero run` sobre múltiples `.dur` y manifiesto (`book.toml`-like) | pendiente |
| HER-22 | `--jobs N` para compilación en paralelo | pendiente |
| HER-23 | Mensajes con colores y `--no-color` | hecho (Sprint 1, v0.0.3) |
| HER-24 | Historial de compilaciones (`--timings`) | hecho (Sprint 1, v0.0.3) |

## M13 · Ecosistema y extensiones (ECO) — 14 fases

| ID | Fase | Estado / cierre |
|---|---|---|
| ECO-01 | Ejemplos canónicos: presupuesto, informe, auditoría, revista | hecho |
| ECO-02 | Paquete estándar `std.doc` (utilidades de formato) | pendiente |
| ECO-03 | Registro de plantillas de terceros (índice en JSON) | pendiente |
| ECO-04 | Tema oscuro/claro en HTML | pendiente |
| ECO-05 | `durero` en contenedor (Docker) reproducible | hecho (Sprint 8; digests inmutables, compilación offline y smoke CI verde #25) |
| ECO-06 | Empaquetado nix/brew/deb | pendiente |
| ECO-07 | WASM playground (`durero.wasm` en el navegador) | pendiente |
| ECO-08 | Publicación en GitHub Pages desde book | pendiente |
| ECO-09 | Comparativa pública con LaTeX (fidelidad, tiempos, tamaño) | pendiente |
| ECO-10 | Sinergia con Ábada: `import std.stat` ya disponible | hecho |
| ECO-11 | Módulo `std.doc.csv` para tablas desde CSV | pendiente |
| ECO-12 | Módulo `std.doc.tex` (exportar a LaTeX) | pendiente |
| ECO-13 | Integración con Inkscape/Graphviz para diagramas | pendiente |
| ECO-14 | Plantillas de ejemplo para usuarios | hecho (Sprint 8; 3 starters con smoke test init/check/PDF/HTML en `check-all`) |

## M14 · QA (fuzz, benchmarks, cobertura) (QA) — 16 fases

| ID | Fase | Estado / cierre |
|---|---|---|
| QA-01 | Arnés de conformidad 25 casos + 4 ejemplos (29 conformes) | hecho |
| QA-02 | Tests de integración 14 | hecho |
| QA-03 | Fuzz del parser con LCG propio (determinista) | hecho (Sprint 1, v0.0.3) |
| QA-04 | Corpus de `.dur` malformados | hecho (Sprint 7, 14 fixtures con diagnóstico esperado y sin artefactos) |
| QA-05 | Fuzz de `img` (PNG/JPEG truncados) | hecho (Sprint 6, LCG determinista) |
| QA-06 | Comprobación en cada commit: arnés + tests | hecho (CI ejecuta `check-all.sh` en push y pull request; tests completos y arnés pasan) |
| QA-07 | `cargo test` en parallel y `--nocapture` | pendiente |
| QA-08 | Benchmarks de `break_lines` y `table_els` | pendiente |
| QA-09 | Pruebas diferenciales PDF (bytes) contra expectativas | pendiente |
| QA-10 | Golden files de HTML por plantilla | pendiente |
| QA-11 | Prueba de determinismo en CI (dos builds → `cmp`) | hecho (v0.0.4; `tools/check-determinism.sh`) |
| QA-12 | Corpus de 50 documentos variados para regresión | hecho (Sprint 6) |
| QA-13 | Pruebas de rendimiento con 1000 párrafos | hecho (Sprint 7, stress release con mediana y umbral) |
| QA-14 | Medir cobertura de ramas en `break_lines`/`paginate` | pendiente |
| QA-15 | Verificación con `qpdf --check` y `mutool info` en CI | hecho (Sprint 6; gate ejecutado en Actions, incluida la validación del tag v0.0.9) |
| QA-16 | Comparación visual PNG (diff de imagen) por página | pendiente |

## M15 · Documentación (DOC) — 15 fases

| ID | Fase | Estado / cierre |
|---|---|---|
| DOC-01 | `docs/SPEC.md` v1.0 (462 líneas) | hecho |
| DOC-02 | `grammar.ebnf` v1.0 | hecho |
| DOC-03 | `README.md` v1.0 | hecho |
| DOC-04 | `CHANGELOG.md` | hecho |
| DOC-05 | Ejemplos `.dur` con figuras | hecho |
| DOC-06 | Guía de inicio rápido (quickstart) | hecho (Sprint 6, probado de cero a PDF/HTML) |
| DOC-07 | Manual del usuario por plantilla | hecho (Sprint 7, 10 perfiles + alias verificados) |
| DOC-08 | Recetario (cookbook) con 30 recetas | hecho (Sprint 8; CI #15) |
| DOC-09 | Guía de estilos y convenciones del `.dur` | hecho (Sprint 8; `docs/STYLE-GUIDE.md`, checker ejecutable en `check-all`) |
| DOC-10 | Referencia de diagnósticos `D0xxx` y `E0xxx` | hecho (Sprint 6, cotejado contra fuentes) |
| DOC-11 | Tutorial de figuras y tablas | hecho (Sprint 8; fuente ejecutable y PDF/HTML verificados en `check-all`) |
| DOC-12 | Guía de plantillas para diseñadores (geometría, colores) | hecho (Sprint 8; métricas cotejadas con `params()` y checker en `check-all`) |
| DOC-13 | Guía de contribución (`CONTRIBUTING.md`) | hecho (Sprint 7, checker sincroniza gates con CI) |
| DOC-14 | Sitio de documentación generado con el propio Durero | hecho (Sprint 9; build reproducible y Pages publicado en CI) |
| DOC-15 | Guía de compatibilidad y migración `0.0.x → 0.1.0` | hecho (`docs/MIGRATION-0.1.md`, alineada al contrato beta) |

## M16 · Gobernanza y versionado (GOB) — 12 fases

| ID | Fase | Estado / cierre |
|---|---|---|
| GOB-01 | Tag `v0.0.1` con lista de cambios | hecho |
| GOB-02 | CHANGELOG con formato Keep a Changelog | hecho |
| GOB-03 | SPEC v1.0 congelada con §13 | hecho |
| GOB-04 | Licencia doble MIT/Apache-2.0 | hecho |
| GOB-05 | Proceso RFC documentado (`docs/RFC/README.md`) | hecho (v0.0.2) |
| GOB-06 | Política de versiones: 0.0.x → 0.1 → 1.0 | hecho (Sprint 6, gates de promoción) |
| GOB-07 | Línea de congelación: v1.1 y qué puede cambiar | hecho (Sprint 7, compatibilidad, RFC y ruptura mayor definidos) |
| GOB-08 | Revisión de compatibilidad antes de cada minor | hecho para `0.1.0` (CLI-CONTRACT, auditoría y gates multiplataforma) |
| GOB-09 | Archivo histórico de specs por versión | pendiente |
| GOB-10 | Plantilla de release notes | hecho (Sprint 7, Keep a Changelog + compatibilidad y validación) |
| GOB-11 | Registro de decisiones (`DECISIONS.md`) | hecho (Sprint 7, IDs/estados/fechas y enlaces comprobados) |
| GOB-12 | Comité de revisión (autorevisión documentada) | hecho (APTO condicionado a gates del cierre y del tag `v0.1.0`) |

---

## Orden de ejecución recomendado (hecho y por venir)

- **v0.0.2 — «sin ImageMagick, con oficio»** ✅: RFC-0001 (PNG nativo, FIG-05/REN-03),
  RFC-0002 (guionado, TIP-09/10), RFC-0003 (kerning y anchos AFM, TIP-08/30),
  RFC-0005 (notas HTML, OUT-04), proceso RFC (GOB-05).
- **v0.0.3 — «de papel a publicación»** ✅: RFC-0004 (citas y bibliografía),
  RFC-0007 (PDF navegable: bookmarks, enlaces, Info), OUT-05 (HTML autocontenido),
  TIP-11/16, QA-11.
- **v0.0.4 — «PDF navegable y citas»** ✅ (Sprint 2): BIB-02/03/04/09, PDF-05/06/07/14,
  TIP-11/16, OUT-05, QA-11.
- **v0.0.5 — «documento que se lee»** ✅ (Sprint 3): PDF-04a/b (Flate), REN-07,
  PDF-09a/b (tagged), PDF-10 (PDF/A-2b), PDF-08 (XMP), TIP-33/34 (TrueType
  incrustada), PDF-12 (ToUnicode), OUT-06/06b (EPUB 3, RFC-0008).
- **v0.0.6 — «herramientas»** ✅ (Sprint 4): HER-03/04/05/06 (check/fmt/watch/init),
  HER-12..15 (LSP: completion, diagnósticos, definición, formato), HER-17/18
  (TextMate y tree-sitter), HER-20 (pre-commit), ING-07 (CI).
- **v0.0.7 — «plantillas y matemática»** (Sprint 5): PLA-07..09, PLA-13/15/16,
  MAT-06/07/09/13, TAB-05/07/11.
- **v0.0.8 — «madurez»** (Sprint 6): profile release LTO, corpus QA-12,
  verificación de referencias y política SemVer.
- **v0.0.9 — «calidad de contribución»** (Sprint 7): gates Rust MSRV/stable,
  cobertura y validación robusta, docs, corpus inválido y políticas GOB; [release
  publicada](https://github.com/omarPVP123131/Durero/releases/tag/v0.0.9) después
  de CI verde en `main` y en el tag.
- **v0.0.10 — «adopción y experiencia de autoría»** ✅ (Sprint 8): materiales,
  starters, VS Code/LSP, preview local y contenedor reproducible; [release
  publicada](https://github.com/omarPVP123131/Durero/releases/tag/v0.0.10) con
  tarball y checksum después de CI verde en `main` (#27) y el tag (#28).
- **v0.1.0 — «beta/maduro»**: contrato, migración y gates multiplataforma completos
  y aprobados (CI #35/#36); promoción expresamente autorizada. Falta el commit de
  cierre versionado, su CI en `main` y el CI del tag `v0.1.0`, que condiciona la
  publicación automática del GitHub Release con tarball/checksum.
