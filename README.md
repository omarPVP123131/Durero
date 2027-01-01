# Durero 0.1.0 — documentos verificados

> El documento es un programa que se verifica antes de emitirse.
> Si sus números no cuadran, no hay PDF.

**Convención del proyecto:** documentación en español, código en inglés.

Workspace Rust de 6 crates con dependencias unidireccionales (hoja → raíz) y
cero dependencias crates.io. `durero-verify` usa el ejecutable oficial de
**Ábada v1.0.0-rc.1** por un adaptador de proceso: la versión, el target y el
SHA-256 quedan fijados en `tools/abada-assets.lock.json`. Para compilar y usar
Durero desde fuentes, instala ese asset con [`tools/install-abada.py`](tools/install-abada.py);
consulta [`docs/QUICKSTART.md`](docs/QUICKSTART.md).

## Mapa del proyecto

- `docs/SPEC.md` — especificación v1.1 del lenguaje `.dur` (gramática v1.0 congelada)
- `docs/QUICKSTART.md` — guía probada desde el clon hasta PDF + HTML
- `docs/SITE.md` — generar y comprobar el sitio documental estático con Durero
- `docs/TEMPLATES.md` — manual de usuario para todas las plantillas editoriales
- `CONTRIBUTING.md` — entorno local, compuertas, commits y pull requests
- `docs/VERSIONING.md` — política SemVer del binario y la especificación
- `docs/RELEASE_NOTES_TEMPLATE.md` — plantilla de notas para releases
- `docs/DECISIONS.md` — registro fechado de decisiones de arquitectura/gobernanza
- `docs/ROADMAP.md` — **roadmap maestro: 340 fases en 17 áreas**
- `docs/RFC/` — proceso de cambio y las RFC abiertas/implementadas
- `conformance/` — arnés de conformidad (25 casos: 11 válidos + 14 errores esperados; + 6 ejemplos = 31 conformes)
- `examples/` — seis documentos que se compilan de verdad
- `CHANGELOG.md` — historia de versiones

## Uso

```bash
cargo build --release
./target/release/durero examples/budget.dur
./target/release/durero examples/portix-magazine.dur
```

```bash
durero informe.dur            # verifica → contratos → HTML + PDF
durero informe.dur --html     # solo HTML
durero informe.dur --no-pdf   # sin PDF
durero informe.dur --informe-verificacion # añade informe como apéndice al PDF
durero informe.dur --out dir  # directorio de salida
durero informe.dur --check --stats --timings --format json  # reportes versionados
```

El contrato CLI de la beta, códigos de salida y esquema JSON se documentan en
[`docs/CLI-CONTRACT-0.1.md`](docs/CLI-CONTRACT-0.1.md).

## El marcado `.dur` (sintaxis v1.0, congelada)

Ver [`docs/SPEC.md`](docs/SPEC.md) (v1.1; base v1.0 congelada) y [`grammar.ebnf`](grammar.ebnf).
Keywords en inglés (son sintaxis); prosa en español.

```
title Presupuesto
template magazine

calc
import std.stat.*;
type Conteo = Decimal<9, 0> where 1 .. 999999999;
const a : Conteo = 10;
end
assert suma_diez: a = 10

section Resultado

El total es {a}[^Contrato verificado por Ábada.].

figure
caption La cifra, en barras
source figs/grafica.png
width 0.8
end
label fig:grafica
```

Dos capas de contenido y una de forma:

- **prosa** — `section` / `subsection` / `subsubsection`, párrafos, listas `- ` y `1. `,
  `table … end`, `figure … end`, marcas `**negrita**` `*cursiva*` `` `código` ``
  `[texto](url)`, `{valor}`, `{valor:,}`, `{ref:etiqueta}`, `$…$` y notas al pie `[^texto]`;
- **bloques** — `calc … end` (**Ábada literal**, con `import` de la stdlib o de módulos
  hermanos) y `assert [nombre:] condición` (contrato: si es falso, no hay documento;
  `assert tipo: x : Decimal<p, s>` verifica el shape decimal);
- **forma** — `template article | magazine | apa | ieee | book` (§12 del SPEC).

## Plantillas editoriales

| plantilla | qué hace |
|---|---|
| `article` | una columna, Helvetica 11, índice (defecto) |
| `magazine` | **portada**, dos columnas justificadas, Times 10,5, capitulares rojas, cornisas, filete en secciones |
| `apa` | Times 12, doble espacio, sin numerar secciones, sangría 0,5″, referencias con sangría francesa |
| `ieee` | Times 10, dos columnas, secciones en versalitas azules, figuras «Fig. N.» |
| `book` | Times 11,2, una columna, márgenes 92 pt, portadilla e índice en página propia, capitulares |

## Arquitectura

```
durero-doc     (hoja)  parser .dur: bloques, párrafos, {interp}, spans por línea
   ↑
durero-synth           síntesis del módulo Ábada + mapa de spans (.aba → .dur)
   ↑
durero-verify          puerto de verificación + adaptador de proceso Ábada;
   ↑                   valores exactos, contratos y re-mapeo de E0xxx al .dur
durero-pdf             emisor PDF propio: A4, A4+plantillas, Helvetica/Times/Symbol,
   ↑                   WinAnsi, multipágina, columnas, notas al pie, figuras JPEG,
                       determinista byte a byte (sin fechas ni metadatos)
durero-cli             el binario `durero` + HTML + diagnósticos D0xxx
```

Contrato de capas: las flechas nunca se cruzan al revés; `durero-pdf`
depende solo de `durero-doc`; `durero-verify` es el único que conoce Ábada.

## Diagnósticos

La referencia completa de errores y avisos (`D0xxx`, `E0xxx`, `W0xxx`) está en [`docs/DIAGNOSTICS.md`](docs/DIAGNOSTICS.md); CI la coteja con los códigos fuente.

| Código | Significado |
|---|---|
| `D0900` | error de sintaxis del `.dur` (plantilla, clave de `figure`, `end` suelto…) |
| `D0100` | fallo de preparación del módulo sintetizado |
| `D0101` | Ábada rechazó los números — el `E0xxx` se re-mapea a la línea del `.dur` |
| `D0110` | una interpolación no se pudo evaluar en el oráculo |
| `D0111` | `{x}` no existe (o es función con parámetros) |
| `D0120` | un contrato no evalúa a Boolean |
| `D0210` | **contrato editorial violado → bloqueo de salida** (cita el nombre del contrato si lo tiene) |

## Pruebas

```bash
cargo test -p durero-cli     # unitarias + integración
./conformance/conformance.sh # 31/31: 11 válidos, 14 errores esperados y 6 ejemplos
```

El arnés [`conformance/`](conformance/) comprueba que **cada ejemplo del SPEC compila** y que cada
caso de error da exactamente su diagnóstico (`% espera: D0900` en la primera línea).

## Estructura

```
crates/      los 6 crates
docs/        SPEC.md (v1.0, congelada) · IDEA.md · HALLAZGOS-v0.md
grammar.ebnf gramática formal del .dur (v1.0)
examples/    budget.dur · portix-report.dur · portix-security-audit.dur
             portix-magazine.dur (revista) · figs/ (imágenes)
conformance/       cases/valid/*.dur · cases/error/*.dur · conformance.sh
CHANGELOG.md historia de versiones
```

## Historia

`git log` — cada commit es un paso compilable de la construcción.
El experimento del puente Typst (2026-12-15) quedó en la historia git y
resumido en `docs/HALLAZGOS-v0.md` §6.
