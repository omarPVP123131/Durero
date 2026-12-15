// plantilla.typ — informe de laboratorio compuesto por Typst.
// REGLA DEL PUENTE: aquí NO se calcula nada. Los números entre
// llaves dobles los inyecta puente.py desde el oráculo de Ábada.

#set page(paper: "a4", margin: 2.5cm)
#set text(font: "New Computer Modern", size: 11pt, lang: "es")
#set par(justify: true, leading: 0.85em)
#set heading(numbering: "1.")
#set math.equation(numbering: "(1)")

#align(center)[
  #text(size: 17pt, weight: "bold")[Informe de laboratorio: densidad de tres muestras]
  #v(0.2em)
  #text(size: 10pt, fill: luma(90))[Determinación gravimétrica · números verificados con Ábada]
]

= Objetivo

Determinar la densidad de una muestra sólida a partir de su masa y su
volumen, y reportar la media de masa de tres especímenes. Todas las cifras
de este informe fueron calculadas y verificadas por el compilador de Ábada
antes de componerse; ninguna se transcribió a mano.

= Datos y resultados

#figure(
  table(
    columns: (1fr, 1fr, auto),
    align: (left, left, right),
    stroke: none,
    inset: (x: 6pt, y: 4pt),
    table.hline(stroke: 0.6pt),
    [*Magnitud*], [*Símbolo*], [*Valor*],
    table.hline(stroke: 0.4pt),
    [Masa de la muestra 1], [$m_1$], [{{masa_1}} g],
    [Volumen de la muestra 1], [$V_1$], [{{volumen_1}} cm³],
    [Masa total (3 muestras)], [#sym.sum $m_i$], [{{masa_total}} g],
    [Masa media], [$overline(m)$], [{{masa_media}} g],
    table.hline(stroke: 0.6pt),
  ),
  caption: [Resumen de magnitudes. Los valores provienen del oráculo
    exacto de Ábada; el redondeo de la densidad es explícito
    (`half_even` a 3 decimales).],
)

La densidad de la muestra 1 resulta

$ rho_1 = m_1 / V_1 = {{densidad_1}} "g/cm"^3 $ <eq:densidad>

con tres decimales exactos y redondeo *half-even* declarado en el código
fuente (@eq:densidad). La masa media de los tres especímenes es
{{masa_media}} g.

= Nota de verificación

Este documento no contiene ningún número escrito a mano. El informe se
genera con `puente.py`: Ábada verifica el módulo `informe.aba` (unidades,
rangos y redondeos explícitos), evalúa cada valor y Typst compone el PDF
con esos literales ya demostrados. Si algún valor dejara de cuadrar, no
habría PDF: el compilador rechazaría el módulo.
