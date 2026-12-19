# Propuesta de Sprint 9 — «Preparación beta y contratos públicos»

> **Estado: BORRADOR; pendiente de aprobación.** No autoriza empezar las fases,
> cambiar la versión ni crear tags. Objetivo tentativo: preparar, sin prometerlo,
> una posible transición `0.0.x → 0.1.0` conforme a `docs/VERSIONING.md`.

## Objetivo

Convertir el estado estable alcanzado en `v0.0.10` en una base que pueda recibir
una política de compatibilidad beta explícita: inventario de interfaces,
migración honesta, documentación accesible, builds reproducibles y decisiones
técnicas rastreables.

El foco es madurez y contratos, no añadir sintaxis. `.dur` v1.1 sigue congelado;
cualquier cambio de gramática o semántica requiere primero una RFC aprobada.
Las ocho fases se conservan aisladas, cada una con prueba y commit propio. El
bump a `0.1.0`, changelog final y tag serían un cierre separado, tras todos los
gates y revisión expresa.

## Fases candidatas

| # | ID | Alcance candidato | Criterio de aceptación candidato |
|---|---|---|---|
| 92 | **GOB-08** | Auditoría de compatibilidad para la transición beta | `docs/COMPATIBILITY.md` inventaría CLI, crates públicos, formatos y diagnósticos; clasifica cada superficie como estable, experimental o interna, con evidencias y cambios de `0.0.x` relevantes. No se cambia comportamiento en esta fase. |
| 93 | **DOC-15** | Guía de migración `0.0.x → 0.1.0` | Guía derivada de la auditoría: cambios realmente necesarios, ejemplos antes/después y declaración explícita si una interfaz no requiere migración; checker de enlaces y referencias al contrato. |
| 94 | **DOC-14** | Sitio de documentación generado con Durero | Sitio estático navegable generado desde fuentes versionadas, con búsqueda/índice básico, enlaces locales comprobados y un build reproducible; sin descargar recursos externos no fijados. |
| 95 | **ING-17** | Publicación de documentación | Publicar el sitio versionado como artefacto estático (GitHub Pages u otro destino acordado); CI verifica el build y la publicación no usa credenciales amplias. Evaluar docs.rs por separado: hoy Durero depende de Ábada como path dependency y no publica en crates.io. |
| 96 | **ING-18** | Tiempo de compilación en frío | Medir al menos tres builds limpios en CI, informar medianas/máximos y toolchain; optimizar y pasar el umbral aprobado (<2 min) sin depender de la caché de Cargo. |
| 97 | **ING-22** | Aislar artefactos con `CARGO_TARGET_DIR` | Los scripts y workflows dejan de asumir `./target`; una ejecución con directorio de artefactos temporal personalizado pasa las compuertas y recoge sus reportes correctamente. |
| 98 | **ING-23** | Registro de ADRs | `docs/adr/` tiene índice y decisiones arquitectónicas fechadas con estado, contexto, alternativas y consecuencias; enlaces y campos se validan automáticamente. Se coordina con `DECISIONS.md` sin duplicar su función de gobernanza. |
| 99 | **GOB-12** | Revisión final de preparación beta | Autorrevisión documentada coteja compatibilidad, guía de migración, documentación, cobertura ≥80 %, `cargo doc`, benchmarks, validación PDF y gates completos; produce recomendación explícita «apto/no apto», sin cambiar versión ni crear tag. |

## Orden sugerido y dependencias

1. **GOB-08 → DOC-15**: establecer primero qué interfaces se prometen; escribir la
   migración a partir de hallazgos reales, no de cambios hipotéticos.
2. **DOC-14 → ING-17**: generar y verificar el sitio antes de publicarlo.
3. **ING-18 e ING-22**: mejorar y medir la experiencia de build; pueden avanzar
   en paralelo con documentación, cada una en su commit.
4. **ING-23**: desarrollar el registro de ADRs en una fase independiente.
5. **GOB-12**: revisar evidencia y cerrar con recomendación; si hay gaps, quedan
   explícitos y bloquean la promoción.

## Gates y fuera de alcance

- `cargo test --workspace --locked`, `tools/check-all.sh`, cobertura ≥80 %,
  `cargo doc`, Clippy/formato, benchmarks y validación PDF deben quedar verdes.
- Mantener `Cargo.lock` y dependencias externas fijadas; documentación y builds
  no descargan recursos sin versión/hash.
- No cambiar la gramática `.dur`, la semántica ni el contrato de salida sin RFC.
- El sprint no publica `0.1.0`: el commit de bump/changelog y el tag/release son
  un cierre posterior, después de aprobar la recomendación y los gates verdes.
- Fuera de alcance: funciones de lenguaje nuevas, promesas de API que no aparezcan
  en la auditoría, publicación en crates.io y rediseño del formato PDF.

## Decisiones pendientes para aprobación

1. Confirmar que la meta es preparar la beta `0.1.0`, no una release `0.0.11`.
2. Elegir destino público del sitio (GitHub Pages es la opción inicial propuesta).
3. Fijar el alcance exacto de interfaces que se consideran públicas para crates,
   CLI, diagnósticos y formatos.
4. Confirmar ocho fases aisladas, sus criterios y el umbral de build frío.
