# Proxmox

A Proxmox entry opens the list of virtual machines and containers of the server or cluster, without going through the browser.

![The machines of a Proxmox cluster](../img/en/proxmox.png)

## Creating the entry

1. **+ New › Proxmox**.
2. Host: the address of a node. Port 8006 is added if you don't give one.
3. User name: with its realm, such as `root@pam`. Without a realm, `@pam` is used.
4. Password: saved in the vault or linked to Bitwarden.

For an **API token**, the user name is `hublot@pve!nom-du-jeton` and the password is its secret. The list and the actions work, but not the consoles: Proxmox refuses tokens there. The web interface will ask you to sign in.

**Two-factor authentication** by code (TOTP) is asked for in the tab.

## Certificate

Proxmox often has a self-signed certificate. Hublot then shows its SHA-256 fingerprint and sends nothing before you accept it. It is saved in the entry. If the certificate changes, Hublot stops and warns you.

To compare, on the server: `openssl x509 -in /etc/pve/local/pve-ssl.pem -noout -fingerprint -sha256`.

## The list

- It is read again every 15 seconds while the tab is visible.
- A VM's address comes from the QEMU guest agent: without it, it stays empty. A container's address is read directly.
- **Double-click**: opens the machine's RDP or SSH entry, recognized by its address or name in the same folder.
- An entry that looks similar but is in another folder is offered on right-click, never opened automatically: two clients can have the same address.

## Creating the entries

**Create entries…** lists the machines that have none. Windows is offered as RDP, the rest as SSH. Check them, choose the folder, then create.

![Creating the missing entries](../img/en/creer-fiches.png)

## Console

**Console** shows the machine's screen, even if its network is down. It opens in private browsing: nothing stays in the history.

## Web interface

The **Web interface** button opens the Proxmox page, already signed in.

## Start, stop, restart

Each action asks for confirmation, and Hublot follows the operation to its end.

- **Shut down** and **Restart** go through the machine's system.
- **Force off** amounts to pulling the plug. Keep it for a frozen machine.

## Snapshots

![The snapshots of a machine](../img/en/snapshots.png)

You can create them, revert to them or delete them. The name starts with a letter and only accepts letters, digits, `-` and `_`.

> A snapshot is not a backup. Restoring permanently erases everything that has changed since.

## Required rights

| To | Proxmox privileges |
|---|---|
| See the list | `VM.Audit`, `Sys.Audit`, `Datastore.Audit` (the `PVEAuditor` role has them) |
| Read a VM's address | `VM.Monitor`, or `VM.GuestAgent.Audit` since Proxmox 9 |
| Open a console | `VM.Console` |
| Start and stop | `VM.PowerMgmt` |
| Snapshots | `VM.Snapshot` and `VM.Snapshot.Rollback` |

With a read-only account, Hublot shows the list and the server refuses the rest.

> This part has been tried on simulated servers. Do your first try on a machine where there is no risk. See [what was tried](fiabilite.md).
