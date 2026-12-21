# RFC 0012 — Plantillas personalizadas para PDF y HTML

- Estado: Borrador · Fecha: 2026-12-17 · Autor: mantenedor · Fase(s): PLA-24
- Versión objetivo: v0.2.0

## Motivación

Durero ofrece perfiles editoriales integrados y opciones limitadas de tema,
geometría y margen. Hoy no existe un contrato para que una persona defina una
identidad visual reutilizable que se aplique de forma coherente al PDF y al
HTML. La guía de diseño lo declara expresamente y el roadmap registra esta
necesidad como PLA-24.

La capacidad debe conservar el principio del proyecto: verificar el documento
antes de emitirlo y producir salidas semánticamente coherentes, sin ejecutar
código arbitrario del archivo de estilo.

## Alcance (y lo que queda fuera)

### Dentro

- Definir una plantilla declarativa, versionada y cargable desde un archivo
  externo al documento `.dur`.
- Aplicarla a las salidas PDF y HTML usando el mismo conjunto de tokens y reglas
  de precedencia.
- Permitir una personalización amplia: geometría y márgenes; paleta; tipografía
  y escala; espaciado; títulos y encabezados; párrafos y listas; tablas, figuras,
  captions, notas y elementos de página como folios/cornisas, dentro de lo que
  soportan los renderizadores.
- Conservar las plantillas integradas como perfiles base y opción de respaldo.
- Rechazar campos desconocidos, duplicados, inválidos o fuera de rango con un
  diagnóstico localizado; no emitir archivos parciales si la plantilla falla.
- Documentar y probar el mismo caso personalizado tanto en PDF como en HTML.

### Fuera

- Código ejecutable, macros, plugins, JavaScript o plantillas HTML arbitrarias.
- Cambios a la gramática `.dur` v1.1 o una sintaxis de estilos incrustada en sus
  fuentes. La carga se propone desde la CLI para no cambiar el lenguaje.
- Prometer igualdad de bytes o maquetación entre PDF y HTML; se comparte la
  intención visual y los tokens, no los motores de composición.
- Diseñar libremente nuevos algoritmos de paginación o estructuras de documento;
  la plantilla ajusta la presentación de los elementos semánticos existentes.
- EPub en esta primera entrega; se puede añadir después usando el mismo contrato.

## Diseño propuesto

### Archivo y carga

- Usar un archivo aparte con extensión propuesta `.durt` (Durero Template), no
  `.dur`, para que no se confunda con una fuente del lenguaje.
- La primera línea declara la versión de esquema; el resto usa una gramática
  declarativa pequeña, tipada y estricta, sin dependencia de código ejecutable.
  Sintaxis concreta y política de fuentes externas quedan pendientes de revisión
  antes de aceptar la RFC.
- Cargarlo explícitamente con `durero documento.dur --template-file marca.durt`.
  La ruta se resuelve desde el directorio de trabajo; mensajes y errores
  identifican el archivo de plantilla. No se busca ni carga contenido implícito.
- La plantilla elige un perfil base (`article`, `magazine`, `apa`, `ieee`,
  `book`, `slides`, `poster-a0`, `poster-a1`, `letter` o `memo`) y sobreescribe
  tokens de presentación permitidos. Si no se indica archivo, las salidas y
  defaults actuales permanecen sin cambios.

### Precedencia y renderizado

1. Parámetros del perfil base declarado en `.dur` (o el perfil por defecto).
2. Tokens definidos por el archivo `.durt`.
3. Flags de CLI explícitos (`--page-size`, `--margin` y `--theme`) cuando se
   proporcionen; un valor implícito por defecto no debe borrar una personalización.

El modelo de tokens alimenta ambos renderizadores. HTML genera CSS desde valores
validados; PDF los traduce a sus primitivas existentes. Un token no puede tener
semántica distinta según el backend. Si alguna propiedad no puede representarse
en uno de los dos formatos, el validador debe rechazarla o declarar claramente
su fallback, nunca ignorarla en silencio.

El contrato inicial cubre propiedades de diseño, no plantillas de marcado. El
uso de fuentes TTF/OTF suministradas por el usuario requiere cerrar primero cómo
se validan, incrustan en PDF y referencian de forma segura en HTML; no se asume
soporte hasta que las pruebas lo demuestren.

## Compatibilidad

- La sintaxis `.dur` v1.1 no cambia: el estilo es un archivo externo seleccionado
  por CLI, no una nueva keyword.
- La CLI suma una opción. Sin `--template-file`, el comportamiento previo debe
  conservarse, incluyendo bytes deterministas cuando corresponda.
- El formato `.durt` obtiene su propio número de esquema y política de
  compatibilidad; una versión futura de Durero debe validar explícitamente las
  versiones que entiende.
- La capacidad se propone para `v0.2.0`: `docs/VERSIONING.md` reserva los parches
  `0.1.x` para correcciones compatibles, no para una nueva superficie pública.
- La plantilla es entrada no confiable: el parser limita tamaño, profundidad,
  cantidades y rangos numéricos; no lee rutas fuera de las permitidas ni ejecuta
  contenido. La salida falla antes de escribir artefactos si la validación falla.

## Alternativas consideradas

- **CSS solo para HTML:** no satisface la salida PDF y permitiría divergencia
  entre formatos.
- **Opciones dentro de `.dur`:** sería cómodo por documento, pero amplía el
  lenguaje congelado y mezcla contenido con presentación.
- **Plantillas HTML/PDF arbitrarias o scripts:** ofrecen libertad máxima, pero
  duplican contratos, complican la seguridad y rompen la verificación uniforme.
- **Solo más flags CLI:** sirve para ajustes puntuales, no para definir y
  reutilizar una identidad visual amplia.
- **Depender de un formato de terceros sin evaluar:** simplifica el parser, pero
  puede introducir dependencias de runtime o romper el build offline sin crates.io;
  decidirlo requiere evidencia de MSRV, licencia, seguridad y build reproducible.

## Plan de pruebas

- Parser: esquema válido, comentarios/espacios según gramática final, claves
  desconocidas/duplicadas, valores malformados, tamaños/rangos, archivo truncado,
  UTF-8 inválido y límites de tamaño.
- Compatibilidad: compilar los mismos ejemplos sin `.durt` y demostrar que
  conservan el comportamiento anterior; probar precedencia base → archivo → CLI.
- PDF/HTML: fixture de marca con paleta, jerarquía tipográfica, geometría,
  encabezados/pies, tablas y figuras; verificar tokens semánticos en el CSS y
  estructuras/medidas de PDF mediante los validadores del proyecto.
- Rechazo: plantilla inválida produce diagnóstico y no deja PDF/HTML parciales.
- Determinismo: dos compilaciones con el mismo documento, plantilla y fuentes
  producen resultados repetibles en el mismo target.
- Integración nativa Linux, Windows y macOS; `check-all`, cobertura, Clippy,
  formato, documentación y validación PDF en CI.

## Criterios de aceptación

- Un ejemplo documentado crea un estilo propio en un archivo externo y lo aplica
  explícitamente al mismo `.dur`.
- PDF y HTML reflejan la misma intención visual para todas las propiedades
  declaradas como compartidas.
- Sin archivo personalizado, las plantillas integradas conservan su
  comportamiento; un archivo inválido no produce salida parcial.
- Se documentan sintaxis, límites, precedencia, errores, instalación de activos
  (si se aceptan fuentes externas) y migración.
- CI valida fixtures de plantilla en Linux, Windows y macOS y mantiene build
  offline reproducible según la política del proyecto.

## Preguntas abiertas para revisión

1. ¿Debe `.durt` permitir cargar archivos TTF/OTF en `v0.2.0`, o se limita
   inicialmente a las familias de fuente que ya soporta el PDF?
2. ¿La primera versión debe incluir plantillas de portada/columnas propias, o
   personaliza exhaustivamente los tokens de un perfil base sin inventar nuevos
   algoritmos de composición?
3. ¿Se mantiene el parser sin dependencias externas o se acepta una dependencia
   de formato solo si supera los gates offline, MSRV, licencia y seguridad?
