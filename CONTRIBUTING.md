# Contribuir a Durero

Gracias por ayudar a mejorar Durero. Esta guía describe el entorno local, las
compuertas que debe pasar un cambio y el flujo de revisión.

## Entorno

- Rust **1.85.1** fijado en [`rust-toolchain.toml`](rust-toolchain.toml), con
  `rustfmt` y `clippy`; instala Rust mediante rustup.
- Python 3 y Bash para los verificadores `tools/`.
- Python 3 y el ejecutable oficial de Ábada `v1.0.0-rc.1` fijado por tag, target y SHA-256:

  ```sh
  python3 tools/install-abada.py --target auto
  export DURERO_ABADA_BIN="$HOME/.cache/durero/abada/abada_checker"
  ```

  El workspace Cargo no compila ni enlaza fuentes de Ábada. En Windows usa
  `python` y define `DURERO_ABADA_BIN` con la ruta al `abada_checker.exe` instalado.

- Para validar PDFs con herramientas independientes: `qpdf` y `mupdf-tools`.
  En Ubuntu: `sudo apt-get install qpdf mupdf-tools`.
- El análisis de dependencias usa `cargo-deny` **0.22.3** en Rust stable. La
  primera ejecución también necesita acceso a la base pública de advisories.

## Compuertas antes de enviar

Ejecuta desde la raíz del repositorio, en este orden. La toolchain del proyecto
está fijada; para el escáner de dependencias se invoca explícitamente stable.

```sh
cargo fmt --package durero-doc --package durero-template --package durero-synth --package durero-verify --package durero-pdf --package durero-cli -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo +stable install cargo-deny --locked --version 0.22.3 # solo si aún no está instalado
bash tools/check-deny.sh
cargo check --workspace --locked
cargo test --workspace --locked
bash tools/check-all.sh
bash tools/check-coverage.sh
```

`check-all.sh` también ejecuta el arnés, ejemplos, determinismo, corpus de
entradas malformadas, benchmark release de 1,000 párrafos y verificadores de
manuales. `check-coverage.sh` requiere `cargo-llvm-cov` 0.6.21; los gates
completos de CI instalan además qpdf y MuPDF. CI prueba tanto Rust 1.85.1 como
stable. Consulta [`docs/MSRV.md`](docs/MSRV.md) para actualizar el MSRV.

## Cambios y pull requests

1. Abre una rama descriptiva desde `main`; mantén el cambio enfocado en una fase
   o corrección.
2. Añade o ajusta una prueba reproducible junto con el cambio. Para errores,
   incluye un caso de regresión en el arnés o en `qa/`.
3. Mantén un commit por fase. Convención: `feat(Sprint N, AREA-NN): resumen`
   (o `fix(...)`/`docs(...)` cuando corresponda); no mezcles fases en un único
   commit. Los mensajes y pruebas deben permitir revertir cada fase por separado.
4. Si modificas la gramática `.dur` o una plantilla en una forma incompatible,
   redacta primero una RFC en `docs/RFC/` y respeta la línea congelada de SPEC.
5. Actualiza documentación, `docs/ROADMAP.md` y `docs/SPRINTS.md` si cambian
   criterios, alcance o comportamiento público.
6. Abre el pull request con propósito, resumen de comportamiento, pruebas
   ejecutadas y cualquier limitación conocida. Espera a que CI termine; atiende
   los fallos en vez de marcar como verificada una compuerta no ejecutada.

## Lista de revisión

- [ ] El cambio es acotado y conserva compatibilidad o incluye la RFC/migración.
- [ ] Hay una prueba de regresión que falla antes del arreglo y pasa después.
- [ ] Formato, Clippy, auditoría de dependencias, tests y `check-all.sh` pasan.
- [ ] Los documentos y criterios afectados están actualizados.
- [ ] No se han añadido artefactos de build, secretos ni cambios ajenos.
- [ ] Se declara con honestidad cualquier prueba externa que no se pudo ejecutar.
