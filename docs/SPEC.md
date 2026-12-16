# Durero — el lenguaje de documentos `.dur`

**Especificación, borrador v0.4 · 2026-12-15 · estado: en definición**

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
type Tasa  = Decimal<3, 2>       where 0.00 .. 1.00;
type Monto = Decimal<12, 2>[USD] where 0.00 .. 99999999.99;
const IVA      : Tasa  = 0.16;
const subtotal : Monto = 1250.00;

function total() -> Monto is
begin
    return (subtotal * (1.00 + IVA))'round(2, half_even);
end total;
end

assert total = 1450.00
```

No hay nada más en el lenguaje: ni macros, ni paquetes, ni archivos de tema, ni sintaxis definida por el usuario.

**Qué hace `durero` con el archivo**

1. lee las líneas; un error de sintaxis se detiene aquí → `D0900`;
2. junta **todos** los bloques `calc` en un solo módulo Ábada y se lo entrega a Ábada; si Ábada lo rechaza, el diagnóstico lleva el código propio de Ábada y la línea del `.dur` (`D0101`, p. ej. `E0301`, `E0501`);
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
| `section` · `subsection` · `subsubsection` | los tres niveles de encabezado — se **numeran solos** (§2.1) |
| `label nombre` | nombre estable para `{ref:nombre}`; va tras un encabezado o una ecuación (§2.2) |
| `calc` … `end` | bloque de cálculo: Ábada puro |
| `assert` | contrato: una línea, o un bloque cerrado por `end` |
| `math` … `end` | ecuación en bloque (subconjunto TeX, §6) |
| `table` … `end` | tabla (§7) |
| `end` | cierra el bloque más interno |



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
Una ecuación `math` con `label` recibe número `(1)`, `(2)`… en el margen derecho.

### 2.2 `label` y referencias cruzadas

```text
section Cálculo
label calc

… como se vio en la sección {ref:calc} …
```

- `label nombre` va en la línea siguiente a un encabezado o a una ecuación, en la
  columna 1. El nombre admite letras, dígitos, `_`, `-` y `:` (`eq:compuesto`).
- `{ref:nombre}` en la prosa se sustituye por el número de esa sección o ecuación.
- Una referencia a una etiqueta inexistente es un error de sintaxis (`D0900`): el
  documento no se emite.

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
| `[texto](https://…)` | enlace |

`- elemento` al inicio de una línea de prosa abre una lista con viñetas; `1. elemento`, una numerada.

---

## 4. `calc` — el bloque de cálculo

```text
calc
unit USD;

type Tasa     = Decimal<3, 2>       where 0.00 .. 1.00;
type Subtotal = Decimal<10, 2>[USD] where 0.00 .. 5000000.00;
type Monto    = Decimal<12, 2>[USD] where 0.00 .. 99999999.99;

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
- `import` dentro de un bloque aún no está soportado.

---

## 5. `assert` — el contrato editorial

Una línea:

```text
assert total = 1450.00
```

o un bloque, para condiciones largas:

```text
assert
total = 1450.00 and total > subtotal
end
```

- La condición es una **expresión booleana en Ábada** (`=`, `/=`, `<`, `<=`, `>`, `>=`, `and`, `or`, `not`). La igualdad es `=` — el operador propio de Ábada; no existe `==`.
- Los nombres son las `const` y las `function` sin parámetros del documento, escritas sin `()`.
- Se evalúa en tiempo de compilación con los valores que Ábada calculó. **Si es falso, el documento no se produce** (`D0210`) — ni HTML ni PDF.
- Un contrato es una *comprobación*, no una demostración. La prueba estática (`property` de Ábada) es una capa posterior y opcional.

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
- **Matemática en línea** dentro de la prosa: `$…$` (`$r = 0.16$`).
- **Las ecuaciones componen; nunca calculan.** Cualquier número que sea un resultado es
  un hueco `{…}`: `math` admite interpolaciones igual que la prosa y se verifican igual.
- Un comando desconocido (`\foo`) o una fórmula mal cerrada es `D0900`.
- En PDF se compone con las fuentes base (Helvetica/Helvetica-Oblique y Symbol, sin
  incrustación); en HTML, con marcado semántico (`<sup>`, `<sub>`, fracciones en CSS).

### 6.1 `table` — tabla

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

---

---

## 8. Ejemplo completo

```text
% presupuesto.dur — el ejemplo canónico
title Presupuesto del proyecto

Un documento que se verifica a sí mismo: los números de esta página no
están escritos a mano, los calcula y los garantiza el compilador.

section Cálculo

calc
unit USD;

type Tasa     = Decimal<3, 2>       where 0.00 .. 1.00;
type Subtotal = Decimal<10, 2>[USD] where 0.00 .. 5000000.00;
type Monto    = Decimal<12, 2>[USD] where 0.00 .. 99999999.99;

const IVA      : Tasa     = 0.16;
const subtotal : Subtotal = 1250.00;

function total() -> Monto is
begin
    return (subtotal * (1.00 + IVA))'round(2, half_even);
end total;
end

section Resultado

El total con IVA es {total}, sobre un subtotal de {subtotal}. En letra
grande, el total es {total:,}.

assert total = 1450.00
assert total > subtotal
```

---

## 9. Diagnósticos

| código | cuándo |
|---|---|
| `D0900` | sintaxis del documento: palabra clave desconocida, bloque sin `end`, interpolación mal formada… |
| `D0100` | fallo al preparar el módulo sintetizado (E/S) |
| `D0101` | Ábada rechazó el módulo: el `E0xxx` se imprime contra la línea del `.dur` |
| `D0110` | una interpolación no se pudo evaluar |
| `D0111` | `{x}` no existe, o es una función con parámetros |
| `D0120` | un contrato no evalúa a Boolean |
| `D0210` | **contrato editorial violado → no se emite documento** |

---

## 10. Decisiones registradas (2026-12-15)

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

## 11. Abierto

- nombres de contrato, para que un `D0210` diga *cuál* contrato falló (`assert nombre: condición`).
- pies, figuras.
- `import` dentro de `calc`.
