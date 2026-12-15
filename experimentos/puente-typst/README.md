# durero-puente — la prueba de que Durero no necesita ser "otro LaTeX"

Prototipo verificado (2026-12-15), sin tocar Ábada:

```
informe.aba ──► abada_checker (rc.1)      ← verifica unidad, rango, redondeo
                   │  rechaza → NO hay documento (E0601, E0501, E0301…)
                   ▼  acepta
              valores exactos            ← densidad_1 = 2.583, masa_total = 135.360 …
                   │
                   ▼
plantilla.typ ──► puente.py inyecta los literales verificados
                   │  (Typst NUNCA calcula: solo compone)
                   ▼
              typst compile ──► informe.pdf   (41 KB, 1 página)
```

## Correr

```bash
python3 puente.py          # verifica → inyecta → compila
```

Ábada: `../abada-src/checker/target/release/abada_checker` (v1.0.0-rc.1).
Typst: 0.15.1.

## Lo que demuestra

1. **Se puede usar la tipografía de Typst sin renunciar a la verificación
   de Ábada.** El puente es de ~80 líneas de Python.
2. **La compuerta es real**: con `Volumen` admitiendo 0, el checker da
   `E0601: divisor posiblemente nulo` y no se emite PDF. Un documento de
   Typst equivalente compilaría sin chistar.
3. **El modo puente convierte "reemplazar a LaTeX/Typst" en "usar su
   tipografía con mis números verificados".**

## Lo que este experimento también enseñó

- El checker cazó dos errores que escribí de buena fe: `Volumen where 0.000…`
  (divisor posiblemente nulo → E0601) y un rango de `Densidad` que no
  contenía el intervalo inferido → E0501. La verificación muerde de verdad.
- Las cotas `where` obligan a pensar los rangos: es fricción, y es la
  fricción que hace que el documento no mienta.
- `'div(volumen, 3, half_even)` es el único modo de dividir exactos: el
  redondeo y su modo son visibles en el fuente.

## Pregunta estratégica que deja abierta

Si el objetivo son **documentos científicos de tus proyectos de GitHub**,
este puente ya sirve: `.aba` + plantilla `.typ` + `puente.py`. Durero (el
compilador con motor propio) puede seguir existiendo como proyecto de
largo plazo, pero ya no carga con la obligación de ganarle a LaTeX.
