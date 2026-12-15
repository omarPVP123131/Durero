# Historia de commits — durero 0.0.1

Repositorio git real en `durero/` (rama `main`). Cada commit es un paso verificable de la construcción: hoja → raíz del workspace.

```
commit 4a73880
Author: Omar Palomares Velasco <omar@durero.local>
Date:   2026-12-15 22:58

    chore: fundación del workspace durero (5 crates, MIT OR Apache-2.0)

Workspace vacío con el contrato de capas escrito y la documentación
fundacional: docs/IDEA.md (la vision original) y docs/HALLAZGOS-v0.md
(la frontera verificada contra Ábada v1.0.0-rc.1).


 .gitignore           |   2 +
 Cargo.toml           |  24 +++++++++++
 LICENSE-APACHE       |   3 ++
 LICENSE-MIT          |  21 +++++++++
 README.md            | 100 +++++++++++++++++++++++++++++++++++++++++++
 docs/HALLAZGOS-v0.md |  96 +++++++++++++++++++++++++++++++++++++++++
 docs/IDEA.md         | 118 +++++++++++++++++++++++++++++++++++++++++++++++++++
 7 files changed, 364 insertions(+)
commit b0cac0f
Author: Omar Palomares Velasco <omar@durero.local>
Date:   2026-12-15 22:58

    feat(doc): parser del marcado .dur con spans por línea

- Bloques: encabezados (#..######), párrafos, fences ~~~aba~~~ y ~~~assert~~~.
- Párrafos con interpolación {expr} y formato {expr:sep=,} (presentación
  sin cambiar el valor); escapes {{ }}.
- Cada línea de un bloque ~~~aba~~~ conserva su línea del .dur (CalcLine)
  y cada interpolación hereda la línea del renglón donde aparece: es la
  base del re-mapeo de diagnósticos.
- present(): separador de miles sobre el literal exacto (1450.00 → 1,450.00).


 crates/durero-doc/Cargo.toml |   9 +
 crates/durero-doc/src/lib.rs | 399 +++++++++++++++++++++++++++++++++++++++++++
 2 files changed, 408 insertions(+)
commit 419a4d0
Author: Omar Palomares Velasco <omar@durero.local>
Date:   2026-12-15 22:58

    feat(synth): síntesis del módulo Ábada + mapa de spans

- Dialecto mixto: declaraciones Ábada literales + azúcar de binding
  'nombre : Tipo = expr;' → function sin parámetros.
- ~~~assert~~~ → _c_N() -> Boolean; en prosa las funciones sin parámetros
  se invocan sin () y la síntesis repone la llamada.
- line_map: por cada línea del .aba sintetizado, la línea del .dur que le
  dio origen (0 = infraestructura).


 crates/durero-synth/Cargo.toml |  10 ++
 crates/durero-synth/src/lib.rs | 257 +++++++++++++++++++++++++++++++++++++++++
 2 files changed, 267 insertions(+)
commit c7894b2
Author: Omar Palomares Velasco <omar@durero.local>
Date:   2026-12-15 22:58

    feat(verify): Ábada in-process, oráculo exacto y contratos editoriales

- Pipeline: check_project → project_env → lower_module → ir::link::link.
- Interpolaciones: const del IR (fmt_dec) o función sin parámetros evaluada
  en el oráculo; Result se presenta desenvolverado.
- Contratos: _c_N() → Boolean; si alguno es falso → ContractViolated.
- Re-mapeo: cada diagnóstico E0xxx se re-ancla a la línea del .dur con
  line_map (D0101 con la línea real del autor).


 crates/durero-verify/Cargo.toml |  12 +++
 crates/durero-verify/src/lib.rs | 210 ++++++++++++++++++++++++++++++++++++++++
 2 files changed, 222 insertions(+)
commit cf04a91
Author: Omar Palomares Velasco <omar@durero.local>
Date:   2026-12-15 22:58

    feat(pdf): emisor PDF propio, determinista y sin dependencias

- A4, Helvetica/Helvetica-Bold (14 fuentes base), WinAnsi para tildes.
- Envoltura de líneas por anchos AFM, justificación por párrafo,
  paginación con número de página.
- Determinista byte a byte: sin CreationDate ni metadatos variables;
  mismo .dur → mismo PDF.


 crates/durero-pdf/Cargo.toml |  10 ++
 crates/durero-pdf/src/lib.rs | 333 +++++++++++++++++++++++++++++++++++++++++++
 2 files changed, 343 insertions(+)
commit 9aa1011
Author: Omar Palomares Velasco <omar@durero.local>
Date:   2026-12-15 22:58

    feat(cli): el binario durero 0.0.1 con la compuerta de salida

- durero informe.dur [--html|--no-pdf|--out dir]: parse → synth → verify
  → HTML + PDF con los valores DEMOSTRADOS.
- Diagnósticos D0xxx: D0900 sintaxis, D0101 rechazo de Ábada re-mapeado,
  D0110/D0111 evaluación, D0120 contrato no-Boolean, D0210 contrato
  editorial violado (bloquea la salida).
- 4 tests de integración: determinismo del PDF, D0210 bloquea, E0301 de
  unidades con span a la línea del .dur (línea 10), D0111.


 crates/durero-cli/Cargo.toml           |  17 +++
 crates/durero-cli/src/main.rs          | 245 +++++++++++++++++++++++++++++++++
 crates/durero-cli/tests/integracion.rs |  93 +++++++++++++
 3 files changed, 355 insertions(+)
commit aac7e3d
Author: Omar Palomares Velasco <omar@durero.local>
Date:   2026-12-15 22:58

    docs(ejemplos): el presupuesto de IDEA.md §4, verificado y emitido

- ejemplos/presupuesto.dur: el ejemplo canónico (IVA 16%, binding con
  azúcar, dos contratos editoriales) + salidas html/pdf generadas.
- experimentos/puente-typst/: prueba de que Durero puede usar la
  tipografía de Typst con los números verificados (informe.aba → puente.py
  → plantilla.typ → PDF), conservada como registro del camino evaluado.


 Cargo.lock                              | 99 +++++++++++++++++++++++++++++++++
 ejemplos/presupuesto.dur                | 36 ++++++++++++
 ejemplos/presupuesto.html               | 41 ++++++++++++++
 ejemplos/presupuesto.pdf                | 51 +++++++++++++++++
 experimentos/puente-typst/README.md     | 52 +++++++++++++++++
 experimentos/puente-typst/informe.aba   | 36 ++++++++++++
 experimentos/puente-typst/plantilla.typ | 60 ++++++++++++++++++++
 experimentos/puente-typst/puente.py     | 69 +++++++++++++++++++++++
 8 files changed, 444 insertions(+)
commit 6914278
Author: Omar Palomares Velasco <omar@durero.local>
Date:   2026-12-15 23:04

    docs: historia legible de los commits (git log --stat renderizado)

Copia estática de la historia para leerla sin clonar el repo; la fuente
de verdad sigue siendo `git log` dentro de durero/.


 docs/HISTORIA-COMMITS.md | 134 +++++++++++++++++++++++++++++++++++++++++++++++
 1 file changed, 134 insertions(+)
commit ce3b40d
Author: Omar Palomares Velasco <omar@durero.local>
Date:   2026-12-15 23:08

    fix(cli): --out crea el directorio de salida si no existe

Detectado en la verificación final: `durero x.dur --out /tmp/nuevo` fallaba
al escribir el HTML con «No such file or directory». Ahora create_dir_all
antes de emitir; el PDF sigue siendo byte a byte idéntico (sha256 8519d8c2…).


 crates/durero-cli/src/main.rs | 4 ++++
 1 file changed, 4 insertions(+)
```
