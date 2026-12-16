# RFC 0004 — Citas y bibliografía (`[@clave]` + `references`)

- Estado: Borrador (para v1.1) · Fecha: 2026-12-16 · Fase(s): BIB-02…04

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

- `revista-portix.dur` con 3 citas reales compila en APA e IEEE.
- Tests: numeración IEEE por aparición, orden alfabético APA, error de clave.
