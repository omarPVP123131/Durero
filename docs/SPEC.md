# Durero — the `.dur` document language

**Specification, draft v0.3 · 2026-12-15 · status: in definition**

Normative grammar: [`grammar.ebnf`](../grammar.ebnf)

---

## 0. In one screen

A `.dur` file is a document **and** a program at the same time. It has exactly two kinds of content:

- **prose** — what the reader sees;
- **blocks** — what the machine checks: `calc` (the calculation, in Ábada) and `assert` (a contract).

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

There is nothing else in the language: no macros, no packages, no theme files, no user-defined syntax.

**What `durero` does with the file**

1. reads the lines; a syntax error stops here → `D0900`;
2. joins **every** `calc` block into one Ábada module and hands it to Ábada; if Ábada rejects it, the diagnostic carries Ábada's own code and the `.dur` line (`D0101`, e.g. `E0301`, `E0501`);
3. fills every `{name}` slot with the value Ábada computed and evaluates every `assert`; **a false contract stops here** → `D0210`: no document is produced;
4. otherwise writes HTML and PDF with the demonstrated values in the slots.

> **The rule.** Prose never states a number by hand. Prose has slots, and the slots are filled with values Ábada computed and checked.

---

## 1. Lines and keywords

The unit of the language is **the line**. Every line of a `.dur` file is exactly one of these four things:

| kind | rule | example |
|---|---|---|
| **blank** | empty or spaces only; separates paragraphs | |
| **comment** | first character is `%`; not printed | `% nota para el autor` |
| **directive** | first word is a **lowercase keyword at column 1** | `section Cálculo` |
| **prose** | everything else | `El total es {total}.` |

Keywords are **case-sensitive**: `section Cálculo` is a heading; `Section Cálculo` is prose. An indented keyword is prose too.

**The complete keyword list (closed):**

| keyword | what it is |
|---|---|
| `title` · `author` · `date` | document information (at most once each) |
| `section` · `subsection` · `subsubsection` | the three heading levels |
| `calc` … `end` | calculation block: pure Ábada |
| `assert` | contract: one line, or a block closed by `end` |
| `math` … `end` | display equation *(draft, §6)* |
| `table` … `end` | table *(draft, §7)* |
| `end` | closes the innermost block |

`end` at column 1 outside a block is a syntax error.

---

## 2. Document information and headings

```text
title Presupuesto del proyecto
author Omar Palomares Velasco
date 2026-12-15
```

- At most one of each; conventionally at the top.
- `title` is the document title; `author` and `date` are printed with it.
- All three accept `{…}` (§3).

```text
section Cálculo
subsection Tasa aplicada
subsubsection Redondeo bancario
```

- Three levels: `section` → `subsection` → `subsubsection`. That is all.
- Text after the keyword is the heading; it accepts `{…}`.

---

## 3. Prose and values

A **paragraph** is one or more consecutive prose lines; they are joined with a single space. A blank line (or a block) closes it.

### 3.1 Interpolation

```text
El total es {total}.   En formato: {total:,}.
```

- `{name}` — replaced by the value named `name`: a `const` or a **function with no parameters** of the `calc` blocks. Anything else → `D0111`.
- `{name:,}` — the same value with commas as thousands separators: `1450.00` → `1,450.00`.
- **Presentation never changes the value**: the digits are the ones Ábada demonstrated. To show fewer digits, round in Ábada (`'round`) and interpolate the result.
- `{{` and `}}` write literal braces.
- May appear in prose, headings, `title`/`author`/`date`, table cells and `math`.

### 3.2 Inline marks *(draft)*

| mark | result |
|---|---|
| `*cursiva*` | italic |
| `**negrita**` | bold |
| `` `literal` `` | monospace, nothing interpreted inside |
| `[texto](https://…)` | link |

`- item` at the start of a prose line starts a bullet list; `1. item` a numbered one.

---

## 4. `calc` — the calculation block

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

- Opens with a line `calc`, closes with a line `end`. Both at column 1.
- Inside: **pure Ábada v1.0.0-rc.1** — the frozen grammar of RFC-0003, exactly as Ábada writes it. **One language, no sugar, no translation**: what you read is what Ábada reads.
- The block is a *fragment*: no `module` line (`durero` is the module).
- All `calc` blocks of a document become **one** Ábada module, in document order; names are shared between blocks.
- `const` and parameterless `function`s are what `{…}` can interpolate.
- Whatever Ábada rejects is reported with its own code (`E0301`, `E0501`, `E0601`, …) against the line of the `.dur`.
- `import` inside a block is not supported yet.

---

## 5. `assert` — the editorial contract

One line:

```text
assert total = 1450.00
```

or a block, for long conditions:

```text
assert
total = 1450.00 and total > subtotal
end
```

- The condition is a **Boolean expression in Ábada** (`=`, `/=`, `<`, `<=`, `>`, `>=`, `and`, `or`, `not`). Equality is `=` — Ábada's own operator, there is no `==`.
- The names are the `const` and parameterless `function`s of the document, written without `()`.
- Evaluated at compile time with the values Ábada computed. **If it is false, the document is not produced** (`D0210`) — no HTML, no PDF.
- A contract is a *check*, not a proof. Static proof (`property` of Ábada) is a later, optional layer.

---

## 6. `math` — display equation *(draft)*

```text
math
E = m c^2
end
```

- Body: math notation, TeX subset (`^`, `_`, `\frac{}{}`, `\sqrt{}`, `\sum_{}^{}`, Greek letters…). Inline math in prose: `$…$`.
- **Equations compose; they never compute.** Any number that is a result is a `{…}` slot.
- Whether math enters v1 is an open question (see §10).

---

## 7. `table` — table *(draft)*

```text
table
Concepto | Monto
:------- | ----:
Subtotal | {subtotal}
IVA      | {iva}
Total    | {total}
end
```

- One row per line, cells separated by `|`, cells accept `{…}`.
- The `:---:` row sets alignment per column (`:---` left, `---:` right, `:---:` center).
- Alternative to decide: which band of the table is bold — rule to be fixed in a later draft.

---

## 8. Complete example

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

## 9. Diagnostics

| code | when |
|---|---|
| `D0900` | document syntax: unknown keyword, block without `end`, bad interpolation… |
| `D0100` | failure preparing the synthesized module (I/O) |
| `D0101` | Ábada rejected the module: `E0xxx` printed against the `.dur` line |
| `D0110` | an interpolation could not be evaluated |
| `D0111` | `{x}` does not exist, or is a function with parameters |
| `D0120` | a contract does not evaluate to Boolean |
| `D0210` | **editorial contract violated → no output** |

---

## 10. Decisions recorded (2026-12-15)

| # | question | decision |
|---|---|---|
| 1 | overall style | an own LaTeX-like style, simpler; everything auditable, nothing hidden, readable at a glance |
| 2 | block delimiters | keyword lines: `calc` … `end` (no fences) |
| 3 | heading syntax | own keyword form: `section` / `subsection` / `subsubsection` |
| 4 | named values | no sugar — plain Ábada: `function total() -> Monto is begin … end total;` |
| 5 | interpolation | Python-like: `{total}` and `{total:,}` |
| 6 | contract | `assert` |
| 7 | keywords language | English |
| 8 | markup | minimal; the rest (inline marks, lists, tables, math) is drafted above and awaiting confirmation |

## 11. Open

- `math`: notation (TeX subset vs own) and whether it is in v1.
- `table`: whether it is in v1 and its alignment notation.
- inline `*…*` / `**…**` / `` `…` `` / links: include or postpone.
- contract names, so a `D0210` can say *which* contract failed (`assert nombre: condición`?).
- cross-references (`{ref …}`), captions, figures.
- `import` inside `calc`.
