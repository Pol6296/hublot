# Proxmox

Una ficha Proxmox abre la lista de las máquinas virtuales y los contenedores del servidor o del clúster, sin pasar por el navegador.

![Las máquinas de un clúster Proxmox](../img/es/proxmox.png)

## Crear la ficha

1. **+ Nueva › Proxmox**.
2. Host: la dirección de un nodo. Si no indicas puerto, se añade el 8006.
3. Usuario: con su dominio, como `root@pam`. Sin dominio, se usa `@pam`.
4. Contraseña: guardada en la bóveda o vinculada a Bitwarden.

Con un **token de API**, el usuario es `hublot@pve!nom-du-jeton` y la contraseña es su secreto. La lista y las acciones funcionan, pero las consolas no: Proxmox no admite tokens en ellas. La interfaz web pedirá iniciar sesión.

La **autenticación en dos pasos** por código (TOTP) se pide en la pestaña.

## Certificado

Proxmox suele tener un certificado autofirmado. En ese caso, Hublot muestra su huella SHA-256 y no envía nada antes de que lo aceptes. La huella se guarda en la ficha. Si el certificado cambia, Hublot se detiene y te avisa.

Para comparar, en el servidor: `openssl x509 -in /etc/pve/local/pve-ssl.pem -noout -fingerprint -sha256`.

## La lista

- Se vuelve a leer cada 15 segundos cuando la pestaña está visible.
- La dirección de una VM viene del agente invitado QEMU: sin él, queda vacía. La de un contenedor se lee directamente.
- **Doble clic**: abre la ficha RDP o SSH de la máquina, reconocida por su dirección o su nombre en la misma carpeta.
- Una ficha que se parece pero está en otra carpeta se propone en el clic derecho, nunca se abre por sí sola: dos clientes pueden tener la misma dirección.

## Crear las fichas

**Crear las fichas…** muestra las máquinas que no tienen ficha. Para Windows se propone RDP, para el resto SSH. Marca, elige la carpeta y crea.

![Creación de las fichas que faltan](../img/es/creer-fiches.png)

## Consola

**Consola** muestra la pantalla de la máquina, aunque su red esté averiada. Se abre en navegación privada: no queda nada en el historial.

## Interfaz web

El botón **Interfaz web** abre la página de Proxmox, con la sesión ya iniciada.

## Arrancar, apagar, reiniciar

Cada acción pide confirmación, y Hublot sigue la operación hasta el final.

- **Apagar correctamente** y **Reiniciar** pasan por el sistema de la máquina.
- **Forzar apagado** equivale a desenchufarla. Resérvalo para una máquina bloqueada.

## Instantáneas

![Las instantáneas de una máquina](../img/es/snapshots.png)

Puedes crearlas, volver a ellas o eliminarlas. El nombre empieza por una letra y solo admite letras, cifras, `-` y `_`.

> Una instantánea no es una copia de seguridad. Restaurar borra definitivamente todo lo que ha cambiado desde entonces.

## Permisos necesarios

| Para | Permisos de Proxmox |
|---|---|
| Ver la lista | `VM.Audit`, `Sys.Audit`, `Datastore.Audit` (el rol `PVEAuditor` los tiene) |
| Leer la dirección de una VM | `VM.Monitor`, o `VM.GuestAgent.Audit` desde Proxmox 9 |
| Abrir una consola | `VM.Console` |
| Arrancar y apagar | `VM.PowerMgmt` |
| Instantáneas | `VM.Snapshot` y `VM.Snapshot.Rollback` |

Con una cuenta limitada a la lectura, Hublot muestra la lista y el servidor rechaza lo demás.

> Esta parte se ha probado en servidores simulados. Haz tu primera prueba en una máquina sin riesgo. Consulta [qué se ha probado](fiabilite.md).
