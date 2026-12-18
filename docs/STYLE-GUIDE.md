# Guía de estilo y convenciones de `.dur`

Esta guía ayuda a que los documentos sean fáciles de revisar, verificar y mantener.
No añade sintaxis: la referencia normativa completa es [`SPEC.md`](SPEC.md). Las
reglas de esa especificación prevalecen sobre cualquier recomendación de estilo.
Para aprender paso a paso, consulta el [recetario](COOKBOOK.md), el [manual de
plantillas](TEMPLATES.md), la [referencia de diagnósticos](DIAGNOSTICS.md) y el
[inicio rápido](QUICKSTART.md).

## Cómo leer esta guía

- **Regla del lenguaje** describe comportamiento exigido por `.dur` v1.1 y se
  puede verificar con `durero check` o con el gate indicado.
- **Recomendación** sugiere una convención para personas que escriben documentos;
  se puede apartar de ella si el proyecto lo justifica.

Una recomendación no es una nueva restricción del compilador.

## Estructura de un documento

### Recomendado: cabecera compacta

Agrupa los metadatos al inicio y conserva un orden estable para facilitar diffs:

```dur
title Informe de ejemplo
author Ana Pérez
date 2026-12-17
template article

section Resumen

Expón primero el propósito y el alcance del documento.
```

El ejemplo se puede validar con `durero check informe.dur`. Consulta el
[recetario](COOKBOOK.md) para más patrones ejecutables.

### Regla del lenguaje: palabras clave

Las directivas distinguen mayúsculas y minúsculas y empiezan en la columna 1.
`section Resultados` es una directiva; `Section Resultados` es prosa. Cierra cada
bloque `calc`, `assert`, `math`, `table`, `figure` o `references` con `end`, según
la forma definida por la [especificación](SPEC.md#1-líneas-y-palabras-clave).

### Recomendado: jerarquía de encabezados

Usa `section`, `subsection` y `subsubsection` en ese orden conceptual. No escribas
números manualmente: Durero numera los encabezados. Si una sección necesita una
referencia estable, asigna una etiqueta breve, por ejemplo `label metodo`, y usa
`{ref:metodo}` en la prosa.

### Regla del lenguaje: separación de párrafos y comentarios

Una línea en blanco separa párrafos. Las líneas que comienzan con `%` son
comentarios y no se imprimen. Úsalos para notas de edición, no para contenido que
el lector deba ver.

## Nombres y valores verificados

### Recomendado: nombres descriptivos

- Usa nombres que expliquen su significado: `subtotal`, `tasa_iva`,
  `total_con_impuesto`.
- Conserva la misma denominación en cálculos, contratos, tablas y prosa.
- Prefiere una unidad o tipo explícito para cantidades financieras y magnitudes
  que no deban mezclarse.
- Usa funciones sin parámetros para cálculos que se interpolarán en la prosa.

Los identificadores de `calc` siguen la gramática de Ábada; Durero no los renombra
ni traduce.

### Regla del lenguaje: prosa sin cifras duplicadas

Cuando un número de la prosa deba coincidir con un cálculo, interpola su nombre
(`{total}`) en vez de escribir una copia manual. Para presentación con separador
de millares se permite `{total:,}`; el formato no modifica el valor calculado.

### Recomendado: contratos legibles

Escribe un contrato por condición editorial importante. Pon nombre a las reglas
que alguien necesitará diagnosticar, por ejemplo:

```dur
calc
unit USD;
type Tasa = Decimal<3, 2> where 0.00 .. 1.00;
type Subtotal = Decimal<10, 2>[USD] where 0.00 .. 5000000.00;
type Monto = Decimal<13, 2>[USD] where 0.00 .. 999999999.99;
const IVA : Tasa = 0.16;
const subtotal : Subtotal = 1250.00;
function total() -> Monto is
begin
    return (subtotal * (1.00 + IVA))'round(2, half_even);
end total;
end

assert presupuesto_cuadra: total = 1450.00
```

El nombre aparece cuando el contrato falla. Evita contratos redundantes que no
protejan una propiedad relevante.

### Regla del lenguaje: contratos

`assert` evalúa condiciones de Ábada. Si una condición es falsa, el documento no
se emite y Durero informa `D0210`. Consulta la [referencia de diagnósticos](DIAGNOSTICS.md)
para distinguir errores de sintaxis, errores del verificador y contratos violados.

## Tablas, figuras y referencias

### Recomendado: tablas enfocadas

- Da a cada columna un encabezado comprensible y elige alineación acorde al dato.
- Mantén unidades explícitas en encabezados o celdas.
- Añade `caption` si la tabla se cita o necesita contexto; añade `source` si los
  datos tienen procedencia externa.
- No uses espacios manuales para alinear columnas: usa la fila de alineación de
  `table`.

### Regla del lenguaje: figuras y texto alternativo

En `figure`, especifica `alt` que describa la información que comunica la imagen,
además de `caption` y `source` cuando correspondan. Las rutas de `source` son
relativas al archivo `.dur`. La disponibilidad de conversores afecta algunos
formatos; revisa los límites de imagen en [`SPEC.md`](SPEC.md#62-figure--flotante-con-rótulo-e-imagen).

### Recomendado: etiquetas y citas

Usa etiquetas estables, cortas y sin números de posición (`fig:ventas`, no
`fig:tercera`). Para citas, mantén una entrada por clave en `references` y
comprueba que la plantilla elegida satisface los requisitos editoriales del
destino. El formato normativo está en [`SPEC.md`, sección de citas](SPEC.md#33-citas-y-bibliografía-rfc-0004).

## Formato, validación y revisión

### Regla del lenguaje: validación antes de emitir

`durero check archivo.dur` verifica el documento sin generar PDF/HTML.
`durero fmt archivo.dur --check` comprueba el formato canónico sin modificar el
archivo; sin `--check`, `fmt` escribe el formato resultante.

### Recomendado: ciclo de revisión

1. Edita una sola idea o sección por cambio.
2. Ejecuta `durero fmt --check` y `durero check`.
3. Emite PDF y HTML; revisa enlaces, referencias, saltos de página, tablas y texto
   alternativo.
4. Si el destino es impresión, prueba el tamaño de página y las fuentes con
   `durero pdfinfo` y una revisión visual.
5. Repite los comandos documentados en el [inicio rápido](QUICKSTART.md) antes de
   compartir el proyecto.

No tomes una compilación exitosa como sustituto de la revisión editorial o de
accesibilidad.

## Convenciones de nombres de archivo

### Recomendado

- Usa nombres breves, estables y legibles, en minúsculas y con guiones: `informe-anual.dur`.
- Conserva los recursos del documento en subdirectorios descriptivos, como
  `figs/` o `datos/`, y mantén sus rutas relativas al `.dur`.
- No reutilices el mismo nombre para fuentes distintas si un documento importa
  varios módulos.

### Regla del lenguaje

La ruta relativa, la sensibilidad a mayúsculas y el soporte de recursos dependen
del sistema de archivos y de cada función del compilador; prueba el proyecto en
el entorno de destino. Esta guía no promete portabilidad de rutas que difieran
solo en mayúsculas.

## Errores comunes

| Evita | Prefiere | Motivo |
|---|---|---|
| Escribir a mano un resultado numérico que también calcula `calc` | Interpolar `{nombre}` | Evita discrepancias entre prosa y cálculo. |
| Cambiar mayúsculas de una palabra clave (`Section`) | Usar la palabra clave exacta (`section`) | Las palabras clave son sensibles a mayúsculas. |
| Escribir `end` sin cerrar el bloque correcto | Revisar la pareja apertura/cierre del bloque | `end` cierra el bloque más interno. |
| Referenciar una etiqueta inexistente | Definir `label` y validar con `durero check` | Las referencias rotas son error. |
| Usar solo `caption` para describir una imagen | Proporcionar también `alt` | El texto alternativo comunica el propósito de la imagen. |
| Alinear columnas con espacios | Usar la fila de alineación de `table` | El espaciado manual no es una alineación de tabla. |

La lista completa de códigos y acciones está en [`DIAGNOSTICS.md`](DIAGNOSTICS.md).
