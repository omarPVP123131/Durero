# RFC 0011 — Cabecera de tabla paginada y alineación decimal

- Estado: Implementada · Fecha: 2026-12-15 · Autor: omarPVP123131 · Fase(s): TAB-07, TAB-11
- Versión objetivo: v0.0.7

## Motivación

Las tablas largas pierden contexto cuando continúan en otra página, y las columnas
numéricas quedan difíciles de comparar cuando sus separadores decimales no coinciden.

## Alcance (y lo que queda fuera)

En PDF se repite la fila de encabezado cuando una tabla continúa en una página
posterior. Una columna se alinea por decimal al usar `---.---` en la fila de
alineación; HTML y PDF conservan los mismos valores. No se modifican las filas ni
los valores de entrada.

Fuera: tablas multipágina en dos columnas con rowspan/colspan, locale decimal
variable, redondeo/formateo de números.

## Diseño

- El parser acepta `---.---` como un separador `.` con guiones a ambos lados;
  otra forma inválida sigue dando `D0900`.
- En PDF, la anchura máxima de la parte entera define el eje y cada celda se
  desplaza hasta que el punto decimal coincide. Celdas enteras se alinean al
  punto implícito.
- HTML/EPUB emiten spans de parte entera, punto y fracción con anchuras tabulares
  calculadas para esa columna; el texto del número se mantiene.
- Al paginar PDF, se recuerda la fila de cabecera y se vuelve a colocar al inicio
  de cada página a la que continúa el cuerpo de la tabla.

## Compatibilidad con la v1.0 congelada

Extiende el símbolo permitido en la fila de alineación de `table` ya existente;
no introduce keywords. Los documentos anteriores no cambian.

## Alternativas consideradas

- Alinear toda la columna a la derecha: no hace coincidir los puntos decimales.
- Repetir el encabezado como contenido: duplicaría fuente accesible; se repite
  desde los elementos de paginación del PDF, y el HTML conserva `<thead>`.

## Plan de pruebas

Integración con tabla de 100 filas y valores `2.3`, `123.45`, `7`: HTML expone
los spans de ancho común y el PDF ocupa varias páginas; se descomprimen los streams
de contenido y se comprueba que `CABECERA_UNICA` aparece en más de una página.

## Criterios de aceptación

- La tabla que parte entre páginas repite su cabecera en el PDF.
- `---.---` alinea el punto en PDF y HTML sin modificar los valores visibles.
- `tabla_larga_repite_cabecera_y_alinea_decimales` pasa.
