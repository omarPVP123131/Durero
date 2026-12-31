# Inicio rápido

Esta guía lleva desde el clon hasta un PDF y un HTML verificados. Durero integra
Ábada mediante el ejecutable oficial fijado por target y SHA-256 en
[`tools/abada-assets.lock.json`](../tools/abada-assets.lock.json); no clona ni
compila el repositorio fuente de Ábada.

## 1. Requisitos

- Rust 1.85.1 o posterior compatible y Cargo (`rustc --version`, `cargo --version`).
- Python 3 para descargar/verificar el ejecutable fijado.
- Conexión HTTPS para instalar Ábada la primera vez.
- Para imágenes opcionales, ImageMagick; los ejemplos principales no lo requieren.

## 2. Clona, instala Ábada y compila

```sh
git clone https://github.com/omarPVP123131/Durero.git Durero
cd Durero
python3 tools/install-abada.py --target auto --dest "$HOME/.cache/durero/abada"
export DURERO_ABADA_BIN="$HOME/.cache/durero/abada/abada_checker"
cargo build --release --locked -p durero-cli
```

En Windows, ejecuta `python tools/install-abada.py --target auto --dest "$HOME/.cache/durero/abada"`
y define en PowerShell:

```powershell
$env:DURERO_ABADA_BIN = "$HOME\.cache\durero\abada\abada_checker.exe"
cargo build --release --locked -p durero-cli
```

El instalador valida SHA-256 antes de extraer el ejecutable y deja
`abada-release.json` con versión, target y procedencia. También puedes colocar
`abada_checker` junto a `durero`; si no se define `DURERO_ABADA_BIN`, la CLI
busca primero ese ejecutable hermano y luego `PATH`.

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

## 5. Binarios y plataformas

Los assets de la [GitHub Release](https://github.com/omarPVP123131/Durero/releases)
incluyen Durero y su `abada_checker` compañero para Linux x86_64, Windows x86_64
y macOS Apple Silicon arm64. Cada archivo declara su SHA-256; cada paquete nativo
incluye `abada-release.json` con el checksum del checker fijado. Se verifica cada
SHA-256 contra `SHA256SUMS.txt`. No se publica macOS Intel: upstream no ofrece ese target en la release fijada
de Ábada.

## 6. Personaliza

Edita `mi-documento/main.dur`: cambia el título, agrega secciones y modifica
los datos de ejemplo. Consulta [`SPEC.md`](SPEC.md), [`TEMPLATES.md`](TEMPLATES.md)
y [`TEMPLATE-DESIGN.md`](TEMPLATE-DESIGN.md).
