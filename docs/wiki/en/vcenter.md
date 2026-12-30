# vCenter and ESXi

A vCenter entry works like a [Proxmox](proxmox.md) entry: list of machines, entry creation, console, power and snapshots. The host can be a vCenter or a standalone ESXi.

## Creating the entry

1. **+ New › vCenter**.
2. Host: `vcenter.domaine.lan` or the address of an ESXi.
3. User name: `administrator@vsphere.local`, or `root` for an ESXi.
4. Password: in the vault or linked to Bitwarden.

## Differences from Proxmox

- Hublot uses the vSphere SOAP API (`/sdk`), present on vCenter and ESXi.
- The address, name and system come from VMware Tools. **Shut down** and **Restart** need it too.
- Snapshot names are free-form. Snapshots are shown as a tree.
- **Console**: on vCenter, it opens with a one-time ticket. On an ESXi, Hublot opens the machine's page in the web interface, where you sign in.
- **Web interface**: the VMware sign-in page is shown, and Hublot can fill it in.

> An ESXi with the free license only allows reading through the API: the list is shown, actions are refused.

## Required rights

| To | vSphere privileges |
|---|---|
| See the list | The “Read-only” role |
| Open a console | Virtual machine › Interaction › Console interaction |
| Start and stop | Virtual machine › Interaction › Power on, Power off, Reset |
| Snapshots | Virtual machine › Snapshot management |

> This part has been tried on simulated servers. Do your first try on a machine where there is no risk. See [what was tried](fiabilite.md).
