# Contrato público de Durero 0.1.x

**Estado:** alcance aprobado e implementado; CI multiplataforma y gates de
compatibilidad pasaron para `v0.1.0`. El contrato rige para la línea `0.1.x`.
La etiqueta y publicación de cada versión se verifican por el flujo de
[`VERSIONING.md`](VERSIONING.md).

La auditoría de superficies permanece en [`COMPATIBILITY.md`](COMPATIBILITY.md).
Esta página concreta el alcance elegido sin alterar la línea normativa `.dur`.

## CLI y códigos de salida

La compatibilidad de parches cubre todos los comandos/flags inventariados en
`COMPATIBILITY.md`: compilar, `check`, inspección, `fmt`, `watch`, `serve`,
`init`, `lsp`, ayuda y versión. Los textos completos de mensajes/ayuda, colores,
mediciones de tiempo y presentación humana no son contrato, salvo que una
interfaz consumible se indique expresamente.

| Código | Significado |
|---:|---|
| `0` | La operación solicitada terminó correctamente. |
| `1` | El documento no valida/verifica, un contrato editorial falla, `fmt --check` encuentra cambios o `pdfinfo` recibe un archivo sin cabecera `%PDF-`. |
| `2` | Uso inválido: argumentos/opciones no válidos, argumentos requeridos ausentes o combinación incompatible de opciones. |
| `3` | Error de entrada/salida del sistema de archivos (lectura, escritura o creación). |

Los diagnósticos Durero `D`/`W` conservan su identificador y significado; el
texto detallado puede cambiar. Los códigos `E` que se exponen al usuario están
asociados a la versión fijada de Ábada. No se reutiliza un identificador con un
significado diferente.

## Catálogo de diagnósticos

`durero diagnostics` imprime la referencia legible de diagnósticos. Con
`durero diagnostics --format json` escribe en stdout un único objeto de catálogo
JSON v1, útil para integraciones y tooling. El archivo exportado es
[`diagnostics.json`](diagnostics.json) y ordena `diagnostics` por código.

El objeto incluye `schema_version`, `catalog`, `compatibility`, la versión y
commit fijados de Ábada y el arreglo `diagnostics`. Cada entrada tiene `code`,
`origin` (`durero` o `abada`), `severity`, `description` y `guidance`; los
códigos de Ábada incluyen además `title`. Los identificadores y su significado
son estables para `0.1.x`; el texto de mensajes concretos de una compilación no
lo es. `docs/DIAGNOSTICS.md` es la referencia humana de origen y CI comprueba
que el JSON exportado esté sincronizado con ella y con el lock de Ábada.

## Reportes JSON, esquema v1

`--format human|json` selecciona formato para compilación, `check` y `pdfinfo`.
`human` es el valor por defecto y conserva la experiencia actual. En JSON, stdout
contiene un único objeto JSON válido; los diagnósticos continúan en stderr. Un
comando que falla no emite un reporte de éxito.

### Compilación y `check`

La forma superior es:

```json
{
  "schema_version": 1,
  "command": "compile",
  "document": "informe.dur",
  "values": [
    { "name": "total", "value": "1450.00", "span": { "line": 30 } }
  ],
  "contracts": [
    {
      "kind": "expression",
      "number": 0,
      "name": "presupuesto_cuadra",
      "expression": "total = 1450.00",
      "ok": true,
      "span": { "line": 31, "column": 1 }
    },
    {
      "kind": "type_shape",
      "number": 0,
      "target": "total",
      "expected_type": "Decimal<14,2>",
      "actual_shape": "esc(s=2)",
      "ok": true,
      "span": { "line": 32, "column": 1 }
    }
  ],
  "stats": {
    "words": 0,
    "paragraphs": 0,
    "headings": 0,
    "figures": 0,
    "tables": 0,
    "equations": 0,
    "lists": 0,
    "pages": 0,
    "interpolations": 0,
    "contracts": 0
  },
  "timings_ms": {
    "parse": 0.0,
    "synth": 0.0,
    "verify": 0.0,
    "html": 0.0,
    "pdf": 0.0,
    "total": 0.0
  }
}
```

`command` vale `compile` o `check`. `values` y `contracts` siempre aparecen, incluso
vacíos, cuando la verificación termina con éxito. Cada valor es la representación
exacta de Ábada para una interpolación única, en orden de primera aparición; su
`span` da la línea (base 1) de esa aparición. Cada contrato contiene su clase,
resultado y `span` de origen (línea y columna, base 1). Los contratos booleanos usan
`kind: "expression"`, `name` puede ser `null`; los de forma de tipo usan
`kind: "type_shape"` con `target`, `expected_type` y `actual_shape`. El esquema v1
admite estos campos adicionales; los consumidores deben ignorar campos que no
reconozcan.

Con `--trace-valores`, el reporte JSON agrega `oracle_values`: los valores que el verificador obtuvo del oráculo, ordenados por nombre, como objetos `{ "name", "value" }`. Sin la opción, el campo se omite. En formato humano, la traza se escribe a stderr e incluye los resultados de contratos; si un `assert` es falso, muestra los valores calculados antes del diagnóstico `D0210`. Si falla el contrato no se emite un reporte JSON de éxito; la traza queda en stderr junto al diagnóstico. La traza puede contener datos del documento; redirígela y compártela con cuidado. `--trace-valores` aplica a compile, `check`, `watch` y `serve`.

`--informe-verificacion` añade al final del PDF un apéndice, en página nueva, con los contratos booleanos, de forma de tipo y los totales de tabla que pasaron. Es opt-in y no modifica HTML ni el esquema JSON; solo aplica a una compilación que emite PDF, no a `--check`, `--html`, `--no-pdf` ni `--epub`.

`stats` solo aparece si se pidió `--stats`;
`timings_ms` solo aparece si se pidió `--timings`. `stats` define `words` como
palabras contadas en prosa de párrafos/encabezados/listas; los demás campos son
conteos de los bloques correspondientes y del sintetizador. `pages` cuenta las
páginas del PDF generado y vale cero si no se emite PDF (incluidos `check` y
EPUB). `interpolations` y `contracts` cuentan las construcciones sintetizadas.
Las duraciones son números en milisegundos y pueden variar entre ejecuciones;
las fases posibles son `parse`, `synth`, `verify`, `html`, `pdf`, `epub` y
`total`, según los formatos y opciones utilizados. En toda compilación o `check`
correctos con `--timings` aparecen `parse`, `synth`, `verify` y `total`; `html`,
`pdf` y `epub` aparecen únicamente cuando se ejecutó esa capa. Por ejemplo,
`check` incluye las tres primeras y `total`, pero no `html` ni `pdf`.

### `pdfinfo`

`durero pdfinfo archivo.pdf --format json` emite `schema_version: 1`, `command`,
`file`, `pdf_version`, `bytes`, `pages`, `fonts` (arreglo de cadenas), `images`
y `content_streams` (`count`, `packed_bytes`, `uncompressed_bytes`). Con
`--tounicode`, añade `tounicode_maps`, arreglo de mapas con `name` y `pairs`;
cada par tiene `byte` y `codepoint` numéricos. Sin esa opción no aparece
`tounicode_maps`.

`pages`, `fonts` e `images` se calculan contando páginas, nombres de fuente
únicos y objetos de imagen observados en el archivo. `content_streams.count` y
sus bytes cubren únicamente streams Flate que Durero pudo descomprimir. Los
pares ToUnicode reportan los códigos fuente y puntos de código recuperados de
los mapas del archivo.

En una misma versión de esquema se pueden añadir campos opcionales compatibles;
quitar/renombrar campos o cambiar sus tipos requiere una nueva versión del
esquema. Los valores de conteos/descriptores son por archivo concreto, no una
promesa de orden de fuentes o igualdad byte a byte de archivos PDF.

## Contrato semántico de PDF, HTML y EPUB

Una compilación exitosa conserva el contenido textual verificado del `.dur`, los
valores calculados y la resolución de encabezados/referencias dentro de las
posibilidades semánticas del formato elegido. Los `assert` fallidos bloquean la
emisión como compilación exitosa; Durero no presenta un PDF válido ficticio.

No se promete igualdad de bytes entre versiones o plataformas, DOM/CSS idéntico,
paginación o métricas tipográficas exactas, ni la estructura interna exacta del
contenedor EPUB. El contrato exige preservar el contenido, no una maqueta
idéntica. Los tests de compatibilidad deben comprobar texto, secciones,
referencias y los artefactos semánticos pertinentes por formato.

## Subconjunto LSP

`durero lsp` habla JSON-RPC 2.0 sobre stdio y soporta este subconjunto:

- `initialize` con sincronización completa de documentos (`textDocumentSync: 1`)
  y capacidades de completion, definition y formatting;
- notificaciones `textDocument/didOpen`, `didChange` y `didClose`;
- `textDocument/publishDiagnostics` para errores `D0900` y avisos `W0100`; al
  cerrar un documento publica una lista vacía para limpiar sus diagnósticos;
- solicitudes `textDocument/completion`, `textDocument/definition` (para
  `{ref:etiqueta}`) y `textDocument/formatting`;
- solicitudes `shutdown` y notificación `exit`.

No implica soporte del protocolo LSP completo ni de rename, hover, semantic
tokens, code actions o workspace symbols. La extensión VS Code, su distribución
y compatibilidad con versiones del editor quedan fuera del contrato.

## Superficies expresamente fuera

- Las APIs Rust de los crates del workspace siguen internas/experimentales; un
  elemento `pub` no es automáticamente una API soportada.
- Docker es una herramienta de desarrollo, no un artefacto publicado con tags o
  política de soporte.
- La extensión VS Code no tiene compromiso de distribución/compatibilidad.
- `.dur` permanece en su línea normativa v1.1; cualquier cambio observable de
  sintaxis o semántica sigue requiriendo RFC y los cambios de contrato aprobados.

## Gates de activación

Antes de declarar apta una beta deben pasar tests de esquema JSON, códigos de
salida, subconjunto LSP y contenido semántico de PDF/HTML/EPUB en los runners
Linux, Windows y macOS, además de todos los gates vigentes de `tools/check-all.sh`
y CI. La recomendación de beta se actualizará con evidencia; este documento no
cambia `Cargo.toml`, no crea tag ni publica release.
