# Sprint 14 — «Regiones y flujo multipágina» · 5 fases

**Objetivo:** consumir en PDF y HTML las regiones, columnas, separación y flujo
ya permitidos por el esquema `.durt` v1; conservar la paridad declarada en
RFC-0012 y la composición anterior cuando esos tokens estén ausentes.
**Estado:** en curso, iniciado tras la aprobación expresa del cierre de Sprint 13.
**Regla:** cinco fases secuenciales, un commit independiente por fase.

| Fase | Entrega | Criterio de aceptación |
|---|---|---|
| 120 | Modelo compartido de layout desde tokens validados. | Extrae `layout.body.columns`, `layout.body.gap_pt`, `layout.flow` y hasta 32 regiones (rol, rectángulo, columnas/gap opcionales) en tipos; campos ausentes heredan; no amplía `.durt` v1 ni acepta contenido arbitrario. |
| 121 | Región body, columnas y separación en PDF. | PDF usa `region.*` con rol `body` para su caja de composición, y aplica `layout.body.columns/gap_pt` o los overrides de la región; sin tokens conserva el resultado existente. |
| 122 | Regiones de maestro y flujo en PDF. | `cover/header/body/footer` se posicionan según rectángulos tipados; `continuous` conserva el flujo y `section-break` inicia cada sección posterior a la primera en página nueva, determinísticamente. |
| 123 | Regiones, columnas y flujo en HTML. | HTML produce geometría/CSS tipado equivalente a PDF: regiones en puntos, columnas/gap y saltos por sección; ningún valor de `.durt` se trata como CSS libre. |
| 124 | Fixture común, documentación y gates. | Fixtures prueban ambos backends, herencia y ausencia de tokens; documentos reflejan el soporte real; `check-all`, Clippy, pruebas y determinismo pasan. |

## Límites y contrato

- No cambia `.dur` v1.1 ni el esquema `.durt` v1. Solo se consumen claves ya
  declaradas y validadas por RFC-0012.
- No se añaden tokens para tipografía ni activos de fuente. La carga/validación
  de fuentes para render continúa fuera de este sprint, según el plan vigente.
- Una misma región/flujo tiene la misma interpretación en PDF y HTML. No se
  interpolan CSS, HTML ni código; no se silencian tokens declarados.
- Se conserva prioridad: perfil integrado → `extends`/tokens presentes → flags
  explícitos de CLI. Los defaults implícitos no eliminan overrides.
- No se publica `v0.2.0`; presentar Sprint 14 completo para revisión antes de
  cualquier sprint posterior.

## Registro de fases

| Fase | Commit | Estado |
|---|---|---|
| 120 | `a9d2196` | hecho |
| 121 | `4b5aced` | hecho |
| 122 | `ddc0edd` | hecho |
| 123 | `24c926e` | hecho |
| 124 | `5e0e88e` | hecho |

**Validación final:** fixtures `layout-compartido.durt` y `layout-portada.durt`
se ejecutan contra PDF y HTML; geometría fuera del perfil/tamaño de página
falla antes de crear salidas. `CARGO_PROFILE_TEST_DEBUG=0 cargo test -p durero-cli
--locked` (28 unitarias, 69 integración), `cargo test -p durero-template --locked`
(17), `cargo test -p durero-pdf --locked` (22), Clippy del workspace y
`CARGO_PROFILE_TEST_DEBUG=0 bash tools/check-all.sh` → **check-all: OK**.

No se inicia Sprint 15 sin presentar el cierre de Sprint 14 y recibir aprobación expresa.
