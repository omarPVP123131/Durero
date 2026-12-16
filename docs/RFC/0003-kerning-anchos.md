# RFC 0003 — Kerning de pares AFM y anchos exactos

- Estado: Implementada · Fecha: 2026-12-16 · Fase(s): TIP-08, TIP-30
- Versión objetivo: v0.0.2

## Motivación

Hasta v0.0.1, `fonts::char_w` calculaba los anchos de negrita multiplicando la
tabla de la regular por **1,07** (Helvetica) y **1,02** (Times). Es un apaño: los
anchos reales de Helvetica-Bold y Times-BoldItalic están en sus AFM y no son un
factor constante (`m` de Helvetica 833 vs Helvetica-Bold 889; `i` 222 vs 278…).
Y no hay kerning: en un titular «AVANCE» se mide como si la `A` y la `V` no se
acercaran; el lector sí dibuja las formas con sus avances reales.

## Alcance

1. **Anchos exactos** para las 8 fuentes de texto (Helvetica ×4, Times ×4) tomados
   de las AFM metric-compatibles de URW (NimbusSans/NimbusRoman = mismas métricas
   que las 14 base de Adobe). Se sustituyen las constantes 1,07/1,02.
2. **Pares de kerning** (`KPX` de las AFM) para los 95 caracteres ASCII: tabla
   estática por fuente, búsqueda binaria.
3. **`text_w` con kerning**: el ancho de una cadena = suma de anchos + pares
   adyacentes. Afecta a la medida, el reparto de líneas y la justificación.
4. **Emisión con `TJ`**: cuando una palabra lleva pares con kerning distinto de
   cero, se emite `[(run) k (run)] TJ` con `k = −kern` (en milésimas de em) para
   que el lector coloque los glifos exactamente donde los medimos. Si no hay
   kerning, se sigue emitiendo `(texto) Tj` (compatibilidad y tamaño).

Fuera: kerning óptico de titulares (TIP-17), ligaduras (TIP-13) y acentos
compuestos con kerning distinto al de su letra base (se usa la base).

## Compatibilidad

No toca sintaxis ni plantillas. Cambia la métrica → los cortes de línea pueden
moverse ligeramente (es el objetivo). Determinismo intacto (tablas fijas).

## Plan de pruebas

- `text_w("AV", …) < text_w("A") + text_w("V")` en Helvetica.
- Un PDF con «AVANCE» en negrita contiene ` TJ` y la secuencia `[(A` … `(V`.
- Los anchos de Helvetica-Bold dejan de ser `×1,07`: `char_w('m', HelvBold) = 889`.
- `cargo test`, arnés 26/26, determinismo, PyMuPDF extrae texto correcto.

## Criterios de aceptación

- Tablas generadas desde las AFM del sistema, documentadas con su origen.
- Sin factores mágicos en `char_w`.
