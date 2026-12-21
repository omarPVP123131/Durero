# Sprint 12 — «Carga segura y preflight `.durt`» · 5 fases

**Objetivo:** exponer `--template-file`, cargar y validar `.durt` v1 y resolver
sus activos locales antes de cualquier emisión, con staging que evite resultados
parciales. Todavía no se aplican tokens a los renderizadores (Sprint 13).
**Estado:** en curso; Sprint 11 fue aprobado expresamente para continuar.
**Regla:** cinco fases exactas, secuenciales, cada una en un commit independiente.

| Fase | Entrega | Criterio de aceptación |
|---|---|---|
| 110 | Opción CLI `--template-file` y plumbing en compilación/`check`; carga, parseo y validación del `.durt`. | Ruta opcional; sin flag conserva comportamiento; archivo inválido genera diagnóstico localizado y falla antes de verificar/empezar salida. |
| 111 | Resolver activos de fuente bajo la raíz canónica del `.durt`. | Rechaza ruta absoluta, URL/traversal, symlink fuera, ausente/no regular, >8 MiB por archivo, >16 activos o >32 MiB total; lectura acotada y sin panic. |
| 112 | Orquestar preflight completo antes de síntesis, verificación y creación del destino. | `--check` y compilación comparten preflight; inválidos nunca crean directorio ni alteran artefactos existentes; el archivo `.dur` no cambia. |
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
| 111 | `e1baafb` | hecho |
| 112 | — | pendiente |
| 113 | — | pendiente |
| 114 | — | pendiente |
