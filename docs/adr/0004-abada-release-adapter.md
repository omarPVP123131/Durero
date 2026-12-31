# ADR-0004: adaptador de release para Ábada

- **Fecha de registro:** 2026-12-17
- **Estado:** Aceptada
- **Contexto:** `durero-verify` acopla la verificación a tipos internos de `abada_checker` mediante una dependencia Cargo a un checkout hermano. Eso obliga a compilar las fuentes de Ábada dentro del workspace Durero y dificulta aislar la integración.
- **Decisión:** Definir un puerto de Durero para la verificación y mantener el adaptador concreto dentro de `durero-verify`. La arquitectura de release empaquetará el ejecutable oficial de Ábada para el mismo target de Durero; CI descargará el asset upstream, verificará SHA-256 y no compilará el repositorio de Ábada. Resolverá la release estable más reciente y, si no existe una estable, la pre-release más reciente.
- **Alternativas consideradas:** Mantener `abada_checker` como dependencia por ruta (se sigue compilando Ábada desde sus fuentes); aceptar un asset sin comprobar target ni checksum; descargar un binario sin registrar su tag y checksum.
- **Consecuencias:** El adaptador deberá traducir protocolo, diagnósticos, valores y códigos de salida al modelo de Durero. Los targets disponibles quedan limitados por los assets upstream; CI debe fallar con un error claro si falta el binario compatible o falla la verificación, nunca compilar Ábada como fallback. Esta decisión define el objetivo, no afirma que el adaptador o el workflow estén implementados.
- **Referencias:** [Arquitectura objetivo y estado](../ARCHITECTURE.md), [`Cargo.toml`](../../Cargo.toml), [workflow de CI](../../.github/workflows/ci.yml), [workflow de binarios](../../.github/workflows/release-binaries.yml).
