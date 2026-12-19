# Medición de compilación en frío (ING-18)

La compuerta `cold-build` mide `cargo build --workspace --locked --offline` en
`ubuntu-latest` con Rust **1.85.1** y Ábada en el commit fijado por el proyecto.
Cada una de las tres ejecuciones obtiene un `CARGO_TARGET_DIR` y un `CARGO_HOME`
nuevos; `CARGO_INCREMENTAL=0`, sin paso `actions/cache` y sin descargas de Cargo.
El checkout, instalación del toolchain y clon de Ábada quedan fuera del tiempo
medido; la compilación de todos los crates del workspace queda dentro.

`tools/bench-cold-build.py` registra duración por ejecución, mediana, máximo,
versión de rustc y host en `$CARGO_TARGET_DIR/cold-build-report.md` (por defecto,
`target/cold-build-report.md`). CI conserva ese reporte como artefacto
`durero-cold-build-report`, incluso si se supera el umbral. Los scripts y
workflows admiten un `CARGO_TARGET_DIR` personalizado; el job
`target-dir-smoke` ejecuta las compuertas con un directorio temporal y verifica
que binarios y reportes se escriban allí.

## Criterio aprobado

Cada build debe acabar antes de **120.000 ms**; la compuerta exige que el máximo
de las tres ejecuciones sea estrictamente menor que dos minutos. Un build que
falle o exceda el límite deja el job rojo. Las conclusiones sobre rendimiento se
toman de la ejecución de CI en `ubuntu-latest`; una medición local no sustituye
ese resultado.

## Muestra local de desarrollo

En el entorno Linux de trabajo, sobre el commit base `a9ee0c9`, con rustc
1.85.1 y tres pares independientes de `CARGO_HOME`/`CARGO_TARGET_DIR`, el build
offline midió 7.877 s, 7.689 s y 7.655 s (mediana 7.689 s; máximo 7.877 s).
Supera el umbral localmente, pero este entorno no es `ubuntu-latest`; **no
sustituye ni cierra el gate de CI**. La evidencia normativa para la fase es el
artefacto generado por el job `cold-build`.

Las optimizaciones solo se introducirán si mejoran el build normal y no
debilitan tests, determinismo, seguridad ni el perfil de release. No se
reutilizan los resultados de QA-13 (tiempo de emisión) ni REN-05 (benchmarks del
binario release): miden procesos distintos.
