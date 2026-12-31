# CHANGELOG — Durero

El formato sigue [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/).
El binario sigue SemVer desde `Cargo.toml`; la especificación del lenguaje `.dur`
tiene versión independiente según [`docs/VERSIONING.md`](docs/VERSIONING.md).

## [v0.1.0] — 2026-12-17 · Sprint 9 «Preparación beta y contratos públicos»

### Resumen

Primera beta con compatibilidad de parche para la CLI documentada y contratos
explícitos de códigos de salida, reportes JSON v1, subconjunto LSP y preservación
semántica de contenido en PDF, HTML y EPUB. `.dur` conserva v1.1 sin cambios.

### Añadido

- Contrato CLI 0.1.x: `--format json` para compilación, `check` y `pdfinfo`, con
  esquema `schema_version: 1`, estadísticas y tiempos opcionales y mapas
  ToUnicode optativos.
- Cobertura de compatibilidad para el ciclo de documentos LSP, diagnósticos,
  completion, definición de etiquetas, formatting y cierre/limpieza de
  diagnósticos.
- Verificación semántica de texto y referencias en HTML, PDF y EPUB; se documenta
  expresamente que no se promete igualdad de bytes ni de maquetación.

### Cambiado

- Los códigos de salida se clasifican como `0` éxito, `1` documento no válido o
  `fmt --check` con cambios, `2` uso/opciones inválidas y `3` error de archivos.
  Los scripts que dependían de las salidas experimentales de `0.0.x` deben
  adoptar estas clases; el texto humano permanece fuera del contrato.
- `pdfinfo` comprueba la cabecera `%PDF-`; `watch` valida ruta y opciones antes
  de iniciar la vigilancia.

### Obsoleto

Sin cambios.

### Eliminado

Sin cambios.

### Corregido

- El reporte JSON de `pdfinfo` incluye campos coherentes y omite
  `tounicode_maps` cuando no se solicitó `--tounicode`.
- Al cerrar un documento LSP se publica una lista vacía de diagnósticos.

### Seguridad

Sin cambios de seguridad conocidos. `serve` mantiene sus límites de loopback y
validación de rutas/Host.

### Compatibilidad y migración

- `0.1.x` conserva por parches toda la CLI documentada, los códigos publicados,
  JSON v1, el subconjunto LSP y el contenido semántico acordado.
- No se cambia sintaxis ni semántica de `.dur` v1.1. Desde `v0.0.10` no se
  requieren ediciones de fuente; automatizaciones deben revisar códigos `0`–`3`
  y pueden migrar de salida humana a `--format json`.
- API Rust, Docker y extensión VS Code siguen fuera del contrato. Véase
  [`docs/MIGRATION-0.1.md`](docs/MIGRATION-0.1.md).

### Validación

- `CARGO_PROFILE_TEST_DEBUG=0 cargo test -p durero-cli --locked`: **17 unitarias
  y 61 de integración** pasan; `tools/check-all.sh`: **PASS**.
- CI #35 (`a67f3e8`) y CI #36 (`c686e04`): **success**, con matriz Linux/Windows/
  macOS, cobertura ≥80 %, Clippy, formato, `cargo doc`, builds fríos, `CARGO_TARGET_DIR`,
  qpdf/MuPDF y Pages.
- El workflow del tag `v0.1.0` volverá a ejecutar los gates completos y solo
  publicará esta GitHub Release, tarball y checksum SHA-256 si todos pasan.
- No se publica en crates.io.

## [v0.0.10] — 2026-12-17 · Sprint 8 «Adopción y experiencia de autoría»

### Resumen

Cierra Sprint 8 con materiales de onboarding, proyectos iniciales, herramientas de
edición local y una ruta de contenedor reproducible. La sintaxis y semántica de
`.dur` v1.1 permanecen sin cambios deliberados.

### Añadido

- Recetario de 30 tareas, guía de estilo, tutorial ejecutable de figuras y tablas
y guía de diseño de plantillas cotejada con los perfiles del código.
- Tres proyectos iniciales para informe, artículo académico APA y presupuesto
verificable, con smoke test de inicialización y salida PDF/HTML.
- Extensión local de VS Code con gramática y conexión LSP para diagnósticos,
completado, definición y formato.
- `durero serve`, preview HTTP limitado a loopback, recompilación al guardar,
recarga automática y diagnóstico visible al fallar.
- Imagen Docker reproducible: Rust e imágenes base por digest, Ábada fijada por
commit, build sin red y smoke de plantilla dentro de la imagen.

### Cambiado

- CI incorpora validación de la extensión, servidor local y configuración/build
del contenedor; la revisión de Ábada verifica su commit exacto.

### Obsoleto

Sin cambios.

### Eliminado

Sin cambios.

### Corregido

Sin cambios.

### Seguridad

- El servidor de preview escucha solo en `127.0.0.1`, no sirve rutas arbitrarias y
rechaza `Host` no local. La imagen de runtime se ejecuta como UID no privilegiado.
- Sin cambios de seguridad conocidos en el lenguaje o en el pipeline de emisión.

### Compatibilidad y migración

- Sintaxis, semántica y versión de SPEC `.dur` v1.1: sin cambios deliberados.
- CLI: añade `durero serve`; APIs de crates y formatos existentes: sin cambios
incompatibles deliberados. No se requiere migración.
- El proyecto continúa en la etapa experimental SemVer `0.0.x`; véase
[`docs/VERSIONING.md`](docs/VERSIONING.md).

### Validación

- `cargo test --workspace --locked`: **107 pruebas** pasan localmente.
- `bash tools/check-all.sh`: compuerta completa en verde; incluye ejemplos,
servidor, extensión, determinismo y verificación estática de contenedor.
- `cargo clippy --workspace --all-targets --locked -- -D warnings` y formato Rust
sin errores.
- CI de ECO-05 construyó la imagen con red deshabilitada y verificó la plantilla;
la matriz Rust 1.85.1/stable pasó. El tag de esta versión volverá a ejecutar
los gates y solo publicará la release si todos concluyen en verde.
- No se publica en crates.io; el workflow de tag adjuntará fuentes reproducibles
y checksum SHA-256.

## [v0.0.9] — 2026-12-17 · Sprint 7 «Calidad de contribución»

### Resumen

Cierre de Sprint 7: endurece las pruebas, la documentación para contribuir y las
compuertas de CI; no cambia deliberadamente la sintaxis ni la semántica `.dur`.

### Añadido

- CI con Rust 1.85.1/stable, rustfmt, Clippy estricto, auditoría de dependencias,
  corpus de entradas inválidas y estrés de composición de 1,000 párrafos.
- Manual de plantillas, guía de contribución, congelación normativa `.dur` v1.1,
  plantilla de release notes y registro de decisiones.
- GitHub Release automatizada para tags `v*`, bloqueada hasta pasar CI y matriz;
  adjunta tarball de fuentes y checksum SHA-256.

### Cambiado

- La instalación de Rust estable y el toolchain de matriz quedan explícitos;
  los fallos de tests generan un check público con diagnóstico saneado.

### Obsoleto

Sin cambios.

### Eliminado

Sin cambios.

### Corregido

- La prueba de PDF etiquetado genera su PNG RGB válido localmente y ya no depende
  de conversiones opcionales de ImageMagick en distintos runners.

### Seguridad

Sin cambios de seguridad conocidos en esta versión.

### Compatibilidad y migración

- CLI, API de crates y formatos: sin cambios deliberados.
- La especificación `.dur` permanece en v1.1; el binario avanza de 0.0.8 a
  0.0.9 dentro de la etapa experimental 0.0.x. No requiere migración.

### Validación

- `cargo test --workspace --locked`: 105 pruebas pasan en Rust 1.85.1 y stable.
- GitHub Actions en `main`: suite, compuerta completa, cobertura y matriz verdes
  (ejecución [#7](https://github.com/omarPVP123131/Durero/actions/runs/50222261377)).
- La validación del tag `v0.0.9` volverá a ejecutar los gates; la release solo se
  publica si concluyen en verde. No se publica en crates.io ni se adjunta binario.

## [v0.0.8] — 2026-12-17 · Sprint 6 «Madurez»

### Añadido

- Perfil release con LTO y `strip`; `durero` mide **2,623,920 bytes** en
  `x86_64-unknown-linux-gnu`. El benchmark release informa tamaño, toolchain,
  commit y mediana/mínimo/máximo por fase.
- Fuzz determinista de decodificadores PNG/JPEG truncados (2,048 entradas LCG)
  y corpus de regresión de **50 documentos**.
- Referencia D/E/W comprobada contra los códigos Durero y Ábada fijado en
  `v1.0.0-rc.1`; quickstart ejecutado desde `durero init` hasta PDF + HTML.
- Política SemVer del binario separada de la versión de SPEC.
- CI para los gates de todo el historial: compuerta completa, cobertura,
  documentación Rust, 50 documentos, integridad PDF (`qpdf`/MuPDF), benchmarks,
  quickstart, diagnósticos y política de versiones.

### Validación local

- `cargo test --workspace --locked`: **105 pruebas** en verde (14 CLI unitarias,
  58 de integración, 11 documento, 18 PDF, 2 synth, 2 verify).
- `bash tools/check-all.sh`: **OK**; arnés 29/29; determinismo 30 archivos; corpus
  50 documentos. Cobertura LCOV: **87.50 %** (8,040/9,189 líneas, 20 fuentes).
- `cargo doc` sin warnings; binario release 2,623,920 bytes (< 5 MB); benchmarks
  release de cinco rondas.
- Nota de entorno: aquí no están instalados `qpdf`/`mutool`, por lo que esa
  comprobación queda configurada en CI pero requiere un runner con esos paquetes.
  La ejecución remota del workflow también espera la autorización SSH del repo.

## [v0.0.7] — 2026-12-15 · Sprint 5 «Plantillas y matemática»

Cierre del **Sprint 5** (12 fases, un commit independiente por fase; filas 48–59
de `docs/SPRINTS.md`).

### Añadido

- Plantillas `slides` 16:9, `poster` A0/A1, `letter` y `memo`; temas `light` y
  `dark`, tamaños A4/A5/B5 y márgenes configurables de 1–200 pt.
- Matemática: `aligned`, `bmatrix`, `pmatrix`, ecuaciones numeradas por sección,
  delimitadores `\left`/`\right` escalados, y bloques de teorema, lema y
  definición con referencias.
- Tablas: `caption`/`source`, cabecera repetida en tablas multipágina y
  alineación decimal con `---.---`; RFC-0009, RFC-0010 y RFC-0011.

### Validación

- `cargo check --workspace` y `cargo test --workspace`: correctos; 104 pruebas
  pasan (14 CLI unitarias, 58 integración, 11 documento, 17 PDF, 2 síntesis,
  2 verificación).
- Arnés: 29 conformes, 0 fallos. Determinismo byte a byte: 30 artefactos,
  0 diferencias.
- Ejemplo con imágenes compilado y emitido con ImageMagick fuera de `PATH`.

## [v0.0.6] — 2026-12-16 · Sprint 4 «Herramientas»

Cierre del **Sprint 4** (12 fases independientes, filas 36–47 de `docs/SPRINTS.md`,
un commit por fase):

### Añadido

- **`durero check <doc.dur>`** (HER-03): subcomando alias de `--check`; verifica y
  no emite artefactos; sin archivo da error de uso.
- **`durero fmt <doc.dur> [--check]`** (HER-04): formateador conservador e
  idempotente — espacios finales, líneas en blanco colapsadas, espacio tras la
  palabra clave, un salto final; `--check` sale 1 con `W0200` si cambiaría.
- **`durero watch <doc.dur> [--out dir] [--interval ms] [--times N]`** (HER-05):
  recompila al guardar por sondeo de mtime; con `--times` termina solo.
- **`durero init [dir]`** (HER-06): proyecto nuevo con `main.dur` (plantilla
  tipada que compila y verifica) y `README.md`; no sobrescribe.
- **`durero lsp`** (HER-12..15): servidor LSP sobre stdio con JSON-RPC 2.0 a
  mano — `initialize` (capabilities de completion, definition, formatting),
  `textDocument/completion` (18 palabras clave), `publishDiagnostics` en
  `didOpen`/`didChange` (D0900 severity 1, W0100 severity 2, línea 0-based),
  `textDocument/definition` de `{ref:etiqueta}` → línea del `label`, y
  `textDocument/formatting` con el texto de `durero fmt`.
- **Syntax highlighting TextMate** (HER-17): `editors/vscode/` con
  `durero.tmLanguage.json`, `package.json` y `language-configuration.json`;
  gramática con las 14 keywords, encabezados, bloques y marcas en línea.
- **Gramática Tree-sitter** (HER-18): `editors/tree-sitter-durero/grammar.js`
  (46 reglas), `queries/highlights.scm` y `corpus/basic.txt`.
- **CI en GitHub Actions** (ING-07): `.github/workflows/ci.yml` con check,
  test, arnés, determinismo y `check-all`; caché de cargo.
- **Hook de pre-commit** (HER-20): `tools/hooks/pre-commit` corre `durero
  fmt --check` y `durero check` sobre los `.dur` en stage.

### Cambiado

- El paquete de pruebas tiene **87 en total** (41 unitarias + 46 de
  integración; antes 66); arnés 29 conformes / 0 fallos; determinismo 30
  archivos byte a byte.
- Nota: `rustfmt`/`clippy` no están instalados en el entorno de trabajo, por
  eso ING-08/ING-09 siguen fuera del sprint.

## [v0.0.5] — 2026-12-16 · Sprint 3 «Documento que se lee»

Cierre del **Sprint 3** (12 fases independientes, filas 24–35 de `docs/SPRINTS.md`,
un commit por fase):

### Añadido

- **Flate propio** (PDF-04a/b, REN-07): módulo `zlib.rs` con deflate propio
  (Huffman fijo y almacenado, Adler-32, determinista) y `/Filter /FlateDecode`
  en los streams de contenido de página. `durero pdfinfo` informa
  `contenido: N stream(s) Flate, X B → Y B (−Z %)`; `tools/bench-size.sh`.
  La revista: 144 121 → 102 291 B (−29 %).
- **Tagged PDF** (PDF-09a/b): `/MarkInfo <</Marked true>>`, `/StructTreeRoot`,
  `/StructElem` para documento, encabezados (H1–H3), párrafos y figuras,
  marcado `/P|/Hn|/Figure <</MCID n>> BDC … EMC` en el contenido y `ParentTree`
  (`/Nums` por página) con `/StructParents` en cada página.
- **PDF/A-2b** (PDF-10): `/OutputIntents` con perfil sRGB ICC propio
  (194 B: cabecera + `wtpt` D65 + `cprt`), `/S /GTS_PDFA1` y `/ID` MD5 en el
  trailer (MD5 RFC 1321 propio sobre los bytes del archivo).
- **XMP** (PDF-08): `/Metadata` con `dc:title`, `dc:creator`,
  `xmp:CreateDate`/`ModifyDate` tomados de `date` del `.dur` (`T00:00:00Z`),
  `pdf:Producer`; sin fecha en el `.dur` no hay fechas XMP. Nunca el reloj.
- **Fuentes TrueType** (TIP-33/34): `ttf.rs` (lector `head/hhea/hmtx/maxp/cmap
  fmt 4 y 12/loca/glyf/name`), `subset.rs` (subconjunto que conserva los glyph
  ids —compuestos intactos—, recorta `glyf`/`loca`, regenera `cmap` y `post`,
  con checksums y `checkSumAdjustment`), incrustado como `/Subtype /TrueType`
  con `/FontDescriptor`, `/FontFile2` (Flate) y `/ToUnicode`; opción
  `durero --ttf <fuente.ttf>`. Con `--ttf`, F1–F8 apuntan a la fuente subseada.
- **`ToUnicode` de las 9 fuentes base** (PDF-12): CMaps `Durero-WinAnsi-UCS`
  (218 pares) y `Durero-Symbol-UCS` (46 pares); `durero pdfinfo <pdf>
  --tounicode` lista los mapas. Copiar texto recupera `—`, `–`, `«»`, `€`.
- **EPUB 3** (OUT-06/OUT-06b, RFC-0008): `durero libro.dur --epub` escribe un
  ZIP propio (stored, CRC-32 propio, fecha fija 1980-01-01, determinista) con
  `mimetype` primero sin comprimir, `META-INF/container.xml`,
  `OEBPS/content.opf`, `nav.xhtml` con el índice real (`numbering.toc`), un
  XHTML por sección, `style.css` y las figuras en `OEBPS/images/`.

### Cambiado

- El paquete de pruebas tiene **66 en total** (29 unitarias + 37 de integración;
  antes 43); arnés 29 conformes / 0 fallos; determinismo 30 archivos byte a byte.

## [v0.0.4] — 2026-12-16 · Sprint 2 «PDF navegable y citas»

Cierre del **Sprint 2** (12 fases independientes, filas 12–23 de `docs/SPRINTS.md`):

### Añadido

- **Citas y bibliografía** (RFC-0004 → SPEC **v1.1**, BIB-02/03/04): marca `[@clave]` y
  `[@clave, p. 12]`, bloque `references … end`; `template apa` cita `(García, 2023)` y ordena
  la lista alfabéticamente; `ieee`/`article` citan `[n]` por orden de primera aparición; la
  sección «Referencias»/«References» se compone al final (sangría francesa, filete IEEE).
- **`D0901`** (BIB-09): cita a clave inexistente → error con la línea exacta y recordatorio de
  la forma de la entrada; no se emite nada. Arnés: `cases/valid/citations-bibliography.dur` y
  `cases/error/citation-without-reference.dur` (29 casos en total).
- **PDF navegable** (RFC-0007): `/Info` con `/Title`, `/Author`, `/CreationDate` (de `date`) y
  `/Producer (Durero 0.0.4 (Ábada rc.1))`; `/Outlines` con un nudo por encabezado y
  `/PageMode /UseOutlines`; `{ref}` → anotación `/Subtype /Link` con `/Dest` a la página;
  `[texto](url)` → `/A <</S /URI /URI (…)>>`.
- **`durero --embed`** (OUT-05): las figuras van como `data:image/png;base64,…` (base64 propio);
  el HTML queda en un solo archivo.
- **`durero --typography-report`** (TIP-16): `[typography] N páginas, N líneas de cuerpo,
  N guionadas, N viudas, N justificadas tensas`; no altera el PDF.
- **TIP-11**: control de la línea final huérfana en párrafos justificados (si la última línea
  se queda con una palabra y la anterior tiene ≥ 3, se traspasa la última palabra).
- **`tools/check-determinism.sh`** (QA-11): compone cada ejemplo y caso conforme dos veces y
  compara con `cmp` (30 archivos idénticos byte a byte); `tools/check-all.sh` lo llama y ahora
  usa `set -o pipefail` (un test rojo ya no queda enmascarado por `grep`).

### Cambiado

- `grammar.ebnf` v1.1 (bloque `references`, marca `cite`, `citation_key`).
- Versión del workspace a 0.0.4 (el salto a 0.0.3 se había quedado sin hacer en `Cargo.toml`).
- Pruebas: 27 integración + 6 doc + 6 pdf + 2 synth + 2 verify = **43** (antes 32).
- `portix-magazine.dur` con 3 citas reales (`[@portix-readme]`, `[@rfc-0024]`, `[@plan-seguridad]`)
  compila en APA, IEEE y magazine (criterio de RFC-0004): prueba
  `revista_portix_con_tres_citas_compila_en_apa_e_ieee`.
- Claves de cita al estilo BibTeX (`portix-readme`, `rfc:0024`, `perez.2024`) admitidas.
- Corrección: una cita dentro de una nota al pie `[^… [@clave] …]` ya no se corta en el
  corchete de la cita (el cierre de `[^…]` ahora equilibra los `[` internos).

## [v0.0.3] — 2026-12-16 · Sprint 1 «Oficio y compuertas»

Plan de sprints en `docs/SPRINTS.md` (340 fases repartidas en sprints de ≥ 10
fases que se trabajan en paralelo; cada fase con criterio de aceptación y prueba).
Cierre del **Sprint 1** (11 fases, todas independientes entre sí):

### Añadido

- **`durero --check`** (OUT-12): verifica sin emitir HTML ni PDF; exit 0 si el
  documento conforma.
- **`durero --stats`** (HER-08): palabras, párrafos, encabezados, figuras,
  tablas, ecuaciones, listas, páginas, interpolaciones y contratos.
- **`durero --timings`** (HER-24): ms por fase — `parse`, `synth`, `verify`,
  `html`, `pdf`, `total` (el `verify` de Ábada domina: ~5,5 ms de 5,7 ms).
- **`durero pdfinfo <pdf>`** (HER-10): versión, bytes, páginas, fuentes e imágenes.
- **`durero --version`** (ING-21) y versión desde `CARGO_PKG_VERSION` en la
  ayuda, el HTML y los pies del PDF (fuera los «0.0.2» a mano).
- **Avisos `W0100`/`W0101`** (LEN-15, VER-21): «¿quisiste decir `section`?» para
  palabras clave a ≤ 2 ediciones (umbral por longitud: `Cada` ya no sugiere
  `calc`), y aviso si una figura apunta a un archivo que no existe. Los avisos
  no bloquean.
- **Etiquetas duplicadas** (VER-20): `D0900` con la línea de la primera
  definición; caso de arnés `etiqueta-duplicada.dur` (arnés: 27 casos).
- **Fuzz determinista del parser** (QA-03): 400 documentos basura con un LCG,
  sin pánicos, como prueba unitaria.
- **Pruebas unitarias en los cinco crates** (ING-10): doc 3, synth 2, verify 2,
  pdf 4, cli 21 (integración) → **32 pruebas** en verde.
- **`tools/check-all.sh`** (ING-19): la compuerta única — check, tests, arnés,
  ejemplos.

### Corregido

- El test de `durero-verify` compartía directorio temporal entre pruebas
  paralelas (flaky); ahora cada prueba tiene su directorio.

## [v0.0.2] — 2026-12-16 · «sin ImageMagick, con oficio»

Ronda de RFCs de `docs/RFC/` (0001, 0002, 0003, 0005) sobre el roadmap
`docs/ROADMAP.md` (340 fases, 17 áreas).

### Añadido

- **PNG nativo en el PDF (RFC-0001)** — un PNG de 8 bits RGB/gris se incrusta tal
  cual con `/FlateDecode` + `/Predictor 15` (los mismos `IDAT` del archivo, sin
  recomprimir). La `revista-portix` pasa de **232 ms a 11 ms** y de 248 KB a
  134 KB, **sin ImageMagick**: la figura ya no depende de un programa externo.
  PNG con alfa/paleta y SVG siguen por `magick` con respaldo a solo rótulo.
- **Guionado del español (RFC-0002)** — silabeador por reglas (`hyphen.rs`):
  diptongos/hiatos, dígrafos `ch`/`ll`/`rr`, grupos `pr pl br bl fr fl tr dr cr
  cl gr gl`, triples `trans-por-te`; nunca una letra suelta a cada lado; solo en
  columnas estrechas (< 330 pt) y con justificación; nunca títulos, URLs ni
  código. La revista ya parte 7 líneas; las columnas dejan de abrir ríos.
- **Kerning y anchos exactos (RFC-0003)** — tablas AFM completas de las 8 fuentes
  de texto (NimbusSans/NimbusRoman, métricamente iguales a Helvetica/Times) y
  sus **pares KPX** (~1 150 por fuente) con búsqueda binaria; `text_w` mide con
  kerning y el emisor usa `[(tramo) k (tramo)] TJ` cuando hay pares. Fuera los
  factores mágicos ×1,07 / ×1,02: `m` en Helvetica-Bold mide 889, no 891; `i`
  278, no 238.
- **Retorno de notas en HTML (RFC-0005)** — cada `<li id="fn-N">` termina en
  `↩` que vuelve a `#fnref-N`; clase `.fnback`.

### Cambiado

- Versión 0.0.2; el pie «Documento verificado por Durero 0.0.2».
- SPEC §6.2: el párrafo de imágenes describe PNG nativo.
- `cargo test -p durero-pdf`: 4 pruebas unitarias (3 de guionado, 1 de kerning);
  `cargo test -p durero-cli`: 16 (2 nuevas: PNG nativo sin magick, TJ con kerning).

## [v1.0] — 2026-12-16 · congelación del lenguaje

**La especificación v1.0 congela el lenguaje `.dur`**: la lista de palabras clave de
línea (16), las marcas en línea (8), la gramática de la Parte A de `grammar.ebnf` y las
cinco plantillas. A partir de aquí, añadir cualquier cosa es romper la versión mayor.

### Añadido

- **Arnés de conformidad** (`conformance/`): `conformance/conformance.sh` + `cases/valid/*.dur` +
  `cases/error/*.dur`. Cada ejemplo del SPEC compila; cada caso de error declara en su
  primera línea `% espera: DXXXX` y el arnés exige que el binario lo dé **y que no
  emita PDF**. Los casos de error se declaran a sí mismos: no hay lista aparte.
- **Contratos con nombre** — `assert nombre: condición`. El nombre (identificador
  Ábada) viaja al diagnóstico `D0210` y a la salida normal:
  `· contrato «suma_diez» (doc.dur:9): a = 11 → FALSA`. Sin nombre se cita por número.
  También en bloque (`assert` / `nombre:` / condición / `end`).
- **`import` dentro de `calc`** — al principio del primer bloque, como exige Ábada:
  `import std.stat.*;` tira de la stdlib embebida (std.money · std.si · std.stat ·
  std.linalg · std.random · std.physics · std.errprop · std.fit · std.ode) y
  `import utilx.*;` de un módulo de usuario `<root>.aba` **hermano del `.dur`** (se copia
  al directorio de trabajo junto al módulo sintetizado). El `import` se sube a la
  cabecera del módulo sintetizado; el span re-mapea igual.
- **`figure … end`** — flotante con `caption`, `source` (JPG/PNG/SVG), `alt` y `width`
  (0,1–1,0). Numeración automática «Figura N.» / «Fig. N.» (IEEE); `label` + `{ref}`
  la referencian. JPEG incrustado con `/DCTDecode`; PNG/SVG con ImageMagick si está;
  si no, la figura sale **solo con su rótulo** (nunca un dibujo inventado).
- **Notas al pie `[^texto]`** — numeración automática en orden de cita; en PDF caen al
  pie de **la página de la llamada**, bajo filete corto, con la altura de la página
  reservada por punto fijo (hasta 4 pasadas de paginación); en HTML van a
  `<section class="footnotes">` con enlaces ida y vuelta.
- **Plantillas editoriales** (`template`, §12 del SPEC): `article` (la de siempre),
  `magazine` (portada a página completa con cejilla, título a 44 pt, índice a dos
  columnas; cuerpo a dos columnas justificadas en Times 10,5; capitulares rojas;
  cornisas con título y folio; filetes de sección), `apa` (Times 12, doble espacio,
  secciones sin numerar, sangría 0,5″, referencias con sangría francesa, sin índice),
  `ieee` (Times 10, dos columnas, título 21 pt, secciones en versalitas azules, «Fig. N.»),
  `book` (Times 11,2, una columna, márgenes 92 pt, portadilla, índice en página propia,
  capitulares, filete de cabeza).
- **Fuentes del PDF**: Helvetica ×4, Times ×4 y Symbol (F1–F9); tablas AFM de anchos de
  Times regular, negrita y cursiva; rayas (`—`, `–`) con su ancho real.
- **HTML por plantilla**: `<body class="template-…">` + hoja de estilos propia de cada
  una (columnas, capitulares `::first-letter`, sangrías, referencias).

### Cambiado

- `durero-pdf` reescrito por dentro (mismo emisor propio, cero dependencias):
  flujo de palabras → líneas → elementos → paginación con reserva de notas.
- `mathset` elige voces sans (Helvetica) o serif (Times) según la plantilla; Symbol no
  cambia.
- `durero-synth` reescribe `assert nombre: expr` → `_c_N` igual que antes; los nombres
  viven en `Contract::name`.
- Pruebas de integración: 8 → **14** (contrato nombrado en D0210, clase de plantilla,
  plantilla desconocida, nota al pie, figura, import de stdlib). `conformance.sh`: **24 casos**.

### Corregido

- Un título de sección largo ya no se sale de la columna en `magazine` (se partía como
  una sola «palabra»).
- El folio no sale duplicado en `magazine` (vive en la cornisa).
- La raya `—` se medía como guion corto y dejaba huecos falsos en las líneas.
- `footnote` no es palabra clave de línea (la nota al pie es la marca `[^texto]`): una
  prosa que empiece por esa palabra ya no choca con el parser.

## [v0.4] — 2026-12-15

- Numeración automática de encabezados, índice, `label` + `{ref:etiqueta}` (etiqueta
  inexistente → `D0900`), bloque `math … end` (subconjunto de TeX) con número de
  ecuación y referencia `{ref:eq:…}`, matemática en línea `$…$`, fuente Symbol en PDF.
- `winansi_bytes`: glifos fuera de WinAnsi (`→ ← ⇒ ≈ ≤ ≥ ≠ √ Σ ∞`) con su forma ASCII
  honesta.
- Arreglo del parser: párrafo pendiente cerrado antes de listas; líneas de continuación
  indentadas se unen al ítem anterior.

## [v0.3] — 2026-12-15

- `table … end` con fila de alineación `:---` / `---:` / `:---:`, columnas con reparto
  water-fill en PDF; listas `- ` y `1. `; `{valor:,}` con separador de miles.
- `title` / `author` / `date`; `calc` y `assert` en la forma de una línea.

## [v0.2] — 2026-12-15

- Primer pipeline completo: `.dur` → módulo Ábada sintetizado → Ábada in-process →
  valores → HTML + PDF. Diagnósticos `D0xxx` con re-mapeo de `E0xxx` a la línea del `.dur`.
- `{nombre}` como única forma de meter un número en la prosa; `assert` como contrato
  editorial (`D0210` bloquea la salida).

## [v0.1] — 2026-12-15

- El experimento del puente Typst queda en la historia (`docs/HALLAZGOS-v0.md` §6) y se
  descarta: el emisor PDF es propio, sin dependencias.

[v1.0]: https://example.invalid/durero/v1.0
[v0.4]: https://example.invalid/durero/v0.4
[v0.3]: https://example.invalid/durero/v0.3
[v0.2]: https://example.invalid/durero/v0.2
[v0.1]: https://example.invalid/durero/v0.1
