# Durero — el lenguaje de documentos `.dur`

**Especificación v1.1 · 2026-12-17 · línea compatible sobre la base v1.0 congelada**

Gramática normativa: [`grammar.ebnf`](../grammar.ebnf)

> Convención del proyecto: **documentación en español, código en inglés**. Las palabras clave
> del lenguaje (`calc`, `assert`, `section`…) son inglés porque son sintaxis, no prosa.

---

## 0. En una pantalla

Un archivo `.dur` es a la vez un documento **y** un programa. Tiene exactamente dos clases de contenido:

- **prosa** — lo que lee el lector;
- **bloques** — lo que la máquina verifica: `calc` (el cálculo, en Ábada) y `assert` (un contrato).

```text
title Presupuesto del proyecto

El total con IVA es {total}, sobre un subtotal de {subtotal}.

calc
unit USD;
type Tasa     = Decimal<3, 2>       where 0.00 .. 1.00;
type Subtotal = Decimal<10, 2>[USD] where 0.00 .. 5000000.00;
type Monto    = Decimal<13, 2>[USD] where 0.00 .. 999999999.99;
const IVA      : Tasa     = 0.16;
const subtotal : Subtotal = 1250.00;

function total() -> Monto is
begin
    return (subtotal * (1.00 + IVA))'round(2, half_even);
end total;
end

assert total = 1450.00
```

No hay macros, paquetes, archivos de tema, ni sintaxis definida por el usuario.
El documento puede llevar bloques semánticos cerrados (`quote`, `note`, `code`, RFC-0013),
**plantillas** (`template magazine`), **figuras** (`figure … end`), **notas al pie** (`[^texto]`)
e `import` de la stdlib dentro de `calc` (§4, §6.2–§6.4, §12).

**Qué hace `durero` con el archivo**

1. lee las líneas; un error de sintaxis se detiene aquí → `D0900`;
2. junta **todos** los bloques `calc` en un módulo Ábada y resuelve los imports hermanos `.aba`; si Ábada rechaza el módulo sintetizado, `D0101` conserva el código `E0xxx` y reubica el span al `.dur`; si falla la sintaxis de un import de usuario, el span señala el archivo `.aba` original, no la copia temporal. Cuando hay columna disponible, el CLI imprime el fragmento fuente con un caret bajo el punto señalado;
3. llena cada hueco `{nombre}` con el valor que Ábada calculó y evalúa cada `assert`; **un contrato falso se detiene aquí** → `D0210`: no se produce documento;
4. si todo pasa, escribe HTML y PDF con los valores demostrados en los huecos.

> **La regla.** La prosa nunca afirma un número a mano. La prosa tiene huecos, y los huecos se llenan con valores que Ábada calculó y comprobó.

---

## 1. Líneas y palabras clave

La unidad del lenguaje es **la línea**. Cada línea de un archivo `.dur` es exactamente una de estas cuatro cosas:

| clase | regla | ejemplo |
|---|---|---|
| **en blanco** | vacía o solo espacios; separa párrafos | |
| **comentario** | el primer carácter es `%`; no se imprime | `% nota para el autor` |
| **directiva** | la primera palabra es una **palabra clave en minúsculas en la columna 1** | `section Cálculo` |
| **prosa** | todo lo demás | `El total es {total}.` |

Las palabras clave distinguen **mayúsculas y minúsculas**: `section Cálculo` es un encabezado; `Section Cálculo` es prosa. Una palabra clave indentada también es prosa.

**La lista completa de palabras clave (cerrada):**

| palabra clave | qué es |
|---|---|
| `title` · `author` · `date` | información del documento (como mucho una vez cada una) |
| `template` | plantilla editorial: `article` (defecto) · `magazine` · `apa` · `ieee` · `book` (§12) |
| `section` · `subsection` · `subsubsection` | los tres niveles de encabezado — se **numeran solos** (§2.1) |
| `label nombre` | nombre estable para `{ref:nombre}`; va tras un encabezado o una ecuación (§2.2) |
| `calc` … `end` | bloque de cálculo: Ábada puro |
| `assert` | contrato: una línea, o un bloque cerrado por `end` |
| `math` … `end` | ecuación en bloque (subconjunto TeX, §6) |
| `table` … `end` | tabla (§7) |
| `figure` … `end` | flotante con rótulo e imagen (§6.2) |
| `references` … `end` | bibliografía: una entrada por línea `clave: Autor. Título. Año.` (RFC-0004, §3.3) |
| `quote` … `end` | cita en bloque; texto con marcas en línea (RFC-0013, §6.4) |
| `note` … `end` | aviso con título opcional; texto con marcas en línea (RFC-0013, §6.4) |
| `code` … `end` | bloque de código literal y opcionalmente etiquetado por lenguaje (RFC-0013, §6.4) |
| `end` | cierra el bloque más interno |

Más las **marcas en línea**, que no son palabras clave de línea: `**negrita**`, `*cursiva*`,
`` `código` ``, `[texto](url)`, `{nombre}`, `{ref:x}`, `[@clave]`, `$…$` y `[^nota al pie]` (§3.2, §3.3, §6.3).



Un `end` en la columna 1 fuera de un bloque es un error de sintaxis.

---

## 2. Información del documento y encabezados

```text
title Presupuesto del proyecto
author Omar Palomares Velasco
date 2026-12-15
```

- Como mucho una línea de cada una; por convención al principio.
- `title` es el título del documento; `author` y `date` se imprimen con él.
- Las tres aceptan `{…}` (§3).

```text
section Cálculo
subsection Tasa aplicada
subsubsection Redondeo bancario
```

- Tres niveles: `section` → `subsection` → `subsubsection`. Nada más.
- El texto tras la palabra clave es el encabezado; acepta `{…}`.

### 2.1 Numeración automática e índice

Los encabezados se numeran solos: `1`, `1.1`, `1.1.1`, `2`, `2.1`… El número no se escribe
en el fuente: lo asigna `durero` antes de componer. El documento lleva
automáticamente un **índice** (si hay dos o más encabezados) que en HTML es navegable.
Una ecuación `math` con `label` recibe número por sección, `(2.1)`, `(2.2)`… en el margen derecho; el contador reinicia al empezar una sección de nivel 1. `{ref:eq:…}` muestra el mismo número.

### 2.2 `label` y referencias cruzadas

```text
section Cálculo
label calc

… como se vio en la sección {ref:calc} …
```

- `label nombre` va en la línea siguiente a un encabezado, ecuación o teorema,
  o después de `end` en una figura, en la columna 1. El nombre admite letras,
  dígitos, `_`, `-` y `:` (`eq:compuesto`).
- `{ref:nombre}` en texto en línea (prosa, títulos, captions, tablas y listas)
  se sustituye por el número del encabezado, ecuación, teorema o figura etiquetada.
- Una referencia a una etiqueta inexistente es un error de sintaxis (`D0900`),
  con el span de la marca; el documento no se emite.

---

## 3. Prosa y valores

Un **párrafo** son una o más líneas de prosa consecutivas; se unen con un espacio. Una línea en blanco (o un bloque) lo cierra.

### 3.1 Interpolación

```text
El total es {total}.   En formato: {total:,}.
```

- `{name}` — se sustituye por el valor llamado `name`: una `const` o una **función sin parámetros** de los bloques `calc`. Cualquier otra cosa → `D0111`.
- `{name:,}` — el mismo valor con comas como separador de miles: `1450.00` → `1,450.00`.
- **La presentación nunca cambia el valor**: los dígitos son los que Ábada demostró. Para mostrar menos decimales, se redondea en Ábada (`'round`) y se interpola el resultado.
- `{{` y `}}` escriben llaves literales.
- Puede aparecer en prosa, encabezados, `title`/`author`/`date`, celdas de tabla y `math`.

### 3.2 Marcas en línea *(borrador)*

| marca | resultado |
|---|---|
| `*cursiva*` | cursiva |
| `**negrita**` | negrita |
| `` `literal` `` | monoespaciado, nada se interpreta dentro |
| `[texto](https://…)` | enlace (PDF: anotación `/Link /URI`; HTML: `<a href>`) |
| `{ref:etiqueta}` | el número de la sección/ecuación/figura etiquetada, clicable en PDF (`/Dest`) y HTML (`#ancla`) |
| `[@clave]` · `[@clave, p. 12]` | cita bibliográfica (§3.3, RFC-0004) |

`- elemento` al inicio de una línea de prosa abre una lista con viñetas; `1. elemento`, una numerada.

| `[^texto]` | nota al pie (§6.3) |

### 3.3 Citas y bibliografía (RFC-0004)

```text
Como dice el informe[@perez2024], la seguridad importa[@garcia2023, p. 12].

references
perez2024: Pérez, J. Seguridad verificable. Editorial Norte, 2024.
garcia2023: García, M. Documentos que se comprueban. Ediciones Sur, 2023.
end
```

- `[@clave]` cita la entrada `clave:` del bloque `references … end`; `[@clave, p. 12]` añade el
  localizador tal cual.
- **El estilo lo pone la plantilla**: en `apa` la cita es `(Autor, año)` — `(García, 2023)`,
  `(García, 2023, p. 12)` — y la lista se ordena **alfabéticamente** por autor, sin numerar; en
  `ieee` y `article` la cita es `[n]` numerada **por orden de primera aparición** (`[1]`,
  `[2, p. 12]`; citar dos veces la misma clave repite su número) y la lista va en ese orden.
- La sección «Referencias» (o «References» en `ieee`) se compone al final en el lugar del bloque
  `references`, con el formato de la plantilla (sangría francesa de 16 pt; filete en IEEE).
  En HTML: `<section class="references"><ol class="reflist"><li id="ref-clave">`.
- Una clave que no existe en ningún bloque `references` es **`D0901`**, con la línea exacta.
- La bibliografía **no se interpola**: es texto del autor, no se verifica con Ábada.

---

## 4. `calc` — el bloque de cálculo

```text
calc
unit USD;

type Tasa     = Decimal<3, 2>       where 0.00 .. 1.00;
type Subtotal = Decimal<10, 2>[USD] where 0.00 .. 5000000.00;
type Monto    = Decimal<13, 2>[USD] where 0.00 .. 999999999.99;

const IVA      : Tasa     = 0.16;
const subtotal : Subtotal = 1250.00;

function total() -> Monto is
begin
    return (subtotal * (1.00 + IVA))'round(2, half_even);
end total;
end
```

- Abre con una línea `calc` y cierra con una línea `end`. Las dos en la columna 1.
- Dentro: **Ábada v1.0.0-rc.1 puro** — la gramática congelada de RFC-0003, escrita exactamente como Ábada la escribe. **Un solo lenguaje, sin azúcar, sin traducción**: lo que lees es lo que Ábada lee.
- El bloque es un *fragmento*: sin línea `module` (`durero` es el módulo).
- Todos los bloques `calc` de un documento forman **un** módulo Ábada, en orden de documento; los nombres se comparten entre bloques.
- `const` y `function` sin parámetros son lo que `{…}` puede interpolar.
- Lo que Ábada rechace se informa con su propio código (`E0301`, `E0501`, `E0601`…) contra la línea del `.dur`.
- Si el PDF se emite y hay alias `Decimal` con `where … .. …`, al final se agrega una nota técnica con cada tipo y su intervalo declarado aceptado por Ábada. La nota distingue esas cotas del tipo de los valores concretos calculados; no se añade al HTML.
- `import` va **al principio del primer bloque `calc`** (Ábada lo exige antes de cualquier
  declaración). `durero` lo sube a la cabecera del módulo sintetizado; el resto del bloque
  conserva su orden.
  - `import std.stat.*;` — la stdlib embebida de Ábada (`std.money`, `std.si`, `std.stat`,
    `std.linalg`, `std.random`, `std.physics`, `std.errprop`, `std.fit`, `std.ode`).
  - `import mis_datos.*;` — un módulo de usuario: `durero` busca `mis_datos.aba` **hermano
    del `.dur`** y lo copia al directorio de trabajo junto al módulo sintetizado.

---

## 5. `assert` — el contrato editorial

Una línea:

```text
assert total = 1450.00
assert presupuesto_cuadra: total = 1450.00
```

La forma `assert nombre: condición` da **nombre al contrato**; el nombre es un identificador
Ábada (`[A-Za-z_][A-Za-z0-9_]*`) y aparece en el diagnóstico y en la salida. El nombre `tipo`
queda reservado para `assert tipo: destino : Decimal<precisión, escala>` (ver abajo).

```text
error[D0210]: contrato editorial violado — el documento NO se emite

  · contrato «presupuesto_cuadra» (informe.dur:31): total = 1450.00  →  FALSA
```

Un contrato sin nombre se cita por su número (`contrato 3`).

o un bloque. Si el bloque no contiene varias cabeceras, conserva una sola condición multilínea. Para varias condiciones, cada `nombre:` inicia un contrato independiente y las líneas siguientes lo continúan hasta la siguiente cabecera `nombre:`.

```text
assert
presupuesto_cuadra:
total = 1450.00 and
total >= subtotal
subtotal_positivo: subtotal > 0.00
end
```

Los contratos múltiples del bloque deben llevar nombre para separar sus expresiones sin ambigüedad. Se evalúan todos; si cualquiera es falso, se bloquea la emisión y `D0210` cita cada contrato falso por separado. El bloque histórico con una única condición (nombrada o sin nombre) conserva la unión de sus líneas con espacios.

- La condición es una **expresión booleana en Ábada** (`=`, `/=`, `<`, `<=`, `>`, `>=`, `and`, `or`, `not`). La igualdad es `=` — el operador propio de Ábada; no existe `==`.
- Para aserciones de texto se admiten `len("literal")` y `contiene("texto", "parte")`. Los argumentos deben ser literales entre comillas dobles, con escapes `\`, `\"`, `\n`, `\r`, `\t`, `\0` y `\u{hex}`. `len` cuenta puntos de código Unicode (no bytes ni grafemas); `contiene` busca una subcadena sensible a mayúsculas. Ambos predicados se reducen durante la síntesis a números/booleanos, por lo que no admiten variables ni expresiones como argumentos.
- Los nombres son las `const` y las `function` sin parámetros del documento, escritas sin `()`.
- Se evalúa en tiempo de compilación con los valores que Ábada calculó. **Si es falso, el documento no se produce** (`D0210`) — ni HTML ni PDF.
- Un contrato es una *comprobación*, no una demostración. La prueba estática (`property` de Ábada) es una capa posterior y opcional.

### Contrato de forma de tipo

La forma especial `assert tipo: nombre : Decimal<precisión, escala>` comprueba la forma
estática publicada por Ábada para una constante o función sin parámetros:

```text
assert tipo: total : Decimal<14,2>
```

No evalúa el valor de `total`. La comprobación compara la forma escalar y la escala;
Ábada representa `Decimal<14,2>` en `--emit-json` como `esc(s=2)`, por lo que no
expone precisión, unidades ni cotas en este contrato. La precisión escrita documenta
la intención, pero no se compara en esta versión. Los aliases se aceptan al resolverse
al mismo shape. Una forma distinta produce `D0211` y bloquea la emisión; destino o tipo
no verificable produce `D0121`.

---

## 6. `math` — ecuación en bloque

```text
math
A = P (1 + r/n)^{n t}
end
label eq:compuesto
```

- Cuerpo: **subconjunto de TeX**: `^` y `_` (exponente y subíndice), `\frac{a}{b}`,
  `\sqrt{x}`, `\sum_{i=1}^{n}`, `\prod`, `\int`, letras griegas por su nombre
  (`\alpha` `\beta` … `\Omega`, `\Sigma`), símbolos (`\cdot \times \pm \le \ge \ne \to \infty \partial`),
  `\text{…}` y espacios `\,` `\;` `\quad` `\qquad`.
- `\begin{aligned} x & = 1 \\ y & = 2 \end{aligned}` alinea sistemas en `&`;
  `\begin{bmatrix} a & b \\ c & d \end{bmatrix}` y `pmatrix` componen matrices
  rectangulares con corchetes o paréntesis. Las celdas admiten el subconjunto math normal;
  filas desiguales se rechazan como `D0900`.
- `\left( … \right)`, `\left[ … \right]`, `\left\{ … \right\}`, `\left| … \right|`
  y `\left\langle … \right\rangle` escalan los delimitadores al alto/profundidad del
  contenido. Parejas faltantes o incompatibles son `D0900`, nunca panic.
- **Matemática en línea** dentro de la prosa: `$…$` (`$r = 0.16$`).
- **Las ecuaciones componen; nunca calculan.** Cualquier número que sea un resultado es
  un hueco `{…}`: `math` admite interpolaciones igual que la prosa y se verifican igual.
- Párrafos iniciados con `[theorem]`, `[lemma]` o `[definition]` son rótulos tipográficos
  numerados independientemente por sección; una línea `label` posterior permite `{ref:…}`.
  No son palabras clave reservadas ni agregan entradas a la lista de directivas.
- Un comando desconocido (`\foo`) o una fórmula mal cerrada es `D0900`.
- En PDF se compone con las fuentes base (Helvetica/Helvetica-Oblique y Symbol, sin
  incrustación); en HTML, con marcado semántico (`<sup>`, `<sub>`, fracciones en CSS).

### 6.1 `table` — tabla
`caption Texto` y `source Atribución` pueden aparecer dentro de `table … end`, antes
de la fila de encabezado. Cada tabla se numera independientemente de las figuras
como `Tabla N.`; el source se compone como pie de fuente (RFC-0010). En la fila de
alineación, `---.---` indica alineación al punto decimal. El encabezado se repite
al partir en páginas; HTML mantiene `<thead>` y los números usan cifras tabulares
(RFC-0011).


```text
table
Concepto | Monto
:------- | ----:
Subtotal | {subtotal}
IVA      | {iva}
Total    | {total}
end
```

- Una fila por línea, celdas separadas por `|`, las celdas aceptan `{…}`, marcas y `{ref:…}`.
- La fila `:---:` fija la alineación por columna (`:---` izquierda, `---:` derecha, `:---:` centro).
- La fila de encabezado va en negrita; la primera línea es el encabezado.
- Totales automáticos (VER-23): un encabezado exactamente `Total` (sin distinguir mayúsculas) activa `row_sum` para cada fila de datos. Se suma desde la segunda celda hasta la celda anterior a `Total`; la primera celda es la etiqueta y no participa. Una última fila de datos cuya primera celda sea exactamente `Total` activa `col_sum`: comprueba las celdas numéricas de esa fila contra la suma de las filas anteriores en su columna. Se aceptan decimales con punto, literales numéricos o interpolaciones `{const}`; se suma con aritmética decimal exacta. Las celdas que participan deben ser numéricas; de lo contrario se informa `D0122`. Una diferencia bloquea la emisión con `D0212`.

---

---

### 6.2 `figure` — flotante con rótulo e imagen

```text
figure
caption La deuda de `unsafe` bajó un 40 %
source figs/unsafe.png
alt Bloques unsafe por módulo
width 0.8
end
label fig:unsafe
```

- `figure` abre el bloque; el texto en su misma línea es un título opcional (se usa como
  rótulo si no hay `caption`). Cierra con `end` en la columna 1.
- Claves (una por línea, `clave valor`): `caption` (el rótulo, acepta `{…}` y `$…$`),
  `source` (ruta relativa al `.dur` de un `.jpg`/`.png`/`.svg`), `alt` (texto alternativo),
  `width` (`0.1`–`1.0`, factor del ancho de columna; por defecto `1.0`). Una clave
  desconocida es `D0900`.
- Las figuras se **numeran solas** en orden de aparición (`Figura 1.`, `Figura 2.`…; en la
  plantilla `ieee`, `Fig. 1.`). `label nombre` tras `end` hace la figura referenciable con
  `{ref:nombre}`.
- **JPEG** se incrusta tal cual (`/DCTDecode`). **PNG** (8 bits, gris o RGB, sin alfa, sin
  entrelazar) se incrusta **también tal cual** con `/FlateDecode` + `/Predictor 15` — no
  hace falta ImageMagick (RFC-0001). **PNG con alfa/paleta** y **SVG** se convierten con
  ImageMagick (`magick`) si está instalado; si no lo está (o falta el archivo), la figura
  se compone **solo con su rótulo** y sin imagen — nunca se inventa un dibujo.

### 6.3 `[^texto]` — nota al pie

```text
La cifra de la suite es {suite_pass}[^Última ejecución: run 49691443018; ver §{\{ref:sec:medicion\}}.]
```

- `[^texto]` en la prosa es una **nota al pie**: se numera sola por orden de aparición
  (`^[1]`, `^[2]`…) y su texto se compone al pie de **la página donde cae la llamada**,
  bajo un filete corto.
- Acepta las marcas en línea habituales; en la nota se admiten `{…}`, `$…$`, `*cursiva*`.
- En HTML la nota va en `<section class="footnotes">` al final del documento, con enlaces
  de ida y vuelta (`#fn-N` / `#fnref-N`).
- Una nota al pie **no** puede contener otra nota al pie (el texto interno se toma plano).

### 6.4 Bloques semánticos (`quote`, `note`, `code`; RFC-0013)

```text
quote
La verificación acompaña al texto citado.
end

note Importante
Los valores se comprueban antes de generar las salidas.
end

code rust
fn main() { println!("literal"); }
end
```

- `quote` acepta texto multilínea con marcas en línea existentes. `note` admite un título opcional en la línea de apertura y texto multilínea. Las líneas en blanco separan párrafos; no se admiten directivas ni bloques anidados.
- `code` conserva el cuerpo como texto literal, sin interpolación, marcas en línea, ejecución ni resaltado. El lenguaje opcional es un identificador ASCII de 1–32 caracteres: letras, dígitos, `_`, `+`, `#`, `.` o `-`; solo se expone como etiqueta segura, no selecciona un procesador.
- Los tres abren en columna 1 y cierran con `end` exacto en columna 1. Por esa convención, el literal `end` como línea completa no está disponible dentro del bloque `code`. Bloques sin cierre, atributos inválidos y directivas anidadas son `D0900`.
- PDF conserva la semántica con estilos tipográficos; HTML usa `<blockquote>`, `<aside role="note">` y `<pre><code>`. El contenido se escapa; no se admite HTML/CSS/JavaScript aportado por el documento. EPUB reutiliza la estructura semántica HTML.

---

## 8. Ejemplo completo

```text
% budget.dur — el ejemplo canónico
title Presupuesto del proyecto
author Omar Palomares Velasco
date 2026-12-16
template article

Un documento que se verifica a sí mismo: los números de esta página no
están escritos a mano, los calcula y los garantiza el compilador.

section Cálculo

calc
unit USD;

type Tasa     = Decimal<3, 2>       where 0.00 .. 1.00;
type Subtotal = Decimal<10, 2>[USD] where 0.00 .. 5000000.00;
type Monto    = Decimal<13, 2>[USD] where 0.00 .. 999999999.99;

const IVA      : Tasa     = 0.16;
const subtotal : Subtotal = 1250.00;

function total() -> Monto is
begin
    return (subtotal * (1.00 + IVA))'round(2, half_even);
end total;
end

section Resultado

El total con IVA es {total}, sobre un subtotal de {subtotal}[^Redondeo bancario
(`'round(2, half_even)`), el de la escuela: centavos al par más cercano.]. En letra
grande, el total es {total:,}.

section Flecha del gasto
label sec:flecha
subsection Pendiente

figure
caption Presupuesto acumulado por partida
source figs/suite-results.png
alt Barras del presupuesto por partida
width 0.8
end
label fig:partidas

La figura {ref:fig:partidas} resume la partida de la sección {ref:sec:flecha}.

assert presupuesto_cuadra: total = 1450.00
assert total > subtotal
```

---

## 9. Diagnósticos

| código | cuándo |
|---|---|
| `D0900` | sintaxis del documento: palabra clave desconocida, bloque sin `end`, interpolación mal formada… |
| `D0100` | fallo al preparar el módulo sintetizado (E/S) |
| `D0101` | Ábada rechazó el módulo sintetizado o un import de usuario: el `E0xxx` apunta al `.dur` o al `.aba` original, respectivamente |
| `D0110` | una interpolación no se pudo evaluar |
| `D0111` | `{x}` no existe, o es una función con parámetros |
| `D0120` | un contrato no evalúa a Boolean o usa `len()`/`contiene()` con argumentos no literales o aridad incorrecta |
| `D0121` | un `assert tipo` no tiene una forma Decimal válida, un destino tipado o un destino sin parámetros |
| `D0122` | un total automático de tabla no puede calcularse por celdas no numéricas o desbordamiento |
| `D0210` | **contrato editorial violado → no se emite documento**; cita el contrato por su nombre si lo tiene (`assert nombre: condición`) |
| `D0211` | **contrato de tipo de forma violado → no se emite documento**; muestra forma esperada y shape obtenido |
| `D0212` | **total automático de tabla incorrecto → no se emite documento**; indica fila o columna afectada |
| `D0901` | **cita sin referencia** (RFC-0004): una `[@clave]` sin entrada `clave: …` en ningún bloque `references … end`; el diagnóstico da la línea exacta y recuerda la forma de la entrada |

El catálogo completo, incluidos los códigos de Ábada y avisos del CLI, está en [`DIAGNOSTICS.md`](DIAGNOSTICS.md) y se verifica en CI.

---

## 10. Decisiones registradas (2026-12-15 · ampliadas 2026-12-16)

| # | pregunta | decisión |
|---|---|---|
| 1 | estilo general | estilo propio tipo LaTeX, más sencillo; todo auditable, nada oculto, legible a ojo |
| 2 | delimitadores de bloque | líneas de palabra clave: `calc` … `end` (sin fences) |
| 3 | sintaxis de encabezado | forma propia con palabra clave: `section` / `subsection` / `subsubsection` |
| 4 | valores con nombre | sin azúcar — Ábada plano: `function total() -> Monto is begin … end total;` |
| 5 | interpolación | tipo Python: `{total}` y `{total:,}` |
| 6 | contrato | `assert` |
| 7 | idioma de las palabras clave | inglés |
| 8 | marcado | mínimo; listas, tablas y matemáticas admitidas (§3.2, §6, §6.1) |
| 9 | numeración | automática (`1`, `1.1`, `1.1.1`); ecuación con `label` → `(1)` |
| 10 | referencias cruzadas | `{ref:nombre}` con `label nombre` tras encabezado o ecuación; etiqueta inexistente → `D0900` |
| 11 | matemáticas | subconjunto de TeX: `^`, `_`, `\frac`, `\sqrt`, `\sum`/`\prod`/`\int`, griegas por nombre; `$…$` en línea |
| 12 | contratos con nombre | `assert nombre: condición` — el nombre va al diagnóstico `D0210` |
| 13 | figuras | bloque `figure` con `caption`/`source`/`alt`/`width`; numeración automática «Figura N.»; `label` + `{ref}` |
| 14 | notas al pie | `[^texto]` en línea; numeración automática; al pie de la página de la llamada (PDF) y en `<section class="footnotes">` (HTML) |
| 15 | `import` en `calc` | permitido al principio del primer bloque; `std.*` de la stdlib embebida; módulo de usuario = `<root>.aba` hermano del `.dur` |
| 16 | plantillas | palabra clave `template` (una sola, cerrada): `article`, `magazine`, `apa`, `ieee`, `book`, `slides`, `poster`/`poster-a0`, `poster-a1`, `letter`, `memo` — estética y reglas de composición, no un lenguaje de estilos |
| 17 | congelación | v1.0: la lista de palabras clave y la gramática de la Parte A quedan congeladas (ver §13) |
| 18 | citas | RFC-0004 (v1.1): `[@clave]` + bloque `references … end`; el estilo lo decide la plantilla (APA autor-año alfabético, IEEE `[n]` por aparición); clave inexistente → `D0901` |
| 19 | PDF navegable | `/Info` (Title/Author/CreationDate/Producer), `/Outlines` por encabezado, `{ref}` y enlaces como anotaciones `/Link` (`/Dest` interno, `/URI` externo); `--embed`, `--typography-report` y `--informe-verificacion` son opciones del binario, no del lenguaje |
| 20 | tipografía | TIP-11: control de la línea final huérfana (runt) en párrafos justificados; `--typography-report` informa sin alterar la salida |
| 21 | contrato de tipo de forma | VER-12: `assert tipo: x : Decimal<14,2>` coteja escala contra el shape serializado por Ábada; la precisión/unidades/cotas aún no se exponen |

## 11. Fuera de la v1.0 (abierto, sin fecha)

Lo que la especificación **no** tiene y no pretende tener en esta versión:

- un lenguaje de estilos (CSS, temas, opciones por documento): el estilo es la plantilla (§12);
- `figure` con dos imágenes o rejillas; tablas de figuras;
- notas al pie dentro de notas al pie;
- bibliografía con formatos BibTeX/CSL completos (las citas APA/IEEE y el bloque `references` ya están en v1.1, §3.3);
- `import` fuera del primer bloque `calc`.

---

## 12. Plantillas (`template`)

`template` elige la **estética y las reglas de composición** de todo el documento. Es una
sola palabra clave, con diez valores cerrados; no hay más opciones:

| plantilla | qué hace |
|---|---|
| `article` | **la de siempre** (defecto): una columna, Helvetica 11 pt, sans; índice; laterales 72 pt |
| `magazine` | **revista**: portada a página completa (título a 44 pt en Times, cejilla, índice a dos columnas, pie anclado), cuerpo a **dos columnas** justificadas, Times 10,5 pt, **capitulares** en rojo `#b02323` al abrir cada sección, cornisas con el título y el folio, filete bajo los títulos (versalitas) |
| `apa` | **APA 7ª**: Times 12 pt, **doble espacio** (27,6 pt de interlínea), sin numerar secciones; H1 centrado en negrita, H2 al margen, H3 en cursiva; párrafos con sangría de 0,5″; **referencias con sangría francesa** (18 pt a partir de la 2.ª línea) en párrafos que empiezan por «Referencias»/«References»; sin índice |
| `ieee` | **IEEE**: Times 10 pt, **dos columnas** justificadas, título a 21 pt centrado con autores en cursiva; secciones **sin numerar**: H1 centrado en versalitas de color azul `#0d2e6b`, H2 y H3 en cursiva; sangría de 1,2 em; figuras rotuladas «Fig. N.»; pie de página como notas de conferencia |
| `book` | **libro**: Times 11,2 pt justificado, **una columna** con márgenes generosos (92 pt), portadilla con filete centrado, **índice en página propia**, capitulares, encabezados corrientes por marca de capítulo/sección y filete de cabeza en cada página; folio exterior alterno (impares a la derecha, pares a la izquierda) |
| `slides` | **presentación**: lienzo PDF panorámico **960 × 540 pt (16:9)**, tipografía sans grande, paleta azul, una sección de nivel 1 por diapositiva; HTML usa página 13,333 × 7,5 in y salto de página entre secciones |
| `poster` / `poster-a0` | **póster A0** (841 × 1189 mm): lienzo de gran formato, jerarquía de títulos y tipografía sans de lectura a distancia |
| `poster-a1` | **póster A1** (594 × 841 mm): mismo diseño adaptado al tamaño menor |
| `letter` | **carta formal**: A4, serif, márgenes amplios, título y byline sobrios, párrafos sin sangría |
| `memo` | **memorando interno**: A4, sans, rótulo de título en versales, jerarquía compacta y filete de acento |

- Las versalitas de los encabezados `magazine`/`ieee`/`memo` son reales: las minúsculas se dibujan como mayúsculas a `0,78 em`, mientras las mayúsculas escritas conservan el tamaño completo.
- El PDF compone ligaduras `fi`/`fl` en las ocho fuentes base Times y Helvetica (regular, negrita y cursiva): usa los glifos AFM `/fi` y `/fl` con sus avances propios, y `/ToUnicode` extrae la secuencia original de dos letras. No se aplican a Courier, Symbol ni fuentes locales.
- En PDF, la puntuación de cierre puede sobresalir ópticamente del margen derecho en líneas justificadas: punto/coma hasta el 50 % de su avance, otros cierres hasta el 40 % o 35 %; comillas de cierre y rayas largas/medias también reciben protrusión. Comillas de apertura y rayas al inicio pueden colgar del margen izquierdo. El ajuste solo cambia la posición visual, nunca el texto extraído; el guion de partición no se trata como raya colgante.
- `template` es una línea en la columna 1, como mucho una vez, antes o después de
  `title`/`author`/`date`; cualquier valor fuera de la lista cerrada es `D0900`.
- Las plantillas cambian **cómo** se compone el documento, no **qué** dice: el mismo `.dur`
  con otro `template` produce el mismo texto y los mismos números verificados, con otra
  forma.
- El flag de compilación `--theme light|dark` cambia la paleta y el fondo de HTML y PDF,
  sin modificar el texto, la síntesis ni los valores verificados. `light` es el valor por
  defecto; otros valores son error de uso.
- `--page-size A4|A5|B5` reemplaza el tamaño físico de página en PDF y `@page` en HTML;
  A4 es el tamaño por defecto. Dimensiones ISO exactas expresadas en puntos PDF.
- `--margin <pt>` aplica márgenes uniformes en puntos a PDF y HTML; acepta 1–200 pt.
  Sin el flag se conservan los márgenes específicos de la plantilla.
- En HTML cada plantilla añade su hoja de estilos (`<body class="template-…">`); en PDF, la
  composición descrita (Times/Helvetica/Symbol, columnas, reglas y paleta).
- Las fuentes son las 14 base del PDF (no se incrustan): Times regular/negrita/cursiva/
  negrita-cursiva, Helvetica ídem y Symbol para la matemática.

---

## 13. Línea de congelación v1.1

La versión **v1.1** es la línea normativa vigente y conserva la compatibilidad con
`.dur` v1.0. Dentro de esta línea quedan congelados:

1. Las 14 palabras clave de v1.0 (§1); v1.1 añade `references` mediante RFC-0004 y `quote`, `note`, `code` mediante RFC-0013 (18 en total). `footnote` no es keyword: la nota al pie es la marca `[^texto]`.
2. Las marcas en línea (§3.2, §6.3): `**`, `*`, `` ` ``, `[...](url)`, `{…}`, `{ref:…}`, `$…$`, `[^…]` y la extensión de cita `[@clave]`.
3. La gramática normativa de la Parte A de `grammar.ebnf`, incluidos los bloques `calc`, `figure`, `references` y los bloques semánticos de RFC-0013.
4. Los nombres y significado publicados de los diez perfiles de §12; `revista`/`libro` y `poster` son alias documentados, no perfiles distintos.
5. El significado de cada diagnóstico publicado en §9. Un código existente no se reutiliza ni cambia de significado.

**Origen de v1.1:** RFC-0004 añadió `references` y `[@clave]`; RFC-0013 añadió `quote`, `note` y `code` como extensiones compatibles. Un `.dur` v1.0 no podía usar esas sintaxis nuevas. El catálogo actual de plantillas se lista en §12 y en
[`TEMPLATES.md`](TEMPLATES.md).

### Qué puede cambiar dentro de v1.1

- Correcciones editoriales, erratas y aclaraciones que no alteren el comportamiento normativo.
- Implementación interna, rendimiento, formatos de prueba y mejoras de accesibilidad que
  mantengan el contrato documentado.
- Diagnósticos nuevos, siempre con códigos nuevos, pruebas y documentación completa.
- Extensiones opcionales y compatibles de sintaxis, semántica, plantillas o salida, **solo**
  tras una RFC aceptada, pruebas de compatibilidad hacia atrás y actualización de SPEC,
  gramática, manual y changelog. La RFC declara explícitamente lo que queda fuera.

### Qué no puede cambiar sin una nueva versión mayor

Eliminar o reinterpretar sintaxis existente, cambiar silenciosamente el resultado de un
programa/documento válido, reutilizar diagnósticos con otro significado o romper el contrato
público de una plantilla/salida publicada. Un cambio incompatible requiere RFC, migración y
una línea normativa nueva (v2.0); no se introduce bajo el número v1.1.

La conformidad se comprueba con el arnés [`conformance/`](../conformance/): cada ejemplo del SPEC compila
y cada caso inválido da el diagnóstico declarado.
