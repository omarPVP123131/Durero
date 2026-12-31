# Registro de decisiones

Este registro resume decisiones vigentes de arquitectura y gobernanza. Las
entradas heredadas se documentan el **2026-12-17**; no se atribuyen fechas
históricas que no estén respaldadas por el historial disponible. Los nuevos
IDs son correlativos, inmutables y no se reutilizan; una decisión sustituida
recibe un nuevo ID que enlaza a la anterior.

## D-0001 — Workspace Rust pequeño y Ábada fijada por ruta

- **Fecha de registro:** 2026-12-17 · **Estado:** Sustituida por D-0007
- **Contexto:** Registro histórico de la primera integración del checker de Ábada.
- **Decisión:** En la revisión inicial se mantuvieron cinco crates Durero y se consumió `abada_checker` por `../abada-src/checker`, fijando `v1.0.0-rc.1`.
- **Consecuencias:** Esta implementación fue reemplazada por D-0007/ADR-0004: ya no se clona el repositorio hermano y el workspace actual tiene seis crates.
- **Referencia:** [D-0007](#d-0007--frontera-de-ábada-y-artefactos-de-release), [ADR-0004](adr/0004-abada-release-adapter.md).

## D-0002 — Línea normativa del lenguaje v1.1

- **Fecha de registro:** 2026-12-17 · **Estado:** Aceptada
- **Contexto:** El lenguaje v1.0 está congelado; citas y bibliografía se añadieron
  como extensión compatible en RFC-0004.
- **Decisión:** Mantener v1.1 como línea normativa, congelar el significado de
  sintaxis/diagnósticos ya publicados y exigir RFC aceptada para cambios
  observables; incompatibilidades requieren una línea mayor y migración.
- **Consecuencias:** Las correcciones internas pueden avanzar sin RFC si no
  alteran contrato; toda extensión compatible actualiza SPEC, gramática, pruebas
  y manual. Una ruptura no se etiqueta como v1.1.
- **Referencia:** [`SPEC.md` §13](SPEC.md), [RFC-0004](RFC/0004-citas.md),
  [`VERSIONING.md`](VERSIONING.md).

## D-0003 — SemVer del producto separado de la versión de `.dur`

- **Fecha de registro:** 2026-12-17 · **Estado:** Aceptada
- **Contexto:** La CLI/crates y la especificación tienen ciclos de compatibilidad
  distintos.
- **Decisión:** Leer la versión del producto del único `workspace.package.version`
  y versionar la gramática mediante `docs/SPEC.md`; no inferir una versión de la
  otra.
- **Consecuencias:** Releases revisan ambos contratos y las promociones pasan
  los gates de `docs/VERSIONING.md`.
- **Referencia:** [`VERSIONING.md`](VERSIONING.md), [`Cargo.toml`](../Cargo.toml).

## D-0004 — Los gates de regresión son reproducibles y bloqueantes

- **Fecha de registro:** 2026-12-17 · **Estado:** Aceptada
- **Contexto:** La compilación de documentos incluye parser, síntesis, checker,
  render HTML/PDF y verificaciones externas.
- **Decisión:** Centralizar los tests con `--locked`, arnés, ejemplos,
  determinismo y verificadores de regresión en `tools/check-all.sh`; CI añade
  análisis, cobertura y validación PDF.
- **Consecuencias:** Una compuerta roja bloquea la integración/promoción; una
  prueba externa no ejecutada se informa como pendiente, no como aprobada.
- **Referencia:** [`check-all.sh`](../tools/check-all.sh),
  [workflow CI](../.github/workflows/ci.yml), [`SPRINTS.md`](SPRINTS.md).

## D-0005 — MSRV declarado y toolchain de trabajo fijado

- **Fecha de registro:** 2026-12-17 · **Estado:** Aceptada
- **Contexto:** El formato de los manifiestos y los builds deben poder
  reproducirse sin renunciar a detectar incompatibilidades con Rust estable.
- **Decisión:** Declarar MSRV Rust 1.85, fijar el toolchain de desarrollo en
  1.85.1 y probar también `stable` en CI.
- **Consecuencias:** Cada crate hereda `rust-version`; subir el MSRV exige revisar
  compatibilidad, manifiestos, matriz y esta decisión.
- **Referencia:** [`MSRV.md`](MSRV.md), [`rust-toolchain.toml`](../rust-toolchain.toml).

## D-0006 — Alcance de compatibilidad para la beta 0.1.x

- **Fecha de registro:** 2026-12-17 · **Estado:** Aceptada
- **Contexto:** La auditoría GOB-08 identificó una CLI amplia, APIs internas,
  salidas documentales, LSP y herramientas de desarrollo sin seleccionar un
  contrato de beta.
- **Decisión:** Para `0.1.x`, comprometer toda la CLI documentada, códigos de
  salida estables `0`–`3`, reportes JSON versionados para `stats`, `timings` y
  `pdfinfo`, un subconjunto explícito LSP, y preservación semántica del contenido
  en PDF/HTML/EPUB sin igualdad de bytes o maquetación. Mantener APIs Rust,
  Docker y extensión VS Code fuera del contrato. `.dur` conserva la línea
  normativa v1.1.
- **Consecuencias:** Cambios de parche no deben alterar esas interfaces
  deliberadamente. Los esquemas, códigos y contenido se cubren con pruebas
  multiplataforma antes de promover beta; cambios incompatibles requieren
  siguiente `0.y.0` con migración según `VERSIONING.md`. La decisión no autoriza
  versión, tag ni release.
- **Referencia:** [`CLI-CONTRACT-0.1.md`](CLI-CONTRACT-0.1.md),
  [`COMPATIBILITY.md`](COMPATIBILITY.md), [`VERSIONING.md`](VERSIONING.md).

## D-0007 — Frontera de Ábada y artefactos de release

- **Fecha de registro:** 2026-12-17 · **Estado:** Implementada con versión fijada
- **Contexto:** El acoplamiento directo de `durero-verify` con `abada_checker` obligaba a clonar y compilar el workspace de Ábada desde una ruta hermana.
- **Decisión:** Definir un puerto neutral en Durero y aislar el adaptador al ejecutable oficial. El instalador, CI, contenedor y releases validan target y SHA-256 contra un lock versionado. No resolver `latest` silenciosamente: una actualización requiere compatibilidad de protocolo comprobada y cambio revisado del lock.
- **Consecuencias:** Cargo no clona ni compila fuentes de Ábada. Los paquetes incluyen el ejecutable y `abada-release.json`. La versión fijada es `v1.0.0-rc.1`; `rc.2` no superó la compatibilidad de sintaxis. Se publican Linux x86_64, Windows x86_64 y macOS Apple Silicon arm64; no macOS Intel sin asset upstream. El build falla si falta el asset, el target no existe o el checksum difiere.
- **Referencia:** [ADR-0004](adr/0004-abada-release-adapter.md), [lock de assets](../tools/abada-assets.lock.json), [Arquitectura](ARCHITECTURE.md), [workflow de CI](../.github/workflows/ci.yml), [workflow de binarios](../.github/workflows/release-binaries.yml).

## Añadir una decisión

Usa `D-NNNN` correlativo y registra fecha, estado (`Propuesta`, `Aceptada`,
`Rechazada` o `Sustituida`), contexto, decisión, consecuencias y referencias.
Para cambios del lenguaje o contratos públicos, enlaza la RFC que los aprobó.
No reescribas una decisión histórica: crea otra y enlaza ambas.
