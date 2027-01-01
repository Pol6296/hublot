# Hyper-V

A Hyper-V entry opens the list of virtual machines of a Windows host, with no web page and no program to install.

![The machines of a Hyper-V host](../img/en/hyperv.png)

> Only tried against a **simulated** host. Start with a machine where there is no risk. See [What was tried](fiabilite.md).

## Creating the entry

1. **+ New › Hyper-V**.
2. Host: the name or address of the Hyper-V server, without a port.
3. User name: `SRV-HV01\admin` for a host outside a domain, otherwise a domain account. Left empty, Hublot uses your Windows account.

The host must run Windows Server 2012 or later. Clusters aren't supported: create one entry per host.

## What the host must allow

Hublot changes nothing on the host. If the connection is refused, check on the host:

| Message | What to check |
|---|---|
| Access denied | The account is in the “Hyper-V Administrators” and “Distributed COM Users” groups |
| RPC (port 135) isn't responding | The firewall lets “Windows Management Instrumentation (WMI)” through |
| Account couldn't be verified | Host outside a domain: enter the user name as `SRV-HV01\admin` |
| Service stopped | The Hyper-V service (`vmms`) is running |

An [SSH jump host](ssh.md) is of no use here: it doesn't carry this type of connection. Go through a VPN.

## The list

- A machine's address and system come from the Hyper-V integration services. Without them, they stay empty.
- Double-click, **Create entries…** and right-click work as for [Proxmox](proxmox.md).
- A machine with no known address can still have its entry: it opens the console, through the host.

## Console

**Console** shows the machine's screen over RDP, through port 2179 of the host, even if its network is down. A saved console entry opens in `mstsc`, the Windows Remote Desktop.

## Start, shut down, restart

Each action asks for confirmation.

- **Shut down** and **Restart** go through the machine's system, without forcing: unsaved work isn't lost.
- **Restart** requires a host running Windows Server 2016 or later. Hublot sends the command but doesn't see when it is finished.
- **Force off** amounts to pulling the plug.

## Snapshots

Hyper-V also calls them “checkpoints”. You can create them, revert to them or delete them. The type, with or without memory, is the one set on the machine.

> A snapshot is not a backup. Restoring permanently erases everything that has changed since.
