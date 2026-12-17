export const EXAMPLE_SCRIPT_NAME = "Convertir selección a MAYÚSCULAS";

export const EXAMPLE_SCRIPT_CODE = `// Copia el texto seleccionado, lo pasa a MAYÚSCULAS y lo reemplaza.
// Devuelve tu portapapeles original al terminar.

waitKeyUp("Ctrl");
waitKeyUp("Alt");

let guardado = clipboardSave();
clipboardSet("");
sendKeys("Ctrl+C");

let texto = clipboardWait(2000);
if texto != "" {
    sendText(upper(texto));
    sleep(200);
}

clipboardRestore(guardado);
`;
