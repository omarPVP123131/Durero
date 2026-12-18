# Imagen de Durero (ECO-05)

El repositorio incluye una construcción Docker reproducible para `linux/amd64`.
Fija Rust 1.85.1 y las imágenes base por digest OCI; Ábada se incorpora desde
el commit `4a9d8e1757f57e8d306d6c9ecc8cb60f5c85f6e8`. La compilación Cargo se
ejecuta en modo `--locked --offline` y el `RUN` de build no tiene red.

Requisitos locales: Docker con BuildKit, Git y acceso a GitHub para descargar
una sola vez el commit exacto de Ábada si no está disponible en `../abada-src`.
El contenido descargado se valida contra su SHA antes de crear el contexto; la
construcción de la imagen no descarga dependencias.

```sh
bash tools/check-container.sh
```

El checker prepara un contexto aislado, construye `durero:eco05` (o la etiqueta
indicada por `DURERO_CONTAINER_IMAGE`), valida durante el build la plantilla
`plantillas/informe/main.dur` y comprueba `durero --version` dentro de la imagen.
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
UID/GID no privilegiado `65532:65532` por defecto. No se montan rutas del host
durante el build; el script solo copia el checkout Durero y el árbol de Ábada
fijado a `target/eco05-context`.
