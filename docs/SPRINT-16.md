# Sprint 16 — «Bloques semánticos básicos» · PROPUESTA

**Estado:** propuesta de alcance; no iniciada. Sprint 15 fue aprobado el 2026-12-17.
**Objetivo:** ampliar `.dur` v1.1 de forma compatible con bloques `quote`, `note`
y `code`, con semántica equivalente en PDF y HTML. La sintaxis normativa y las
reglas de compatibilidad se fijan primero mediante RFC-0013.
**Base de roadmap:** hito v0.3.0, limitado a bloques semánticos en este sprint.
Columnas e inclusiones quedan fuera de este alcance y requieren diseño/fases
propias; no se amplía silenciosamente la gramática.
**Regla propuesta:** cinco fases secuenciales, cada una con commit independiente.

| Fase | Entrega propuesta | Criterio de aceptación |
|---|---|---|
| 130 | RFC-0013 para `quote`, `note` y `code`. | Define gramática exacta, terminadores/anidamiento, metadatos opcionales, diagnósticos, representación compartida, render PDF/HTML, límites y compatibilidad aditiva con `.dur` v1.1. No se implementa sintaxis antes de aceptar el RFC. |
| 131 | AST y parser para los tres bloques. | Parseo de bloques válidos; errores localizados para apertura/cierre, anidamiento y contenido malformado; corpus y pruebas deterministas según RFC-0013. |
| 132 | Render semántico de `quote` y `note` en PDF/HTML. | Ambos backends preservan contenido y rol semántico; estilo controlado por plantilla, sin markup ejecutable, y salida estable para documentos existentes. |
| 133 | Render de `code` en PDF/HTML. | Texto literal escapado en HTML y texto preformateado en PDF con fuente mono, ajuste/overflow definido por RFC, sin ejecución ni resaltado dependiente de red. |
| 134 | Fixtures, documentación y gates de cierre. | Casos positivos/negativos por bloque, paridad PDF/HTML, determinismo, manuales y `check-all`, Clippy, fmt y diff-check en verde. |

## Límites de la propuesta

- No cambia la versión normativa `.dur` v1.1: solo extensiones aditivas aprobadas
  por RFC-0013, con compatibilidad de los documentos existentes.
- No incluye `columns`, `span`, `include`, resaltado sintáctico, nuevas opciones
  de plantilla ni publicación de versión.
- No empieza implementación hasta que el alcance de Sprint 16 y RFC-0013 estén
  aprobados expresamente.
- Cada fase deberá añadir pruebas junto con su cambio; el cierre técnico no
  autoriza tag, release ni publicación.

## Registro de fases

| Fase | Commit | Estado |
|---|---|---|
| 130 | — | propuesta; pendiente de aprobación |
| 131 | — | propuesta; pendiente de aprobación |
| 132 | — | propuesta; pendiente de aprobación |
| 133 | — | propuesta; pendiente de aprobación |
| 134 | — | propuesta; pendiente de aprobación |
