# Propuesta de Sprint 8 — «Adopción y experiencia de autoría»

> **Estado: BORRADOR — no aprobado, no implementado.** La selección final de
> fases y sus criterios requiere aprobación antes de abrir commits de producto.
> Se propone como siguiente incremento `v0.0.10`, sujeto a la política de
> versionado y a gates verdes antes del tag.

## Objetivo

Que una persona nueva pueda aprender Durero, crear un documento, editarlo con
herramientas familiares y distribuirlo en un entorno reproducible. El sprint
prioriza onboarding y experiencia de autoría sin cambiar la sintaxis ni la
semántica congelada de `.dur` v1.1; cualquier cambio de lenguaje o plantilla que
lo requiera debe pasar por RFC.

## Fases candidatas

| # | ID | Alcance propuesto | Criterio de aceptación propuesto |
|---|---|---|---|
| 84 | **DOC-08** | Recetario de uso | 30 recetas breves organizadas por tarea; cada receta tiene entrada, comando/salida esperada y enlaces locales válidos. Un verificador detecta enlaces rotos y ejemplos obsoletos. |
| 85 | **DOC-09** | Estilo y convenciones `.dur` | Guía práctica que separa reglas normativas de recomendaciones; ejemplos cubren nombres, estructura, formato y errores comunes sin contradecir `SPEC.md`. Checker de coherencia/enlaces. |
| 86 | **DOC-11** | Tutorial de figuras y tablas | Recorrido desde cero hasta PDF/HTML, con ejemplos ejecutables de figuras, referencias y tablas; CI compila los documentos del tutorial. |
| 87 | **DOC-12** | Guía de diseño de plantillas | Documenta geometría, colores, tipografía y límites de los perfiles existentes; ejemplos reproducibles y revisión contra los perfiles reales del código. |
| 88 | **ECO-14** | Plantillas de ejemplo para usuarios | Paquete pequeño de proyectos iniciales listos para `durero init`, con instrucciones, licencia y smoke test de compilación para cada plantilla. |
| 89 | **HER-16** | Extensión de VS Code | Paquete instalable localmente con resaltado y conexión al LSP ya existente; prueba automatizada de manifiesto, gramática y lanzamiento del servidor. No requiere publicar en Marketplace. |
| 90 | **HER-11** | Servidor local con recarga | `durero serve` sirve una vista previa local y recompila al cambiar el documento; prueba de integración en directorio temporal, errores visibles y límites explícitos de acceso local. |
| 91 | **ECO-05** | Contenedor reproducible | Imagen de construcción con toolchain/dependencias fijados; CI construye la imagen y compila un ejemplo sin acceder a rutas del host ni descargar dependencias sin fijar. |

## Orden sugerido

1. **DOC-08/09/11/12**: acordar contenido y automatizar la validación de ejemplos.
2. **ECO-14**: convertir el material validado en proyectos iniciales reutilizables.
3. **HER-16 y HER-11**: mejorar el ciclo de edición usando el LSP y `watch` ya existentes.
4. **ECO-05**: empaquetar una ruta reproducible de uso/desarrollo y verificarla en CI.

La secuencia puede ajustarse si el esfuerzo de extensión/servidor supera el tamaño
acordado; se recomienda mantener los ocho ítems como fases independientes o
reducir el alcance antes de aprobar, no fusionar fases después de iniciarlas.

## Reglas de cierre propuestas

- Un commit aislado por fase, con identidad Git ya configurada para el repositorio.
- Prueba o checker determinista por fase; ejemplos de documentación deben
  compilarse en CI y no depender de recursos externos no fijados.
- No modificar el lenguaje `.dur` ni los contratos públicos sin RFC aprobado.
- Tras cerrar las fases, actualizar changelog/roadmap en el cierre separado;
  ejecutar todos los gates en `main`, esperar CI verde y solo después crear el
  tag `v0.0.10` para la publicación automatizada.

## Fuera de alcance de esta propuesta

DOC-14 (sitio completo de documentación), ECO-06 (paquetes de distribución para
varios gestores), OUT-09 (DOCX), bibliografía avanzada y cambios a la
especificación del lenguaje. Pueden priorizarse en sprints posteriores o entrar
si se reduce otra fase antes de aprobar el alcance.
