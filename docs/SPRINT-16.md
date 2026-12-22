# Sprint 16 — «Bloques semánticos básicos» · COMPLETADO PARA REVISIÓN

**Estado:** implementación completa; gates finales en verde. Sprint 16 se entrega para revisión y aprobación expresa. No se inicia Sprint 17 ni se publica versión.
**Objetivo:** ampliar `.dur` v1.1 de forma compatible con bloques `quote`, `note`
y `code`, con semántica equivalente en PDF y HTML. La sintaxis normativa y las
reglas de compatibilidad se fijan primero mediante RFC-0013.
**Base de roadmap:** hito v0.3.0, limitado a bloques semánticos en este sprint.
Columnas e inclusiones quedan fuera de este alcance y requieren diseño/fases
propias; no se amplía silenciosamente la gramática.
**Regla:** cinco fases secuenciales, cada una con commit independiente.

| Fase | Entrega | Criterio de aceptación |
|---|---|---|
| 130 | RFC-0013 para `quote`, `note` y `code`. | Define gramática exacta, terminadores/anidamiento, metadatos opcionales, diagnósticos, representación compartida, render PDF/HTML, límites y compatibilidad aditiva con `.dur` v1.1. No se implementa sintaxis antes de aceptar el RFC. |
| 131 | AST y parser para los tres bloques. | Parseo de bloques válidos; errores localizados para apertura/cierre, anidamiento y contenido malformado; corpus y pruebas deterministas según RFC-0013. |
| 132 | Render semántico de `quote` y `note` en PDF/HTML. | Ambos backends preservan contenido y rol semántico; estilo controlado por plantilla, sin markup ejecutable, y salida estable para documentos existentes. |
| 133 | Render de `code` en PDF/HTML. | Texto literal escapado en HTML y texto preformateado en PDF con fuente mono, ajuste/overflow definido por RFC, sin ejecución ni resaltado dependiente de red. |
| 134 | Fixtures, documentación y gates de cierre. | Casos positivos/negativos por bloque, paridad PDF/HTML, determinismo, manuales y `check-all`, Clippy, fmt y diff-check en verde. |

## Contrato y límites

- No cambia la versión normativa `.dur` v1.1: solo extensiones aditivas aprobadas
  por RFC-0013, con compatibilidad de los documentos existentes.
- No incluye `columns`, `span`, `include`, resaltado sintáctico, nuevas opciones
  de plantilla ni publicación de versión.
- La implementación comenzó tras la aprobación expresa del Sprint 16 y del
  contrato de RFC-0013; no se amplía el alcance aprobado.
- Cada fase deberá añadir pruebas junto con su cambio; el cierre técnico no
  autoriza tag, release ni publicación.

## Validación final

- `CARGO_BUILD_JOBS=1 CARGO_PROFILE_TEST_DEBUG=0 bash tools/check-all.sh` → `check-all: OK`.
- El arnés reporta 31 conformes; el corpus malformado rechaza 14/14 casos; QA-13 completó tres rondas de 1,000 párrafos (mediana 0.082 s, máximo 0.289 s).
- El gate de determinismo verificó 34 archivos idénticos; el checker RFC-0013 verifica 12 contratos de parser, SPEC, editor, fixtures y pruebas.
- `cargo fmt --all -- --check`, Clippy con `-D warnings` y `git diff --check` pasan. No se cambió la versión del binario ni se creó tag o publicación.

## Registro de fases

| Fase | Commit | Estado |
|---|---|---|
| 130 | `98ecd92` | RFC-0013 aceptada, contrato cerrado |
| 131 | `4192c58` | AST, parser, gramática, SPEC, referencias y diagnósticos |
| 132 | `6b012ad` | render semántico de `quote`/`note` en PDF, HTML y EPUB |
| 133 | `66cc282` | código literal, Courier PDF, escape HTML/EPUB y pruebas |
| 134 | — | fixtures, manuales, highlighters/LSP y checker RFC-0013; `check-all: OK`, Clippy, fmt y diff-check en verde |
