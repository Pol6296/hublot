# Bitwarden

Hublot puede tomar las credenciales de tu bóveda de Bitwarden, con el programa oficial `bw`.

## Puesta en marcha

1. Instala la CLI de Bitwarden (`bw.exe`).
2. Inicia sesión con tu cuenta una vez, en un terminal: `bw login`.
3. En **Ajustes › Contraseñas › Bitwarden**, indica dónde está `bw.exe` si no se encuentra solo y pulsa **Desbloquear…**.
4. En una ficha, elige el elemento que quieres vincular.

## Qué aporta el elemento vinculado

| Tipo de ficha | Efecto |
|---|---|
| RDP, SSH, VNC | Usuario y contraseña al conectar, con prioridad sobre la bóveda de Hublot |
| Proxmox, vCenter | Usuario y contraseña del hipervisor |
| Web, iLO, iDRAC | Relleno automático, si la dirección de la página corresponde a un URI del elemento |
| PowerShell | Usuario; la contraseña se copia durante 30 segundos |

## Seguridad

- La contraseña maestra de Bitwarden y la clave de sesión permanecen en memoria. Nunca están en el disco ni en una línea de comandos.
- El bloqueo es automático tras el plazo elegido. `0` lo desactiva.
- La ficha solo guarda el identificador del elemento, nunca su contenido.
