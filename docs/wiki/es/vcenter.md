# vCenter y ESXi

Una ficha vCenter funciona como una ficha [Proxmox](proxmox.md): lista de máquinas, creación de fichas, consola, alimentación e instantáneas. El host puede ser un vCenter o un ESXi solo.

## Crear la ficha

1. **+ Nueva › vCenter**.
2. Host: `vcenter.domaine.lan` o la dirección de un ESXi.
3. Usuario: `administrator@vsphere.local`, o `root` para un ESXi.
4. Contraseña: en la bóveda o vinculada a Bitwarden.

## Diferencias con Proxmox

- Hublot usa la API SOAP de vSphere (`/sdk`), presente en vCenter y ESXi.
- La dirección, el nombre y el sistema vienen de VMware Tools. **Apagar correctamente** y **Reiniciar** también lo necesitan.
- El nombre de una instantánea es libre. Las instantáneas se muestran en árbol.
- **Consola**: en vCenter, se abre con un tique de un solo uso. En un ESXi, Hublot abre la página de la máquina en la interfaz web, donde inicias sesión.
- **Interfaz web**: se muestra la página de inicio de sesión de VMware, y Hublot puede rellenarla.

> Un ESXi con la licencia gratuita solo permite la lectura por la API: la lista se muestra, las acciones se rechazan.

## Permisos necesarios

| Para | Privilegios de vSphere |
|---|---|
| Ver la lista | El rol «Solo lectura» |
| Abrir una consola | Virtual machine › Interaction › Console interaction |
| Arrancar y apagar | Virtual machine › Interaction › Power on, Power off, Reset |
| Instantáneas | Virtual machine › Snapshot management |

> Esta parte se ha probado en servidores simulados. Haz tu primera prueba en una máquina sin riesgo. Consulta [qué se ha probado](fiabilite.md).
