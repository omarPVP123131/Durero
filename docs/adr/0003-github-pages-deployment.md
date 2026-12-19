# ADR-0003: Despliegue de documentación en GitHub Pages con permisos mínimos

- **Fecha de registro:** 2026-12-17
- **Estado:** Aceptada
- **Contexto:** El sitio generado necesita alojamiento estático. La integración
  debe impedir despliegues desde pull requests y no otorgar credenciales amplias
  al job que solo publica contenido. GitHub Pages es la propuesta inicial de
  destino, sujeta a que el repositorio habilite Pages con Actions.
- **Decisión:** En pushes a `main`, el job de pruebas genera y conserva el
  artefacto del sitio. Un job de despliegue separado depende de los gates
  requeridos, se limita a `pages: write` e `id-token: write`, y publica el
  artefacto con las acciones oficiales de Pages. Pull requests no despliegan.
- **Alternativas consideradas:** (1) publicar desde el mismo job de pruebas; se
  rechaza porque mezcla permisos de escritura con validaciones que procesan
  cambios de contribución; (2) usar un token de repositorio amplio o una clave
  de despliegue; se rechaza por privilegio excesivo; (3) alojar en otro servicio
  estático; se difiere mientras Pages sea el destino inicial acordado.
- **Consecuencias:** La integración separa build y deploy, aplica gates antes de
  publicar y limita el alcance de permisos. El destino requiere configuración
  de Pages con GitHub Actions en el repositorio; habilitarlo no forma parte de
  la ejecución local del build. Esta decisión no establece estabilidad para
  interfaces de producto.
- **Referencias:** [configuración de publicación](../SITE.md),
  [workflow CI](../../.github/workflows/ci.yml),
  [D-0004](../DECISIONS.md#d-0004--los-gates-de-regresión-son-reproducibles-y-bloqueantes).
