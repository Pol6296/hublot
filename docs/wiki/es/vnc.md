# VNC y PowerShell

## VNC

La pantalla remota se muestra en una pestaña, con el ratón, el teclado y el portapapeles.

- Protocolo RFB 3.3 a 3.8, codificaciones Raw, CopyRect y Zlib.
- Autenticación: ninguna o contraseña VNC. Los servidores que imponen otro método se rechazan con un mensaje.
- Puerto predeterminado: 5900.

> VNC no cifra la sesión. Resérvalo para la red local o una VPN.

## PowerShell remoto

La pestaña abre una sesión `Enter-PSSession` con el host, en un terminal.

- El host debe aceptar la administración remota (WinRM). En el servidor, `Enable-PSRemoting` la activa.
- Fuera de un dominio, Windows puede exigir que el host figure en `TrustedHosts` en tu PC.
- PowerShell pide la contraseña él mismo: Hublot solo le da el usuario.

## Apertura externa

**Ajustes › Conexiones › Comandos de apertura externa** admite un programa y sus argumentos, con `{host}`, `{port}` y `{user}`. Se ejecuta sin shell. Un campo vacío mantiene la apertura habitual.
