# Registros

Hublot lleva dos registros: uno para las conexiones y otro para entender un problema.

## Registro de conexiones

**Menú › Registro de conexiones** muestra quién se ha conectado, cuándo y durante cuánto tiempo.

![El registro de conexiones](../img/es/journal.png)

- Cada línea indica el inicio, la duración, la ficha, la carpeta, la cuenta usada y el usuario de Windows.
- Filtra por carpeta, por periodo o por texto. Se calcula el total de las duraciones mostradas.
- **Exportar (CSV)** guarda las líneas mostradas: práctico para justificar una intervención.
- **Informe de intervención** crea una página para enviar al cliente, ver más abajo.
- Un clic en una línea abre la ficha, si todavía existe.

A tener en cuenta:

- Una sesión se anota cuando está realmente conectada, no cuando falla.
- Una conexión abierta fuera de Hublot también se anota, pero solo se puede seguir la duración de `mstsc`. Las demás indican «desconocida».
- El registro está en `journal.jsonl`. No contiene ninguna contraseña, pero no está cifrado.

## Informe de intervención

1. Elige la carpeta del cliente y después el periodo. La búsqueda también cuenta.
2. Haz clic en **Informe de intervención** y guarda la página. Se abre en tu navegador.
3. Envía el archivo, o haz clic en **Imprimir o guardar como PDF**.

El informe da las fechas, las duraciones, el nombre de las fichas y el usuario de Windows de cada conexión. No contiene direcciones ni cuentas. Léelo antes de enviarlo: los nombres de las fichas aparecen tal como los escribiste.

> **Tiempo de presencia**: dos conexiones abiertas a la vez por la misma persona cuentan una sola vez. Una conexión sin duración conocida no se cuenta, y el informe lo indica.

## Registro técnico

**Menú › Registro técnico** guarda lo que ocurre en Hublot: tus acciones, las conexiones, los errores y los fallos graves. Es el sitio donde mirar cuando algo no funciona.

![El registro técnico](../img/es/technique.png)

- El filtro **Errores y fallos graves** va directo al problema. **Sin clics** muestra lo que ha hecho Hublot.
- La búsqueda abarca el mensaje, la fecha y la hora.
- Un clic en una línea la copia. **Guardar una copia…** crea un archivo de texto con las líneas mostradas.
- Sus líneas siguen en francés sea cual sea el idioma elegido, salvo los mensajes mostrados en pantalla: así, un registro enviado para pedir ayuda se lee siempre igual.
- Cuando cierras Hublot, se anota cada paso: «Fermeture : enregistrement», «Fermeture : onglets»… Si Windows anuncia que Hublot dejó de funcionar, la última línea dice dónde.
- Si Hublot se ha cerrado bruscamente, te lo dice en el siguiente arranque, y el registro conserva la causa cuando se conoce.

| Tipo | Qué se anota |
|---|---|
| Acción | Clic en un botón, un menú o una casilla, comando de la paleta Ctrl+K |
| Info | Pestaña abierta o cerrada, conexión, guardado de la libreta, bóveda abierta o bloqueada, copia de seguridad |
| Aviso | Corte seguido de un nuevo intento, bóveda rechazada, cierre brusco |
| Error | Cualquier mensaje de error mostrado en pantalla |
| Fallo grave | Error interno de Hublot o de un componente de Windows, con su ubicación |

A tener en cuenta:

- El archivo es `hublot.log`, junto a `hublot.exe`. Al llegar a 2 MB pasa a ser `hublot-ancien.log` y empieza uno nuevo: 4 MB como máximo en total.
- Lo que tecleas nunca entra en él. Lo que parece una contraseña o un token en un mensaje se sustituye por `***`.
- Contiene nombres y direcciones de servidores, y no está cifrado. Revisa una copia antes de enviarla.
- Lo que pasa dentro de una sesión (comandos SSH, clics en el escritorio remoto) no se anota.
- Un corte de luz o un programa terminado por Windows no dejan causa: solo se señala el cierre brusco.
