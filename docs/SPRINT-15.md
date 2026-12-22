# Sprint 15 — «Fuentes locales validadas» · 5 fases

**Objetivo:** consumir los roles `font.*` del `.durt` v1 en PDF y HTML bajo el
contrato de RFC-0012: TrueType outlines, preflight binario/licencia, subset PDF
y activos HTML locales, con publicación transaccional.
**Estado:** completado y aprobado el 2026-12-17.
**Regla:** cinco fases secuenciales, un commit independiente por fase.

| Fase | Entrega | Criterio de aceptación |
|---|---|---|
| 125 | Modelo tipado de roles de fuente y preflight SFNT seguro. | Extrae body/heading/caption/mono sin rutas arbitrarias; valida estructura y límites de tablas, formato TrueType `glyf/loca`, `OS/2.fsType` y rechaza CFF/CFF2, colecciones y fuentes variables con diagnósticos localizados. |
| 126 | Consumo de fuentes `.durt` en PDF. | Incrusta solo subconjuntos permitidos; asigna fuentes por rol según RFC; `--ttf` explícito conserva su prioridad heredada; sin activos mantiene los bytes actuales. |
| 127 | Activos tipográficos locales en HTML. | Copia solo fuentes preflightadas a `fonts/` con nombres derivados de rol, genera `@font-face` tipado y no emite URLs externas ni `data:`. |
| 128 | Publicación transaccional de PDF, HTML y fuentes. | Staging/rollback cubre todos los artefactos; rechaza colisiones de nombres y conserva destinos existentes ante error. |
| 129 | Fixtures de seguridad/paridad, documentación y gates. | Fixtures positivos y negativos cubren TTF, permisos, rol y salida; `check-all`, Clippy, docs y determinismo pasan. |

## Límites y contrato

- No cambia `.dur` v1.1 ni `.durt` v1; solo aplica las cuatro claves `font.*`
  ya existentes.
- Se admiten sfnt TrueType `0x00010000` o `true` con `glyf/loca`; OpenType
  `OTTO`/CFF/CFF2, variable, TTC/OTC, color y bitmap-only se rechazan.
- Se rechaza embedding restringido (`OS/2.fsType & 0x0002`), no-subsetting
  (`0x0100`) y bitmap-only (`0x0200`); falta de `OS/2` o tabla truncada es error.
  El permiso técnico no sustituye licencia/derechos de redistribución.
- Se preservan límites actuales: 8 MiB por archivo, 32 MiB total y máximo de
  activos/rutas de RFC-0012; nada de red, CSS libre, fallback silencioso o
  escritura fuera de staging.
- Sin `--template-file` ni `--ttf` explícito se conserva la salida determinista
  existente. No se publica `v0.2.0` como parte de este sprint; el release
  mantiene gates y autorización independientes.

## Registro de fases

| Fase | Commit | Estado |
|---|---|---|
| 125 | `c4aab9f` | implementada; pruebas focalizadas y `check-all` pasan |
| 126 | `efac59f` | implementada; PDF por rol, prioridad `--ttf` y pruebas pasan |
| 127 | `d4f2da1` | implementada; `@font-face` y activos locales con pruebas pasan |
| 128 | `b6b5963` | implementada; rollback parcial preserva PDF, HTML y fuentes |
| 129 | `29d1fce` | documentación, seguridad, determinismo y gates finales pasan; Sprint aprobado |
