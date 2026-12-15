# Durero 0.0.1 — documentos verificados

> El documento es un programa que se verifica antes de emitirse.
> Si sus números no cuadran, no hay PDF.

Workspace Rust de 5 crates con dependencias unidireccionales (hoja → raíz),
cero crates.io: la única dependencia es el facade de **Ábada
v1.0.0-rc.1** (por path, in-process).

## Uso

```bash
cargo build --release
./target/release/durero ejemplos/presupuesto.dur
```

```bash
durero informe.dur            # verifica → contratos → HTML + PDF
durero informe.dur --html     # solo HTML
durero informe.dur --no-pdf   # sin PDF
durero informe.dur --out dir  # directorio de salida
```

## El marcado `.dur`

```
# Título                              encabezados (hasta 6 niveles)

Párrafo con {total} y {total:sep=,}   interpolación de valores verificados

~~~aba
unit USD;
type Monto = Decimal<12, 2>[USD] where 0.00 .. 99999999.99;
const subtotal : Monto = 1250.00;
total : Monto = (subtotal * 1.16)'round(2, half_even);   -- azúcar: binding → función
~~~

~~~assert total == 1450.00
~~~
```

### Reglas del dialecto

- **Mixto**: dentro de `~~~aba~~~` vale Ábada literal (`unit`, `type`,
  `const`, `function`, `property`…) más **azúcar de binding**:
  `nombre : Tipo = expr;` se sintetiza a `function nombre() -> Tipo`.
- En prosa, `{nombre}` interpola una `const`, un binding o una **función
  sin parámetros** (el `()` se repone en la síntesis).
- `{nombre:sep=,}` presenta con separador de miles: cambia la escritura,
  nunca el valor.
- `~~~assert expr~~~` es un **contrato editorial**: se evalúa con el valor
  real; si es `false` → **no se emite nada**.

## Arquitectura

```
durero-doc     (hoja)  parser .dur: bloques, párrafos, spans con línea, {interp}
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
cargo test -p durero-cli     # 4 de integración: determinismo, D0210, D0101+span, D0111
```

## Estructura

```
crates/            los 5 crates
ejemplos/          presupuesto.dur + salidas verificadas (html/pdf/png)
docs/              IDEA.md (visión original) · HALLAZGOS-v0.md (frontera con Ábada rc.1)
experimentos/      puente-typst/ (probaron que Durero puede usar tipografía de Typst)
```

## Historia

Ver `git log` (los commits cuentan la construcción en orden).
