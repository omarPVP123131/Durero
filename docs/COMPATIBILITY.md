# Inventario de compatibilidad de Durero

**Auditoría GOB-08 · instantánea de `v0.1.0` · comparación desde `v0.0.10`.**
El alcance elegido está registrado en [`DECISIONS.md` D-0006](DECISIONS.md) y los
términos vigentes en [`CLI-CONTRACT-0.1.md`](CLI-CONTRACT-0.1.md). Los gates
multiplataforma pasaron para activar el contrato de compatibilidad de la beta;
la publicación de esta versión se rige por `VERSIONING.md`.

## Resumen de clasificación

| Superficie | Situación en `v0.0.10` | Estado elegido para `0.1.x` | Evidencia / límite |
|---|---|---|---|
| Sintaxis y semántica `.dur` | Línea normativa v1.1 congelada por `SPEC.md` §13; cambios observables requieren RFC. | Conservar v1.1 y su significado; incompatibilidades requieren nueva línea mayor y RFC/migración según política. | `docs/SPEC.md`, `grammar.ebnf`, `docs/VERSIONING.md` |
| CLI `durero` | Superficie de usuario disponible; etapa 0.0.x experimental. | Incluir toda la CLI documentada, con códigos de salida `0`–`3`; salida humana sigue siendo el valor predeterminado. | [`CLI-CONTRACT-0.1.md`](CLI-CONTRACT-0.1.md), `durero --help`, `README.md` |
| Reportes CLI | `--stats`, `--timings` y `pdfinfo` imprimen texto humano. | Añadir salida JSON v1 con `--format json`; sin congelar los mensajes humanos. | `crates/durero-cli/src/main.rs`, pruebas de integración |
| API Rust | Los crates exportan estructuras/funciones `pub`; no hay publicación en crates.io. | Interna/experimental; no comprometida como API externa estable. | `crates/durero-{doc,synth,verify,pdf}` |
| Códigos de diagnóstico | Los D/W de Durero y E de Ábada aparecen en diagnósticos al usuario. | D/W conservan ID y significado; E se vincula a Ábada fijado. El texto de mensajes no es estable. | `docs/DIAGNOSTICS.md`, `tools/check-diagnostics-doc.sh` |
| HTML, PDF y EPUB generados | Pruebas cubren composición y artefactos en distintos formatos. | Preservar el contenido y las referencias semánticas; no bytes, DOM/CSS, paginación ni maqueta idénticos. | `docs/CLI-CONTRACT-0.1.md`, tests PDF/HTML/EPUB |
| LSP / VS Code | LSP local implementa diagnóstico, completion, definición y formato; extensión no está publicada en Marketplace. | Fijar el subconjunto descrito en `CLI-CONTRACT-0.1.md`; extensión y distribución fuera. | `crates/durero-cli/src/lsp.rs`, `editors/vscode/` |
| Imagen Docker | Build local reproducible en amd64; no existe registry. | Herramienta de desarrollo, fuera de la promesa de producto. | `Dockerfile`, `docs/CONTAINER.md` |
| Tarball de release | Una release GitHub adjunta source tarball y SHA-256 tras gates. | Se mantiene como proceso, si una release se autoriza; no implica ABI ni crate publicado. | `docs/VERSIONING.md`, workflow `.github/workflows/ci.yml` |

## Inventario concreto de API Rust exportada

Los crates siguientes tienen `pub` items en su código, aunque esta auditoría no
los declara automáticamente contratos compatibles. Ninguno se publica en
crates.io a `v0.0.10`; son crates del workspace y consumidores internos.

| Crate | Superficie visible observada | Clasificación de esta auditoría |
|---|---|---|
| `durero-doc` | `Template`, `Span`, `Inline`, `Meta`, `Heading`, `TheoremKind`, `TheoremMark`, `Paragraph`, `CalcLine`, `CalcBlock`, `AssertBlock`, `FigureBlock`, `MathBlock`, `Align`, `TableBlock`, `ListBlock`, `Block`, `ReferencesBlock`, `ReferenceEntry`, `Document`, `ParseError`; `parse`, `keyword_warnings`, `suggest_keyword`, helpers de referencias/texto, numeración y validación; módulo `math`. | API implementadora, **experimental**; no prometer semver del crate. |
| `durero-synth` | `Contract`, `Synthesis`, `synthesize(&Document)`. | API implementadora, **experimental**. |
| `durero-verify` | `Verified`, `ContractResult`, `VerifyOutcome`, `verify(...)`. | API implementadora, **experimental**. |
| `durero-pdf` | `render`, `render_with_dir`, `render_with`, `render_with_theme`, `render_with_layout`, `TypographyReport`, `typography_report`; módulos públicos `fonts`, `hyphen`, `img`, `mathset`, `subset`, `tounicode`, `ttf`, `zlib`. | API implementadora, **experimental**; módulos auxiliares públicos no equivalen a contrato soportado. |

La presencia de `pub` permite visibilidad entre crates, no significa que todo
sea interfaz pública soportada. D-0006 mantiene estas APIs fuera del contrato
0.1.x; una decisión futura de estabilizarlas requiere selección de elementos,
política semver y pruebas de consumidor/documentación. Se excluyen detalles
privados y módulos privados de `durero-cli`.

## Comandos/flags presentes en la CLI

Inventario observado en `durero-cli` v0.1.0, contrastado con la superficie de
`v0.0.10`. El alcance soportado y sus límites se definen en el contrato beta.

| Grupo | Comandos / opciones |
|---|---|
| Compilar | `durero <archivo.dur>`; `--html`, `--no-pdf`, `--epub`, `--out <dir>`, `--ttf <fuente>` |
| Verificar / inspeccionar | `check`, `--check`, `--stats`, `--timings`, `--trace-valores`, `--typography-report`, `pdfinfo [--tounicode]`, `diagnostics [--format human|json]` |
| Edición | `fmt [--check]`, `watch [--interval] [--times]`, `serve [--port] [--interval]`, `lsp` |
| Proyectos / presentación | `init [dir]`, `--theme light|dark`, `--page-size A4|A5|B5`, `--margin <pt>`, `--embed`, `--no-color`, `--format human|json` |
| Ayuda / versión | `--help` / `-h`; `--version` / `-V` |

La matriz define el alcance elegido, no congela el texto completo de ayuda o
mensajes. Los códigos de salida, los esquemas JSON, los límites de cada comando
y el comportamiento observable se especifican y prueban según
[`CLI-CONTRACT-0.1.md`](CLI-CONTRACT-0.1.md).

## Evidencia de activación

Los tests de códigos/opciones CLI, JSON v1, subconjunto LSP y fixtures semánticos
PDF/HTML/EPUB pasan en los gates locales y CI multiplataforma del commit de
implementación. Los cambios de versión y notas de publicación se cotejan en
`CHANGELOG.md` y `docs/MIGRATION-0.1.md`.

## No incluido

La auditoría GOB-08 no cambia `.dur` ni convierte APIs Rust, Docker o VS Code en
superficies estables. El cierre `0.1.0` conserva el lenguaje v1.1 y no publica
crates en crates.io.
