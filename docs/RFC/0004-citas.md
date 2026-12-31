# RFC 0004 — Citas y bibliografía (`[@clave]` + `references`)

- Estado: **Implementada** en v0.0.4 (SPEC v1.1) · Fecha: 2026-12-16 · Fase(s): BIB-02, BIB-03, BIB-04, BIB-09

## Motivación

Las plantillas `apa` e `ieee` componen el cuidado editorial (doble espacio,
columnas, versalitas) pero las citas se escriben a mano. Para que «reglas de la
industria» sea verdad y no forma, falta: citar por clave, numerar/ordenar solo
según el estilo, y emitir la lista de referencias.

## Diseño propuesto (necesita RFC porque cambia el lenguaje)

- Nueva marca en línea `[@clave]` y `[@clave, p. 3]`; múltiples `[@a; @b]`.
- Nuevo bloque `references … end`, una referencia por línea `clave: Autor.
  Título. Editorial, año.` (o `@tipo{clave, campos…}` BibTeX simplificado).
- Estilo: `apa` → `(Autor, año)`; `ieee` → `[n]` por orden de aparición;
  `article` → número `[n]`. La sección «Referencias» se genera sola al final.
- En HTML: `<section class="references">`; en PDF: página o columna final.
- `{ref:bib:clave}` para citas largas.
- Errores: clave sin definir → `D0x`; referencia nunca citada → aviso.

## Compatibilidad

Cambio de lenguaje → **v1.1** (v1.0 congelada). Debe acompañarse de SPEC §3.3,
`grammar.ebnf` (marca inline), un ejemplo y casos de arnés.

## Criterios de aceptación

- `portix-magazine.dur` con 3 citas reales compila en APA e IEEE.
- Tests: numeración IEEE por aparición, orden alfabético APA, error de clave.

## Implementación (v0.0.4)

- `durero-doc`: `Inline::Cite { key, locator, span }`, `Block::References(ReferencesBlock)`,
  `parse_references` (una entrada `clave: texto` por línea; errores de sintaxis con línea),
  `reference_map`, `author_year`, `cite_display` (APA `(Autor, año[, loc.])`; IEEE/article
  `[n[, loc.]]`), `references_ordered` (APA alfabético; IEEE por aparición), `check_citations`
  (clave inexistente → `D0901` con la línea).
- `durero-pdf`: `Seg::Link`/`Seg::Ref` → anotaciones `/Link` (`/URI` y `/Dest`);
  `references_els` compone la sección «Referencias»/«References» (sangría francesa, filete IEEE).
- `durero-cli`: HTML `<a href="#ref-clave">` en la cita, `<section class="references">` con
  `<ol class="reflist"><li id="ref-clave">`; `check_citations` antes de numerar; salida 1 con `D0901`.
- Pruebas: `durero_doc::tests::citas_se_numeran_por_aparicion_y_orden_apa_alfabetico`,
  `cita_a_clave_inexistente_da_error_con_linea`; integración `pdf_navegable_enlaces_marcadores_e_info`,
  `cita_sin_referencia_es_d0901`, `plantilla_apa_e_ieee_cambian_la_cita`; arnés
  `cases/valid/citations-bibliography.dur` y `cases/error/citation-without-reference.dur` (D0901).
- Desviaciones del borrador: `[@a; @b]` múltiple **no** se implementó (se anota para v1.2);
  `{ref:bib:clave}` tampoco (la cita ya enlaza en HTML a `#ref-clave`); «referencia nunca
  citada → aviso» queda pendiente. El código de error de clave inexistente es `D0901`.
