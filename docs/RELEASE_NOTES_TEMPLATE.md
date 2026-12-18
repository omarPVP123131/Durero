# Plantilla de notas de versión

Copia este esquema en `CHANGELOG.md` para cada release; completa los valores,
elimina las secciones no aplicables y no publiques texto entre corchetes sin
revisarlo. Mantén el orden histórico inverso de Keep a Changelog.

```markdown
## [vX.Y.Z] — AAAA-MM-DD · Sprint N «Nombre»

### Resumen

Una o dos frases sobre el usuario afectado y el propósito de la versión.

### Añadido

- Capacidad nueva y cómo se usa.

### Cambiado

- Cambio observable, razón y alternativa si afecta una migración.

### Obsoleto

- Elemento obsoleto, versión de retirada prevista y reemplazo.

### Eliminado

- Elemento retirado y pasos de migración.

### Corregido

- Defecto y resultado esperado después de la corrección.

### Seguridad

- Aviso, impacto y versión corregida; «Sin cambios» si no aplica.

### Compatibilidad y migración

- SPEC `.dur` / CLI / API / formatos: compatible o incompatible; RFC y pasos.

### Validación

- `cargo test --workspace --locked`: resultado.
- `bash tools/check-all.sh`: resultado.
- CI, plataforma y cualquier gate no ejecutado, con motivo.
- Artefactos publicados y checksum, si corresponde.
```

## Criterios de publicación

- La versión del encabezado coincide con `Cargo.toml` y el tag `vX.Y.Z`.
- La especificación `.dur` se informa por separado de la versión del binario.
- No se afirman pruebas ni publicaciones que no ocurrieron; se detallan
  limitaciones y cambios incompatibles.
- La promoción de etapa respeta los gates de [`VERSIONING.md`](VERSIONING.md).
