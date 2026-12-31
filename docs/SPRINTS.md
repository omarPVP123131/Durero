# Durero — plan de sprints

> El roadmap (`docs/ROADMAP.md`) conserva el inventario histórico de fases. Los
> Sprints 1–9 se documentan tal como se ejecutaron. **Desde Sprint 10**, cada
> sprint contiene exactamente **5 fases**, se ejecuta fase por fase y cada fase
> termina en un commit independiente; se entrega el sprint completo para
> aprobación antes de comenzar el siguiente. Las dependencias se anotan y se
> respetan; una fase no se marca «hecho» sin su criterio y prueba.
>
> **Regla de oro**: un sprint se cierra cuando sus 5 fases tienen criterio de
> aceptación cumplido, pruebas en verde y arnés sin fallos. Los gates de release
> siguen siendo independientes y un fallo detiene la promoción.
>
> **Leyenda de estado**: `hecho` · `en curso` · `pendiente`.

## Cómo se prueba (común a todos los sprints)

| compuerta | comando | debe dar |
|---|---|---|
| pruebas por crate | `cargo test -p <crate>` | todo `ok` |
| pruebas del binario | `cargo test -p durero-cli` | todo `ok` |
| conformidad | `./conformance/conformance.sh` | `arnes: N conformes, 0 fallos` |
| avisos | `cargo check --workspace` | 0 warnings |
| determinismo | mismo `.dur` dos veces → `cmp` | idéntico byte a byte |
| ejemplos | `durero examples/*.dur` | exit 0, PDF y HTML |

Cada fase añade al menos **una** prueba (unidad en el crate que toca, o un caso
nuevo en `conformance/cases/`).

---

## Sprint 1 — «Oficio y compuertas» (11 fases) · **CERRADO** · v0.0.3

Todas independientes: distintos archivos o funciones; ninguna necesita a otra.

| # | Fase | Qué se hizo | Criterio de aceptación | Prueba |
|---|---|---|---|---|
| 1 | **LEN-15** | Aviso `W0100` «¿quisiste decir `section`?» para palabras clave mal escritas (distancia ≤ 2, umbral por longitud); `ParseError.hint` | `seccion Uno` → aviso con sugerencia `section`; prosa normal sin aviso; el `.dur` sigue compilando | `durero_doc::tests::sugerencias_de_palabras_clave` + `aviso_w0100_de_palabra_mal_escrita_no_bloquea` (integración) |
| 2 | **VER-20** | Etiquetas duplicadas → `D0900` con la línea de la primera definición | `label x` dos veces falla con `etiqueta duplicada` y no emite PDF | `etiquetas_duplicadas_se_detectan` + arnés `cases/error/etiqueta-duplicada.dur` |
| 3 | **VER-21** | Aviso `W0101` si `figure` declara `source` y el archivo no existe | `source x.png` ausente → aviso, el documento compila y la figura sale solo con rótulo | manual + `figure-sin-imagen.dur` del arnés (ya existente, sigue verde) |
| 4 | **QA-03** | Fuzz determinista del parser con LCG: 400 documentos basura, nunca pánico | el test termina en verde en < 1 s | `durero_doc::tests::fuzz_el_parser_nunca_entra_en_panico` |
| 5 | **ING-10** | Pruebas unitarias `#[cfg(test)]` en los 5 crates | hay tests en `doc` (3), `synth` (2), `verify` (2), `pdf` (4 + …), `cli` (integración 21) | `cargo test -p <crate>` por crate |
| 6 | **OUT-12** | `durero --check`: verifica y **no** emite artefactos | exit 0, sin `.pdf` ni `.html`, mensaje `--check` | `check_no_emite_artefactos` |
| 7 | **HER-08** | `durero --stats`: palabras, párrafos, encabezados, figuras, tablas, ecuaciones, listas, páginas, interps, contratos | aparece la línea `[stats] …` con los conteos | `stats_y_timings_y_version` |
| 8 | **HER-24** | `durero --timings`: milisegundos por fase (parse, synth, verify, html, pdf, total) | la salida tiene `[time] parse` y `[time] total` | `stats_y_timings_y_version` |
| 9 | **HER-10** | `durero pdfinfo <archivo.pdf>`: versión, bytes, páginas, fuentes, imágenes | `páginas: 1`, `fuentes: 9`, lista de fuentes | `pdfinfo_cuenta_paginas_y_fuentes` |
| 10 | **HER-23** | Color ANSI en `[ok]` solo si stdout es terminal; `--no-color` y `NO_COLOR` lo apagan | con `--no-color` no hay `\x1b[`; en tubería tampoco | manual + (los tests corren en tubería: sin color) |
| 11 | **ING-21** | Versión única: `--version`, ayuda, HTML y pies del PDF toman `CARGO_PKG_VERSION` | `durero --version` → `durero 0.0.2 …`; el HTML dice `Verificación (Durero 0.0.2, Ábada rc.1)` | `stats_y_timings_y_version` |

**Cierre Sprint 1**: `cargo test` 3+2+2+4+21 = 32 pruebas en verde; arnés **27/27**;
`cargo check --workspace` 0 avisos; ejemplos intactos.

> **Nota de honestidad**: la versión se había subido a 0.0.2 en la ronda
> anterior; este sprint no la cambia (es la misma línea). El tag v0.0.3 se pone
> al cerrar el sprint.

---

## Sprint 2 — «PDF navegable y citas» (12 fases) · **CERRADO** · v0.0.4

Depende de Sprint 1 solo en que `pdfinfo` y `--check` ya existen (herramientas
de verificación del propio sprint). Las fases entre sí: independientes.

| # | Fase | Qué se hizo | Criterio de aceptación | Prueba |
|---|---|---|---|---|
| 12 | **PDF-07** | `/Info` con Title/Author/CreationDate/Producer | `pdfinfo`/visores muestran título y autor | test de integración que busca `/Title` en el PDF |
| 13 | **PDF-05** | Enlaces internos: `{ref}` y `[texto](url)` como `/Annots /Link` | un `{ref:sec:x}` produce `/Subtype /Link` con `/Dest` a la página de la sección | test: PDF contiene `/Subtype /Link` y `/Dest [` |
| 14 | **PDF-06** | `/Outlines` con un nudo por encabezado | el PDF tiene `/Outlines` con `/Title (…section…)` | test: contiene `/Outlines` y `/First` |
| 15 | **PDF-14** | Enlaces externos `/URI` clicables | `[portix](https://…)` → `/S /URI /URI (https://…)` | test |
| 16 | **BIB-02** | `[@clave]` + bloque `references … end` (RFC-0004) | documento de prueba con 2 claves: cita en el texto y lista final | arnés caso ok + unit |
| 17 | **BIB-03** | Citing APA: `(Autor, año)` | en `template apa`, `[@x]` → «(Pérez, 2024)» | unit |
| 18 | **BIB-04** | Citing IEEE: `[1]` por orden de aparición | en `ieee`, dos citas → `[1]`, `[2]` y referencias ordenadas | unit |
| 19 | **BIB-09** | Cita a clave inexistente → `D0x` | error con la línea | arnés error |
| 20 | **OUT-05** | HTML `--embed` con imágenes en data URI | el HTML no tiene `src="figs/…"` sino `src="data:image/png;base64,…"` | test |
| 21 | **TIP-11** | Control de líneas viudas/huérfanas en párrafos | una línea suelta al final/inicio de columna se evita (métrica) | unit `break_lines` |
| 22 | **TIP-16** | Inspector tipográfico: cuenta ríos/viudas/huecos | `--typography-report` imprime conteos | manual/test |
| 23 | **QA-11** | Determinismo en CI: dos builds → `cmp` | script `tools/check-determinism.sh` | script en verde |


**Cierre Sprint 2** (v0.0.4): `cargo test` **43** pruebas en verde (integ 27, doc 6, pdf 6,
synth 2, verify 2); arnés **29 conformes / 0 fallos** (25 casos: 11 ok + 14 error, + 4 ejemplos; 2 casos nuevos:
`citations-bibliography.dur` y `citation-without-reference.dur`); `tools/check-determinism.sh` **30 archivos idénticos byte a byte**;
`bash tools/check-all.sh` → `check-all: OK` (ya con `pipefail`); ejemplos 4/4.

| # | Fase | Hecha en | Prueba que la respalda |
|---|---|---|---|
| 12 | PDF-07 `/Info` | `emit` (objeto `/Info` + trailer) | integ `pdf_navegable_enlaces_marcadores_e_info` (`/Title`, `/Author`, `/CreationDate`, `/Producer`) |
| 13 | PDF-05 `{ref}` → `/Dest` | `Seg::Ref`, `AnchorPos`, anotación `/Dest` | misma integración (`/Dest [`), fitz abre el enlace a la página 1 |
| 14 | PDF-06 `/Outlines` | `emit` (raíz + nudo por `numbering.toc`) | misma integración (`/Outlines`, `/PageMode /UseOutlines`, `/Title (1  Introduccion)`), fitz `get_toc()` = 2 nudos |
| 15 | PDF-14 `/URI` | `Seg::Link` → `/A <</S /URI …>>` | misma integración (`/S /URI /URI (https://portix.example/docs)`), fitz 3 enlaces |
| 16 | BIB-02 `[@clave]` + `references` | `durero-doc` (`Cite`, `ReferencesBlock`), HTML y PDF | `durero_doc::tests::citas_se_numeran_por_aparicion_y_orden_apa_alfabetico` + arnés `citations-bibliography.dur` |
| 17 | BIB-03 APA | `cite_display`/`references_ordered` | integ `plantilla_apa_e_ieee_cambian_la_cita` (`(Pérez, 2024)`) |
| 18 | BIB-04 IEEE | idem `[n]` por aparición | misma integ + unit (`cite_order`, `cite_num`) |
| 19 | BIB-09 clave inexistente → `D0901` | `check_citations` antes de numerar; CLI sale 1 | integ `cita_sin_referencia_es_d0901` + arnés `cases/error/citation-without-reference.dur` |
| 20 | OUT-05 `--embed` | `data_uri` + base64 propio en `durero-cli` | integ `embed_convierte_figuras_en_data_uri` |
| 21 | TIP-11 viudas/huérfanas | `break_lines_narrow` (runt final) | unit `tip11_evita_la_linea_final_con_una_palabra`, `tip11_no_toca_una_distribucion_sana` |
| 22 | TIP-16 inspector | `typography_report` + `--typography-report` | integ `informe_tipografico_no_cambia_el_pdf` + manual (`portix-magazine`: 3 pág., 51 líneas, 7 guionadas, 0 viudas) |
| 23 | QA-11 determinismo | `tools/check-determinism.sh`; `check-all.sh` con `pipefail` | script en verde: `determinismo: 30 archivo(s) idénticos byte a byte (0 fallos)` |

---

## Sprint 3 — «Documento que se lee» (12 fases) · **CERRADO** · v0.0.5 · 1 commit por fase

Todas independientes entre sí salvo donde se anota la dependencia blanda (la
fase 25 usa el módulo de la 24, pero cada una es su commit y se puede revertir
la 25 dejando la 24 en pie). Rama de trabajo: `main`.

| # | Fase | Qué hace | Criterio de aceptación | Prueba |
|---|---|---|---|---|
| 24 | **PDF-04a** | Módulo `zlib.rs`: deflate propio (bloques almacenados + Huffman fijo + LZ77, ventana 32 KiB) | `deflate(b)` devuelve un stream zlib válido; un `inflate` de prueba recupera el original en 200 casos LCG | unit `zlib::tests::roundtrip` + vector zlib conocido |
| 25 | **PDF-04b** | Flate en streams de contenido de página (`/Filter /FlateDecode`) | el PDF de la revista baja de tamaño y `/Filter /FlateDecode` aparece en los contenidos | integración `flate_comprime_los_contenidos` + medido |
| 26 | **REN-07** | Medición del ahorro de Flate: `durero pdfinfo` informa `contenido: N B → M B (−X %)` | informe de tamaño por corrida; cifras reales | `pdfinfo` sobre la revista + script `tools/bench-size.sh` |
| 27 | **PDF-09a** | Tagged PDF: `/StructTreeRoot`, `/MarkInfo <</Marked true>>`, `/StructElem` de documento y encabezados (H1–H3), `BDC/EMC` en el contenido | el PDF declara `/MarkInfo` y el catálogo lleva `/StructTreeRoot`; el texto no cambia | integración `pdf_etiquetado_declara_estructura` |
| 28 | **PDF-09b** | StructElem de párrafos, listas, tablas, figuras y notas al pie + `ParentTree` | cada `BDC` del contenido apunta a un `/StructElem` existente | unit/integ con conteo `BDC` = `StructElem` |
| 29 | **PDF-10** | PDF/A-2b básico: `/OutputIntent` sRGB, `/ID` en el trailer, sin transparencias, fuentes base + `/Metadata` | `durero pdfinfo` y fitz aceptan el PDF; claves de PDF/A presentes | integración `pdf_a_declara_output_intent_y_id` |
| 30 | **PDF-08** | XMP `/Metadata` determinista (dc:title, dc:creator, xmp:CreateDate del `.dur`) | el PDF lleva el paquete XMP y no depende del reloj | integración + determinismo |
| 31 | **TIP-33** | Lector de fuentes TrueType (`.ttf`): tablas `head/hhea/hmtx/cmap/glyf/loca/maxp`, anchos y cmap Unicode | `Ttf::parse(bytes)` da unidades/em, ascendente, descendente y ancho de `A` exactos | unit `ttf::tests::lee_liberation_sans` (fuente del sistema si existe) + vector embebido |
| 32 | **TIP-34** | Subset de TrueType incrustado: `/Type /Font /Subtype /TrueType` con `/FontFile2`, `/Widths`, `/FirstChar/LastChar`, `/ToUnicode` CMap | una fuente `.ttf` del sistema se incrusta y el texto se copia bien (`ToUnicode`) | integración `fuente_truetype_incrustada_con_tounicode` |
| 33 | **PDF-12** | `ToUnicode` para las 9 fuentes base (WinAnsi → Unicode) para copiar bien `—`, `–`, `«»`, `€` | `pdfinfo --tounicode` lista los mapas; el texto copiado de un PDF base es correcto | unit de tabla WinAnsi→Unicode + integración |
| 34 | **OUT-06** | EPUB 3 desde `book`: `mimetype` (stored) + `META-INF/container.xml` + `OEBPS/content.opf` + `nav.xhtml` + un XHTML por sección; ZIP propio (stored) | `durero libro.dur --epub` produce un zip con `mimetype` primero y sin compresión | integración `epub_tres_archivos_minimos` + `unzip -l` |
| 35 | **OUT-06b** | EPUB con imágenes y CSS de la plantilla; `nav.xhtml` con el índice real | el EPUB abre y contiene figuras; `unzip -l` lista `OEBPS/images/…` | integración `epub_incluye_figuras` |

> Nota: el desglose numérico (24…35) fue el orden de los commits; cada fila
> es **un commit** con su prueba (`b666b12` docs, `5fe9d9d` 24, `32a9dda` 25,
> `4ff1ef2` 26, `8e123b2` docs, `33148a3` 27, `f2c2430` 28, `193f92e` 29,
> `8e7f91a` 30, `4fb7ff7` 31, `be2aca1` 32, `c1ffa8f` 33, `59a0644` 34,
> `59db577` 35) y el cierre va en commit aparte.

**Cierre Sprint 3** (v0.0.5): `cargo test --workspace` **66** pruebas en verde
(unit 29: cli 2, doc 6, pdf 17, synth 2, verify 2; integración 37); arnés
**29 conformes / 0 fallos**; `tools/check-determinism.sh` **30 archivos
idénticos byte a byte**; `cargo check --workspace` 0 avisos; ejemplos 4/4.

## Sprint 4 — «Herramientas» (12 fases) · **CERRADO** · v0.0.6 · 1 commit por fase

Todas independientes entre sí (la 37 `fmt` la reutilizan la 43 LSP-formato y la
47 pre-commit, pero cada una es su commit y se revierte sola). Rama: `main`.
Nota: en este sandbox no hay `rustfmt`/`clippy` instalados (`cargo fmt` no
existe); por eso ING-08/09 quedan fuera del sprint y su sitio lo ocupan
herramientas de verdad probables aquí.

| # | Fase | Qué hace | Criterio de aceptación | Prueba |
|---|---|---|---|---|
| 36 | **HER-03** | `durero check <doc.dur>`: subcomando, alias de `--check` (verifica y no emite artefactos) | `durero check x.dur` sale 0 con `[ok] comprobado`, sin crear pdf/html; con error sale 1 | integración `subcomando_check_verifica_sin_emitir` |
| 37 | **HER-04** | `durero fmt <doc.dur>`: formateador propio idempotente (`--check` para solo comprobar) | `fmt(fmt(x)) == fmt(x)`; una línea con espacios sobrantes queda normalizada; `--check` sale 1 si cambiaría | unit `fmt_es_idempotente` + integración `fmt_normaliza_y_es_idempotente` |
| 38 | **HER-05** | `durero watch <doc.dur> --out dir [--times N]`: recompila al cambiar el archivo (sondeo mtime) | con `--times 2` recompila dos veces y sale; imprime `[watch]` por vuelta | integración `watch_recompila_al_cambiar` |
| 39 | **HER-06** | `durero init [dir]`: crea proyecto nuevo con `main.dur` de plantilla y `README.md` | en dir vacío crea `main.dur` que compila (`durero main.dur --check` sale 0) | integración `init_crea_un_documento_que_compila` |
| 40 | **HER-12** | LSP (JSON-RPC stdio): `durero lsp` con `initialize` y `textDocument/completion` (palabras clave) | tras `initialize`, una petición `completion` devuelve las palabras clave | integración `lsp_completion_devuelve_palabras_clave` |
| 41 | **HER-13** | LSP: `publishDiagnostics` al abrir/cambiar (errores del parser con línea) | `didOpen` de un `.dur` roto → notificación `publishDiagnostics` con `severity 1` y línea | integración `lsp_diagnostico_en_linea` |
| 42 | **HER-14** | LSP: `textDocument/definition` para `{ref:etiqueta}` → la línea del `label` | `{ref:sec:x}` lleva a la línea del `label sec:x` | integración `lsp_definicion_de_etiqueta` |
| 43 | **HER-15** | LSP: `textDocument/formatting` → devuelve el documento formateado por `fmt` | el texto devuelto == `durero fmt` | integración `lsp_formato_al_guardar` |
| 44 | **HER-17** | Syntax highlighting TextMate: `editors/vscode/durero.tmLanguage.json` + `package.json` con `languages`/`grammars` | JSON válido; el grammar declara los 14 keywords del lenguaje | test unit del JSON (parseo propio) en `durero-cli` |
| 45 | **HER-18** | Gramática Tree-sitter: `editors/tree-sitter-durero/grammar.js` + `queries/highlights.scm` + `corpus` | `node -e "require('./grammar.js')"` no falla y la gramática declara las reglas base | test con `node --check` si hay node; si no, salta |
| 46 | **ING-07** | CI en GitHub Actions: `.github/workflows/ci.yml` (check + test + arnés + determinismo) | YAML válido con los pasos `check-all`; se valida con un parser mínimo de claves | test unit `ci_yaml_tiene_los_pasos` |
| 47 | **HER-20** | Hook de pre-commit `tools/hooks/pre-commit`: `fmt --check` + `check` sobre los `.dur` tocados | ejecutado sobre un `.dur` sin formatear sale 1; formateado sale 0 | integración `pre_commit_falla_si_no_formateado` |

> Nota: cada fila es **un commit** con su prueba. El cierre de sprint (tag,
> CHANGELOG, ROADMAP) va en commit aparte, como en los sprints 2 y 3.

**Cierre Sprint 4** (v0.0.6): `cargo test --workspace` **87** pruebas en verde
(unit 41: cli 14, doc 6, pdf 17, synth 2, verify 2; integración 46); arnés
**29 conformes / 0 fallos**; `tools/check-determinism.sh` **30 archivos
idénticos byte a byte**; `cargo check --workspace` 0 avisos; `check-all: OK`.
Commits: `4bbca70` docs, `0c36cb0` 36, `9658684` 37, `bd8d76a` 38, `dbe31ef` 39,
`d630065` 40, `667ffcb` 41, `7e33761` 42, `051ac47` 43, `46806a2` 44, `6e9834e` 45,
`90c1ff3` 46, `4763429` 47.

## Sprint 5 — «Plantillas y matemática» (12 fases) · completado · 1 commit por fase

Alcance: `PLA-07..09`, `PLA-13`, `PLA-15/16`, `MAT-06/07/09/13`, `TAB-05/07/11`.
**Independencia:** ninguna fase exige otra fase del sprint; cada criterio es
comprobable en su propio commit. Las ampliaciones `.dur` conservan la gramática
v1.0 congelada y se expresan en bloques/atributos ya permitidos o requieren RFC
antes de tocarla.

| # | Fase | Qué hace | Criterio de aceptación | Prueba |
|---|---|---|---|---|
| 48 | **PLA-07** | `template slides`: plantilla de presentación panorámica | PDF con MediaBox 960×540 (16:9), tipografía grande y una sección nivel 1 por página; HTML con `template-slides` y `@page` 16:9 | integración `template_slides_emite_pdf_16_9_y_una_pagina_por_seccion` |
| 49 | **PLA-08** | `template poster`/`poster-a0`/`poster-a1`: lienzo de póster A0/A1 | A0 841×1189 mm y A1 594×841 mm exactos en PDF (MediaBox) y HTML (`@page`); A0 es el alias por defecto de `poster` | integración `poster_tamanos_a0_a1` |
| 50 | **PLA-09** | `template letter`/`memo` | ambas plantillas aceptan parseo, título/byline y estilos de carta legibles; PDF no altera contenido ni verificación | integración `letter_y_memo_renderizan` |
| 51 | **PLA-13** | tema visual seleccionable por plantilla con `--theme light|dark` | temas claro/oscuro cambian CSS y paleta/fondo PDF, sin cambiar los valores verificados; tema inválido sale 1 | integración `theme_dark_cambia_paleta_sin_cambiar_valores_verificados` |
| 52 | **PLA-15** | geometrías A5/B5 y `--page-size` | PDF `/MediaBox` coincide con tamaño solicitado y HTML `@page`; A4 por defecto sin cambios | integración `page_size_a5_b5_y_a4_default` |
| 53 | **PLA-16** | márgenes configurables con `--margin <pt>` | margen uniforme de 1–200 pt aplicado a composición PDF y `@page` HTML; inválido sale 1; sin flag se conservan márgenes de plantilla | integración `margin_cli_aplica_y_rechaza` |
| 54 | **MAT-06** | `aligned`, `bmatrix`, `pmatrix` | parser/síntesis preservan filas, alinean `&`, delimitadores y celdas; PDF y HTML muestran disposición coherente | unit math + integración `aligned_y_matrices_renderizan` |
| 55 | **MAT-07** | numeración de ecuaciones por sección `(2.1)` | contador reinicia al cambiar sección; `{ref}` resuelve al mismo número mostrado | integración `ecuaciones_numeradas_por_seccion` |
| 56 | **MAT-09** | delimitadores matemáticos escalados `\left/\right` | delimitadores de apertura/cierre rodean la altura del contenido; faltante/mal emparejado es diagnóstico, no panic | unit layout + integración `left_right_escalados_y_diagnosticados` |
| 57 | **MAT-13** | párrafos `[theorem]`, `[lemma]`, `[definition]` (RFC-0009) | contadores independientes por tipo reinician por sección; label/ref muestra el mismo rótulo en HTML/PDF/EPUB, sin keyword reservada | unit `teoremas_lemmas_definiciones_se_numeran_por_seccion` + integración `teoremas_y_definiciones_numerados` |
| 58 | **TAB-05** | `caption` y `source` en `table` (RFC-0010) | salida semántica `<caption>Tabla N.</caption>` + fuente; contador de tablas independiente de figuras; PDF/HTML/EPUB | unit tabla metadatos + integración `tabla_caption_y_source` |
| 59 | **TAB-07 + TAB-11** | repetir `thead` en PDF/HTML y alineación decimal con `---.---` (RFC-0011) | tabla de 100 filas supera 2 páginas; el texto de cabecera aparece en cada página PDF; separadores decimales comparten eje en PDF/HTML | integración `tabla_larga_repite_cabecera_y_alinea_decimales` |

**Cierre técnico Sprint 5:** `cargo check --workspace` correcto; `cargo test
--workspace` **104 pruebas en verde** (CLI 14 unit + 58 integración, doc 11, PDF
17, synth 2, verify 2); arnés **29 conformes / 0 fallos**; determinismo
**30 artefactos idénticos byte a byte**. La integración con PNG se ejecutó con
ImageMagick fuera de `PATH`. Commits por fase: 48 `b9c2a17`, 49 `7735a6f`, 50
`2d10e27`, 51 `3a11835`, 52 `6dae652`, 53 `d79dcb3`, 54 `9e3f86b`, 55
`a584a2b`, 56 `6a05dbf`, 57 `ebe258c`, 58 `fcfe6bd`, 59 `23579ce`.

> Cada fase se cerró con **un commit aislado**. El cierre de Sprint 5 queda en
> commit aparte (CHANGELOG, ROADMAP, versión `v0.0.7`, tag y tarball), sin mezclar
> trabajo de fases; las publicaciones remotas se hacen desde ese cierre.

## Sprint 6 — «Madurez» (12 fases) · 12/12 implementadas · v0.0.8

Cada fase es independiente y lleva una prueba repetible. **Estado histórico de Sprint 6:** la integración usaba el checkout hermano `../abada-src` en `v1.0.0-rc.1`. Desde la implementación de ADR-0004, CI descarga y verifica por SHA-256 el ejecutable oficial; Cargo ya no compila las fuentes de Ábada.

| # | Fase | Qué hace | Criterio de aceptación | Prueba |
|---|---|---|---|---|
| 60 | **ING-12** | Perfil release con LTO y `strip` | binario `durero` menor de 5 MB | `tools/check-release-size.sh` |
| 61 | **ING-16** | Cobertura de líneas con umbral ≥ 80 % | CI instrumenta el workspace Durero completo, guarda LCOV y falla bajo 80 %; Ábada se ejecuta como proceso externo no instrumentado | `tools/check-coverage.sh` (`cargo llvm-cov --workspace --all-targets --fail-under-lines 80`) |
| 62 | **ING-17** | Documentación Rust generada limpia | `cargo doc --workspace --no-deps` sin warnings y compuerta reproducible en CI | `tools/check-docs.sh` |
| 63 | **ING-24** | Política SemVer explícita | reglas de cambio público documentadas para 0.0.x, 0.1.x y 1.x; binario y lenguaje quedan versionados por separado | `tools/check-versioning-policy.sh` |
| 64 | **QA-05** | Fuzz determinista de PNG/JPEG truncados | bytes truncados/alterados nunca causan panic ni lecturas fuera de rango | unit `img::tests::fuzz_truncados_y_bytes_arbitrarios_no_panean` (prefijos + 2.048 casos LCG) |
| 65 | **QA-12** | Corpus de regresión de 50 documentos | 25 casos existentes de conformidad + 25 `.dur` nuevos variados; CI verifica los 50 y espera las salidas previstas | `tools/check-corpus.sh` + `./conformance/conformance.sh` |
| 66 | **QA-15** | Validación externa de PDFs | PDFs de todos los ejemplos pasan `qpdf --check` y `mutool info`; CI instala `qpdf`/`mupdf-tools` | `tools/check-pdf-integrity.sh` |
| 67 | **REN-04** | Banco de benchmarks sin dependencias nuevas | cinco rondas por ejemplo, mediana/mínimo/máximo por fase, número de versión y commit; CI conserva CSV | `tools/benchmarks.sh` → `target/benchmarks.csv` |
| 68 | **REN-05** | Medir binario optimizado con LTO | reporte Markdown con tamaño binario, toolchain, commit y latencias de cinco rondas; CI lo publica como artefacto | `tools/bench-release.sh` → `target/release-benchmark.md` |
| 69 | **DOC-06** | Quickstart probado de cero a salida | copia comandos documentados, crea proyecto, verifica y genera HTML/PDF no vacíos | `tools/check-quickstart.sh` |
| 70 | **DOC-10** | Tabla de diagnósticos `D0xxx`/`E0xxx` | catálogo Durero/Ábada cotejado contra fuentes fijadas; ningún código emitido queda sin entrada | `tools/check-diagnostics-doc.sh` |
| 71 | **GOB-06** | Política de versiones `0.0.x → 0.1 → 1.0` | promociones con gates explícitos, revisión de compatibilidad y changelog; lenguaje/binario versionados por separado | `tools/check-versioning-policy.sh` |

**Orden de commits:** cada fila se implementa y valida por separado; el cierre
integra changelog, roadmap, versión y estado de CI, sin mezclar código de fase.

**Validación local Sprint 6:** `cargo test --workspace --locked` (**105/105**),
`bash tools/check-all.sh` (**OK**), arnés **29/29**, determinismo **30/30**,
corpus **50 documentos**, cobertura **87.50 %** (8,040/9,189 líneas), `cargo doc`
sin warnings, release **2,623,920 B** y benchmarks de cinco rondas. El workflow
instala `qpdf`/`mupdf-tools` y ejecuta todos los gates desde un checkout limpio.
Nota histórica al cierre local: entonces el sandbox no tenía esas herramientas y
faltaba autorización de publicación. Posteriormente, QA-15 se ejecutó en GitHub
Actions; la validación externa quedó cubierta en las ejecuciones verdes de Sprint 7.

Commits por fase: 60 `a6d1f90`, 61 `46a487f`, 62 `68f40ef`, 63 `5cc247f`, 64
`980056e`, 65 `ccd2b88`, 66 `7b8db87`, 67 `2aaf5d0`, 68 `02ae4ec`, 69 `2c56f4f`,
70 `2331171`, 71 `3084c5d`. CI/docs transversales: `3670833`, `7c7a371`,
`8295d84`, `c7a115e` (el último activa el límite de tamaño en el workflow).

---

## Sprint 7 — «Calidad de contribución» (12 fases) · CERRADO · v0.0.9

Alcance aprobado: ING-08/09/11/14/15, QA-04/13, DOC-07/13 y GOB-07/10/11.
Cada fila se cierra con un commit aislado; las fases de tooling agregan compuertas
al workflow sin duplicar ni debilitar los gates ya vigentes. Se fija Rust 1.85.1
como MSRV y toolchain reproducible; las versiones futuras se prueban en matriz.

| # | Fase | Qué hace | Criterio de aceptación | Prueba / estado |
|---|---|---|---|---|
| 72 | **ING-08** | Formatear el workspace y exigir rustfmt en CI | `cargo fmt --check` pasa para los crates del workspace Durero; no hay checkout externo de Ábada que formatear | formateo + test estático del workflow; **hecho** |
| 73 | **ING-09** | Clippy estricto en CI | `cargo clippy --workspace --all-targets --locked -- -D warnings` pasa | gate CI + ejecución local limpia; **hecho** |
| 74 | **ING-11** | Política de dependencias y licencias | `cargo +stable deny check` pasa: advisories, licencias, fuentes y versiones duplicadas | `deny.toml` y gate CI (`cargo-deny` 0.22.3); Ábada es un asset runtime SHA-pinned; **hecho** |
| 75 | **ING-14** | Toolchain de Rust fijado | `rust-toolchain.toml` fija 1.85.1 y componentes rustfmt/Clippy | `tools/check-toolchain.sh` + `cargo check --workspace --locked`; **hecho** |
| 76 | **ING-15** | Matriz MSRV/estable | compilar y probar el workspace locked en Rust 1.85.1 y stable | matriz Actions; `check-msrv.sh` valida los seis manifiestos; check local en ambas toolchains; **hecho** |
| 77 | **QA-04** | Corpus duradero de entradas `.dur` inválidas | 14 fixtures cubren parser y validaciones semánticas; cada uno da diagnóstico/error, no panic ni artefactos | `tools/check-malformed-corpus.sh`, integrado a `check-all.sh`; **hecho** |
| 78 | **QA-13** | Estrés de composición de 1,000 párrafos | documento sintético compila y emite HTML/PDF en release, 3 rondas con umbral de 60 s | `tools/check-stress-1000.sh` integrado en `check-all.sh`; reporte CI; **hecho** |
| 79 | **DOC-07** | Manual de usuario organizado por plantilla | manual `docs/TEMPLATES.md` cubre propósito, opciones y límites de los 10 perfiles | `tools/check-template-manual.sh` coteja todos los nombres/alias contra `Template::from_name`; **hecho** |
| 80 | **DOC-13** | Guía de contribución | toolchain, dependencias, gates, PR, commits y pruebas documentados | `tools/check-contributing.sh` coteja instrucciones clave con CI; **hecho** |
| 81 | **GOB-07** | Línea de congelación de lenguaje v1.1 | SPEC §13 fija base v1.0/v1.1, invariantes, extensiones compatibles por RFC y ruptura v2.0 | `tools/check-freeze-policy.sh` coteja SPEC/VERSIONING/RFC; **hecho** |
| 82 | **GOB-10** | Plantilla de notas de versión | plantilla Keep a Changelog con cambios, seguridad, migración, CI y límites honestos | `tools/check-release-template.sh` valida secciones y gates; **hecho** |
| 83 | **GOB-11** | Registro de decisiones | 5 decisiones relevantes con registro fechado, estado, contexto, consecuencias y referencias | `tools/check-decisions.sh` valida IDs únicos y enlaces locales/RFC; **hecho** |

**Cierre verificado:** `cargo test --workspace --locked` pasó (105 pruebas).
La suite de `main` pasó en la [ejecución #11](https://github.com/omarPVP123131/Durero/actions/runs/50226568319)
y los gates del tag, incluida cobertura y matriz MSRV/stable, pasaron en la
[ejecución #12](https://github.com/omarPVP123131/Durero/actions/runs/50226867672).
La [GitHub Release v0.0.9](https://github.com/omarPVP123131/Durero/releases/tag/v0.0.9)
se publicó automáticamente con tarball de fuentes y checksum SHA-256.

---

## Sprint 8 — «Adopción y experiencia de autoría» (8 fases) · CERRADO · v0.0.10

Alcance aprobado: DOC-08/09/11/12, ECO-14/05 y HER-16/11. Las ocho fases están
implementadas con commits aislados. No se cambia la sintaxis ni la semántica
congelada de `.dur` v1.1. El commit de cierre prepara `v0.0.10`; el tag y la
publicación automatizada ocurren solo después de CI verde.

| # | Fase | Qué hace | Criterio de aceptación | Prueba / estado |
|---|---|---|---|---|
| 84 | **DOC-08** | Recetario con 30 recetas | 30 tareas numeradas con objetivo, comandos/ejemplos, resultado esperado y enlaces locales válidos; los bloques `.dur` se verifican en CI | `tools/check-cookbook.sh`; CI #15 verde; **hecho** |
| 85 | **DOC-09** | Guía de estilo y convenciones `.dur` | reglas normativas separadas de recomendaciones, coherencia con `SPEC.md` y enlaces comprobados | `docs/STYLE-GUIDE.md`; CI #16 verde; **hecho** |
| 86 | **DOC-11** | Tutorial de figuras y tablas | tutorial de cero a PDF/HTML con fuentes `.dur` compiladas en CI | `docs/TUTORIAL-FIGURAS-TABLAS.md`; `examples/tutorial/figures-tables.dur`; CI #17 verde; **hecho** |
| 87 | **DOC-12** | Guía de diseño de plantillas | geometría, color, tipografía y límites verificados contra perfiles existentes | `docs/TEMPLATE-DESIGN.md`; CI #18 verde; checker coteja los 10 perfiles con `params()`; **hecho** |
| 88 | **ECO-14** | Plantillas iniciales para usuarios | proyectos pequeños listos para `durero init`, con licencia, instrucciones y smoke test | `templates/`; `tools/check-starter-templates.sh` inicializa, verifica y compone los 3 starter; CI #19 verde; **hecho** |
| 89 | **HER-16** | Extensión VS Code | paquete instalable localmente con gramática y LSP; pruebas sin publicar a Marketplace | `editors/vscode/`; `tools/check-vscode-extension.sh` y smoke LSP; CI #20 verde; **hecho** |
| 90 | **HER-11** | Servidor local con recarga | vista previa de acceso local, recompilación tras cambios y prueba en directorio temporal | `durero serve`; `docs/LOCAL-PREVIEW.md`; `tools/check-serve.sh` prueba recarga, errores y límites de loopback; CI #21 verde; **hecho** |
| 91 | **ECO-05** | Contenedor reproducible | toolchain/dependencias fijados; CI construye la imagen y compila un ejemplo | `Dockerfile` con digests inmutables y Ábada fijada; `tools/check-container.sh` compila offline y verifica el starter dentro de la imagen; CI #25 verde; **hecho** |

**Cierre de versión:** `v0.0.10` publicada tras CI verde en `main` (#27) y en el
tag (#28), con tarball y checksum en la [GitHub Release](https://github.com/omarPVP123131/Durero/releases/tag/v0.0.10).

Detalle de alcance y secuencia: [`SPRINT-8.md`](SPRINT-8.md).

---

## Sprint 9 — «Preparación beta y contratos públicos» · FASES CERRADAS · promoción v0.1.0 autorizada

Las fases 92–99 y sus gates técnicos se cerraron; CI #35/#36 pasó en Linux,
Windows y macOS, con validación PDF externa. El commit de versión y el tag se
mantienen separados de los cambios de implementación. La publicación automática
requiere CI verde en el tag. Se conserva `.dur` v1.1 sin cambios.

| # | ID | Fase | Entregable / aceptación resumida | Estado |
|---|---|---|---|---|
| 92 | **GOB-08** | Auditoría de compatibilidad | `docs/COMPATIBILITY.md` clasifica CLI, API, formatos y diagnósticos | hecho (`d4fbb8d`) |
| 93 | **DOC-15** | Guía de migración beta | pasos 0.0.x→0.1.0 basados en cambios reales; enlaces verificados | hecho (`60eef40`) |
| 94 | **DOC-14** | Sitio de documentación | sitio estático generado reproduciblemente con Durero | hecho (`271b222`) |
| 95 | **ING-17** | Publicar documentación | CI verifica y publica el sitio estático con permisos mínimos | hecho (CI #35/#36; Pages publicado) |
| 96 | **ING-18** | Build en frío | tres builds limpios offline en `ubuntu-latest`, mediana/máximo y gate max <2 min | hecho (CI #35/#36; umbral aprobado) |
| 97 | **ING-22** | Aislar target | workflows/scripts respetan `CARGO_TARGET_DIR` personalizado | hecho (local y CI #35/#36) |
| 98 | **ING-23** | ADRs | registro técnico estructurado, fechado y validado | hecho (`tools/check-adrs.py`) |
| 99 | **GOB-12** | Revisión beta | autorevisión documentada y recomendación apto/no apto; sin tag | hecho (apto condicional; release sigue gateado por CI de tag) |

---

## Sprint 10 — «Contrato ejecutable de plantillas» (5 fases) · COMPLETADO PARA REVISIÓN

Diseño y seguridad de PLA-24 antes de iniciar implementación. RFC-0012 sigue en
borrador hasta aprobación expresa; no se agregó soporte `.durt` al binario ni se
publicó una versión. Cada fase tiene commit aislado:

| # | Fase | Resultado | Commit |
|---|---|---|---|
| 100 | Formato `.durt` v1 | Gramática de registros, ejemplo, esquema cerrado y diagnóstico localizado | `6fba4f1` |
| 101 | Contornos de fuentes | TTF y OTF de outlines TrueType `glyf/loca`; CFF/CFF2, colecciones y variables fuera | `f13ef64` |
| 102 | Seguridad y límites | Límites concretos, rutas locales contenidas, no ejecución/red y salida sin parciales | `4b17ef4` |
| 103 | Precedencia y backends | Herencia base → `.durt` → flags explícitos; mapeo compartido PDF/HTML | `8895fa4` |
| 104 | Pruebas y plan de implementación | Matriz multiplataforma, checker en `check-all` y secuencia de Sprints 11–15 | `1127721` |

**Validación:** `python3 tools/check-template-rfc.py`, `git diff --check` y
`CARGO_PROFILE_TEST_DEBUG=0 bash tools/check-all.sh` → **check-all: OK**; el
checker comprueba además el contrato de Sprint 10 durante CI.

**Continuidad:** el contrato aprobado se implementó en los Sprints 11–13,
con cinco fases y commits independientes por sprint. La distribución nativa de
`v0.1.0` sigue siendo una tarea separada pendiente de push autenticado y
CI/Assets verdes.

---

## Sprint 11 — «Parser `.durt` v1» · COMPLETADO

| Fase | Entrega | Commit |
|---|---|---|
| 105 | AST y diagnósticos localizados | `c21b969` |
| 106 | Parser `.durt` sin dependencias | `1c3b728` |
| 107 | Esquema cerrado y validación de tokens | `4acc14a` |
| 108 | Límites y rechazo de contenido no permitido | `aaf6a3a` |
| 109 | Fixtures, documentación y gates | `659eb1c` |

## Sprint 12 — «Carga segura y preflight `.durt`» · COMPLETADO

| Fase | Entrega | Commit |
|---|---|---|
| 110 | Opción `--template-file` y validación inicial | `5b81517` |
| 111 | Resolución segura de activos locales | `a8921fa` |
| 112 | Orden del preflight y pruebas de fallos | `dffe89a` |
| 113 | Staging y publicación con rollback | `19fe7a8` |
| 114 | Documentación y gates | `4f0f7e1` |

## Sprint 13 — «Tokens compartidos de plantilla» · COMPLETADO PARA REVISIÓN

| Fase | Entrega | Commit |
|---|---|---|
| 115 | Modelo compartido de overrides | `87b4a04` |
| 116 | Geometría y paleta PDF | `cd0b906` |
| 117 | Geometría y paleta HTML | `8ae626d` |
| 118 | Herencia de perfil y prioridad de flags | `e47323a` |
| 119 | Fixture compartido, documentación y gates | `95be22d` |

Sprint 13 fue aprobado. Sprint 14 («Regiones y flujo multipágina», fases 120–124) está completado para revisión: FASE-120 (`a9d2196`) modeló tokens tipados; FASE-121 (`4b5aced`) aplicó región body/columnas en PDF; FASE-122 (`ddc0edd`) añadió regiones de maestro y flujo por sección en PDF; FASE-123 (`24c926e`) los reflejó en HTML; FASE-124 (`5e0e88e`) cierra fixtures compartidos, docs y gates. Plan: [`SPRINT-14.md`](SPRINT-14.md). Cierre de Sprint 14 aprobado. Sprint 15 («Fuentes locales validadas», fases 125–129) se completó y aprobó el 2026-12-17: FASE-125 (`c4aab9f`) implementa preflight SFNT; FASE-126 (`efac59f`) incrusta subsets PDF por rol; FASE-127 (`d4f2da1`) publica activos HTML locales; FASE-128 (`b6b5963`) verifica rollback transaccional; FASE-129 (`29d1fce`) cierra documentación, fixtures y gates. Plan y cierre: [`SPRINT-15.md`](SPRINT-15.md). Sprint 16 («Bloques semánticos básicos», fases 130–134) fue aprobado y completado para revisión: FASE-130 (`98ecd92`) aceptó RFC-0013; FASE-131 (`4192c58`) añadió AST/parser; FASE-132 (`6b012ad`) dio render semántico; FASE-133 (`66cc282`) añadió código literal; FASE-134 (`9d8450e`) cerró fixtures, docs y gates (`check-all: OK`). No hay autorización de publicación. El plan aprobado de Sprint 17 se encuentra en [`SPRINT-17.md`](SPRINT-17.md); FASE-135 cerró con RFC-0014 aceptada y checker; FASE-136 cerró con RFC-0015 aceptada. FASE-137 está confirmada; FASE-138 se confirma con alcance replanificado para el núcleo `.durt` v2 compartido y FASE-139 queda cerrada técnicamente con la matriz Unicode, inspección PDF/Chromium y gates completos. El resto de RFC-0014 se distribuye en cuatro fases de diseño aprobadas (140–143), que quedan abiertas para ejecución después del cierre de Sprint 17. Shaping de escrituras complejas queda para una propuesta futura. No hay autorización de release/publicación.

---

## Sprint 17 — «Unicode base y sistema de diseño `.durt`» · AUTORIZADO · FASE-137/138/139 CONFIRMADAS

El usuario aprobó cinco fases con esta división: `.durt` v2 rico y texto Unicode
base en Sprint 17; shaping de escrituras complejas queda para Sprint 18 futuro,
sin alcance autorizado. El PDF Portix revisado es la línea de base del trabajo.
No hay release, tag ni publicación autorizados. El plan detallado está en
[`SPRINT-17.md`](SPRINT-17.md).

| Fase | Entrega | Estado |
|---|---|---|
| 135 | RFC-0014 para `.durt` v2: estilos reutilizables, selectores semánticos, layout y primitivas seguras | Completada; RFC aceptada, sin parser/render |
| 136 | RFC-0015 para Unicode PDF base, fallback y escrituras sin shaping complejo | Completada; RFC aceptada |
| 137 | PDF Unicode Type 0/CID, ToUnicode y fallback de fuentes para el corpus acordado | Confirmada (`7fb5fee`) |
| 138 | Parser/modelo `.durt` v2 y estilos/layout declarativos compartidos PDF/HTML | Confirmada con alcance replanificado; QA `check-all: OK` el 2026-12-17 |
| 139 | Showcase, fixtures, documentación y gates; cierre técnico sin promoción | Confirmada; matriz Unicode PDF/HTML, qpdf/MuPDF, extractor y gates en verde |

**Regla de avance:** RFC-0014 debe ser aceptada antes de FASE-136; RFC-0015 debe
ser aceptada antes de FASE-137. Cada fase añadirá pruebas y tendrá su propio
commit. Los scripts de shaping completo no se declaran conformes en Sprint 17.
La evidencia QA de FASE-138 y FASE-139 está en [`QA-FASE-138-2026-12-17.md`](QA-FASE-138-2026-12-17.md) y [`QA-FASE-139-2026-12-17.md`](QA-FASE-139-2026-12-17.md). El cierre replanificado de FASE-138 cubre solo el subconjunto explícito de `SPRINT-17.md`; RFC-0014 conserva el contrato objetivo.

### Continuación aprobada: cuatro fases de diseño (140–143)

El usuario aprobó la replanificación el 2026-12-17: las capacidades de RFC-0014
que exceden el subconjunto cerrado de FASE-138 quedan asignadas a este track.
Son cuatro fases numeradas, no un Sprint nuevo; con FASE-139 cerrada, FASE-140
queda abierta como siguiente ejecución. Cada fase tendrá pruebas, evidencia y
commit aislado. No se autoriza por ello tag, release ni publicación.

| Fase | Enfoque | Criterio de aceptación | Dependencia |
|---|---|---|---|
| 140 | **Slots, retículas y placements generales**: modelo de regiones/slots, selección/orden de columnas y spans parciales | Casos cover/body y una retícula de varias columnas verifican placements por label, `order`, `column` y `column_span`; PDF/HTML consumen el mismo modelo; overflow y colisión no se silencian | RFC-0014; cierre de FASE-139 |
| 141 | **Paridad visual verificable PDF/HTML**: fixtures de referencia y prueba real en navegador a tamaño de página | Showcase propio inspeccionado en PDF y navegador; geometría, color, tipografía y cajas dentro de tolerancias publicadas; capturas reproducibles y diferencias registradas, sin exigir saltos idénticos | FASE-140 |
| 142 | **Guardas editoriales y activos**: overflow, colisiones, contraste/legibilidad, accesibilidad y adornos de imagen local | Matriz positiva/negativa en ambos backends; diagnóstico medible para overflow/contraste; semántica/alt preservados; imagen decorativa local solo se acepta si tiene paridad y preflight seguro | FASE-141 |
| 143 | **Galería de diseños y cierre del track**: fixtures, documentación, guía de capacidades y gates | Galería ejecutable representa el subconjunto soportado; RFC/manual/documentación coinciden; `check-all`, fmt, Clippy, arnés y determinismo verdes; cierre técnico sin tag/release/publicación | FASE-142 |

FASE-140 se cierra con la evidencia `QA-FASE-140-2026-12-17.md`: placements
body por label/order, columna general y span parcial consumen el mismo modelo en
PDF/HTML; los spans fuera de retícula fallan antes de publicar y las pruebas PDF
comprueban flujo sin colisión. La inspección visual HTML/PDF a tamaño real queda
a cargo de FASE-141; esta aceptación no adelanta esa paridad. La siguiente fase
autorizada es FASE-141. No se crea tag, release ni publicación.

---

## Reglas para ejecutar las fases

1. **Una fase = un archivo o una función.** Nada de dos fases editando la misma
   función en el mismo sprint.
2. **La prueba se escribe en la misma fase** (no se deja para después).
3. **Si una fase necesita algo que no existe, se cambia de sprint** y se anota
   en la columna «Dependencias».
4. **Una fase = un commit.** Cada fase se cierra con **su propio commit**
   (`feat(Sprint N, FASE-ID): …`): compila, pasa su prueba y queda aislada
   para poder revertirla (`git revert <sha>`) sin tocar las demás fases del
   sprint. El cierre de sprint (tag, tarball, CHANGELOG) es un commit aparte
   que no mezcla código de ninguna fase.
5. **Al cerrar la fase**: `cargo check --workspace` sin avisos, la prueba de
   la fase en verde y `git status` limpio; al cerrar el sprint,
   `tools/check-all.sh` (check+tests+arnés+ejemplos+determinismo) en verde.
6. Las fases que cambian el lenguaje o las plantillas pasan antes por RFC.
