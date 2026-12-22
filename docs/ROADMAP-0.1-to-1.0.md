# Plan de versiones: v0.1.0 → v1.0.0

**Estado:** propuesta de planificación; no cambia contratos ni autoriza publicaciones.  
**Punto de partida:** v0.1.0 está publicada con fuentes, pero su distribución nativa aún queda pendiente de completar y verificar.  
**Meta acordada:** recorrer los hitos minor `0.1.0` a `0.30.0` inclusive antes de evaluar `1.0.0`.

> Un número de versión no obliga a publicar por calendario. Cada hito se libera solo cuando sus criterios están implementados, documentados y pasan los gates; si no, se aplaza. Los temas se pueden reordenar mediante decisión registrada, sin saltarse los requisitos de compatibilidad.

## Principios de ejecución

1. **Sprints de cinco fases:** desde Sprint 10, cada sprint contiene exactamente cinco fases; cada fase termina en un commit independiente. Se entrega un sprint completo y se espera aprobación explícita antes de comenzar el siguiente.
2. **Un minor, un contrato claro:** cada versión agrupa un conjunto acotado de entregas, criterios comprobables y notas de migración.
2. **Estabilidad aditiva:** durante `0.x`, los cambios incompatibles se evitan; si fueran indispensables, requieren RFC, migración y aviso explícito. Desde `1.0.0` se congelan los contratos públicos definidos.
3. **RFC antes de ampliar sintaxis o formatos:** aplica al lenguaje `.dur`, plantillas, formatos de salida y contratos CLI/JSON/LSP.
4. **Gates antes de publicar:** formato, Clippy, pruebas, cobertura, arnés, ejemplos, QA de entradas malformadas, seguridad, documentación, build frío, matriz nativa y smoke tests. Un gate fallido detiene la promoción.
5. **Distribución completa:** conservar fuentes; para cada release comprometida, verificar paquetes de Linux x86_64, Windows x86_64, macOS Intel y Apple Silicon, sus checksums y `SHA256SUMS.txt`.
6. **Cierre auditable:** actualizar changelog, versión, registro de decisiones y guía de migración; comprobar assets y checksums en GitHub Release después del workflow.
7. **Seguridad de credenciales:** no guardar claves privadas, tokens ni `.git/config` en Drive. Para respaldo, usar `git bundle` (historial y refs sin secretos de autenticación).

## Hitos minor propuestos

| Versión | Tema principal | Alcance / criterio de salida |
|---|---|---|
| **0.1.0** | Base beta y contrato público | Completar/verificar la distribución nativa de cuatro plataformas, checksums y tarball de fuentes; confirmar CI, binarios y assets de release. No iniciar la siguiente promoción con esta pendiente. |
| **0.2.0** | Plantillas personalizadas (`PLA-24`) | Resolver RFC-0012; diseñar e implementar formato declarativo `.durt` para PDF/HTML, layouts y fuentes locales; validación, límites de recursos, rechazo de código/markup ejecutable y pruebas de seguridad. Precisar soporte real de TTF/OTF y contornos aceptados. |
| **0.3.0** | Flujo de contenido y estructura | Sprint 16 entrega `quote`, `note` y `code` literal mediante RFC-0013; columnas e inclusiones siguen diferidas y requieren RFC/fases adicionales antes de considerar completo este hito. |
| **0.4.0** | Sintaxis y diagnósticos | Escapes uniformes, columnas reales en spans, listas y sugerencias; actualizar EBNF, spec y golden tests. |
| **0.5.0** | Contratos y reportes verificables | Ampliar `--json` con spans/valores estables, códigos de diagnóstico y tiempos por capa; publicar esquema y compatibilidad del reporte. |
| **0.6.0** | Tablas y datos | Completar semántica compartida PDF/HTML para tablas multipágina, celdas y totales; métricas de tablas grandes y casos límite. |
| **0.7.0** | Citas y bibliografía | Mejorar importación BibTeX/RIS/JSON, estilos, citas con página y enlaces; fixtures deterministas y referencias rotas como diagnósticos. |
| **0.8.0** | Figuras e imágenes | Aumentar robustez de formatos, transparencia, SVG permitido y flotantes; sanitización, límites de tamaño y pruebas de archivos hostiles. |
| **0.9.0** | Tipografía y paginación | Mejoras medibles en saltos, viudas/huérfanas, tracking y reportes tipográficos; comparar fixtures y evitar regresiones visuales. |
| **0.10.0** | Matemática y accesibilidad web | MathML/semántica accesible en HTML, notación y enlaces; pruebas de lector/estructura y equivalencia semántica. |
| **0.11.0** | PDF accesible y calidad documental | Mejorar etiquetas, metadatos y estructura accesible donde sea técnicamente verificable; auditorías automatizadas y documentación de límites. |
| **0.12.0** | Formatos de salida | Revisar EPUB y otros formatos existentes; definir por RFC contratos, seguridad y paridad semántica antes de ampliar. |
| **0.13.0** | Rendimiento y uso de memoria | Benchmarks reproducibles de documentos, tablas e imágenes; optimizaciones con límites y sin cambiar resultados contractuales. |
| **0.14.0** | CLI y automatización | Mejoras aditivas de opciones/configuración, selección de salida y errores; contratos de códigos de salida y compatibilidad de scripts. |
| **0.15.0** | LSP y experiencia de edición | Diagnósticos incrementales, completion y acciones de editor; pruebas de ciclo completo, concurrencia y cierre de documentos. |
| **0.16.0** | Formateador y herramientas de proyecto | Formato canónico, configuración de proyecto y validación; idempotencia, preservación semántica y migración documentada. |
| **0.17.0** | Plantillas integradas y galería | Completar plantillas pendientes y catálogo reproducible de muestras PDF/HTML; licencias de assets y pruebas de render. |
| **0.18.0** | Internacionalización | Reglas/formatos localizados y metadatos multilingües sin alterar documentos existentes; RFC, fallbacks y tests por locale. |
| **0.19.0** | Seguridad y cadena de suministro | Auditoría de dependencias, entradas y empaquetado; SBOM/procedencia si es viable, permisos mínimos y revisión de amenazas actualizada. |
| **0.20.0** | APIs de integración | Definir superficie estable para uso desde otras herramientas, si procede; RFC, ejemplos, compatibilidad y política de deprecación. |
| **0.21.0** | Escalabilidad de documentos | Rendimiento y comportamiento en documentos extensos, caché controlada y límites de recursos; benchmarks de regresión. |
| **0.22.0** | Compatibilidad multiplataforma | Endurecer rutas, Unicode, permisos, procesos y diferencias de sistemas; pruebas nativas Linux/Windows/macOS y guía de soporte. |
| **0.23.0** | Reproducibilidad de artefactos | Mejorar reproducibilidad, metadatos y verificación de checksums; ensayo independiente de instalación/actualización desde cada paquete. |
| **0.24.0** | Documentación y onboarding | Tutoriales, recetas y proyectos iniciales alineados con contratos; validar cada ejemplo en CI y cerrar enlaces/guías obsoletos. |
| **0.25.0** | Usabilidad de errores y recuperación | Mensajes con contexto, códigos estables, sugerencias accionables y salidas legibles; pruebas de regresión de diagnósticos. |
| **0.26.0** | Auditoría de compatibilidad | Inventario de todos los contratos CLI, `.dur`, JSON, LSP, plantillas y salidas; identificar incompatibilidades y publicar matriz de soporte. |
| **0.27.0** | Candidata funcional completa | Completar fases prioritarias del roadmap existente; congelar nuevas funciones durante el endurecimiento y resolver fallos de severidad alta. |
| **0.28.0** | Estabilización y migraciones | Ensayo de actualización desde `0.1.0` y versiones intermedias; probar migraciones, proyectos reales y reversión de errores. |
| **0.29.0** | RC1 y congelación de contratos | Publicar candidata solo tras gates; fijar spec, CLI, JSON, LSP, formatos y plantillas objetivo; aceptar solo correcciones y seguridad. |
| **0.30.0** | RC final y auditoría de salida | Resolver bloqueantes de RC, repetir matriz completa, verificar paquetes/checksums, docs, licencias y seguridad; aprobar checklist `1.0.0` sin pendientes críticos. |
| **1.0.0** | Estabilidad mayor | Publicar únicamente cuando el contrato congelado, política SemVer, migraciones, soporte, documentación y distribución completa estén aprobados y verificados. |

## Gate de cada versión

- [ ] Alcance y criterios de aceptación completados; no hay tareas críticas abiertas.
- [ ] RFC/ADR y decisión de compatibilidad actualizados cuando aplique.
- [ ] `CHANGELOG`, versión, quickstart y migración actualizados.
- [ ] `cargo fmt`, Clippy, check, pruebas, cobertura y `tools/check-all.sh` en verde.
- [ ] Arnés, ejemplos, corpus malformado, determinismo, seguridad y benchmarks pasan.
- [ ] Builds nativos y smoke tests completos en los cuatro targets; fuentes conservadas.
- [ ] Tag y versión Cargo coinciden; GitHub Release tiene paquetes y checksums verificados.

## Gate adicional para `1.0.0`

- Cero cambios incompatibles pendientes o documentados sin migración.
- Contratos CLI, códigos de salida, JSON v1+, LSP, lenguaje `.dur`, plantillas y formatos publicados y congelados.
- Política de soporte, deprecación y seguridad publicada.
- Todos los issues bloqueantes cerrados; lista de conocidas no críticas explícita.
- Instalación y smoke test repetidos desde artefactos descargados, no solo desde el árbol de CI.
- Aprobación final expresa antes de crear/publicar el tag `v1.0.0`.

## Nota sobre autonomía y publicaciones

Este documento organiza el trabajo, pero no implica ejecución continua fuera de la sesión ni autorización para saltar gates. El desarrollo puede avanzar por hitos y dejar commits locales; publicar exige acceso autenticado seguro y gates verdes. Nunca compartir ni subir una clave SSH privada al chat o a Drive; usar un mecanismo de credenciales de alcance mínimo que el usuario controle.
