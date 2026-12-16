# Durero 0.0.1 — documentos verificados

> El documento es un programa que se verifica antes de emitirse.
> Si sus números no cuadran, no hay PDF.

**Convención del proyecto:** documentación en español, código en inglés.

Workspace Rust de 5 crates con dependencias unidireccionales (hoja → raíz),
cero crates.io: la única dependencia es el facade de **Ábada
v1.0.0-rc.1** (por path, in-process).

## Uso

```bash
cargo build --release
./target/release/durero ejemplos/presupuesto.dur
./target/release/durero ejemplos/informe-portix.dur
```

```bash
durero informe.dur            # verifica → contratos → HTML + PDF
durero informe.dur --html     # solo HTML
durero informe.dur --no-pdf   # sin PDF
durero informe.dur --out dir  # directorio de salida
```

## El marcado `.dur` (sintaxis v0.3)

**La sintaxis está en definición** — ver [`docs/SPEC.md`](docs/SPEC.md) y [`grammar.ebnf`](grammar.ebnf)
(propuesta abierta, aún no congelada). Keywords en inglés (son sintaxis); prosa en español.

```
title Presupuesto

calc
unit USD;
type Monto = Decimal<12, 2>[USD] where 0.00 .. 99999999.99;
const subtotal : Monto = 1250.00;

function total() -> Monto is
begin
    return (subtotal * 1.16)'round(2, half_even);
end total;
end

section Resultado

El total con IVA es {total}; en letra grande, {total:,}.

table
Concepto | Monto
:------- | ----:
Total    | {total}
end

assert total = 1450.00
```

Capas: prosa (`section`/`subsection`/`subsubsection`, párrafos, `- ` y `1. ` listas,
`table … end`), cálculo (`calc … end` = **Ábada literal**, sin azúcar) y contrato
(`assert …`; si es falso, el documento no se emite). Prosa admite `{valor}`,
`{valor:,}` (miles), `**negrita**`, `*cursiva*`, `` `código` `` y `[texto](url)`.

## Arquitectura

```
durero-doc     (hoja)  parser .dur: bloques, párrafos, {interp}, spans por línea
   ↑
durero-synth           síntesis del módulo Ábada + mapa de spans (.aba → .dur)
   ↑
durero-verify          Ábada in-process (check→lower→link), oráculo de valores
   ↑                   exactos, contratos editoriales, re-mapeo de E0xxx al .dur
durero-pdf             emisor PDF propio: A4, Helvetica, WinAnsi, multipágina,
   ↑                   determinista byte a byte (sin fechas ni metadatos)
durero-cli             el binario `durero` + HTML + diagnósticos D0xxx
```

Contrato de capas: las flechas nunca se cruzan al revés; `durero-pdf`
depende solo de `durero-doc`; `durero-verify` es el único que conoce Ábada.

## Diagnósticos

| Código | Significado |
|---|---|
| `D0900` | error de sintaxis del `.dur` |
| `D0100` | fallo de preparación del módulo sintetizado |
| `D0101` | Ábada rechazó los números — el `E0xxx` se re-mapea a la línea del `.dur` |
| `D0110` | una interpolación no se pudo evaluar en el oráculo |
| `D0111` | `{x}` no existe (o es función con parámetros) |
| `D0120` | un contrato no evalúa a Boolean |
| `D0210` | **contrato editorial violado → bloqueo de salida** |

## Pruebas

```bash
cargo test -p durero-cli     # 5 de integración: determinismo, D0210, D0101+span, D0111, D0900
```

## Estructura

```
crates/      los 5 crates
docs/        SPEC.md (sintaxis, en definición) · IDEA.md · HALLAZGOS-v0.md
grammar.ebnf gramática formal del .dur
ejemplos/    presupuesto.dur (el ejemplo canónico) · informe-portix.dur (reporte real)
```

## Historia

`git log` — cada commit es un paso compilable de la construcción.
El experimento del puente Typst (2026-12-15) quedó en la historia git y
resumido en `docs/HALLAZGOS-v0.md` §6.
