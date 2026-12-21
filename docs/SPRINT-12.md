# Sprint 12 — «Carga segura y preflight `.durt`» · 5 fases

**Objetivo:** exponer `--template-file`, cargar y validar `.durt` v1 y resolver
sus activos locales antes de cualquier emisión, con staging que evite resultados
parciales. Todavía no se aplican tokens a los renderizadores (Sprint 13).
**Estado:** completo; entrega para revisión y aprobación expresa antes de Sprint 13.
**Regla:** cinco fases exactas, secuenciales, cada una en un commit independiente.

| Fase | Entrega | Criterio de aceptación |
|---|---|---|
| 110 | Opción CLI `--template-file` y plumbing en compilación/`check`; carga, parseo y validación del `.durt`. | Ruta opcional; sin flag conserva comportamiento; archivo inválido genera diagnóstico localizado y falla antes de verificar/empezar salida. |
| 111 | Resolver activos de fuente bajo la raíz canónica del `.durt`. | Rechaza ausente/no regular y symlink fuera; impone rutas relativas, 8 MiB por archivo y 32 MiB totales; lectura acotada y sin panic. |
| 112 | Asegurar orden común de preflight para compilación, `check`, `watch` y `serve`. | `.durt` y activos se resuelven antes de parsear/verificar `.dur` o crear el destino; fallos no alteran artefactos previos. |
| 113 | Staging/publicación segura de salidas. | HTML/PDF se calculan antes de publicar; errores al preparar no dejan archivos parciales ni destruyen destinos anteriores. |
| 114 | Fixtures, documentación de la CLI y gates. | Casos válidos/inválidos de CLI y activos; `check-all`, determinismo, fmt, Clippy y docs en verde; Sprint 12 se entrega antes de Sprint 13. |

## Límites

- No se cambia `.dur` v1.1 ni se aplican aún paleta/geometría/tipografía a HTML o PDF.
- No se conecta el contenido de fuentes al PDF/HTML; su validación binaria,
  subset y copia local quedan en Sprint 15. Este sprint verifica solo ruta,
  contención, archivo regular y límites de lectura.
- No se publica `v0.2.0`; la publicación sigue condicionada por sus gates.

## Registro de fases

| Fase | Commit | Estado |
|---|---|---|
| 110 | `5b81517` | hecho |
| 111 | `a8921fa` | hecho |
| 112 | `dffe89a` | hecho |
| 113 | `19fe7a8` | hecho |
| 114 | `4f0f7e1` | hecho |

La guía operativa de la opción está en [`DURT-CLI.md`](DURT-CLI.md).

## Cierre y validación

- `cargo test -p durero-template --locked`: **14 pasaron**.
- `CARGO_PROFILE_TEST_DEBUG=0 cargo test -p durero-cli --locked`: **25 unitarias
  y 63 de integración pasaron**.
- `cargo clippy --workspace --all-targets --locked`: pasó sin avisos.
- `CARGO_PROFILE_TEST_DEBUG=0 bash tools/check-all.sh`: **`check-all: OK`**;
  arnés 30/30, QA-04 14/14 y determinismo 32/32.
- Los gates locales verifican la configuración CI nativa Windows/macOS y los
  cuatro destinos de release; no se ejecutó una acción remota en esta sesión.
- Se conservó `.dur` v1.1 y la salida sin `--template-file`. La opción solo
  valida/carga el modelo y los activos; aún no cambia composición ni aplica
  fuentes a los renderizadores.
- Sprint 13 inició tras la aprobación expresa posterior del usuario («Sigue»).
