# Sitio documental estático

El sitio se genera con el ejecutable Durero desde las fuentes `.dur` versionadas
en [`site-src/`](site-src/). El generador añade una navegación común y búsqueda
local básica; no requiere fuentes, scripts, estilos ni imágenes de terceros.

## Construir y comprobar

Desde la raíz del repositorio, con Rust/Cargo y la dependencia Ábada preparada
como indica [`QUICKSTART.md`](QUICKSTART.md):

```sh
python3 tools/build-docs-site.py
```

La herramienta compila cada página con Durero, comprueba enlaces y recursos
locales, genera dos copias limpias y exige que sus hashes coincidan. La salida
lista para servir queda en `target/docs-site/`; no se versionan los archivos
compilados. Para elegir otra ubicación bajo `target/`:

```sh
python3 tools/build-docs-site.py --output target/site-preview
```

`bash tools/check-all.sh` vuelve a construir y validar el sitio. Los enlaces entre
páginas y fragmentos se comprueban contra los archivos HTML generados; el build
falla si detecta recursos externos o páginas enlazadas que no existen.

## Fuentes

Cada `.dur` de `site-src/` produce una página HTML independiente. `index.dur`
funciona como índice, y el generador incorpora un control de búsqueda que filtra
páginas por título y contenido en el navegador. Las páginas emitidas por Durero
incluyen CSS embebido y funcionan sin conexión. Para cambiar navegación o
contenido, edita las fuentes `.dur` y regenera; no edites a mano `target/docs-site/`.

## Publicación con GitHub Pages

En push a `main`, el job de pruebas adjunta `target/docs-site/` como artefacto de
Pages solo después de las compuertas verdes. Un job separado lo despliega y
espera tanto `test` como la matriz de toolchains; los pull requests y tags no
publican el sitio. El enlace de despliegue aparece en el entorno `github-pages`
de la ejecución de Actions.

El job de despliegue solo recibe `pages: write` e `id-token: write` para OIDC;
no hace checkout, no usa secretos ni tiene `contents: write`. Para habilitar el
primer despliegue, una persona con permisos de administración debe seleccionar
**Settings → Pages → Build and deployment → Source: GitHub Actions** y revisar
las protecciones del entorno `github-pages`. El workflow no cambia esos ajustes
remotos.

El contenido es una guía de orientación. Las referencias completas versionadas
(`SPEC.md`, `VERSIONING.md`, `COMPATIBILITY.md`, `MIGRATION-0.1.md` y
`DIAGNOSTICS.md`) siguen siendo las fuentes normativas del repositorio.
