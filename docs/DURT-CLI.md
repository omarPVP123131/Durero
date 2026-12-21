# Preflight de plantillas `.durt` desde la CLI

> Alcance implementado en Sprint 12. El archivo se carga y valida, pero sus
> tokens todavía no cambian la composición HTML/PDF; esa aplicación se implementa
> en los Sprints 13–14. La validación binaria/subconjunto de fuentes y la copia
> final a los activos HTML quedan para Sprint 15.

## Uso

```sh
durero informe.dur --template-file marca.durt --out salida
# Comprueba documento, plantilla y activos sin emitir archivos ni crear el destino
durero check informe.dur --template-file marca.durt --out salida
```

`--template-file` acepta un archivo `.durt` y es opcional. Sin la opción se
conserva el comportamiento de las plantillas integradas. No cambia la fuente
`.dur`, no activa una carga implícita y no se combina con `--epub`.

La ruta de `marca.durt` se resuelve desde el directorio de trabajo actual. Las
rutas declaradas en claves `font.*` se resuelven desde el directorio canónico que
contiene el archivo `.durt`. Los separadores `/` y `\\` se normalizan. Los
activos deben quedar dentro de esa raíz; symlinks que resuelven fuera se
rechazan.

## Preflight y errores

La CLI lee el `.durt` con un máximo de 64 KiB, exige UTF-8 y aplica el esquema,
los rangos y diagnósticos localizados del crate `durero-template`. Antes de
parsear/sintetizar/verificar el `.dur` o crear el destino, resuelve los activos
locales declarados. Solo admite rutas relativas locales `.ttf`/`.otf`, archivos
regulares, hasta 8 MiB por activo y hasta 32 MiB acumulados. Activos repetidos
se leen una sola vez. No sigue una referencia de activo a una URL ni permite
traversal fuera de la raíz.

Un `.durt` o activo inválido devuelve error y conserva los artefactos previos;
no deja HTML/PDF nuevos ni crea el directorio de salida. `--check` ejecuta el
mismo preflight completo y no crea el directorio de salida. Los destinos HTML y
PDF se preparan en un directorio de staging antes de publicarse; ante errores de
preparación se restaura el contenido anterior.

**Límite deliberado:** en Sprint 12 no se inspeccionan firmas/tablas de fuentes,
`OS/2.fsType`, licencia, symlinks internos tras la carga ni permiso de
embedding. El parser y el preflight solo verifican la ruta local, tipo de archivo
y límites de lectura; no uses esta etapa como garantía de que una fuente sea
válida o utilizable. Esa validación corresponde a Sprint 15.
