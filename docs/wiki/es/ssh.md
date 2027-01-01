# SSH y archivos (SFTP)

Hublot tiene su propio cliente SSH: el terminal y la transferencia de archivos pasan por una sola conexión, sin programas externos.

## Primera conexión a un servidor

Hublot muestra la huella del servidor **antes** de enviar la contraseña. Compárala si puedes y pulsa **Confiar y continuar**. Se guarda en `%USERPROFILE%\.ssh\known_hosts`, el archivo de OpenSSH.

Si la clave de un servidor conocido ha cambiado, la conexión se rechaza. Después de una reinstalación, elimina la antigua con `ssh-keygen -R nom-du-serveur`.

## Orden de autenticación

1. La contraseña de la ficha, de la cuenta compartida o de Bitwarden.
2. Tus claves `id_ed25519`, `id_ecdsa` e `id_rsa`, en `%USERPROFILE%\.ssh`. Su frase de contraseña se pide si hace falta.
3. Escribirla a mano, tres intentos como máximo.

Las preguntas del servidor, como un código de un solo uso, aparecen en la pestaña.

## Terminal

- Selecciona con el ratón y Ctrl+C copia. Sin selección, Ctrl+C interrumpe el programa remoto.
- La rueda sube por el historial. En `less` o `vim`, envía flechas.
- Ctrl+Mayús+K abre la paleta de Hublot.
- `exit` cierra la pestaña, salvo si hay una transferencia de archivos en curso.
- Tras un corte de red, Hublot se [reconecta solo](rdp.md), cinco veces como máximo. El programa remoto, en cambio, se pierde: usa `tmux` o `screen` para conservarlo.

## Comandos guardados

Encima del terminal aparece un botón por cada comando. **Un clic lo ejecuta al momento.** Se configuran en **Ajustes › Conexiones › Comandos SSH** y valen para todos los servidores.

> No escribas una contraseña en un comando: la libreta no está cifrada.

## Enviar un comando a varios servidores

1. Abre las sesiones SSH y haz clic en el icono de las capas, encima de un terminal.
2. Teclea el comando o elige uno guardado y marca los servidores.
3. **Continuar** muestra el comando y la lista. **Ejecutar** lo envía, con Intro.

![La confirmación antes del envío a varios](../img/es/groupee.png)

Cada terminal debe estar esperando un comando: en `vim` o en un menú, el texto se escribiría ahí. Una sesión que se haya cortado entretanto no recibe nada.

## Pasar por otro servidor

Para un servidor accesible solo desde otro, el bastión:

1. Crea una ficha SSH para el bastión y comprueba que se abre.
2. En la ficha del servidor oculto, elige el bastión en **Pasar por**.

| Tipo | Qué hace Hublot |
|---|---|
| SSH | Abre la sesión dentro de la del bastión |
| RDP | Enlaza un puerto de este PC con el servidor, a través del bastión |
| Página web | Toda la página pasa por el bastión, que también resuelve los nombres internos |

- La dirección de la ficha es la que se ve **desde el bastión**.
- Se verifica la clave de cada servidor, y cada pregunta dice qué servidor la hace. El propio bastión puede pasar por otro.
- Si el bastión es inaccesible o se ha eliminado, la conexión falla. Hublot nunca lo intenta en directo.
- En RDP, Windows avisa de que no se ha verificado la identidad del servidor: su certificado no lleva la dirección del túnel.
- La ficha se abre siempre en Hublot. VNC, PowerShell, Proxmox y vCenter no pasan por un host de salto, ni tampoco una ficha RDP que tenga su propia puerta de enlace o que exija `mstsc`.

> Mientras la pestaña está abierta, los demás programas de este PC también pueden usar el puerto local del túnel, como con `ssh -L`. No es visible desde la red.

## Archivos

El botón **Archivos** abre un panel SFTP junto al terminal.

- **Doble clic**: abre una carpeta o descarga un archivo. También puedes teclear una ruta.
- **Enviar archivos…**: elígelos en tu PC. Hublot pregunta antes de sustituir.
- **Arrastrar desde el Explorador**: los archivos soltados en el panel van a la carpeta mostrada. Si los sueltas en el terminal, el panel se abre y Hublot pregunta adónde enviarlos. Las carpetas no se envían.
- **Clic derecho**: descargar, cambiar el nombre, copiar la ruta, eliminar.
- La eliminación es definitiva, y una carpeta debe estar vacía.

## Apertura externa

**Ajustes › Conexiones › Terminal** permite elegir entre Windows Terminal, `ssh.exe` y PuTTY. La contraseña nunca se pone en la línea de comandos: la pide el programa.
