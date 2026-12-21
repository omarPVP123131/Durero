# Sprint 13 — «Tokens compartidos de plantilla» · 5 fases

**Objetivo:** aplicar en PDF y HTML la geometría de página, los márgenes y la
paleta validados por `.durt`, respetando herencia de perfil y flags explícitos.
**Estado:** completado; pendiente de revisión/aprobación del usuario antes
de Sprint 14.
**Regla:** cinco fases secuenciales, un commit independiente por fase.

| Fase | Entrega | Criterio de aceptación |
|---|---|---|
| 115 | Modelo común de overrides de presentación y normalización de color/tamaño. | Los tokens ausentes heredan; los presentes conservan su tipo y unidad; separa herencia de perfil, tokens y overrides CLI. |
| 116 | Aplicar geometría y paleta en PDF. | MediaBox, caja de composición, fondo, tinta, acento, soft y rule reflejan el mismo estilo validado; salida sin `.durt` no cambia. |
| 117 | Aplicar geometría y paleta en HTML. | `@page` y CSS generado usan los mismos valores que PDF, sin interpolar CSS arbitrario. |
| 118 | Resolver `extends` como perfil base y prioridad de flags. | El perfil del `.durt` prevalece sobre `.dur`; `--page-size`, `--margin` y `--theme` escritos prevalecen sobre tokens; defaults implícitos no borran overrides. |
| 119 | Fixtures compartidos, documentación y gates. | Un mismo `.durt` prueba PDF/HTML, herencia, flags y defaults; `check-all`, Clippy, docs y determinismo pasan. |

## Límites

- No cambia `.dur` v1.1 ni el esquema `.durt` v1.
- Los archivos `font.*` se prevalidan pero no se consumen todavía por los
  renderizadores; validación binaria, subset PDF y activos CSS locales son
  Sprint 15. El perfil heredado sí selecciona las métricas/tipografía integrada.
- Las regiones, columnas y flujo multipágina pertenecen a Sprint 14.
- No se publica `v0.2.0`; la entrega se revisa antes de Sprint 14.

## Registro de fases

| Fase | Commit | Estado |
|---|---|---|
| 115 | `87b4a04` | hecho |
| 116 | `cd0b906` | hecho |
| 117 | `8ae626d` | hecho |
| 118 | `e47323a` | hecho |
| 119 | `c44f7ee` | hecho |

**Validación final:** el fixture compartido
`crates/durero-cli/tests/fixtures/tokens-compartidos.durt` se verifica en PDF y
HTML, con herencia, flags explícitos y tokens omitidos.
`CARGO_PROFILE_TEST_DEBUG=0 cargo test -p durero-cli --locked` (27 unitarias,
66 de integración), `cargo test -p durero-template --locked` (16),
`cargo test -p durero-pdf --locked` (19),
`cargo clippy --workspace --all-targets --locked` y
`CARGO_PROFILE_TEST_DEBUG=0 bash tools/check-all.sh` → **check-all: OK**.

No se inicia Sprint 14 hasta presentar este cierre y recibir aprobación expresa.
