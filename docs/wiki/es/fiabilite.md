# Qué se ha probado, y sobre qué

Esta página separa lo que ha funcionado en equipos reales de lo que solo se ha probado en servidores **simulados**. Una prueba simulada verifica las respuestas descritas en la documentación del fabricante. No demuestra que tu versión responda igual.

| Función | Pruebas automáticas | Servicio real |
|---|---|---|
| Proxmox VE | Servidor simulado | **Nunca probado** |
| vCenter | Servidor simulado | **Nunca probado** |
| ESXi solo | Servidor simulado | **Nunca probado** |
| Hyper-V | Host simulado | **Nunca probado** |
| Veeam Backup & Replication | Servidor simulado | **Nunca probado** |
| NAS Synology y QNAP | Páginas de inicio de sesión imitadas | **Nunca probado** |
| iLO e iDRAC, página web | Páginas de inicio de sesión imitadas | **Nunca probado** |
| iLO e iDRAC, estado del hardware | Tarjetas simuladas | **Nunca probado** |
| SSH, SFTP, saltos y túneles | Servidor SSH de prueba, en este PC | Ningún equipo real |
| Rendimiento de un servidor | Windows: este PC. Linux: servidor SSH de prueba | **Nunca probado** a distancia |
| VNC | Servidor de prueba, en este PC | Ningún equipo real |
| Telnet | Servidor simulado, en este PC | **Nunca probado** |
| Puerto serie | Puerto simulado, y puerto ausente de este PC | **Nunca probado** |
| RDP en una pestaña | Puerto cerrado, teclado y cursor, sin escritorio remoto | Ningún servidor RDP en las pruebas |
| OpenVPN | OpenVPN GUI falso, y túnel aislado entre dos programas de este PC | Ninguna VPN de cliente, ninguna orden dada al OpenVPN GUI real |
| Importación de RDM, mRemoteNG | Archivos ficticios | Ningún archivo real de mRemoteNG |
| Importación de KeePass | Bases ficticias y bases de prueba públicas de KeePassXC | Ninguna base personal |
| Windows Hello | Firmante simulado | **Nunca probado** |
| Copia de seguridad, restauración, libreta cifrada | Archivos ficticios, en la aplicación | Solo carpetas de este PC |

## Fallos simulados

Para Proxmox, vCenter, ESXi y Veeam, las pruebas cubren también:

- el servidor inaccesible, demasiado lento o cortado a mitad;
- una página de error en lugar de la respuesta esperada, una respuesta vacía o incompleta;
- una contraseña rechazada, una cuenta sin permisos, una sesión caducada, un código de autenticación en dos pasos;
- un certificado desconocido o cambiado.

Tras una contraseña rechazada, Hublot **nunca reintenta por su cuenta**: la vuelve a pedir.

## Primera prueba en un servidor real

1. Usa una cuenta de **solo lectura**.
2. Abre la ficha y compara la lista con la interfaz del fabricante.
3. Prueba las acciones (arrancar, instantánea…) en una máquina sin riesgo.
4. Si hay alguna diferencia, **menú › Registro técnico** conserva el mensaje, sin contraseñas.
