# Versiones de Rust soportadas

Durero declara **Rust 1.85.0** como MSRV en el manifiesto del workspace
(`rust-version = "1.85"`) y en cada crate. El toolchain reproducible de desarrollo
está fijado en `rust-toolchain.toml` a **1.85.1** con `rustfmt` y `clippy`.

La CI prueba `cargo check --workspace --locked` y
`cargo test --workspace --locked` en dos canales:

| Canal | Propósito |
|---|---|
| 1.85.1 | mínimo práctico fijado para builds reproducibles |
| stable | detectar incompatibilidades anticipadas con el Rust actual |

Una actualización del MSRV requiere revisión explícita, justificar el cambio,
ajustar la matriz y mantener los manifiestos de los cinco crates sincronizados.
El canal `stable` es un detector adelantado y no reemplaza al MSRV declarado.
