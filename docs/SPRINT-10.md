# Sprint 10 — «Contrato ejecutable de plantillas» · 5 fases

**Objetivo:** cerrar las decisiones de diseño que bloquean la implementación de PLA-24 (`.durt`) antes de tocar el pipeline de render. El sprint es de diseño/contrato; no declara implementada la carga ni la composición personalizada.  
**Versión candidata:** base de v0.2.0.  
**Estado:** en curso; requiere aprobación del usuario al cerrar antes de iniciar Sprint 11.

Cada fase se entrega en un commit separado, con checker/gate documental en verde. Las fases son secuenciales porque refinan el mismo contrato; no se mezclarán entre sí ni se reescribirá el historial de Sprints 1–9.

| Fase | Alcance | Aceptación verificable |
|---|---|---|
| 100 | Definir sintaxis `.durt` v1 y esquema cerrado, con un ejemplo completo y semántica de campos. | La RFC contiene gramática, ejemplo que pasa por la gramática, regla de versión y rechazo de claves desconocidas/duplicadas. |
| 101 | Precisar fuentes TTF/OTF por firma y contornos, incluida política de incrustación. | Se especifica el subconjunto basado en `glyf/loca`, rechazo CFF/CFF2, validación real de tablas y flags de embedding; no prometer `.otf` por extensión. |
| 102 | Cerrar límites de seguridad y resolución de activos. | Límites concretos para bytes/líneas/claves/fuentes; rutas locales contenidas bajo la plantilla, symlinks fuera rechazados, cero red/código y error antes de emitir. |
| 103 | Fijar precedencia y correspondencia PDF/HTML para layout. | Tabla base → `.durt` → flags explícitos; cada propiedad compartida tiene mapeo y comportamiento ante falta de soporte, sin silencios. |
| 104 | Definir fixtures, pruebas, gates y slices de implementación posteriores. | Matriz que cubre parseo, seguridad, fuentes, PDF/HTML, multipágina, determinismo y cuatro targets; plan de implementación se puede ejecutar por sprints de cinco fases. |

## Dependencias, secuencia posterior y límites

- RFC-0012 continúa siendo borrador hasta aprobación; Sprint 10 la hace precisa, no la convierte en funcionalidad.
- No se cambia `.dur` v1.1, salida por defecto, API CLI existente ni se publica `v0.2.0`.
- La promoción de `v0.1.0` sigue pendiente de que el commit local `5608a8a` llegue al remoto, CI/Actions pasen y los assets se verifiquen.
- La implementación de layout, fuentes y render queda para los siguientes sprints aprobados.

Secuencia candidata para PLA-24 (cada fila se detallará en grupos de cinco fases,
con un commit por fase y aprobación antes de avanzar):

| Sprint | Fases | Entrega candidata |
|---|---:|---|
| 11 | 105–109 | AST `.durt` v1, parser sin dependencias, errores localizados, esquema y límites estructurales |
| 12 | 110–114 | `--template-file`, preflight completo, resolución segura de activos y ausencia de salidas parciales |
| 13 | 115–119 | tokens compartidos de página, paleta y tipografía; precedencia aplicada en PDF y HTML |
| 14 | 120–124 | regiones de portada/cabecera/cuerpo/pie, columnas y composición multipágina determinista |
| 15 | 125–129 | fuentes TTF/OpenType TrueType compatibles, subset PDF, activos HTML locales, guía/migración y gate candidato de v0.2.0 |

Estos son límites tentativos, no autorización de publicación. Las dependencias
reales pueden mover una fase a otro sprint, conservando commits aislados y la
aprobación entre sprints.

## Registro de commits

| Fase | Commit | Estado |
|---|---|---|
| 100 | `6fba4f1` | hecho |
| 101 | `f13ef64` | hecho |
| 102 | `4b17ef4` | hecho |
| 103 | `8895fa4` | hecho |
| 104 | por registrar al cerrar la fase | hecho |
