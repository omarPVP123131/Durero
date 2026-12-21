# Guía de migración hacia Durero 0.1.0

> **Estado:** guía de migración para `v0.1.0`, basada en la línea de origen
> `v0.0.10` y cotejada con el contrato CLI beta. No implica que haya cambios de
> fuente `.dur`; cualquier automatización debe revisar los códigos de salida y
> los reportes JSON documentados.

Esta guía cubre proyectos `.dur` y el uso del ejecutable. La política general está
en [`VERSIONING.md`](VERSIONING.md), el inventario auditado en
[`COMPATIBILITY.md`](COMPATIBILITY.md) y los cambios registrados en
[`CHANGELOG.md`](../CHANGELOG.md).

## Resumen: migración desde la base actual

Para un proyecto que funciona con `v0.0.10`, **no hay una migración de fuente identificada** para `.dur`: la línea normativa v1.1 y su sintaxis/semántica no cambian. El contrato beta de `v0.1.0` fija códigos de salida `0`–`3` y ofrece `--format json` para reportes versionados. Las automatizaciones que dependían del comportamiento experimental de `0.0.x` deben revisar explícitamente los códigos; no infieras migraciones de fuente a partir del número de versión.

| Desde | Evidencia disponible | Acción conocida hacia la base auditada |
|---|---|---|
| `v0.0.10` | `.dur` v1.1 sin cambios; `v0.1.0` añade el contrato estable de códigos `0`–`3` y reportes JSON optativos. | No editar fuentes `.dur`. Ajusta scripts que distingan fallos de uso/documento/archivos; adopta `--format json` si necesitas reportes parseables. Ejecuta `durero check` sobre los documentos. |
| `v0.0.9` | Su changelog declara CLI/API/formatos sin cambios deliberados y que no requiere migración. | Ninguna migración documentada. |
| `v0.0.8` y anteriores (`0.0.x`) | La etapa era experimental y el historial no mantiene una declaración de migración uniforme para cada versión. | No se puede afirmar compatibilidad histórica completa. Revisar el changelog de cada versión intermedia y validar los proyectos con la versión de destino; no aplicar cambios hipotéticos en bloque. |

## Pasos recomendados

1. Guarda el proyecto y registra la versión exacta de Durero y de Ábada que lo
   verifican. Conserva una copia de los PDF/HTML de referencia si son necesarios
   para comparar el resultado.
2. Comprueba los cambios registrados entre tu versión y la elegida en
   [`CHANGELOG.md`](../CHANGELOG.md). Atiende primero a las secciones
   «Compatibilidad y migración», «Obsoleto» y «Eliminado»; no saltes versiones
   si alguna entrada incluye una transición explícita.
3. Compila Durero desde el tag/revisión que realmente quieras probar siguiendo
   [`QUICKSTART.md`](QUICKSTART.md). No hay paquete de Durero en crates.io: para
   consumidores de crates workspace, el API Rust se considera experimental y
   no tiene una guía de migración de API garantizada.
4. Ejecuta `durero check` con todos tus `.dur`; corrige diagnósticos reales y
   conserva sus códigos. Después emite los mismos formatos y compara el
   contenido/resultado relevante. No se promete igualdad byte a byte entre
   versiones.
5. Si una versión futura publica pasos concretos, aplícalos y vuelve a verificar
   cálculos, contratos `assert`, referencias, imágenes y salidas antes de
   distribuirlas.

## Ejemplo comprobado: no hay cambio de fuente conocido

La forma de invocar una compilación ordinaria no cambia entre la base
`v0.0.10` y `v0.1.0`. El ejemplo muestra la misma fuente y el mismo comando;
**no es necesario editar `.dur`** por esta transición.

Fuente antes y después (sin cambios):

```dur
% informe.dur
title Informe

section Resultado

Este documento conserva su contenido y su sintaxis.
```

Antes, con el ejecutable `v0.0.10`:

```sh
durero informe.dur --out salida
```

Con `v0.1.0`, el mismo uso continúa siendo:

```sh
durero informe.dur --out salida
```

Durero no se publica en crates.io. La release `v0.1.0` incluye un tarball de
fuentes. Los ejecutables para Linux x86_64, Windows x86_64 y macOS (Intel x86_64 /
Apple Silicon arm64) se consideran disponibles cuando el workflow de binarios
termina en verde y aparecen como assets en la
[GitHub Release](https://github.com/omarPVP123131/Durero/releases/tag/v0.1.0);
verifícalos con `SHA256SUMS.txt`. Si aún no aparecen, compila el código fuente
con los pasos del quickstart; la dependencia Ábada fijada y sus requisitos se
detallan allí.

## Límites y reporte de problemas

- `.dur` v1.1 sigue su política de congelación en [`SPEC.md`](SPEC.md): un cambio
  observable requiere RFC aceptada, pruebas de compatibilidad y documentación.
- Los códigos D/W publicados deben conservar su significado; consulta
  [`DIAGNOSTICS.md`](DIAGNOSTICS.md). El texto completo del mensaje no se fija
  como contrato.
- Los crates Rust son internos al workspace y experimentales; no asumir
  estabilidad de API por el hecho de que un elemento sea `pub`.
- La CLI y las estructuras internas de PDF/HTML/EPUB se detallan en
  [`COMPATIBILITY.md`](COMPATIBILITY.md); no se promete igualdad de bytes,
  DOM/CSS o paginación.
- Si detectas un cambio incompatible no descrito aquí, adjunta la versión de
  Durero/Ábada, el `.dur` mínimo, los diagnósticos y una comparación del
  resultado. No ocultes el cambio con una edición automática sin revisión.

## Cierre de versión

Esta guía refleja el alcance de `v0.1.0`. Las versiones posteriores deben
actualizarla cuando introduzcan pasos de migración; la política vigente está en
[`VERSIONING.md`](VERSIONING.md). El historial de alcance y fases está en
[`SPRINT-9.md`](SPRINT-9.md).
