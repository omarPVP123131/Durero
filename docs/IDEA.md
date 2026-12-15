# Durero — Documentos verificados

> Nombre de trabajo. Un compilador de documentos donde los números, las unidades y la maquetación se verifican **antes** de generar el PDF.

- **Autor:** Omar Palomares Velasco
- **Fecha:** Diciembre 2026
- **Lenguaje:** Rust, sin dependencias externas en el núcleo
- **Licencia sugerida:** MIT OR Apache-2.0
- **Base:** [Ábada](https://github.com/omarPVP123131/Abada-Lang), lenguaje verificado de aritmética exacta

---

## 1. Qué es

Durero es un motor de composición tipográfica y compilación de documentos que integra un núcleo de cálculo exacto. Un documento deja de ser texto estático que *describe* resultados y pasa a ser un programa que *los calcula, los verifica y los compone*.

La propuesta en una frase:

> Si el documento compila, sus números, sus unidades y su maquetación son correctos.

El nombre de trabajo viene del grabado del rinoceronte de Durero (1515), la imagen de imprenta más famosa de la bestia de un cuerno que da nombre a Ábada.

## 2. El problema

En artículos científicos, tesis, informes de ingeniería, auditorías y libros técnicos se repiten los mismos fallos, y ninguna herramienta actual los resuelve de forma nativa:

1. **Cálculo y narrativa desincronizados.** Al cambiar un parámetro hay que actualizar a mano ecuaciones, tablas, gráficas y conclusiones. Cada edición manual es una oportunidad de error.
2. **Ceguera dimensional y numérica.** Un documento puede afirmar que `10 kg + 5 m = 15 s`, o mostrar redondeos financieros incoherentes, sin que el compilador diga nada.
3. **Herramientas fragmentadas.** Se calcula en una herramienta, se grafica en otra, se exportan imágenes y se incrustan en el documento. Se rompen la coherencia tipográfica y la reproducibilidad.
4. **Compilación impredecible.** Macros complejas, errores crípticos y PDFs que cambian según las fuentes o paquetes instalados en cada máquina.

## 3. La idea central

El documento es un **programa verificado** que produce un PDF. Tres ideas lo sostienen:

- **Documentos vivos.** Los bloques de cálculo se evalúan con aritmética decimal exacta, intervalos y unidades. Las variables alimentan automáticamente el texto, las tablas, las ecuaciones y las gráficas.
- **Contratos editoriales.** El documento puede afirmar cosas sobre sí mismo, como "esta columna suma exactamente el total del resumen" o "ninguna referencia cruzada está rota". Si el contrato falla, no se emite el PDF.
- **Un solo origen, varias salidas.** Un único árbol de diseño intermedio sirve para el PDF vectorial y, a futuro, para HTML accesible.

## 4. Cómo se ve

*Borrador ilustrativo de sintaxis, aún no definitivo.*

```
# Presupuesto del proyecto

~~~aba
type Monto = Decimal<10, 2>[USD] where 0.00 .. 9999999.99;
const subtotal : Monto = 1250.00;
const total    : Monto = (subtotal * 1.16)'round(2, half_even);
~~~

El total con IVA es {total}, sobre un subtotal de {subtotal}.

~~~assert
total == 1450.00
~~~
```

Si cambia `subtotal`, el texto se actualiza solo. Si el monto sale de rango, o el total ya no coincide con lo declarado, el compilador rechaza el documento con un diagnóstico claro en lugar de entregar un PDF con un error.

## 5. Principios de diseño

1. **Cero dependencias externas en el núcleo.** Lexer, parser, evaluador, layout, lector de fuentes y emisor PDF se construyen sobre la biblioteca estándar de Rust. Esto da portabilidad, compilación rápida y auditoría completa.
2. **Determinismo.** El mismo código fuente con los mismos recursos produce el mismo PDF, byte a byte, en cualquier sistema operativo. No hay marcas de tiempo ocultas ni metadatos variables.
3. **La verdad matemática es parte del documento.** Ninguna cifra pierde precisión en silencio. Unidades, intervalos y contratos se verifican de forma estática.
4. **Diagnósticos de calidad industrial.** Cada error lleva un código estable, ubicación exacta, contexto y sugerencia de corrección.
5. **Honestidad ante todo.** Lo que el documento muestra es exactamente lo que se calculó y verificó. No existe un "valor de presentación" distinto del valor demostrado.

## 6. Relación con Ábada

Durero no reescribe el lado verificado: lo **reutiliza**.

| Ábada aporta | Durero aporta |
|---|---|
| Decimal exacto, intervalos, unidades, dimensiones | Marcado del documento y bloques incrustados |
| Diagnósticos `E0xxx` estables | Diagnósticos propios `D0xxx` del documento |
| Renderizado exacto de valores (`print`, `texto`) | Composición tipográfica, layout y paginación |
| Procedencia de datos (`Fuente<T>`) | Mostrar la procedencia en notas y referencias |
| LSP, formateador, gestor de paquetes | Integración de esas herramientas con el marcado |

Dos fronteras importantes:

- **La gramática de Ábada está congelada.** Durero usa Ábada como lenguaje incrustado y no le pide cambios. El marcado del documento es un lenguaje aparte, con sus propias reglas.
- **Ábada trata el texto como bytes UTF-8 y nunca segmenta grafemas.** El motor tipográfico sí necesita reglas Unicode (saltos de línea, y más adelante shaping), y las implementa por su cuenta, sin tocar el núcleo de Ábada.

## 7. Qué lo diferencia

| | LaTeX | Typst | Quarto / Jupyter | **Durero** |
|---|---|---|---|---|
| Calidad tipográfica de imprenta | ✅ | ✅ | ➖ | ✅ (objetivo) |
| Compilación rápida | ❌ | ✅ | ❌ | ✅ (objetivo) |
| Cálculo integrado | ❌ | ➖ (scripting) | ✅ (herramientas externas) | ✅ **exacto y verificado** |
| Unidades y dimensiones comprobadas | ➖ (paquetes) | ❌ | ➖ (librerías) | ✅ **nativo** |
| Contratos editoriales que bloquean la salida | ❌ | ❌ | ❌ | ✅ |
| PDF idéntico en cualquier máquina | ➖ | ✅ | ❌ | ✅ (objetivo) |

La diferencia no es "otro motor de composición". Es que el documento **no puede mentir** sobre sus propios números.

## 8. Para quién es

- Informes de ingeniería y de laboratorio donde un valor desactualizado cuesta caro.
- Tesis y artículos científicos con muchas ecuaciones, tablas y gráficas derivadas.
- Reportes financieros y auditorías donde las sumas deben cuadrar exactamente.
- Material académico técnico, como formularios, apuntes y libros de texto, con resultados reproducibles.

## 9. Fuera de alcance

Para mantener el proyecto enfocado, Durero **no** pretende:

- Ser un procesador de texto visual o un editor WYSIWYG.
- Reemplazar LaTeX en toda su amplitud de paquetes y compatibilidad histórica.
- Calcular con aritmética de punto flotante dentro del universo verificado. Lo aproximado queda confinado y marcado, como ya hace Ábada.
- Depender de servicios externos o de procesos de terceros para graficar o calcular.

## 10. Filosofía

Durero parte de la misma convicción que el resto del trabajo de su autor: el conocimiento debe ser libre y accesible. Por eso el proyecto es de código abierto, auditable de principio a fin y sin dependencias opacas. Un documento verificado es más fácil de confiar, de reproducir y de compartir.
