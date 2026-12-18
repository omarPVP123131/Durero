# Plantillas de inicio para usuarios

Tres documentos `.dur` pequeños para comenzar sin inventar la estructura desde
cero. Primero crea el proyecto y luego elige una fuente de este directorio:

```sh
durero init mi-documento
cp plantillas/informe/main.dur mi-documento/main.dur
durero check mi-documento/main.dur
durero mi-documento/main.dur --out mi-documento/out
```

`cp` reemplaza el documento inicial que creó `durero init`; hazlo solo cuando
quieras sustituirlo. También puedes copiar un `main.dur` a una carpeta vacía sin
usar `init`. Las opciones son:

| Plantilla | Para empezar con |
|---|---|
| [`informe/`](informe/main.dur) | informe narrativo general |
| [`articulo-academico/`](articulo-academico/main.dur) | trabajo con perfil APA |
| [`presupuesto/`](presupuesto/main.dur) | cálculo financiero con interpolación y contratos |

Personaliza título, autor, fecha, secciones y datos antes de distribuir. Las
plantillas son ejemplos, no certifican conformidad con una norma editorial o
fiscal. Los ejemplos y esta guía se distribuyen con las mismas licencias que
Durero: [MIT](../LICENSE-MIT) o [Apache-2.0](../LICENSE-APACHE).

La CI ejecuta `durero check` y genera PDF y HTML para cada fuente. Ejecuta
`bash tools/check-starter-templates.sh` desde la raíz para repetir esa prueba.
