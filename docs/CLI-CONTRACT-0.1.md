# Contrato público propuesto para Durero 0.1.x

**Estado:** alcance aprobado por el mantenedor; implementación y gates en curso.
No representa una versión ya publicada ni autoriza tag/release. Las garantías de
este documento se activan para la línea `0.1.x` solo después de cerrar los gates
de [`VERSIONING.md`](VERSIONING.md).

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
  "timings_ms": { "parse": 0.0, "total": 0.0 }
}
```

`command` vale `compile` o `check`. `stats` solo aparece si se pidió `--stats`;
`timings_ms` solo aparece si se pidió `--timings`. `stats` define `words` como
palabras contadas en prosa de párrafos/encabezados/listas; los demás campos son
conteos de los bloques correspondientes y del sintetizador. `pages` cuenta las
páginas del PDF generado y vale cero si no se emite PDF (incluidos `check` y
EPUB). `interpolations` y `contracts` cuentan las construcciones sintetizadas.
Las duraciones son números en milisegundos y pueden variar entre ejecuciones;
las fases posibles son `parse`, `synth`, `verify`, `html`, `pdf`, `epub` y
`total`, según los formatos y opciones utilizados.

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
