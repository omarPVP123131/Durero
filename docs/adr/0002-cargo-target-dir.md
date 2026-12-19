# ADR-0002: Respetar CARGO_TARGET_DIR

- **Fecha de registro:** 2026-12-17
- **Estado:** Aceptada
- **Contexto:** Los scripts de calidad y publicación necesitan localizar
  ejecutables y reportes de Cargo. Asumir `./target` dificulta aislar varios
  checkouts, runners efímeros y entornos con directorios de artefactos
  administrados por el sistema.
- **Decisión:** Los scripts de Durero leen `CARGO_TARGET_DIR`, resuelven las
  rutas relativas a la raíz del repositorio y exportan una ruta absoluta común
  mediante `tools/lib/target-dir.sh`. Los workflows usan el mismo directorio
  para cachés, binarios y reportes; CI incluye una compuerta con un destino
  temporal fuera del checkout.
- **Alternativas consideradas:** (1) conservar rutas `target/` en cada script;
  se rechaza porque dispersa supuestos y falla al personalizar el directorio;
  (2) aceptar solo rutas absolutas; se rechaza porque hace menos práctico el
  uso desde el checkout; (3) dejar que cada herramienta interprete su variable
  por separado; se rechaza para evitar resoluciones inconsistentes.
- **Consecuencias:** Los artefactos pueden ubicarse fuera del árbol fuente y los
  scripts que cambian de directorio conservan una ruta estable. El modo por
  defecto sigue siendo `target/`; esta decisión no afecta la gramática `.dur`,
  la semántica, el contrato de salida ni las garantías de compatibilidad.
- **Referencias:** [helper compartido](../../tools/lib/target-dir.sh),
  [prueba del resolver](../../tools/check-target-dir-config.sh),
  [compuerta CI](../../.github/workflows/ci.yml),
  [ING-22](../SPRINT-9.md#fases-candidatas).
