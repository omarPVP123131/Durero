# RFC 0001 — PNG nativo con `/FlateDecode` (sin ImageMagick)

- Estado: Implementada · Fecha: 2026-12-16 · Fase(s): FIG-05, REN-03
- Versión objetivo: v0.0.2

## Motivación

Hasta v0.0.1 un PNG se convertía a JPEG lanzando `magick`/`convert` (subproceso
externo). Consecuencias medidas: la `revista-portix` pasa de **10–13 ms**
(figura JPG) a **232 ms** (figura PNG), y **sin ImageMagick instalado la figura
sale sin imagen** — el documento admite que no da el dibujo. Además el JPEG
introducía una pérdida de calidad (q=92) que el original PNG no tenía. Y el PDF
dejaba de ser autocontenido en su elaboración: dependía de un programa ajeno.

## Alcance

Dentro: PNG con profundidad 8, sin entrelazado, color type 0 (gris) o 2 (RGB),
sin canal alfa ni `tRNS` — que es exactamente lo que produce el pipeline de las
figuras actuales. Se **incrusta el flujo zlib del PNG tal cual** (concatenación
de todos los chunks `IDAT`) y el PDF lo decodifica con
`/FlateDecode` + `/DecodeParms << /Predictor 15 /Colors C /BitsPerComponent 8 /Columns W >>`
(el predictor 15 de PDF es el mismo predictor PNG — desplazamiento/Sub/Up/Average/Paeth).

Fuera: PNG con alfa (color type 4/6), paleta (3), bit depth ≠ 8, entrelazado
(Adam7), `tRNS` → se siguen convirtiendo con `magick` si está disponible (y si
no, se cae al comportamiento anterior).

## Diseño

- `img::Image { data, w, h, comps, kind: Kind::Jpeg | Kind::Png }` sustituye a
  `{ jpeg, … }`; el emisor elige `/DCTDecode` o `/FlateDecode` + predictor según `kind`.
- `img::load`: para `.png` intenta primero `png_passthrough(bytes)`; si devuelve
  `None`, sigue el camino de siempre (ImageMagick).
- Sin dependencias: los chunks se leen con `u32` big-endian a mano; no se
  recalcula CRC (no se modifica el PNG, solo se desempacan sus `IDAT`).

## Compatibilidad

No toca sintaxis `.dur` ni plantillas. Cambia bytes del PDF (las figuras PNG ya
no son JPEG dentro) y su tamaño. Determinismo intacto: misma entrada → mismo flujo
zlib → mismos bytes.

## Alternativas

- **Decodificar PNG en Rust y recomprimir**: más código (inflate propio),
  recompresión lenta y sin ganancia.
- **Seguir con magick + caché**: no resuelve la dependencia externa.

## Plan de pruebas

1. `portix-magazine.dur` (2 PNG) debe bajar de ~230 ms a < 50 ms.
2. El PDF debe contener `/Filter /FlateDecode` y `/Predictor 15`; sin `/DCTDecode`.
3. PyMuPDF debe ver 2 imágenes por documento y extraerlas.
4. Determinismo byte a byte; arnés 26/26; 14 tests.
5. PNG con alfa sigue funcionando por la vía `magick` (probado con un PNG RGBA).

## Criterios de aceptación

- Sin ImageMagick en el PATH, `portix-magazine.dur` emite las 2 figuras.
- Tiempo < 50 ms con las figuras PNG.
