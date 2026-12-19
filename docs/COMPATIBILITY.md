# Inventario de compatibilidad de Durero

**Auditoría GOB-08 · instantánea de `v0.0.10` · preparatoria para una posible
`0.1.0`.** Este inventario no publica por sí solo una promesa beta: las
superficies siguen bajo la política de [`VERSIONING.md`](VERSIONING.md), y la
promesa concreta de `0.1.0` necesita aprobarse en el cierre de esa versión.

## Resumen de clasificación

| Superficie | Situación en `v0.0.10` | Candidata para el contrato `0.1.x` | Evidencia / límite |
|---|---|---|---|
| Sintaxis y semántica `.dur` | Línea normativa v1.1 congelada por `SPEC.md` §13; cambios observables requieren RFC. | **Candidata a estable**: conservar keywords y significado; cambios incompatibles requieren línea mayor, según política del lenguaje. | `docs/SPEC.md`, `grammar.ebnf`, `docs/VERSIONING.md` |
| CLI `durero` | Superficie de usuario disponible; etapa 0.0.x experimental. | **Candidata**: comandos y opciones documentados. Falta decidir compatibilidad de códigos de salida, texto exacto de ayuda y nombres/ubicación de artefactos. | `durero --help`, `README.md`, `docs/LOCAL-PREVIEW.md` |
| API Rust | `durero-doc`, `durero-synth`, `durero-verify` y `durero-pdf` exportan estructuras/funciones públicas; no hay promesa de estabilidad de API ni publicación en crates.io. | **No clasificada todavía**: el inventario del API público se revisará antes de comprometer compatibilidad. | `crates/durero-{doc,synth,verify,pdf}` |
| Códigos de diagnóstico | `docs/DIAGNOSTICS.md` declara estables los identificadores para logs, arnés y editores; los códigos `E0xxx` proceden de Ábada fijado. | **Candidatos a estables** los IDs ya publicados; mensajes completos, puntuación y presentación visual no se consideran contrato en esta auditoría. | `docs/DIAGNOSTICS.md`, `tools/check-diagnostics-doc.sh` |
| HTML, PDF y EPUB generados | Durero valida/compone contenido; el PDF tiene test de determinismo para igual fuente/toolchain. | **No se promete** igualdad de bytes entre versiones, DOM/CSS, métricas tipográficas exactas ni estructura EPUB interna. Debe definirse si `0.1.x` garantiza estructura o solo contenido semántico. | `crates/durero-pdf`, `crates/durero-cli/src/epub.rs`, tests PDF |
| LSP y extensión VS Code | LSP y extensión locales implementan diagnósticos, completion, definición y formato. No se publica la extensión en Marketplace. | **Experimental** hasta definir el subconjunto LSP, su ciclo de soporte y distribución. | `crates/durero-cli/src/lsp.rs`, `editors/vscode/` |
| Imagen Docker | Build local reproducible en amd64; bases fijadas por digest, toolchain/Ábada por versión/commit y smoke de ejemplo en CI. | **Herramienta de desarrollo**, no artefacto publicado: no existe registry ni política de tags multiplataforma. | `Dockerfile`, `docs/CONTAINER.md` |
| Tarball de release | La release GitHub adjunta source tarball y SHA-256 después de gates. | **Candidata a proceso estable**; no implica compatibilidad binaria ni publicación en crates.io. | `docs/VERSIONING.md`, workflow `.github/workflows/ci.yml` |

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
sea interfaz pública soportada. Antes de considerar una API estable, el cierre
0.1.0 debe seleccionar explícitamente elementos, establecer semver y añadir
pruebas de consumidor/documentación. Se excluyen detalles privados y módulos
privados de `durero-cli`.

## Comandos/flags presentes en la CLI

Inventario observado en `durero-cli` v0.0.10. La lista describe lo que existe,
no es una promesa de que cada flag sea permanente antes de aprobar el contrato
beta.

| Grupo | Comandos / opciones |
|---|---|
| Compilar | `durero <archivo.dur>`; `--html`, `--no-pdf`, `--epub`, `--out <dir>`, `--ttf <fuente>` |
| Verificar / inspeccionar | `check`, `--check`, `--stats`, `--timings`, `--typography-report`, `pdfinfo [--tounicode]` |
| Edición | `fmt [--check]`, `watch [--interval] [--times]`, `serve [--port] [--interval]`, `lsp` |
| Proyectos / presentación | `init [dir]`, `--theme light|dark`, `--page-size A4|A5|B5`, `--margin <pt>`, `--embed`, `--no-color` |
| Ayuda / versión | `--help` / `-h`; `--version` / `-V` |

Códigos de salida, salida estándar/errores, colisiones entre flags globales y
subcomandos, y nombres exactos de archivos emitidos son temas pendientes para
DOC-15/decisión de contrato. No se deben inferir garantías de estabilidad de esta
tabla.

## Criterios para cerrar la clasificación en 0.1.0

1. Publicar una lista cerrada de APIs Rust garantizadas; marcar módulos helpers y
   formatos aún experimentales; fijar semver para los crates que realmente se
   distribuyan.
2. Definir comandos/flags soportados, comportamiento de `--help`, códigos de
   salida y ubicación/nombres de artefactos; cada grupo debe tener smoke tests.
3. Preservar el significado de los diagnósticos D/W; documentar que el texto
   completo puede variar. Cualquier cambio de un ID existente requiere revisión.
4. Aclarar contrato de salida: contenido semántico y enlaces frente a bytes,
   estilos, paginación/maquetación y contenedores internos.
5. Decidir explícitamente qué se considera experimental: LSP, VS Code, Docker y
   formatos de salida; no anunciar su estabilidad sin distribución/CI dedicada.
6. Vincular cada interfaz soportada a tests de compatibilidad y a pasos reales de
   migración en `docs/SPRINT-9.md` / futura `docs/MIGRATION-0.1.md`.

## No incluido

No hay cambios de código ni de sintaxis en GOB-08. Esta instantánea no aprueba
Sprint 9 completo, no cambia `Cargo.toml` y no crea tag; el estado propuesto para
`0.1.0` debe ser revisado antes del commit de cierre.
