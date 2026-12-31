# Registro de decisiones

Este registro resume decisiones vigentes de arquitectura y gobernanza. Las
entradas heredadas se documentan el **2026-12-17**; no se atribuyen fechas
históricas que no estén respaldadas por el historial disponible. Los nuevos
IDs son correlativos, inmutables y no se reutilizan; una decisión sustituida
recibe un nuevo ID que enlaza a la anterior.

## D-0001 — Workspace Rust pequeño y Ábada fijada por ruta

- **Fecha de registro:** 2026-12-17 · **Estado:** Sustituida por D-0007
- **Contexto:** Durero verifica sus bloques `calc` mediante el checker de Ábada;
  los builds deben ser reproducibles en checkout local y CI.
- **Decisión:** Mantener los cinco crates de Durero en un workspace Cargo y
  consumir `abada_checker` por `../abada-src/checker`, fijando Ábada en
  `v1.0.0-rc.1`. El workspace de Durero no añade dependencias de crates.io.
- **Consecuencias:** El entorno de desarrollo clona Ábada en la ruta hermana;
  CI debe fijar el tag y los comandos usan `--locked`.
- **Referencia:** [`Cargo.toml`](../Cargo.toml), [`CONTRIBUTING.md`](../CONTRIBUTING.md).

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

- **Fecha de registro:** 2026-12-17 · **Estado:** Aceptada
- **Contexto:** El acoplamiento directo de `durero-verify` con `abada_checker` obliga a clonar y compilar el workspace de Ábada desde una ruta hermana. Además, hay salidas de pruebas y showcases dentro del árbol del repo.
- **Decisión:** Definir un puerto de Durero para la ejecución/verificación de Ábada y aislar su adaptador. Los binarios de release incluirán el ejecutable oficial de Ábada, descargado para el target exacto y verificado por SHA-256. Resolver la estable más reciente; si no hay estable, usar la pre-release más reciente. Renombrar rutas fuente a inglés, conservar documentación y comentarios en español, y mantener salidas generadas fuera del repo.
- **Consecuencias:** CI no clona ni compila el código fuente de Ábada. Si upstream no publica asset compatible o el checksum no valida, el build falla explícitamente. Los artefactos de showcase y test no se versionan. Los cambios de estructura se migran en etapas con pruebas de caracterización, suite completa y commits locales revisables; no se publica en GitHub hasta una aprobación posterior.
- **Referencia:** [ADR-0004](adr/0004-abada-release-adapter.md), [Arquitectura objetivo](ARCHITECTURE.md), [workflow de CI](../.github/workflows/ci.yml), [workflow de binarios](../.github/workflows/release-binaries.yml).

## Añadir una decisión

Usa `D-NNNN` correlativo y registra fecha, estado (`Propuesta`, `Aceptada`,
`Rechazada` o `Sustituida`), contexto, decisión, consecuencias y referencias.
Para cambios del lenguaje o contratos públicos, enlaza la RFC que los aprobó.
No reescribas una decisión histórica: crea otra y enlaza ambas.
