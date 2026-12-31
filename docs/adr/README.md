# Architecture Decision Records (ADRs)

Este índice registra decisiones **técnicas de arquitectura** que explican una
forma de construir o desplegar Durero. No sustituye el registro general
[`docs/DECISIONS.md`](../DECISIONS.md): ese documento contiene decisiones de
gobernanza, política de compatibilidad, versionado y gates. Cuando un ADR depende
de una política, la referencia alinea ambos registros sin copiar su contenido.

Los IDs `ADR-NNNN` son correlativos, permanentes y no se reutilizan. Cada ADR
incluye fecha de registro, estado, contexto, decisión, alternativas y
consecuencias. Los estados permitidos son `Propuesta`, `Aceptada`, `Rechazada`
y `Sustituida`. Una decisión sustituida conserva su registro y enlaza al ADR
que la reemplaza. Fechas históricas solo se registran cuando hay evidencia; los
ADR iniciales se registraron el 2026-12-17.

| ID | Fecha | Estado | Decisión |
|---|---|---|---|
| [ADR-0001](0001-generated-docs-site.md) | 2026-12-17 | Aceptada | Generar el sitio de documentación con la CLI Durero y publicar archivos estáticos reproducibles. |
| [ADR-0002](0002-cargo-target-dir.md) | 2026-12-17 | Aceptada | Respetar `CARGO_TARGET_DIR` para aislar artefactos locales y de CI. |
| [ADR-0003](0003-github-pages-deployment.md) | 2026-12-17 | Aceptada | Desplegar Pages desde un job separado con permisos mínimos. |
| [ADR-0004](0004-abada-release-adapter.md) | 2026-12-17 | Aceptada | Aislar Ábada tras un puerto y empaquetar el ejecutable oficial verificado. |

## Añadir o sustituir un ADR

1. Elige el siguiente ID libre y un nombre de archivo `NNNN-tema.md`.
2. Documenta el contexto y las alternativas consideradas, no solo la opción
   elegida; limita consecuencias a las implicaciones técnicas conocidas.
3. Añade una fila a este índice y ejecuta `bash tools/check-adrs.sh`.
4. No edites decisiones históricas para reflejar un cambio posterior: crea un
   ADR nuevo, marca el anterior como `Sustituida` y enlaza ambos.
5. No copies políticas generales de `DECISIONS.md`; referencia el ID o la
   sección pertinente cuando aplique.
