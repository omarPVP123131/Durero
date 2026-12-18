# Durero para Visual Studio Code

Extensión ligera para archivos `.dur`: reutiliza la gramática TextMate y conecta
el LSP incluido con Durero para diagnósticos, autocompletado, ir a definición de
etiquetas y formato de documento (se puede vincular a guardado con `editor.formatOnSave`).

## Ejecutar en modo desarrollo

1. Compila Durero desde la raíz del repositorio (`cargo build -p durero-cli`).
2. Abre el repositorio en VS Code con esta carpeta como extensión de desarrollo:

   ```sh
   code --extensionDevelopmentPath="$PWD/editors/vscode" .
   ```

3. Si el ejecutable no está en `PATH`, configura `Durero: Server Path` en los
   ajustes de VS Code con la ruta absoluta a `target/debug/durero`.
4. Abre un `.dur`. Usa `Durero: Restart Language Server` si cambias la ruta.

No necesita publicar en Marketplace ni descargar dependencias npm. El runtime
inicia `durero lsp` como proceso hijo; el proceso no usa un shell para resolver
la ruta del ejecutable.

## Verificación en el repositorio

Desde la raíz:

```sh
bash tools/check-vscode-extension.sh
```

El verificador valida el manifiesto, recursos declarados, sintaxis JavaScript y
arranque/protocolo del LSP (initialize, diagnóstico y completion). No requiere
instalar VS Code ni conectarse a servicios externos.
