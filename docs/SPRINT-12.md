# Sprint 12 — «Carga segura y preflight `.durt`» · 5 fases

**Objetivo:** exponer `--template-file`, cargar y validar `.durt` v1 y resolver
sus activos locales antes de cualquier emisión, con staging que evite resultados
parciales. Todavía no se aplican tokens a los renderizadores (Sprint 13).
**Estado:** en curso; Sprint 11 fue aprobado expresamente para continuar.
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
| 113 | `4fd5000` | hecho |
| 114 | — | pendiente |
