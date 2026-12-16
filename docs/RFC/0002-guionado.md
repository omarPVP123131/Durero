# RFC 0002 — Guionado del español en columnas estrechas

- Estado: Implementada · Fecha: 2026-12-16 · Fase(s): TIP-09, TIP-10
- Versión objetivo: v0.0.2

## Motivación

Justificar en columnas estrechas (magazine 2×, ieee 2×) sin partir palabras
produce **ríos** (huecos verticales alineados) y líneas con espacios forzados.
LaTeX lo resuelve con patrones de Liang; aquí se propone un **silabeador
español por reglas** (suficiente para el idioma) que decide los puntos de corte
legales y elige el mejor corte solo cuando una línea no cabe de otra forma.

## Diseño

- `hyph.rs`: `pub fn puntos(palabra: &str) -> Vec<usize>` (posiciones de sílaba).
  Reglas: grupos vocálicos (diptongos crecientes/decrecientes, triptongos; con
  tilde de ruptura), consonantes entre vocales (`CC`: digrafos `ch/ll/rr` —
  nunca se parten; `pr/pl/br/bl/fr/fl/tr/dr/cr/cl/gr/gl` se van con la vocal
  siguiente; el resto `C-C`; `CCC`: se parte en `CC-C` salvo `C+grupo`),
  prefijos cómodos (`in-`, `cons-`, `abs-`…).
- Solo se considera en `break_lines` cuando `justify == true` y el ancho de
  columna < 330 pt. Nunca en títulos, URLs, código, ni palabras < 7 letras.
- Se elige el corte más cercano al final de línea que deje ≥ 2 caracteres en
  cada lado (`a-` / `-o` prohibidos); se añade el guion `-` al ancho medido.
- `El::Line` ya admite varios `Seg`; el guion es un `Seg::Txt` más.

Fuera: patrones Liang exactos, diccionario de excepciones, otros idiomas.

## Plan de pruebas

Unidad: `trans-portix`, `cons-truc-ción`, `in-for-ma-ción`, `Ma-drid`,
`gu-e-rra` no (guerra → gue-rra), `cam-po`, `ins-truc-ción`.
Integración: un documento con columna estrecha y palabras largas contiene `-`
al final de línea; el determinismo se mantiene.
