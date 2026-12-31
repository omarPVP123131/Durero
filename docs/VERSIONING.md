# Política de versiones de Durero

Esta política distingue el **binario/paquetes** de la **especificación del
lenguaje**. Ambos tienen versiones propias; una no se copia ni se deduce de la
otra.

## Versiones del proyecto (`Cargo.toml`)

Se usa SemVer 2.0.0 en `workspace.package.version`. El número publicado en los
tags y en el binario se toma de ese único valor.

### Etapa `0.0.x` — prototipo (histórica; última versión `0.0.10`)

- La interfaz pública todavía es experimental; puede haber cambios incompatibles
  entre entregas, incluso entre parches.
- Cada entrega incrementa el parche y describe cambios y migraciones en
  `CHANGELOG.md`. Un cambio incompatible no se disfraza de corrección.
- No se promete estabilidad de CLI, API de crates ni formatos generados.

### Etapa `0.1.x` — beta con compatibilidad de parche (etapa actual desde `0.1.0`)

- Las versiones `0.y.0` pueden introducir cambios incompatibles; deben incluir
  motivo, migración y aviso de deprecación cuando sea viable.
- Las versiones `0.y.z` solo corrigen defectos o vulnerabilidades sin cambiar
  deliberadamente el comportamiento público compatible.
- Las nuevas capacidades se documentan en changelog y en la documentación
  correspondiente.

### Etapa `1.0.0` en adelante — interfaz estable

- Un cambio incompatible en la CLI, API pública o formatos prometidos requiere
  un nuevo major (`2.0.0`, …) y guía de migración.
- Un minor añade capacidades compatibles o depreca con aviso; un patch corrige
  defectos de forma compatible.
- Las versiones previas a una entrega estable usan sufijos SemVer (`-alpha.N`,
  `-beta.N`, `-rc.N`); los metadatos de build no determinan precedencia.

No se salta de etapa automáticamente. Cada transición exige revisión del
mantenedor y evidencia guardada en CI:

| Transición | Gate obligatorio |
|---|---|
| `0.0.x → 0.1.0` | Auditar CLI/API y formatos emitidos; documentar qué interfaces pasan a ser compatibles; publicar migraciones de cambios previos; correr `tools/check-all.sh`, cobertura, `cargo doc`, benchmarks y validación PDF. |
| `0.1.x → 1.0.0` | Publicar la matriz de compatibilidad prometida; cerrar o documentar RFC incompatibles; fijar el contrato de la especificación `.dur`; pasar todos los gates del CI y revisar las notas de versión antes de crear el tag. |
| `1.x → 2.0.0` | Identificar cada ruptura, proveer guía de migración y actualizar la matriz de compatibilidad antes de etiquetar. |

Un gate rojo bloquea la promoción. El cambio de `Cargo.toml`, `CHANGELOG.md` y
tag de versión se hace en el commit de cierre, nunca mezclado con una fase.

## Versión del lenguaje `.dur`

La versión de `docs/SPEC.md` describe gramática y comportamiento del lenguaje,
independientemente del número del binario. La línea normativa vigente es **v1.1**:
conserva la base v1.0 y la extensión compatible RFC-0004 (citas/bibliografía).
`docs/SPEC.md` §13 define con precisión qué permanece congelado y qué extensiones
compatibles caben en v1.1.

Toda modificación observable de sintaxis, semántica, diagnósticos, plantillas o
contrato de salida requiere una RFC aceptada en `docs/RFC/`, pruebas de
compatibilidad y actualización de SPEC, gramática, manuales y changelog. Los
códigos existentes no cambian de significado; los nuevos son aditivos. Una
ruptura de sintaxis o semántica requiere una nueva línea mayor (v2.0) y una guía
de migración: no se introduce bajo v1.1.

## Antes de publicar

1. Revisar `Cargo.toml`, `Cargo.lock`, changelog y compatibilidad con la fase de
   versionado elegida.
2. Ejecutar `bash tools/check-all.sh` y los gates de CI.
3. Crear el tag `vX.Y.Z` solo después de que todos los gates pasen; no reutilizar
   ni mover tags publicados.
4. CI vuelve a ejecutar todos los gates al recibir `v*`; solo si las pruebas y la
   matriz MSRV/estable terminan en verde publica la GitHub Release. La publicación
   comprueba que tag, `Cargo.toml` y `CHANGELOG.md` coincidan y adjunta el archivo
   fuente reproducible con su checksum SHA-256. Un workflow posterior compila y
   prueba ejecutables nativos para Linux x86_64, Windows x86_64 y macOS Apple
   Silicon arm64; cada paquete incluye el checker Ábada con versión y SHA-256
   registrados, y se adjuntan los checksums Durero y `SHA256SUMS.txt`. No se
   publica macOS Intel: upstream no ofrece ese asset compatible. La
   release se considera completa cuando ese workflow termina en verde. Ningún
   workflow crea ni mueve tags.
