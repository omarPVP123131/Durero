# Sprint 11 — «Parser `.durt` v1» · 5 fases

**Objetivo:** implementar el parser/modelo de datos del contrato aprobado en Sprint 10, sin conectar aún el CLI ni alterar renderizadores.  
**Estado:** en curso; se espera aprobación al cerrar antes de Sprint 12.  
**Regla:** exactamente cinco fases; cada fase tiene un commit independiente, prueba propia y commit aislado.

| Fase | Entrega | Criterio de aceptación |
|---|---|---|
| 105 | Crate `durero-template`, AST de asignaciones y diagnósticos con archivo/línea. | Parser base `.durt` versionado; prueba de encabezado, orden, errores sintácticos localizados; crate sin dependencias. |
| 106 | Lexer y valores tipados. | Cadenas con solo `\\` y `\"`, bool, número finito, lista numérica, comentarios fuera de strings; pruebas de sintaxis malformada. |
| 107 | Esquema cerrado y validación de tipos. | `durt_version=1`, perfiles/tokens permitidos, claves desconocidas/duplicadas/tipo incorrecto rechazados. |
| 108 | Límites y validación semántica. | Límites de bytes/líneas/claves/listas, rangos geométricos, paleta, regiones y rutas de fuente; sin panic con entradas hostiles. |
| 109 | Fixtures, documentación del parser y gates de CI. | Ejemplo de RFC parseable, corpus inválido esperado, `check-all` y tests de crate verdes; API documentada. |

## Fuera de alcance

- No añade `--template-file`, no cambia HTML/PDF ni emite activos; eso corresponde a Sprint 12 en adelante.
- No cambia `.dur` v1.1 ni añade dependencias externas.
- La distribución `v0.1.0` sigue pendiente de push autenticado/Actions verde y assets comprobados.

## Registro de fases

| Fase | Commit | Estado |
|---|---|---|
| 105 | `c21b969` | hecho |
| 106 | `1c3b728` | hecho |
| 107 | `4acc14a` | hecho |
| 108 | por registrar al cerrar la fase | hecho |
| 109 | — | pendiente |
