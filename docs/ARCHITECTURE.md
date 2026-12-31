# Arquitectura objetivo de Durero

Este documento registra la arquitectura objetivo y el estado verificable del refactor en curso. Mantiene el contrato del lenguaje `.dur` y de la CLI: la reorganización no debe cambiar resultados, diagnósticos ni compatibilidad sin una decisión explícita.

## Convenciones

- Identificadores, tipos, funciones, módulos y nombres de archivo nuevos: inglés, `snake_case` en Rust y `kebab-case` en rutas.
- Comentarios, docstrings, guías y especificaciones: español claro; los nombres literales de APIs y comandos conservan su grafía original.
- Cada módulo tiene una responsabilidad definida; ningún `lib.rs` o `main.rs` concentra parser, reglas de negocio, I/O y presentación.
- Las funciones públicas son una superficie deliberada. La implementación cruza módulos mediante tipos de dominio o puertos pequeños, no mediante detalles de otro subsistema.
- Las pruebas siguen el nombre y la responsabilidad del módulo; los fixtures son fuentes versionadas y las salidas generadas viven fuera del árbol del repositorio.

## Dirección de dependencias

```text
CLI / adaptadores de entrada
        ↓
casos de uso de Durero
        ↓
modelo de documento · síntesis · contratos
        ↓                         ↓
puerto Abada                 puertos de salida
   ↓                            ↓
adaptador de ejecución      HTML · PDF · EPUB
```

El código de casos de uso no conoce el mecanismo concreto de Ábada. Los renderizadores reciben un documento ya validado y no ejecutan cálculos. La CLI coordina casos de uso y traduce sus resultados a salidas humanas, JSON o archivos.

## Responsabilidades por crate

| Crate | Responsabilidad estable | Límites internos previstos |
|---|---|---|
| `durero-doc` | Modelo `.dur`, parseo, numeración y referencias | `model`, `parser`, `numbering`, `references`, `diagnostics` |
| `durero-synth` | Transformación determinista de `calc` y `assert` | recolección de símbolos, transformación de expresiones, mapa de spans, emisión |
| `durero-verify` | Caso de uso de verificación y contratos editoriales | tipos de resultado, importación de módulos hermanos, puerto `AbadaEngine`, mapeo de diagnósticos |
| `durero-pdf` | Composición, paginación y serialización PDF | `layout`, `pagination`, `typography`, `tables`, `figures`, `fonts`, `stream`, `metadata`, `icc`, `serialize` |
| `durero-cli` | Interfaz de línea de comandos y adaptadores | parseo de argumentos/comandos, orquestación, HTML, EPUB, LSP, servidor, watch, salida y reportes |
| `durero-template` | Modelo y resolución de plantillas | tokens, propiedades, parseo y validación de configuración |

La división es incremental: se extraen módulos cohesivos preservando APIs públicas hasta que existan pruebas de caracterización suficientes.

## Estado actual del refactor

- El render HTML del CLI vive en `crates/durero-cli/src/html.rs`; la generación de estilos vive en `src/html/styles.rs`. `epub.rs` consume las piezas compartidas mediante una fachada del crate para no duplicar el render en línea.
- `durero-pdf` separa el flujo de bajo nivel (`stream.rs`), la construcción de objetos (`emitter.rs`), el enrutamiento de bloques (`flow.rs`), paginación (`pagination.rs`), el perfil ICC (`icc.rs`) y las pruebas (`tests.rs`). `lib.rs` conserva el contexto tipográfico, la medición, la orquestación de render y algunos reportes PDF; esos límites todavía se pueden extraer.
- Las fuentes de ejemplos, plantillas y conformidad están bajo `examples/`, `templates/` y `conformance/`; las pruebas de conformidad distinguen `cases/valid/` y `cases/error/`. Se actualizaron enlaces, scripts, fixture paths y el Dockerfile para estos nombres.
- La frontera de Ábada aún no está implementada: `durero-verify` conserva la API Rust in-process y Cargo continúa apuntando al checkout hermano. ADR-0004 fija la decisión de diseño para reemplazarla; la política de descarga/verificación no se debe confundir con un workflow ya operativo.
- Los archivos núcleo siguen siendo mayores que el objetivo de mantenimiento; se priorizan extracciones pequeñas, cohesionadas y cubiertas por la suite antes que una reescritura amplia.

## Integración de Ábada

El objetivo es que `durero-verify` defina un puerto en términos de documentos sintetizados y resultados neutrales de Durero, sin exponer tipos de `abada_checker` al resto del workspace. El código actual todavía no tiene ese puerto: conserva la llamada Rust in-process. ADR-0004 decide reemplazarla por un adaptador del ejecutable oficial de Ábada incrustado para el target de Durero; el workflow correspondiente aún no se implementa.

Resolución del artefacto en CI:

1. Buscar la release estable más reciente del repositorio original de Ábada.
2. Si todavía no hay una estable, elegir la release pre-lanzamiento publicada más reciente.
3. Seleccionar únicamente el asset que coincide exactamente con el target; verificar SHA-256 antes de incorporarlo.
4. Registrar versión, tag, URL y checksum en el log y en la procedencia del binario Durero.
5. Fallar con diagnóstico claro si no hay asset compatible o si el checksum no coincide; nunca sustituir silenciosamente una arquitectura.

El workflow compila Durero, no el repositorio de Ábada. Su matriz solo puede prometer targets para los que la release upstream publique un ejecutable compatible. El soporte Intel de macOS queda condicionado a que Ábada publique ese asset.

## Artefactos y rutas

Los directorios fuente usan nombres ingleses (`examples/`, `templates/`, `conformance/`). Los PDF/HTML de showcase, capturas, paquetes y reportes de build no se versionan. Las salidas de herramientas y Cargo se escriben en directorios temporales o se excluyen de forma explícita; los assets que sirven como entrada o fixture sí permanecen versionados.

## Estrategia de migración

1. **En curso:** conservar y ampliar pruebas de caracterización; registrar los límites y dependencias observados.
2. **En curso:** extraer presentación y render sin alterar contratos; ya se separaron HTML, estilos y módulos PDF de stream, emisión, flujo y paginación.
3. **Decidido, pendiente de código:** ADR-0004 establece el puerto y el límite de Ábada; falta implementarlo y probarlo con dobles.
4. **Pendiente:** crear el adaptador del ejecutable oficial con pruebas de protocolo, seguridad, checksum y códigos de salida.
5. **En curso:** seguir dividiendo los núcleos; `durero-doc`, `durero-template` y parte de `durero-pdf` aún necesitan extracción.
6. **Completado para rutas principales:** `examples/`, `templates/` y `conformance/` usan nombres ingleses; enlaces, scripts, fixtures y Docker se actualizaron.
7. **Hecho en este cambio:** retirar outputs rastreados, mantener assets fuente y ampliar `.gitignore`; verificar que no se agreguen caches.
8. **Validación:** suite Rust, arnés, gates de documentación, determinismo, clippy y build release deben quedar verdes. La validación externa con `qpdf`/MuPDF requiere esas herramientas instaladas. Crear commit local; publicar solo tras autorización explícita.

Cada etapa debe quedar en un commit pequeño y revertible. Los documentos afectados se actualizan en la misma etapa que el código.

## Criterios de aceptación

- No hay dependencias de Ábada fuera del adaptador del puerto.
- CI obtiene y verifica el ejecutable oficial según la política estable/RC indicada arriba y no clona/compila Ábada.
- Cada target empaquetado ejecuta su smoke test con el checker incrustado.
- No se versionan artefactos de build, salida ni pruebas visuales.
- Los contratos públicos `.dur`, CLI, PDF/HTML/EPUB y diagnósticos permanecen cubiertos por pruebas de regresión.
- Los archivos núcleo se dividen por responsabilidad y las decisiones vigentes se documentan en español.
