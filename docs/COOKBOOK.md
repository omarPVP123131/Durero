# Recetario de Durero

Treinta tareas frecuentes, de la primera prueba al documento listo para revisar.
Los ejemplos usan `durero` desde el `PATH`; si compilas desde fuentes, sigue
primero el [inicio rápido](QUICKSTART.md). Para la sintaxis normativa consulta
la [especificación `.dur`](SPEC.md) y para perfiles el [manual de plantillas](TEMPLATES.md).
Los comandos asumen que estás en la carpeta del proyecto y que `durero --version`
funciona.

## Empezar

### Receta 01 — Crear un proyecto

**Objetivo:** generar una carpeta inicial sin escribir archivos a mano.

```sh
durero init mi-informe
```

**Comprueba:** aparece `mi-informe/main.dur`; si el archivo ya existe, `init` no lo sobrescribe.

### Receta 02 — Validar antes de componer

**Objetivo:** detectar errores sin producir archivos de salida.

```sh
durero check mi-informe/main.dur
```

**Comprueba:** el comando termina sin diagnóstico de error; `check` no emite PDF ni HTML.

### Receta 03 — Producir PDF y HTML

**Objetivo:** generar los formatos habituales en un directorio explícito.

```sh
durero mi-informe/main.dur --out salida
```

**Comprueba:** se crean `salida/main.pdf` y `salida/main.html`.

### Receta 04 — Emitir solo HTML

**Objetivo:** obtener una versión ligera para revisar en navegador.

```sh
durero mi-informe/main.dur --html --out salida-html
```

**Comprueba:** `salida-html/main.html` contiene el documento; consulta `durero --help` para las opciones de emisión de tu versión.

### Receta 05 — Elegir una plantilla

**Objetivo:** cambiar el perfil editorial desde el documento.

```dur
title Informe trimestral
template magazine

section Resumen

Este documento usa el perfil de revista.
```

**Comprueba:** `durero check informe.dur` acepta el perfil y la sección. El catálogo está en [`TEMPLATES.md`](TEMPLATES.md).

## Dar forma al documento

### Receta 06 — Añadir metadatos

**Objetivo:** identificar el documento y a su autor.

```dur
title Informe de operaciones
author Ana Pérez
date 2026-12-17

El encabezado recoge el título, la autoría y la fecha.
```

**Comprueba:** `durero check metadatos.dur` termina correctamente.

### Receta 07 — Organizar con secciones

**Objetivo:** construir una jerarquía numerada.

```dur
section Alcance
subsection Incluido
subsubsection Excepciones

El contenido sigue el nivel del encabezado anterior.
```

**Comprueba:** `durero check secciones.dur` acepta los tres niveles.

### Receta 08 — Separar párrafos

**Objetivo:** iniciar un párrafo nuevo con una línea en blanco.

```dur
Primer párrafo: presenta el hallazgo.

Segundo párrafo: explica su consecuencia.
```

**Comprueba:** `durero check parrafos.dur` acepta la separación; en la salida se ven dos párrafos.

### Receta 09 — Aplicar énfasis en línea

**Objetivo:** destacar términos sin cambiar el contenido.

```dur
La palabra **crítica** va en negrita y *revisión* en cursiva.
```

**Comprueba:** `durero check enfasis.dur` acepta ambas marcas; revisa el aspecto final en PDF o HTML.

### Receta 10 — Mostrar código literal

**Objetivo:** marcar un nombre de opción o identificador dentro de la prosa.

```dur
Activa `--strict` en el comando de verificación.
```

**Comprueba:** `durero check literal.dur` acepta el texto monoespaciado.

### Receta 11 — Crear una lista

**Objetivo:** resumir elementos en viñetas.

```dur
- Primero, valida los datos.
- Después, compón el documento.
- Por último, revisa la salida.
```

**Comprueba:** `durero check lista.dur` termina correctamente y la salida presenta tres elementos.

### Receta 12 — Añadir un enlace

**Objetivo:** enlazar una referencia externa desde la prosa.

```dur
Consulta [la especificación](https://example.org/especificacion) antes de publicar.
```

**Comprueba:** `durero check enlace.dur` acepta el enlace; confirma que el destino sea el correcto antes de distribuir.

### Receta 13 — Agregar una nota al pie

**Objetivo:** apartar una aclaración breve del flujo principal.

```dur
El valor se redondea al centavo más cercano.[^Se usa redondeo half-even.]
```

**Comprueba:** `durero check nota.dur` acepta la nota; la salida muestra el marcador y la nota correspondiente.

## Calcular y verificar

### Receta 14 — Calcular un valor una sola vez

**Objetivo:** interpolar un valor calculado en la prosa, no copiarlo a mano.

```dur
title Total verificado

calc
unit USD;
type Tasa = Decimal<3, 2> where 0.00 .. 1.00;
type Subtotal = Decimal<10, 2>[USD] where 0.00 .. 5000000.00;
type Monto = Decimal<13, 2>[USD] where 0.00 .. 999999999.99;
const IVA : Tasa = 0.16;
const subtotal : Subtotal = 1250.00;
function total() -> Monto is
begin
    return (subtotal * (1.00 + IVA))'round(2, half_even);
end total;
end

El total calculado es {total}.
```

**Comprueba:** `durero check total.dur` verifica el módulo y resuelve la interpolación.

### Receta 15 — Formatear miles para lectura

**Objetivo:** separar visualmente los millares sin cambiar el valor demostrado.

```dur
calc
unit USD;
type Tasa = Decimal<3, 2> where 0.00 .. 1.00;
type Subtotal = Decimal<10, 2>[USD] where 0.00 .. 5000000.00;
type Monto = Decimal<13, 2>[USD] where 0.00 .. 999999999.99;
const IVA : Tasa = 0.16;
const subtotal : Subtotal = 1250.00;
function total() -> Monto is
begin
    return (subtotal * (1.00 + IVA))'round(2, half_even);
end total;
end

El total formateado es {total:,}.
```

**Comprueba:** `durero check miles.dur` acepta `{habitantes:,}`; el formato es presentación, no una operación aritmética.

### Receta 16 — Proteger una condición con `assert`

**Objetivo:** bloquear la emisión si una relación no se cumple.

```dur
calc
unit USD;
type Tasa = Decimal<3, 2> where 0.00 .. 1.00;
type Subtotal = Decimal<10, 2>[USD] where 0.00 .. 5000000.00;
type Monto = Decimal<13, 2>[USD] where 0.00 .. 999999999.99;
const IVA : Tasa = 0.16;
const subtotal : Subtotal = 1250.00;
function total() -> Monto is
begin
    return (subtotal * (1.00 + IVA))'round(2, half_even);
end total;
end

assert total = 1450.00

El total verificado es {total}.
```

**Comprueba:** `durero check saldo.dur` evalúa el contrato; cambia un dato en una copia para comprobar el diagnóstico de fallo.

### Receta 17 — Nombrar un contrato

**Objetivo:** hacer que un fallo indique qué regla editorial se rompió.

```dur
calc
unit USD;
type Tasa = Decimal<3, 2> where 0.00 .. 1.00;
type Subtotal = Decimal<10, 2>[USD] where 0.00 .. 5000000.00;
type Monto = Decimal<13, 2>[USD] where 0.00 .. 999999999.99;
const IVA : Tasa = 0.16;
const subtotal : Subtotal = 1250.00;
function total() -> Monto is
begin
    return (subtotal * (1.00 + IVA))'round(2, half_even);
end total;
end

assert total_cuadra: total = 1450.00
```

**Comprueba:** `durero check contrato.dur` pasa; si la condición es falsa, el diagnóstico identifica `todas_las_filas_validas`.

### Receta 18 — Referenciar una sección

**Objetivo:** enlazar una sección por etiqueta, en lugar de escribir su número.

```dur
section Método
label metodo

El procedimiento se describe aquí.

section Resultados

Como explica la sección {ref:metodo}, se validaron los datos.
```

**Comprueba:** `durero check referencias.dur` resuelve la etiqueta; si la renombras, actualiza el `label` y los usos.

## Tablas, figuras y referencias

### Receta 19 — Crear una tabla sencilla

**Objetivo:** presentar encabezados y filas de datos.

```dur
table
Concepto | Cantidad
:--------|---------:
Informes | 12
Revisiones | 4
end
```

**Comprueba:** `durero check tabla.dur` acepta la tabla y la alineación declarada.

### Receta 20 — Añadir título y fuente a una tabla

**Objetivo:** dar contexto y atribución a los datos.

```dur
table
caption Incidencias por prioridad
source Registro interno, corte 2026-12-17
Prioridad | Casos
:---------|------:
Alta      | 3
Media     | 7
end
```

**Comprueba:** `durero check tabla-fuente.dur` acepta título, fuente y celdas.

### Receta 21 — Insertar una figura accesible

**Objetivo:** declarar una imagen con pie y texto alternativo.

```dur
figure
caption Ejecuciones por semana
source figs/ejecuciones.png
alt Gráfica de ejecuciones semanales
width 0.8
end
```

**Comprueba:** `durero check figura.dur` revisa la estructura; confirma que la ruta relativa al `.dur` exista antes de generar el PDF.

### Receta 22 — Referenciar una figura

**Objetivo:** citar la figura con numeración automática.

```dur
figure
caption Tendencia mensual
source figs/tendencia.png
alt Línea de tendencia mensual
end
label fig:tendencia

La figura {ref:fig:tendencia} resume el periodo.
```

**Comprueba:** `durero check figura-ref.dur` resuelve la etiqueta. La referencia se mantiene aunque cambie el orden de las figuras.

### Receta 23 — Escribir una ecuación en bloque

**Objetivo:** componer matemática sin usarla como calculadora.

```dur
math
E = mc^2
end
```

**Comprueba:** `durero check ecuacion.dur` acepta la fórmula. Si el resultado debe ser verificado, calcúlalo en `calc` y presenta su valor mediante interpolación.

### Receta 24 — Citar una fuente

**Objetivo:** conectar una cita con una entrada bibliográfica.

```dur
La práctica se describe en [@perez2024].

references
perez2024: Pérez, Ana. Escritura verificable. Editorial Norte, 2024.
end
```

**Comprueba:** `durero check cita.dur` no informa una cita sin referencia; el estilo de cita lo determina la plantilla.

## Bloques semánticos

### Citas, avisos y código literal

El ejemplo completo está en [`ejemplos/bloques-semanticos.dur`](../ejemplos/bloques-semanticos.dur).

```dur
quote
Una cita en bloque admite marcas en línea como **énfasis**.
end

note Importante
El aviso tiene un título opcional y no ejecuta contenido.
end

code rust
fn main() { println!("<texto literal>"); }
end
```

**Comprueba:** `durero check ejemplos/bloques-semanticos.dur` acepta los bloques. `quote` y `note` admiten párrafos y marcas ya existentes; `code` es literal, seguro y sin resaltado/ejecución. El terminador exacto `end` cierra cada bloque.

## Revisar y emitir

### Receta 25 — Probar una plantilla APA

**Objetivo:** elegir un perfil académico y validar su sintaxis.

```dur
title Informe de investigación
template apa

section Método

Describe la muestra y el procedimiento.
```

**Comprueba:** `durero check apa.dur` valida el perfil; confirma las reglas editoriales requeridas por tu institución por separado.

### Receta 26 — Cambiar tema y tamaño de página

**Objetivo:** probar una variación visual desde la CLI.

```sh
durero informe.dur --theme dark --page-size A5 --out salida-a5
```

**Comprueba:** el comando termina sin error y escribe la salida bajo `salida-a5`; revisa el resultado final antes de imprimir.

### Receta 27 — Incrustar imágenes en HTML

**Objetivo:** generar HTML autocontenido para transferirlo como un solo archivo.

```sh
durero informe.dur --html --embed --out html-autocontenido
```

**Comprueba:** se genera HTML con recursos compatibles incrustados; valida el archivo en el navegador de destino.

### Receta 28 — Ver estadísticas del documento

**Objetivo:** consultar métricas durante la emisión.

```sh
durero informe.dur --stats --out salida
```

**Comprueba:** el CLI informa estadísticas además de producir la salida. Compara siempre con el documento generado, no con conteos estimados.

### Receta 29 — Inspeccionar un PDF

**Objetivo:** consultar páginas, fuentes e imágenes de un PDF existente.

```sh
durero pdfinfo salida/informe.pdf
```

**Comprueba:** el informe corresponde al PDF que acabas de generar; si falta el archivo, primero ejecuta la receta 03.

### Receta 30 — Formatear sin sobrescribir a ciegas

**Objetivo:** comprobar si un `.dur` ya sigue el formato canónico.

```sh
durero fmt mi-informe/main.dur --check
```

**Comprueba:** salida cero significa que no hay cambios pendientes; si informa diferencias, ejecuta `durero fmt mi-informe/main.dur` y revisa el diff.

## Siguiente lectura

- [Inicio rápido](QUICKSTART.md): instalación desde fuentes y primer PDF.
- [Especificación](SPEC.md): sintaxis completa y semántica normativa.
- [Manual de plantillas](TEMPLATES.md): perfiles editoriales disponibles.
- [Referencia de diagnósticos](DIAGNOSTICS.md): códigos y acciones sugeridas.
