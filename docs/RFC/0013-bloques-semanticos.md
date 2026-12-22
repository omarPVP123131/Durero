# RFC 0013 — Bloques semánticos `quote`, `note` y `code`

- Estado: Implementada · Fecha: 2026-12-17 · Autor: mantenedor · Fase(s): 130–134
- Versión objetivo: v0.3.0

## Motivación

Los documentos pueden expresar párrafos, listas, tablas, figuras y ecuaciones,
pero carecen de bloques semánticos para citas en bloque, avisos editoriales y
código literal. Representarlos como prosa pierde su rol y obliga a estilos
manuales. Esta extensión añade tres bloques declarativos comunes a los
renderizadores sin permitir HTML, CSS, macros ni ejecución.

## Alcance (y lo que queda fuera)

Dentro: `quote`, `note` y `code`; AST explícito; diagnósticos localizados; render
PDF y HTML con estructura equivalente y estilos de plantilla; soporte de
contenido multilínea.

Fuera: `columns`, `span`, `include`, bloques anidados, macros, resaltado
sintáctico, ejecución del código, inserción de markup arbitrario, carga de
recursos o extensiones en tiempo de ejecución. EPUB conserva compatibilidad y
representa estos bloques usando semántica HTML equivalente, sin prometer paridad
visual con PDF.

## Diseño

### Sintaxis

```text
quote
Texto citado, con marcas en línea permitidas.
end

note Importante
Este aviso también puede tener varias líneas.
end

code rust
fn main() {
    println!("literal");
}
end
```

- `quote` no lleva argumentos. `note` acepta título opcional como texto en la
  misma línea de apertura; el título admite el parser de marcas en línea actual.
  `code` acepta, opcionalmente, un identificador de lenguaje de 1–32 caracteres
  ASCII del conjunto `[A-Za-z0-9_+#.-]`; se conserva como etiqueta inerte, no
  activa resaltado ni selecciona un ejecutor.
- Los tres bloques abren en columna 1 y terminan con una línea exacta `end` en
  columna 1, igual que los demás bloques. Un `end` dentro de `code` cierra el
  bloque; por tanto, un literal cuya línea completa sea `end` no se representa
  en esta versión. El texto anterior a un `end` válido queda como contenido.
- `quote` y `note` contienen líneas de prosa, preservan separación de párrafos
  por líneas en blanco e interpretan las marcas en línea e interpolaciones ya
  soportadas. No admiten directivas ni bloques dentro; una palabra clave de
  bloque en columna 1 antes del terminador produce error localizado, no abre un
  bloque anidado.
- `code` conserva cada línea literalmente en el AST, incluidos espacios
  iniciales y signos de puntuación; no interpreta interpolaciones, enlaces,
  math ni marcas en línea. Se normalizan terminadores CRLF/LF como ya hace el
  lector; no se agrega una línea final sintética. PDF expande cada tab a cuatro
  espacios para su composición monoespaciada; HTML/EPUB preservan el tab dentro
  de `<pre>`.
- Los bloques vacíos son válidos. `note` con título vacío tras espacios se
  trata como nota sin título. Un identificador de lenguaje inválido, argumento
  extra o `end` ausente genera `D0900` en la línea del problema. No hay cierres
  implícitos ni anidamiento.

### AST y diagnósticos

Cada variante guarda `Span` de apertura. `QuoteBlock` y `NoteBlock` guardan
párrafos como vectores de `Inline`; `NoteBlock` guarda título opcional como
`Inline`; `CodeBlock` guarda el texto literal como `String` y el identificador
opcional. El parser inserta un `Block` por bloque de fuente. Los errores usan el
código existente de sintaxis `D0900`; no se agrega una familia de códigos.

### Render PDF y HTML

- PDF: `quote` se compone como párrafos con sangría lateral y una barra de
  acento; `note` como caja no flotante con barra de acento y título opcional;
  `code` como texto monoespaciado literal con fondo neutro. Se respetan saltos
  de página y límites actuales del compositor. El diseño evita recortar texto:
  el contenido largo se envuelve según el contrato de composición existente.
- HTML/EPUB: `<blockquote>` para `quote`, `<aside class="note" role="note">`
  con `<strong>` opcional para `note`, y `<pre><code>` para `code`. El lenguaje
  se expone como clase escapada `language-*`, sin scripts, estilos externos ni
  interpretación del contenido como HTML. Texto y atributos se escapan con los
  codificadores existentes.
- La intención semántica se conserva en ambos backends; la geometría exacta no
  tiene que coincidir. No se introduce CSS provisto por el documento.

## Compatibilidad con `.dur` v1.1

Extensión aditiva: los documentos existentes mantienen el mismo parseo y la
misma salida. Se agregan tres palabras clave cerradas a la lista; el contenido
con esos tokens en columna 1 pasa a reservarse para los bloques. La gramática,
la sección de palabras clave y los ejemplos de la especificación se actualizan
junto con la implementación. La reserva se documenta explícitamente; se prueban
las líneas similares usadas como prosa y se conserva la regla actual de que una
palabra clave en mayúsculas o indentada es prosa.

## Seguridad y límites

El código es texto no confiable, no se ejecuta ni se procesa con un highlighter.
HTML escapa todo el contenido. El lenguaje solo forma una clase tras validación
ASCII y escape de atributo. El límite máximo de contenido por bloque es el
límite ya aplicado a la fuente `.dur`; no se leen archivos adicionales ni se
emite salida hasta completar el preflight del documento. No se aceptan HTML/CSS,
URLs, comandos ni rutas como atributos especiales.

## Alternativas consideradas

- Simular los bloques con prefijos de prosa: no proporciona semántica estable ni
  permite renderizadores consistentes.
- Usar cercas Markdown: difieren de la sintaxis de bloques existente basada en
  `end`, necesitan reglas de cierre y escapan el flujo del parser actual.
- Ejecutar o resaltar código según el lenguaje declarado: fuera del objetivo y
  agrega dependencias y superficie de ataque; se limita a texto literal.

## Plan de pruebas

- Parser: los tres bloques, contenido multilínea, bloques vacíos, opciones
  válidas, identificadores inválidos, directivas anidadas, cierre faltante y
  errores con `Span` exacto.
- Seguridad: contenido HTML hostil permanece escapado; código que contiene
  interpolation markers no se evalúa; clases de lenguaje restringidas a ASCII.
- Render: fixture compartido para PDF/HTML/EPUB con párrafos, nota titulada,
  código con signos reservados y documento largo; determinismo entre ejecuciones.
- Regresión: los documentos existentes y `check-all` producen los resultados
  esperados, sin cambio en documentos que no usen las nuevas palabras clave.

## Criterios de aceptación

- Parseo y diagnósticos satisfacen la gramática de esta RFC.
- PDF, HTML y EPUB conservan contenido literal y rol semántico, sin markup
  ejecutable ni recortes de texto.
- Pruebas positivas/negativas, fixtures, documentación y gates completos pasan.
