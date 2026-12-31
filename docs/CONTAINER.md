# Imagen de Durero (ECO-05)

El repositorio incluye una construcción Docker reproducible para `linux/amd64`.
Fija Rust 1.85.1, las imágenes base OCI y el ejecutable oficial de Ábada por
target y SHA-256 en `tools/abada-assets.lock.json`. `tools/check-container.sh`
instala ese asset y lo verifica antes de crear el contexto. El `docker build`
se ejecuta con `--network=none`; Cargo compila Durero `--locked --offline` y la
imagen contiene ambos ejecutables más el manifiesto de procedencia de Ábada.

Requisitos locales: Docker con BuildKit, Python 3 y acceso HTTPS a GitHub para
bajar una vez el asset fijado. No se clona ni compila el repositorio fuente de
Ábada.

```sh
bash tools/check-container.sh
```

El checker prepara un contexto aislado, construye `durero:eco05` (o la etiqueta
indicada por `DURERO_CONTAINER_IMAGE`), valida durante el build la plantilla
`templates/report/main.dur` y comprueba `durero --version` dentro de la imagen.
No publica la imagen a un registry.

Ejemplo de uso con el directorio de entrada montado en solo lectura y la salida
persistida en el host:

```sh
mkdir -p out
docker run --rm \
  --user "$(id -u):$(id -g)" \
  -v "$PWD:/work:ro" \
  -v "$PWD/out:/out" \
  durero:eco05 main.dur --out /out
```

La imagen runtime no contiene Cargo ni las fuentes. El binario se ejecuta como
UID/GID no privilegiado `65532:65532` por defecto. El contexto contiene solo el
checkout Durero y el checker oficial fijado, sin rutas del host ni fuentes de
terceros.
