# Bitwarden

Hublot can take sign-in details from your Bitwarden vault, using the official `bw` program.

## Setup

1. Install the Bitwarden CLI (`bw.exe`).
2. Sign in to your account once, in a terminal: `bw login`.
3. In **Settings › Passwords › Bitwarden**, point to `bw.exe` if it isn't found automatically, then click **Unlock…**.
4. In an entry, choose the item to link.

## What the linked item provides

| Entry type | Effect |
|---|---|
| RDP, SSH, VNC | User name and password at connection, ahead of the Hublot vault |
| Proxmox, vCenter | Hypervisor user name and password |
| Web, iLO, iDRAC | Autofill, if the page address matches one of the item's URIs |
| PowerShell | User name; the password is copied for 30 seconds |

## Security

- The Bitwarden master password and the session key stay in memory. They are never on disk or on a command line.
- Locking is automatic after the delay you choose. `0` turns it off.
- The entry only keeps the item's identifier, never its content.
