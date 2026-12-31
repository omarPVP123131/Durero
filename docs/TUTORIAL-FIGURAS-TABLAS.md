# Tutorial: figuras y tablas de principio a fin

En este recorrido construirás un documento con una tabla y una imagen, validarás
su estructura y generarás PDF y HTML. La fuente ejecutable es
[`examples/tutorial/figures-tables.dur`](../examples/tutorial/figures-tables.dur);
CI la verifica y compone en cada ejecución.

## Antes de empezar

Necesitas un binario `durero` compilado. Si trabajas desde fuentes, usa el
[inicio rápido](QUICKSTART.md). La ruta de imagen de este ejemplo apunta a un PNG
RGB incluido en el repositorio: no necesita ImageMagick.

## 1. Define la tabla

Abre la fuente del tutorial y localiza el bloque `table`:

```text
table
caption Resultados resumidos de pruebas
source Datos de ejemplo del tutorial
Categoría | Casos
:---------|------:
Correctos | 29
Con error esperado | 14
Total | 43
end
```

La primera fila es el encabezado. La fila siguiente determina la alineación: en
este caso, texto a la izquierda y números a la derecha. `caption` añade el título
y `source` identifica de dónde proceden los datos. Cambia las filas por las tuyas
y conserva el número de celdas por fila.

## 2. Añade la figura

El bloque `figure` declara los datos editoriales y de accesibilidad:

```text
figure
caption Vista del conjunto de pruebas
source ../figs/suite-results.png
alt Captura de una terminal mostrando las pruebas de la suite
width 0.8
end
label fig:suite
```

- `source` es relativo al archivo `.dur`, no a la carpeta desde donde ejecutas
  el comando.
- `alt` debe describir la información que aporta la imagen; no repitas solo el
  pie de figura.
- `width 0.8` reserva el 80 % del ancho disponible en la columna.
- `label` va después del `end`; úsala en la prosa como `{ref:fig:suite}`. El
  compilador asigna la numeración automáticamente.

Para formatos de imagen admitidos y límites de conversión consulta la sección de
[figuras de la especificación](SPEC.md#62-figure--flotante-con-rótulo-e-imagen).

## 3. Valida antes de emitir

Desde la raíz del repositorio:

```sh
durero check examples/tutorial/figures-tables.dur
```

`check` informa si el documento se verifica sin dejar salidas. Una ruta de imagen
inexistente puede dejar la figura sin imagen, por lo que también debes revisar la
ruta y el resultado visual.

## 4. Genera PDF y HTML

```sh
durero examples/tutorial/figures-tables.dur --out salida-tutorial
```

Se esperan `salida-tutorial/figuras-tablas.pdf` y
`salida-tutorial/figuras-tablas.html`. Revisa que la tabla tenga su encabezado y
que el PDF muestre la imagen en una escala legible. El HTML facilita inspeccionar
la estructura semántica.

## 5. Revisa el PDF

```sh
durero pdfinfo salida-tutorial/figuras-tablas.pdf
```

Confirma páginas, fuentes y tamaño. Para calidad editorial, revisa además el PDF
a tamaño real: la validación sintáctica no detecta todos los problemas de
recorte, contraste o legibilidad.

## Errores frecuentes

| Síntoma | Qué revisar |
|---|---|
| La imagen no aparece | `source` se resuelve desde el `.dur`; confirma ruta, mayúsculas y formato. |
| La referencia no se resuelve | `label` debe seguir inmediatamente al bloque de figura y coincidir con `{ref:...}`. |
| Columnas desalineadas | Ajusta la fila de alineación, no los espacios de las celdas. |
| Figura difícil de comprender sin imagen | Escribe `alt` con la información principal, y deja los detalles editoriales en `caption`. |
| La tabla se corta o queda apretada | Reduce columnas, simplifica encabezados o divide la tabla; no reduzcas el texto hasta volverlo ilegible. |

## Más ayuda

- [Recetario](COOKBOOK.md)
- [Guía de estilo](STYLE-GUIDE.md)
- [Manual de plantillas](TEMPLATES.md)
- [Diagnósticos](DIAGNOSTICS.md)
