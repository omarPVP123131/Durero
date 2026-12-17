# Corpus malformado de `.dur` (QA-04)

Cada `.dur` debe fallar de forma controlada. La primera línea declara los
fragmentos esperados del diagnóstico (`% espera: D0900` o un código y nombre de
contrato); las fixtures cubren errores de sintaxis y validación semántica.

Ejecuta `bash tools/check-malformed-corpus.sh`. El gate ejecuta cada fixture con
un límite temporal, exige el diagnóstico declarado, rechaza panics y confirma
que un documento inválido no emite PDF ni HTML. Añade casos aquí y mantiene la
cabecera `% espera:` como contrato ejecutable.
