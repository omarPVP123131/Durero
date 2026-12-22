# Guía de diseño de plantillas

Esta guía explica cómo elegir y revisar los perfiles editoriales integrados de
Durero. Para personalizaciones declarativas de geometría, paleta y fuentes
locales mediante `.durt`, consulta la [guía de la CLI](DURT-CLI.md). El catálogo
de perfiles está en el [manual de plantillas](TEMPLATES.md); la declaración del
lenguaje está en [`SPEC.md`](SPEC.md#12-plantillas-template).

## Unidades y opciones

- Las medidas internas se expresan en **puntos PDF** (72 puntos = 1 pulgada).
- Los márgenes que aparecen aquí son izquierda, derecha, superior e inferior.
- `--page-size A4|A5|B5` sustituye el tamaño de página del perfil.
- `--margin N` aplica el mismo margen a los cuatro lados; la CLI acepta valores
  entre 1 y 200 puntos.
- `--theme light|dark` elige una de las dos paletas integradas. Si necesitas
  valores de color propios, decláralos como tokens tipados en un `.durt`; el
  flag explícito de tema sustituye esa paleta.

Los valores se mantienen sincronizados con `params()` en
[`crates/durero-pdf/src/lib.rs`](../crates/durero-pdf/src/lib.rs) mediante el
gate `tools/check-template-design-guide.sh`.

## Perfiles y geometría

| Perfil (`template`) | Página base (pt) | Columnas | Márgenes L/R/T/B (pt) | Tipografía de cuerpo | Intención visual |
|---|---:|---:|---:|---|---|
| `article` | A4 595.28 × 841.89 | 1 | 72 / 72 / 84 / 78 | Helvetica 11 pt | Perfil general, tinta oscura y jerarquía sobria. |
| `magazine` | A4 595.28 × 841.89 | 2; canal 22 pt | 54 / 54 / 62 / 68 | Times 10.5 pt | Portada, composición justificada, capitular y acento rojo apagado. |
| `apa` | A4 595.28 × 841.89 | 1 | 72 / 72 / 72 / 72 | Times 12 pt; interlineado doble | Monocromo, sangría inicial y referencias con sangría francesa. |
| `ieee` | A4 595.28 × 841.89 | 2; canal 18 pt | 44 / 44 / 54 / 56 | Times 10 pt | Denso, justificado, citas numeradas y acento azul oscuro. |
| `book` | A4 595.28 × 841.89 | 1 | 92 / 92 / 86 / 82 | Times 11.2 pt | Caja de texto más estrecha, serif y capitular. |
| `slides` | 960 × 540 (16:9) | 1 | 64 / 64 / 54 / 52 | Helvetica 24 pt | Gran escala, acento azul; cada `section` principal inicia página. |
| `poster-a0` (`poster`) | 2383.94 × 3370.39 | 1 | 140 / 140 / 150 / 130 | Helvetica 30 pt | Lienzo A0 para lectura a distancia; jerarquía de titulares amplia. |
| `poster-a1` | 1683.78 × 2383.94 | 1 | 110 / 110 / 120 / 100 | Helvetica 22 pt | Lienzo A1; conserva la paleta azul del póster A0. |
| `letter` | A4 595.28 × 841.89 | 1 | 82 / 82 / 72 / 72 | Times 11.5 pt | Correspondencia, tinta neutra y acento azul marino. |
| `memo` | A4 595.28 × 841.89 | 1 | 66 / 66 / 64 / 64 | Helvetica 10.8 pt | Memorando compacto, títulos con acento terracota. |

La paleta `dark` cambia tinta, acento, tonos secundarios, reglas y fondo; la
paleta `light` conserva los valores propios del perfil. La paleta oscura integrada
usa tinta clara `RGB (0.90, 0.93, 0.97)` y acento azul `RGB (0.36, 0.67, 0.98)`.
No se garantiza que una combinación concreta cumpla por sí sola una norma externa
de contraste o identidad corporativa: revisa la salida en el medio final.

## Elegir un perfil

- **Informe general:** comienza con `article`; es el perfil por defecto.
- **Texto académico:** usa `apa` o `ieee` como punto de partida y verifica la
  edición normativa que te exija tu institución o editorial.
- **Texto extenso:** prueba `book` y evalúa la caja de texto y la paginación.
- **Revista o boletín:** usa `magazine`; comprueba imágenes y tablas en dos
  columnas y revisa el ritmo de la portada.
- **Presentación:** usa `slides`; prepara contenido breve por sección y revisa
  que cada diapositiva sea legible a distancia.
- **Póster:** elige A0 o A1 según el tamaño de impresión disponible; no reduzcas
  indiscriminadamente el tamaño de cuerpo para forzar contenido.
- **Correspondencia o comunicación interna:** elige `letter` o `memo` según el
  propósito; no son certificaciones de un formato corporativo externo.

## Ajustar la salida sin confundir las opciones

```sh
durero informe.dur --theme dark --page-size A5 --margin 54 --out salida
```

`--page-size` y `--margin` son opciones de emisión, no nuevos parámetros de la
sintaxis `.dur`. Pueden cambiar la geometría efectiva de un perfil; por ejemplo,
forzar A5 en un póster no conserva el tamaño de póster. Valida PDF y HTML tras
cualquier cambio y conserva las dimensiones físicas si el destino es impresión.

## Recomendaciones para quien diseña documentos

1. Elige el perfil por destino y distancia de lectura, antes de retocar el texto.
2. Mantén títulos, captions y etiquetas concisos; la anchura de columna cambia
   entre perfiles.
3. En dos columnas, prueba tablas e imágenes con la longitud real del contenido.
4. En slides y pósteres, comprueba tamaño de letra desde la distancia de uso y
   realiza una prueba física de impresión.
5. Usa `alt` en todas las imágenes informativas y no dependas solo del color para
   distinguir series o estados.
6. Revisa la salida en PDF y HTML; comparten contenido pero no idéntica composición.

## Límites actuales

- Los diez perfiles y sus dimensiones son los perfiles integrados; cualquier
  perfil integrado nuevo o cambio de su geometría requiere modificar el código y
  sus tests. Un `.durt` puede aplicar overrides declarativos tipados, no crear un
  perfil ejecutable ni CSS libre.
- `--theme dark` elige la paleta oscura integrada; no cambia automáticamente las
  imágenes, el contenido del usuario ni el contraste de activos externos.
- Los perfiles APA/IEEE son perfiles de composición, no una certificación de
  conformidad con todas las reglas editoriales vigentes.

## Ejemplo y validación

El [recetario](COOKBOOK.md) incluye comandos reproducibles. Para comprobar que una
selección de perfil y fuente sea válida antes de emitir:

```sh
durero check informe.dur
durero informe.dur --out salida
durero pdfinfo salida/informe.pdf
```

Ver también el [tutorial de figuras y tablas](TUTORIAL-FIGURAS-TABLAS.md), el
[manual de plantillas](TEMPLATES.md) y el [inicio rápido](QUICKSTART.md).
