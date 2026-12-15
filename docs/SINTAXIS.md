# Durero — sintaxis del documento (`.dur`)

**Borrador v0.2 · 2026-12-15 · EN DEFINICIÓN**
Leyenda: ✅ implementado en `durero 0.0.1` · 🟨 propuesto, en decisión · ⬜ pendiente, sin diseño.

---

## 0. El documento en un vistazo

```text
---
título: Presupuesto del proyecto
autor: Omar Palomares Velasco
---

# Presupuesto

El total con IVA es {total}; con separador de miles, {total:sep=,}.
El subtotal es {subtotal} y la tasa aplicada, el 16 %.

~~~aba
unit USD;
type Tasa  = Decimal<3, 2>       where 0.00 .. 1.00;
type Monto = Decimal<12, 2>[USD] where 0.00 .. 99999999.99;
const IVA      : Tasa  = 0.16;
const subtotal : Monto = 1250.00;
total : Monto = (subtotal * (1.00 + IVA))'round(2, half_even);
~~~

~~~assert total = 1450.00
~~~
```

> Los nombres de bloque del ejemplo (`aba`, `assert`) son los de hoy; están en decisión (§9, D1).

**Tres capas, tres sintaxis.** No hay más superficie que esta:

| capa | qué es | de quién es la sintaxis |
|---|---|---|
| **texto** | Markdown mínimo | Durero |
| **cálculo** | bloque `~~~aba~~~`: Ábada literal + azúcar de binding | Ábada v1.0.0-rc.1 (congelada) + azúcar de Durero (§4.2) |
| **contrato** | bloque `~~~assert~~~`: condición que bloquea la salida | Durero |

Si una construcción no cabe en una de las tres capas, **no es sintaxis de Durero**.

## 1. Principios

1. **Markdown primero.** Un párrafo es texto llano hasta que aparece una marca: `#` (encabezado), `{…}` (valor), `~~~` (bloque). Nada más se interpreta.
2. **Todo número del texto es una interpolación.** Un literal numérico escrito a mano en la prosa es una transcripción — exactamente lo que Durero existe para abolir.
3. **Ábada no se imita.** Dentro de `~~~aba` vale la gramática congelada de Ábada (RFC-0003) más una sola azúcar, documentada aquí. No hay un segundo lenguaje de cálculo.
4. **La presentación no cambia el valor.** `{total:sep=,}` inserta separadores en la escritura; los dígitos son los demostrados.
5. **Los bloques se cierran.** Un fence sin su `~~~` de cierre, o una etiqueta desconocida, es `D0900`.
6. **Nada mágico.** Toda construcción tiene su traducción a Ábada escrita en esta especificación.

## 2. Texto (capa 1)

### 2.1 Encabezados ✅

`#` a `######` al inicio de línea (seis niveles como máximo; siete es error). Se recomienda un espacio tras las almohadillas: `# Título`.

### 2.2 Párrafos ✅

Líneas no vacías consecutivas forman un párrafo (se unen con un espacio); una línea en blanco lo cierra. Un párrafo admite interpolaciones (§3) y, cuando exista la marca inline, énfasis (§2.5).

### 2.3 Listas, tablas, citas, código 🟨

```text
- elemento
- otro
  - anidado

1. primero
2. segundo
```

```text
| Concepto  |     Monto |
|-----------|----------:|
| Subtotal  | {subtotal} |
| IVA (16%) | {iva}      |
| **Total** | {total}    |
```

- **Tablas**: pipes; la fila de guiones es opcional pero da la alineación (`:---`, `---:`, `:---:`); cada celda es texto inline y admite `{…}`. Una tabla es la forma natural de mostrar una `Matrix` de Ábada ⬜.
- **Cita**: `> texto` 🟨.
- **Código literal** (no se ejecuta, no se interpreta): fence de tres tildes invertidas ` ``` `. El fence de tildes `~~~` queda reservado a los bloques de Durero.

### 2.4 Metadatos 🟨

```text
---
título: Presupuesto del proyecto
autor: Omar Palomares Velasco
fecha: 2026-12-15
---
```

- Si existen, van al principio del archivo, entre dos líneas `---`.
- Solo `clave: valor`, una por línea, sin anidar (no es YAML).
- Claves: `título`, `autor`, `fecha`, `resumen`, `palabras clave`.
- Si no hay metadatos, el primer `#` es el título.

### 2.5 Marca inline 🟨

| marca | resultado |
|---|---|
| `*cursiva*` | cursiva |
| `**negrita**` | negrita |
| `` `literal` `` | monoespaciado; no se interpreta nada dentro |
| `[texto](https://…)` | enlace |
| `\*` | escape: el carácter siguiente es literal |

Dentro de `` `…` `` no hay interpolación ni énfasis.

### 2.6 Matemáticas 🟨 — en decisión (§9, D4)

La composición de fórmulas (ecuaciones que se imprimen, numeradas y referenciables) es una capa distinta del cálculo: **las fórmulas no calculan**. Las cuentas siguen siendo Ábada; si un número aparece dentro de una fórmula, será una interpolación.

## 3. Valores: `{ … }` ✅

```text
El total es {total}; en formato, {total:sep=,}.
```

- **Qué es `nombre`**: una `const` del bloque de cálculo, un binding de la azúcar (§4.2) o una función de Ábada sin parámetros. Cualquier otra cosa → `D0111`.
- **Formatos** (uno por interpolación): `sep=X` con X un solo carácter — `{total:sep=,}` → `1,450.00`, `{total:sep=.}` → `1.450.00`. Sin formato, el valor sale como Ábada lo demuestra (`1450.00`).
- **Escapes**: `{{` y `}}` producen llaves literales.
- **Espacios**: `{ total }` equivale a `{total}`.
- **Regla**: `{…}` nombra, no calcula. Las cuentas van al bloque de cálculo; dentro de las llaves no hay expresiones (🟨 D3).
- **Honestidad**: el valor interpolado es el `Val` exacto del oráculo. La presentación nunca quita dígitos ni redondea: si se necesita `1450`, se redondea en Ábada con `'round` y se interpola el resultado.

## 4. Cálculo: `~~~aba` ✅

### 4.1 Ábada literal

Dentro del bloque vale la gramática de Ábada tal cual —`unit`, `type`, `const`, `function`, `property`— con sus unidades, rangos y atributos:

```text
unit USD;
type Monto = Decimal<12, 2>[USD] where 0.00 .. 99999999.99;
const subtotal : Monto = 1250.00;
```

Lo que Ábada rechace es `D0101`, con su `E0xxx` re-anclado a la línea del `.dur` (§7).

> Los `import` dentro del bloque están por probar ⬜ (el módulo sintetizado se llama `documento_durero`).

### 4.2 Azúcar de binding

Una línea con forma `nombre : Tipo = expr;` (identificador, `:` y `=`) es un **binding**: un valor calculado, con nombre y tipo.

```text
total : Monto = (subtotal * (1.00 + IVA))'round(2, half_even);
```

se sintetiza exactamente a:

```text
function total() -> Monto is
begin
    return (subtotal * (1.00 + IVA))'round(2, half_even);
end total;
```

Reglas:

1. **El tipo es obligatorio**: lleva el rango (`where`) y la unidad — es la parte contractual del binding (🟨 D2).
2. **Sin paréntesis para los nombres sin parámetros**: en la expresión de un binding, en los contratos y en `{…}`, un binding o una función de cero parámetros se escribe sin `()`; la síntesis repone la llamada. En Ábada literal los paréntesis son de Ábada y no se tocan.
3. **Una línea es azúcar si no empieza por palabra clave de Ábada** (`unit`, `type`, `const`, `function`, `property`, `let`, `var`, `return`, `if`, `for`, `while`, `case`, `begin`, `end`, `import`, `module`, `export`). Si empieza por una, es Ábada literal y se copia tal cual.
4. **`==` no existe en Ábada**: la igualdad es `=` (el alias `==` solo se acepta en los contratos, §5).
5. **Un módulo**: todos los bloques `~~~aba` del documento, en orden, forman **un solo** módulo Ábada; los nombres se comparten entre bloques.
6. **El bloque no se imprime**: es la parte demostrativa. Para mostrar un valor va en prosa (§3); para mostrar una fórmula, matemáticas (§2.6).

### 4.3 Lo que no es azúcar

- `const` sigue siendo literal puro (gramática de Ábada): los valores calculados son bindings.
- `function` y `property` se escriben en Ábada; no hay azúcar para ellos.

## 5. Contratos: `~~~assert` ✅

```text
~~~assert total = 1450.00
~~~
```

o la condición en el cuerpo:

```text
~~~assert
total = 1450.00
~~~
```

- La condición es una **expresión booleana de Ábada** sobre los valores del documento; puede nombrar `const`, bindings y funciones sin `()`.
- `=` es la igualdad; `==` se acepta como alias y se normaliza a `=` ✅.
- Se evalúa al compilar con los valores demostrados. Si es falsa → **`D0210` y no se emite nada** (ni HTML ni PDF).
- Si no evalúa a `Boolean` → `D0120`.
- Un contrato por bloque; los bloques se pueden repetir.
- **Forma estática** 🟨: `~~~assert estatico …~~~` se analiza hoy y se reserva para descargar como `property` de Ábada cuando el rango la demuestre (aún no implementado).
- **Nombre del contrato** 🟨 para diagnósticos: `nombre: condición` (D6).

## 6. Cuarentena de LaTeX 🟨

```text
~~~latex
\newcommand{\R}{\mathbb{R}}
~~~
```

- Contenido LaTeX literal que Durero **no** interpreta. Existe para importar documentos con construcciones sin equivalente en Durero; nunca se mezcla con sintaxis de Durero dentro del mismo bloque.
- Reservado por decisión (T8); sin implementar.

## 7. Diagnósticos del documento

| código | cuándo |
|---|---|
| `D0900` | sintaxis del `.dur`: fence sin cerrar, bloque desconocido, encabezado inválido, `{` sin cerrar… |
| `D0100` | fallo preparando el módulo sintetizado (E/S) |
| `D0101` | Ábada rechazó el módulo: se imprime el `E0xxx` con **la línea del `.dur`** |
| `D0110` | una interpolación no se pudo evaluar en el oráculo |
| `D0111` | `{x}` no existe — o es función con parámetros |
| `D0120` | un contrato no evalúa a Boolean |
| `D0210` | **contrato editorial violado → no se emite el documento** |

## 8. Lo que no es sintaxis de Durero

- Aritmética en la prosa: las cuentas van al bloque de cálculo.
- Expresiones dentro de `{…}` (🟨 D3).
- HTML crudo, YAML/TOML, macros definidas por el usuario.
- Sintaxis de LaTeX fuera de `~~~latex`.

## 9. Decisiones abiertas

| # | decisión | opciones | recomendación |
|---|---|---|---|
| D1 | nombres de los bloques | `aba`/`assert` (hoy) · `calculo`/`contrato` · `aba`/`contrato` · backticks | `aba`/`contrato`: `aba` nombra el lenguaje (como `latex`), `contrato` el concepto del proyecto (IDEA.md §3) |
| D2 | azúcar de binding | tipo obligatorio (hoy) · tipo opcional · sin azúcar | obligatorio: el tipo con `where` y unidad es el contrato |
| D3 | `{…}` | solo nombres (hoy) · nombres y expresiones | solo nombres: un número sin nombre no tiene demostración |
| D4 | matemáticas de composición | `$…$`/`$$…$$` subconjunto TeX · bloque propio · posponer | subconjunto TeX pequeño: es la notación que toda la ciencia ya escribe |
| D5 | metadatos | `---` clave: valor · sin metadatos por ahora | `---` |
| D6 | nombre de contrato | sin nombre (hoy) · `nombre: condición` | `nombre:` para que D0210 diga «contrato `el_total_cuadra` violado» |
