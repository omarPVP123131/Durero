# Inicio rápido

Esta guía lleva desde el clon hasta un PDF y un HTML verificados. Durero integra
Ábada por una ruta relativa (`../abada-src/checker`), por eso al compilar desde
fuentes hay que clonar ambos repositorios como hermanos.

## 1. Requisitos

- Rust estable y Cargo (verifica con `rustc --version` y `cargo --version`).
- Git.
- Para las imágenes opcionales, ImageMagick; los ejemplos principales y el
  caso de regresión de PNG nativo no lo necesitan.

## 2. Clona y compila

Ejecuta estos comandos desde una carpeta de trabajo vacía:

```sh
git clone https://github.com/omarPVP123131/Durero.git Durero
git clone --depth 1 --branch v1.0.0-rc.1 https://github.com/omarPVP123131/Abada-Lang.git abada-src
cd Durero
cargo build --release --locked -p durero-cli
```

El `abada-src` del segundo comando debe quedar al mismo nivel que la carpeta
`Durero`. El ejecutable queda en `target/release/durero`.

Si prefieres no compilar, revisa los assets de la
[GitHub Release](https://github.com/omarPVP123131/Durero/releases). La publicación
de binarios se considera completa cuando el workflow **Adjuntar binarios nativos
a GitHub Release** termina en verde; entonces estarán los paquetes para Linux
x86_64, Windows x86_64, macOS Intel x86_64 y macOS Apple Silicon arm64, además
del tarball de fuentes. Descarga el paquete de tu plataforma y verifica su
SHA-256 con `SHA256SUMS.txt`. Cada paquete incluye el ejecutable, licencias y
`LEEME.txt`; comprueba la instalación con `durero --version`. Si esos assets aún
no aparecen, usa el tarball de fuentes o compila siguiendo los pasos anteriores.

## 3. Crea un proyecto y verifica los datos

```sh
./target/release/durero init mi-documento
./target/release/durero check mi-documento/main.dur
```

`init` crea `main.dur` y un README sin sobrescribir archivos existentes.
`check` valida sintaxis, cálculos e invariantes sin producir artefactos.

## 4. Emite los archivos

```sh
./target/release/durero mi-documento/main.dur --out mi-documento/out
```

El directorio `mi-documento/out/` contiene `main.pdf` y `main.html`. Si una
condición de `assert` no se cumple, Durero informa el diagnóstico y no deja un
PDF como si los valores fueran válidos.

## 5. Personaliza

Edita `mi-documento/main.dur`: cambia el título, agrega secciones y modifica
los valores del bloque `calc`. Conserva los contratos `assert`; son las
comprobaciones que impiden publicar resultados inconsistentes.

Comandos útiles:

```sh
./target/release/durero --help
./target/release/durero mi-documento/main.dur --check --stats
./target/release/durero mi-documento/main.dur --check --stats --timings --format json
./target/release/durero mi-documento/main.dur --html --out mi-documento/out
```

`--format json` emite el esquema versionado para `stats`/`timings`; `pdfinfo`
también admite este formato. Consulta el [contrato CLI 0.1](CLI-CONTRACT-0.1.md).

Para la sintaxis completa consulta [`SPEC.md`](SPEC.md); para instalar y compilar
el workspace desde cero, sigue exactamente los pasos de esta guía.
