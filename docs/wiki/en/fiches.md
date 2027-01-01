# Entries

An entry describes a connection. **+ New** offers sixteen types: RDP, SSH, VNC, [Telnet, Serial port](telnet.md), PowerShell, [OpenVPN](openvpn.md), Web, iLO, iDRAC, Proxmox, vCenter, [Hyper-V](hyperv.md), Veeam, Synology and QNAP.

![The entry editor](../img/en/editeur.png)

## Main fields

| Field | Good to know |
|---|---|
| Name | Required. Shown in the tree and on the tab |
| Host | DNS name, IPv4 or IPv6 address, or web address |
| Port | Filled in according to the type: RDP 3389, SSH 22, VNC 5900, Web 443, PowerShell 5985 |
| Folder | `/` separates the levels, for example `Clients/Acme` |
| User name and domain | Left empty, they can come from the folder or a shared account |
| Credentials | See below |
| Open in | Built-in (Hublot tab) or External (Windows program) |

## Credentials

- **Saved password**: encrypted in the [vault](coffre.md).
- **Always ask for password**: nothing is saved.
- **None**: Hublot provides nothing.
- **Shared account**: the one chosen from the list, see [Clients and folders](clients.md).
- **Bitwarden**: the linked item takes precedence over the vault, see [Bitwarden](bitwarden.md).

The editor gives the password a **score** from 0 to 4 (weak, fair or strong), estimates the time needed to guess it and suggests improvements. The score depends only on that password. Everything happens on this PC, without the network, see [Vault and health check](coffre.md).

## Organizing

- **Tags**: comma-separated words, found by the search.
- **Status**: Normal, Under maintenance, Retired or Locked, with a message. “Locked” prevents connecting.
- **Expiration date**: `YYYY-MM-DD`. An expired entry shows a warning before connecting.
- **Priority**: the highest come first, in a folder you haven't arranged by hand.
- **Tab title**: replaces the name on the tab.

## Editing several entries

Select entries in the left column, with Shift or Ctrl+Shift, then right-click › **Edit … connections…**. A right-click on a folder offers it for all its contents.

![The bulk editing window](../img/en/plusieurs.png)

1. Check the boxes only for what should change. The rest stays put.
2. **Preview** lists each entry, the old value and the new one. Entries that don't accept a setting are left as they are, with the reason.
3. **Apply** saves everything at once: either it all goes through, or nothing changes.

**Undo change** puts everything back, passwords included, as long as Hublot is open and none of these entries has changed since. You can also find it with Ctrl+K.

## Logo, icon and color

Each entry carries the logo of its type: Windows for RDP, SSH, VNC, PowerShell, iLO, iDRAC, Proxmox, vCenter, ESXi, Veeam, Synology, QNAP or OpenVPN. An RDP to a **Hyper-V** console, or one whose name contains “Hyper-V”, gets the Hyper-V logo.

An ordinary **Web** entry gets the logo of the manufacturer named in its title: “FortiGate Lyon”, “Aruba Central”, “Sophos HQ” or “UniFi”. An address on port 4444, that of the Sophos console, gets the Sophos logo. Otherwise, it's a globe.

To change it: **Edit**, **Interface** tab. The other logos are below the icons. The first box restores the automatic logo. Folders can take the same logos.

Aruba, HPE, vCenter, ESXi, Hyper-V, SSH, VNC, iLO and Sophos have a marker **drawn for Hublot**, because their official logo can't be freely redistributed. The others come from Simple Icons. All are inside the exe: nothing is downloaded.

![Choosing an icon or a logo](../img/en/logos.png)

Choose an icon from the built-in set or import a PNG, SVG or ICO image of up to 2 MiB. It is copied into `icons/`, next to `hublot.exe`. The color is picked from the palette or chosen freely. Folders have the same settings, with a right-click.

## Server performance

The entry of an RDP, PowerShell or SSH server shows its processor, its memory, its fullest disk and its network. **Technical details** adds the busiest programs, disk activity, network cards and the exact system version.

![A server's performance, on its entry](../img/en/performances.png)

- Windows is read through WMI: you need an **administrator** account on the server, and the “Windows Management Instrumentation (WMI)” rule open in its firewall. Linux is read through SSH, with the entry's account; open a session once to accept the server's key.
- Nothing is installed on the server. Readings are taken every 3 seconds, **only while the entry is on screen**.
- A refused account is never sent again on its own: **Read performance** tries again.
- Behind a VPN, readings arrive while a session is using it. Through an SSH jump host, only Linux can be read. Through an RDP gateway, nothing can.
- **Settings › Connections** lets you read only on a click.

> Tried only on this PC and on simulated servers, see [What was tried](fiabilite.md).

## Seeing the password

**Show**, next to the password, displays it in plain text on the entry or in the editor. When the vault is locked, Hublot asks for the master password first.

- It hides itself after 30 seconds, when the vault locks, or with **Hide**.
- An entry that uses a shared account shows the account's password.
- To use it elsewhere, prefer **Copy password**: what you select by hand in the editor goes into the Windows history.

## Previous passwords

When a password changes, the vault keeps the five before it, with the date of the change. **… previous**, next to the password, lists them: you can show or copy one, or **Erase all…**. Deleting the entry erases them too.

## Copied password

**Copy password** puts it on the clipboard for 30 seconds. It doesn't go into the Windows clipboard history (Win+V) or its sync.
