# Hyper-V

Una ficha Hyper-V abre la lista de las máquinas virtuales de un host Windows, sin página web ni programas que instalar.

![Las máquinas de un host Hyper-V](../img/es/hyperv.png)

> Solo se ha probado con un host **simulado**. Empieza con una máquina sin riesgo. Consulta [Qué se ha probado](fiabilite.md).

## Crear la ficha

1. **+ Nueva › Hyper-V**.
2. Host: el nombre o la dirección del servidor Hyper-V, sin puerto.
3. Usuario: `SRV-HV01\admin` para un host fuera del dominio; si no, una cuenta del dominio. Si está vacío, Hublot usa tu cuenta de Windows.

El host debe tener Windows Server 2012 o posterior. Los clústeres no se gestionan: crea una ficha por host.

## Lo que el host debe permitir

Hublot no cambia nada en el host. Si se rechaza la conexión, comprueba en el host:

| Mensaje | Qué comprobar |
|---|---|
| El host deniega el acceso | La cuenta está en los grupos «Administradores de Hyper-V» y «Usuarios COM distribuidos» |
| RPC (puerto 135) no responde | El firewall deja pasar «Instrumental de administración de Windows (WMI)» |
| No se puede verificar la cuenta | Host fuera del dominio: escribe el usuario como `SRV-HV01\admin` |
| Servicio detenido | El servicio de Hyper-V (`vmms`) está en ejecución |

Un [host de salto SSH](ssh.md) no sirve aquí: no transporta este tipo de enlace. Usa una VPN.

## La lista

- La dirección y el sistema de una máquina vienen de los servicios de integración de Hyper-V. Sin ellos, quedan vacíos.
- El doble clic, **Crear las fichas…** y el clic derecho funcionan como en [Proxmox](proxmox.md).
- Una máquina sin dirección conocida puede tener de todos modos su ficha: abre la consola a través del host.

## Consola

**Consola** muestra la pantalla de la máquina por RDP, a través del puerto 2179 del host, aunque su red esté caída. Una ficha de consola guardada se abre en `mstsc`, el Escritorio remoto de Windows.

## Iniciar, apagar, reiniciar

Cada acción pide una confirmación.

- **Apagar correctamente** y **Reiniciar** pasan por el sistema de la máquina, sin forzar: un trabajo sin guardar no se pierde.
- **Reiniciar** requiere un host con Windows Server 2016 o posterior. Hublot envía la orden, pero no ve cuándo termina.
- **Forzar apagado** equivale a desenchufar el equipo.

## Instantáneas

Hyper-V las llama también «puntos de control». Puedes crearlas, volver a ellas o eliminarlas. El tipo, con o sin memoria, es el que está configurado en la máquina.

> Una instantánea no es una copia de seguridad. Restaurarla borra definitivamente todo lo que ha cambiado desde entonces.
