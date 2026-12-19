# ADR-0001: Sitio de documentación generado con la CLI Durero

- **Fecha de registro:** 2026-12-17
- **Estado:** Aceptada
- **Contexto:** La documentación pública necesita una versión navegable que se
  pueda regenerar desde fuentes versionadas. Mantener HTML editado a mano
  permitiría divergencias entre el ejemplo `.dur` y su contenido publicado;
  descargar dependencias web externas también ampliaría la superficie de
  suministro y debilitaría la reproducibilidad.
- **Decisión:** Mantener las páginas como fuentes `.dur` versionadas y
  generarlas usando la CLI de Durero. El builder verifica enlaces locales,
  construye dos veces y compara los artefactos; la salida es un árbol estático
  bajo `CARGO_TARGET_DIR/docs-site` (por defecto `target/docs-site`). La
  publicación consume ese árbol, no fuentes compiladas en un servicio externo.
- **Alternativas consideradas:** (1) escribir y mantener HTML a mano; se rechaza
  porque duplica contenido y compilación; (2) adoptar un generador web externo;
  se difiere porque agrega una herramienta y configuración que no son necesarias
  para el sitio actual; (3) usar docs.rs; no cubre el sitio de usuario y el
  workspace usa una dependencia de Ábada por ruta.
- **Consecuencias:** Los cambios publicados pasan por el compilador, los
  enlaces internos se detectan antes de desplegar y no se requieren recursos
  remotos para renderizar el sitio. La selección del destino inicial y el gate
  de publicación se rigen por [ING-17](../SITE.md) y
  [D-0004](../DECISIONS.md#d-0004--los-gates-de-regresión-son-reproducibles-y-bloqueantes).
- **Referencias:** [Fuentes del sitio](../site-src/),
  [builder](../../tools/build-docs-site.py),
  [procedimiento de publicación](../SITE.md).
