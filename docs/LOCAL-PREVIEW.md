# Vista previa local con `durero serve`

Desde la raíz del proyecto, compila Durero y ejecuta:

```sh
cargo build -p durero-cli
./target/debug/durero serve documento.dur
```

Abre la URL `http://127.0.0.1:4173` que imprime el programa. El documento se
verifica y se genera como HTML; al guardar cambios, el servidor vuelve a
compilar y la página abierta se recarga automáticamente. Si el documento no
compila, el preview muestra el estado de error, los diagnósticos aparecen en la
terminal y una compilación posterior correcta restaura el documento.

Opciones disponibles:

```text
durero serve <archivo.dur> [--port <0..65535>] [--interval <50..60000>] [--out <directorio>]
```

El puerto predeterminado es `4173`; `--port 0` solicita uno libre y la URL
impresa indica el puerto asignado. La comprobación de cambios usa un intervalo
de 250 ms por defecto. Sin `--out`, los artefactos temporales van a
`$TMPDIR/durero-serve-<pid>`.

## Límites de acceso

- El socket se enlaza **solo a `127.0.0.1`**; no se admite una opción para
  exponerlo en la red local o pública.
- Solo se sirven `GET /` y `GET /__durero/status`; rutas y métodos distintos se
  rechazan. El servidor no es un servidor de archivos y no lee rutas enviadas
  por el cliente.
- Los encabezados `Host` que no identifiquen `localhost`, `127.0.0.1` o `[::1]`
  se rechazan. No se habilita CORS.
- Es una vista previa de desarrollo, no un servicio de publicación ni una
  frontera de seguridad para documentos que contengan HTML activo.

## Prueba de integración

Desde la raíz del repositorio:

```sh
bash tools/check-serve.sh
```

La prueba ejecuta el binario en un directorio temporal y valida render inicial,
recarga, error y recuperación, además del rechazo de Host/rutas no permitidos.
