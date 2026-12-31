# Durero × Ábada — hallazgos de la primera pasada (2026-12-15)

> **Registro histórico previo a ADR-0004.** Las secciones que describen un
> checker Rust in-process, dependencia por ruta y clon/compilación del checkout
> de Ábada ya no representan la integración vigente. Consulta
> [ADR-0004](adr/0004-abada-release-adapter.md) y
> [Arquitectura](ARCHITECTURE.md) para el adaptador externo actual.

Verificado contra `Abada-Lang` @ `main` (v1.0.0-rc.1, tag `4a9d8e17`):
clonado, compilado (`cargo build --release`, 0 warnings), binario
`abada_checker` ejecutado sobre ~15 módulos de prueba, y **el facade de
Ábada usado como librería Rust in-process** (hoy en `crates/durero-verify`).

## 1. Lo que funciona hoy, tal cual

| Idea de IDEA.md | Verificado | Nota |
|---|---|---|
| Ábada como librería | ✅ | `durero-verify` depende de `abada_checker` por path; `link::discover` → `check_project` → `lower_module` → `ir::link::link` → `interp::Interp::run_entry`. Sin subprocesos, sin crates.io. |
| Párrafo con valores calculados | ✅ | `texto("El total con IVA es ", total(), " sobre un subtotal de ", subtotal, ".")` → `El total con IVA es 1450.00 sobre un subtotal de 1250.00.` compuesto **dentro** de Ábada. |
| Contrato que bloquea la salida | ✅ (como función Boolean) | `export function contrato_1() -> Boolean is begin return total() = 1450.00[USD]; end contrato_1;` → el intérprete devuelve `true`/`false`. Con `subtotal = 1250.01` el contrato devuelve `false` y el párrafo cambia a `1450.01`. |
| Valor exacto para maquetar | ✅ | `Val::Dec { m: 145000, s: 2 }` — Durero recibe mantisa+escala y decide la presentación (miles, coma, etc.) sin perder un dígito. |
| `const` con expresión | ❌ habría que cambiar la gramática (congelada) | `const` solo acepta un literal numérico con signo (`parser.rs::const_decl` → `signed_num`). `const total : Monto = (subtotal * 1.16)'round(...)` es E0900. |
| `~~~assert total == 1450.00~~~` como `property` | ⚠️ no es lo que parece | `property`/`ensures` de Ábada es **estático y universal**: exige que TODO valor en el intervalo del argumento cumpla la propiedad. Con el rango amplio de `Monto`, `ensures total_ok(resultado)` produce E0209 "call site viola la propiedad" aunque el valor concreto sea 1450.00. No sirve como "assert del valor real"; sí sirve como contrato fuerte cuando el rango lo permite. |
| El ejemplo de IDEA.md §4 compila | ❌ | Además de la sintaxis: con `Monto = Decimal<10,2>[USD] where 0 .. 9999999.99`, `subtotal * (1.00 + IVA)` infiere intervalo `[0.00 .. 11599999.99]` → no cabe en `Monto` → **E0501** (salvo `checked(...)` → `Result`, que `texto()` imprime como `Ok(1450.00)`). |

## 2. Reglas de la gramática congelada que afectan el diseño de Durero

1. **`const` = literal.** Los bindings calculados del documento deben ser
   `function` sin parámetros (`function total() -> Total is begin … end total;`),
   o Durero los sintetiza así a partir de azúcar propia.
2. **`ensures` necesita `;`**: `ensures P(args);` — el tutorial lo omite en
   un ejemplo, el parser lo exige.
3. **`property` es universal y estática** (ver §1). Un assert editorial
   "el valor calculado ES 1450.00" se expresa como función `Boolean`
   evaluada en tiempo de documento.
4. **Los tipos no cruzan módulos** (E9990 "tipo desconocido"): el módulo
   sintetizado por Durero debe ser autocontenido (repetir alias de tipos
   en el módulo principal aunque existen en un hermano importado).
5. **Las cotas `where` propagan por intervalos**: hay que elegir rangos
   con cuidado o usar `checked`/`saturate`. Es una feature para un
   documento verificable (el presupuesto de dígitos ES parte del contrato),
   pero el autor lo va a notar.
6. **`texto()` con `Result` imprime `Ok(...)`** — si los párrafos se
   componen dentro de Ábada, los valores deben ser `Decimal` plano; si
   Durero compone el texto en Rust desde `Val`, puede desenvolver `ResOk`.
7. **Nombres de módulo = nombre de archivo** y las funciones pueden
   referenciarse hacia adelante (probado).

## 3. Recomendación de arquitectura v0 (sin tocar Ábada)

```
budget.dur
   │  parser de marcado (Durero, propio)
   ▼
árbol de documento (párrafos, bloques cálc, asserts, tablas…)
   │  sintetizador: 1 módulo .aba autocontenido
   ▼
Ábada (librería, in-process): parse → check_project → lower → interp
   │  ─ si Ábada rechaza → diagnóstico D01xx con coords del .dur (no hay PDF)
   │  ─ si acepta: run_entry("parrafo_N") → texto exacto de cada párrafo
   │               run_entry("contrato_N") → true/false (false bloquea)
   │               run_entry("valor_X") → Val::Dec(m, s) para maquetar
   ▼
layout → PDF (Durero, propio, cero deps)
```

- El **assert editorial** es evaluación (no `property`): si `contrato_N`
  devuelve `false` → diagnóstico `D03xx` "contrato editorial violado" y
  no se emite PDF. Opcionalmente, el mismo contrato puede emitirse como
  `property` cuando el rango permita descarga estática (dos niveles:
  estático + evaluado).
- **Azúcar de documento** (`{total}` en texto, `~~~assert```, bindings
  `total = ...` sin `function`) es traducción de Durero a Ábada: la
  gramática congelada no se toca. El bloque `~~~aba~~~` puro es Ábada
  literal (declaraciones `type`, `unit`, `function`).
- Los **valores para el layout** salen de `Val::Dec` (mantisa i128 +
  escala): la presentación (separador de miles, coma decimal, `$`) es
  decisión de render, nunca un valor distinto.

## 4. Prueba de concepto ejecutable

La prueba de concepto original (2026-12-15) leía la fuente sintetizada, la
verificaba con Ábada in-process e imprimía:

```
[ok] el módulo sintetizado compila con Ábada rc.1
PÁRRAFO: El total con IVA es 1450.00 sobre un subtotal de 1250.00.
CONTRATO editorial: CUMPLE
VALOR total: mantisa=145000 escala=2 → 1450.00
```

Hoy eso vive en `crates/durero-verify` + `crates/durero-cli` (`durero 0.0.1`
ya emite HTML y PDF); la carpeta del experimento se retiró del árbol y
queda en la historia git.

## 5. Preguntas abiertas (para decidir antes de escribir el parser)

1. Dialecto de los bloques de cálculo: ¿`~~~aba~~~` = Ábada literal
   (bindings calculados como `function`), azúcar Durero que compila a
   función, o mixto?
2. Semántica de `~~~assert~~~`: evaluado (bloquea PDF), `property`
   estático de Ábada, o ambos.
3. Qué se concreta ahora: prototipo `durero 0.0.1` (.dur → verificación →
   texto + veredicto, sin PDF), SPEC-DURERO v0.1, o los dos.
4. Alcance del primer PDF: texto/verificación primero, PDF mínimo de una
   página, o tipografía ambiciosa (Knuth–Plass) desde el inicio.

## 6. El puente Typst (experimento retirado del árbol; queda en git)

`experimentos/puente-typst` probó, con Typst 0.15.1, que **Durero no
necesita ser "otro LaTeX"**: `informe.aba` se verificaba con el checker
(si Ábada rechazaba, no había PDF: p. ej. `Volumen` admitiendo 0 →
`E0601` divisor posiblemente nulo), `puente.py` inyectaba los literales
verificados en `plantilla.typ` y `typst compile` emitía el PDF.
Typst nunca calcula; solo compone lo que Ábada ya demostró.
La conclusión estratégica: "reemplazar a LaTeX/Typst" puede ser
"usar su tipografía con mis números verificados".
