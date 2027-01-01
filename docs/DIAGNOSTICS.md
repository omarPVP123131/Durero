# Referencia de diagnósticos

La referencia completa se exporta con `durero diagnostics --format json` como
[`diagnostics.json`](diagnostics.json), catálogo estable de esquema v1 para
integraciones. El JSON se genera desde esta tabla y el código fijado de Ábada;
`tools/check-diagnostics-doc.sh` comprueba que no se desincronicen.

Los códigos son identificadores estables para logs, arnés y editores. `D` y `W`
son emitidos por Durero; `E` proviene del verificador Ábada fijado en
`v1.0.0-rc.1` (ejecutable externo con SHA-256 registrado). El CLI puede presentar un `D0101` envolviendo el `E0xxx` que
explica el rechazo: conserva ambos códigos al reportarlo.

El span apunta al `.dur` cuando el diagnóstico proviene del módulo sintetizado;
los errores dentro de un módulo importado apuntan al `.aba` original y conservan
línea y columna. Cuando existen archivo y span, el CLI muestra la línea fuente y
un caret bajo la columna. Nunca se expone la ruta del workdir temporal. Un
diagnóstico no siempre implica que Durero haya escrito un artefacto: ante error,
no se emite un PDF válido ficticio.

## Códigos de salida del CLI

Para la compatibilidad de `0.1.x`, los códigos numéricos son estables:

| Código | Significado |
|---:|---|
| `0` | Operación correcta. |
| `1` | Documento inválido/no verificado, `pdfinfo` recibe un archivo sin cabecera `%PDF-` o `fmt --check` detecta cambios. |
| `2` | Uso u opciones inválidas, argumento requerido ausente o combinación no soportada. |
| `3` | Error de lectura, escritura o creación del sistema de archivos. |

El texto de ayuda/diagnóstico no forma parte del contrato. Los códigos `D`/`W`
identifican diagnósticos y no sustituyen el código de proceso; los `E` se
asocian a la versión fijada de Ábada.

## Durero — errores `D0xxx`

| Código | Cuándo aparece | Qué revisar |
|---|---|---|
| `D0100` | No se pudo preparar el módulo o iniciar/usar `abada_checker` (I/O, protocolo, timeout o salida inválida). | Verifica permisos, espacio y `DURERO_ABADA_BIN`; reinstala el asset fijado si falta o se corrompió. |
| `D0101` | Ábada rechazó el módulo sintetizado o un módulo importado. | Lee el `E0xxx` interior; el span señala el `.dur` sintetizado o el `.aba` original del import, según corresponda. |
| `D0110` | Una función usada como interpolación no pudo evaluarse. | Revisa dominio, rango y operaciones de la función indicada. |
| `D0111` | La interpolación nombra un valor inexistente o una función con parámetros. | Declara el valor en `calc` o interpola una función sin argumentos. |
| `D0120` | Un `assert` no produjo un Boolean, falló al evaluarse o usó mal `len()`/`contiene()` (aridad incorrecta o argumento no literal). | Haz que la condición sea booleana; `len("texto")` y `contiene("texto", "parte")` requieren sus argumentos literales. |
| `D0121` | Un `assert tipo` tiene una forma Decimal inválida, un destino inexistente o una función con parámetros. | Usa un identificador de constante o función sin parámetros y `Decimal<precisión, escala>`. |
| `D0122` | Un total automático de tabla no puede calcularse por celdas no numéricas o desbordamiento decimal. | Usa celdas numéricas o interpolaciones de constantes numéricas dentro de las filas/columnas marcadas como total. |
| `D0210` | Un contrato editorial `assert` evaluó a falso. | Corrige los datos o la condición; Durero bloquea la emisión por diseño. |
| `D0211` | La forma de tipo del destino no coincide con `assert tipo`. | Ajusta el tipo exigido o el tipo declarado; Durero bloquea la emisión por diseño. |
| `D0212` | La suma indicada automáticamente en una fila o columna de tabla no coincide con su celda `Total`. | Corrige los valores de la fila/columna o su total; Durero bloquea la emisión por diseño. |
| `D0900` | Error de sintaxis, bloque, plantilla o referencia estructural del `.dur`. | Usa el contexto y la línea señalados; consulta `SPEC.md` y `grammar.ebnf`. |
| `D0901` | `[@clave]` no tiene entrada `clave: …` en un bloque `references`. | Añade la entrada bibliográfica correspondiente. |
| `D0902` | Un carácter o secuencia requiere shaping/posicionamiento Unicode aún no soportado (RTL, escritura compleja, marcas combinantes, selectores o secuencias emoji). | El PDF no se emite; usa una secuencia base compatible o espera el soporte de shaping previsto para Sprint 18. |
| `D0903` | No hay un recurso PDF Unicode con cmap→GID utilizable para el carácter; incluye el perfil base WinAnsi sin TTF explícita. | Añade una fuente con cobertura real para `U+XXXX` a la fuente o fallback del rol. |

## Durero — avisos `W0xxx`

| Código | Cuándo aparece | Efecto |
|---|---|---|
| `W0100` | Una palabra parece una palabra clave mal escrita. | Sugerencia no bloqueante; confirma si querías usar esa keyword. |
| `W0101` | Una figura referencia un archivo que no existe. | Se emite el rótulo sin imagen; corrige `source` o añade el archivo. |
| `W0200` | `durero fmt --check` detecta cambios de formato pendientes. | Sale con estado no-cero para que CI o pre-commit pueda detener el commit. |

## Ábada — errores `E0xxx`

El título de cada fila coincide con el catálogo del proveedor fijado; el detalle
del mensaje puede incluir datos concretos (tipo, span, límites o contraejemplo).

| Código | Título canónico | Resumen |
|---|---|---|
| `E0100` | error de linking del proyecto | Imports, ciclo, nombre de módulo o profundidad de dependencias. |
| `E0101` | tipo Decimal imposible | Parámetros de precisión/escala fuera del rango permitido. |
| `E0102` | presupuesto de dígitos excedido | Una subexpresión excede el presupuesto de precisión. |
| `E0201` | literal no ajustable al destino | El literal necesita redondeo explícito o un destino más amplio. |
| `E0203` | estrechamiento de escala implícito | Falta una operación explícita de redondeo. |
| `E0204` | orden de estrechamiento incorrecto | `checked` aparece antes del redondeo requerido. |
| `E0205` | aserción de tipo no verificada | La anotación de tipo no coincide con la inferencia. |
| `E0206` | propiedad desconocida en ensures | `ensures` nombra una `property` que no existe. |
| `E0207` | aridad incorrecta en la instanciación ensures | La llamada pasa un número de argumentos distinto al declarado. |
| `E0208` | el cuerpo de la propiedad no es una comparación | La propiedad no tiene la forma lineal que el verificador puede demostrar. |
| `E0209` | call site viola la propiedad ensures | Los argumentos reales contradicen la propiedad del callee. |
| `E0210` | propiedad duplicada | Dos propiedades comparten el mismo nombre. |
| `E0211` | `resultado` sobre un retorno no descargable | La postcondición usa `resultado` en un retorno no escalar Exact. |
| `E0301` | unidades incompatibles | La operación combina unidades incompatibles. |
| `E0401` | dimensiones no unificables | Las dimensiones de matrices/tensores no pueden reconciliarse. |
| `E0402` | dimensión fuera del alcance lineal v0.1 | Falta una cota lineal requerida para la dimensión. |
| `E0403` | índice fuera de rango (base 1) | Índice literal fuera de `1..R` o `1..C`. |
| `E0501` | intervalo fuera del rango del destino | El intervalo demostrado no cabe en el tipo destino. |
| `E0601` | divisor posiblemente nulo | El intervalo del divisor contiene cero sin manejo explícito. |
| `E0602` | raíz de posiblemente negativo | El argumento de raíz podría ser negativo. |
| `E0701` | mezcla implícita de universos | Se mezclan valores Exact y Approx sin conversión explícita. |
| `E0702` | no representable en el destino | Error de runtime al convertir un valor Approx a Exact. |
| `E0710` | obligación assume incumplida | Error de runtime: la obligación de terminación/`assume` no se cumplió. |
| `E0801` | presupuesto de memoria estática excedido | Los tipos globales superan el límite estático. |
| `E0802` | datos externos incompatibles | El archivo de datos no coincide con dimensiones, escala o rangos. |
| `E0803` | intervalo imposible (lo > hi) | El extremo inferior supera al superior. |
| `E0804` | el denominador del intervalo contiene al cero | La división de intervalos no tiene denominador acotado lejos de cero. |
| `E0805` | división de intervalos sin escala explícita | Falta declarar la escala del cociente. |
| `E0806` | el modelo no es derivable | El cuerpo no cumple la forma de modelo derivable admitida. |
| `E0807` | la derivada apunta fuera del modelo | Parámetro o aridad de la derivada no coincide con el modelo. |
| `E0808` | operación no derivable simbólicamente | La expresión contiene una operación fuera del subconjunto derivable. |
| `E0900` | error de sintaxis | El parser de Ábada rechazó la sintaxis del módulo generado. |
| `E0902` | operandos booleanos requeridos | `and`, `or` o `not` recibió un operando que no es Boolean. |
| `E0903` | código de carácter fuera de rango | `char(n)` no está demostrado dentro del rango de byte `0..255`. |
| `E9990` | no implementado en el prototipo | La operación existe en la especificación de Ábada pero no en esa versión. |

## Fuentes y sincronización

- Códigos Durero: `crates/durero-verify/src/lib.rs`, `crates/durero-cli/src/main.rs` y el parser en `crates/durero-doc/src/lib.rs`.
- Códigos/títulos Ábada: [`DiagCode` en Abada-Lang v1.0.0-rc.1](https://github.com/omarPVP123131/Abada-Lang/blob/v1.0.0-rc.1/checker/crates/abada-domain/src/diag.rs); los códigos fijados para DOC-10 viven en `tools/abada-diagnostics.lock.json`.
- `bash tools/check-diagnostics-doc.sh` compara la referencia con los códigos locales y el catálogo de metadata fijado; no necesita clonar fuentes upstream.
