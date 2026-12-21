# `durero-template`

Parser y validador local del formato declarativo `.durt` v1. No evalúa código,
no carga archivos y no participa todavía en el CLI ni en los renderizadores.

## API

```rust
use durero_template::{parse, Value};

let parsed = parse("marca.durt", "durt_version = 1\npage.width_pt = 612\n")?;
let template = parsed.validate().map_err(|diagnostics| {
    diagnostics.into_iter().map(|d| d.to_string()).collect::<Vec<_>>()
})?;
assert_eq!(template.get("page.width_pt"), Some(&Value::Number(612.0)));
# Ok::<(), Box<dyn std::error::Error>>(())
```

`parse_bytes` permite validar UTF-8 antes de construir el texto. Los errores
sintácticos y semánticos son `Diagnostic` con archivo, línea, clave opcional y
mensaje estable. `ParsedTemplate::validate` aplica esquema cerrado y devuelve
`Template`; los consumidores deben usar el modelo solo si la validación tuvo
éxito.

## Sintaxis y tokens

- Una asignación `clave = valor` por línea; `durt_version = 1` debe ser la
  primera asignación (se ignoran líneas vacías y comentarios previos).
- `#` inicia comentario fuera de una cadena entre comillas dobles.
- Cadenas solo admiten los escapes `\\` y `\"`; los demás se rechazan.
- Valores escalares: cadenas, `true`/`false`, números decimales finitos y listas
  de números entre corchetes.
- Claves ASCII, sensibles a mayúsculas, sin asignaciones duplicadas y dentro
  del esquema de `.durt` v1 descrito en RFC-0012. No hay secciones, interpolación,
  macros, objetos ni contenido ejecutable.

Claves aceptadas: `durt_version`, `extends`, `page.width_pt`,
`page.height_pt`, `page.margin_pt`, `palette.ink`, `palette.accent`,
`palette.background`, `palette.soft`, `palette.rule`, `layout.body.columns`,
`layout.body.gap_pt`, `layout.flow`, `font.body`, `font.heading`,
`font.caption`, `font.mono`, y `region.<id>.{rect_pt,role,columns,gap_pt}`.
Los perfiles permitidos son `article`, `magazine`, `apa`, `ieee`, `book`,
`slides`, `poster-a0`, `poster-a1`, `letter` y `memo`.

## Límites y alcance de seguridad

Se aplican 64 KiB por plantilla, 512 líneas, 1.024 bytes por línea, 256
asignaciones, 64 bytes por clave y 256 bytes por valor de texto. Los números
son finitos; dimensiones de página: 72–14.400 pt; márgenes no negativos que
deben dejar área útil; columnas: 1–8; gap: 0–144 pt; máximo 32 regiones. Los
rectángulos usan `[x, y, ancho, alto]`, deben estar dentro de la página y no
solaparse; se validan los roles `cover`, `header`, `body` y `footer`, colores y tokens de flujo.

Las rutas declaradas para fuentes se comprueban como rutas relativas locales
sin traversal, URL o prefijo absoluto, con extensión `.ttf`/`.otf`. **Este crate
no abre esas rutas ni valida contenido binario, tablas OpenType, licencia,
symlinks o permisos de embedding**; esas comprobaciones pertenecen al futuro
cargador de activos de RFC-0012 y deben completarse antes de usar la fuente.
`MAX_FONT_BYTES` documenta el límite contractual futuro de 8 MiB por archivo,
pero no implica que esta API haya leído o limitado un archivo fuente.

## Verificación

Desde la raíz del repositorio:

```sh
cargo test -p durero-template --locked
bash tools/check-all.sh
```

Los fixtures de `tests/fixtures/` cubren una plantilla válida y diagnósticos de
clave, duplicidad y geometría. El crate no tiene dependencias de runtime.
