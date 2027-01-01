# Dashboard

**Menu › Dashboard** shows one card per client: what Hublot already knows, and since when.

![The dashboard](../img/en/tableau.png)

> Opening this page sends nothing over the network. It reads back what Hublot saw last time.

| Line | Where the information comes from |
|---|---|
| Servers | The [live status](clients.md), if it is turned on for the folder |
| A hypervisor | The last reading of its [Proxmox](proxmox.md), [vCenter](vcenter.md) or [Hyper-V](hyperv.md) entry |
| An iLO or iDRAC | The last [health](web.md) reading, requested from its entry |
| A Veeam server | The last reading of its [Veeam](veeam.md) entry |
| Certificates | Those of web pages that have expired or are about to, see [Web pages](web.md) |
| Recent | The last three connections at this client |

## Reading the colors

- **Red**: an observed error. Server that doesn't respond, failed backup, repository or node offline, expired certificate. The card is then framed in red.
- **Orange**: a warning, a certificate that expires in less than 30 days, a failed reading or one more than 24 hours old.
- **Gray**: missing data. “Never read” or “Live status not enabled” don't mean that all is well.
- **A powered-off machine** is listed without being counted as an error: it may be off on purpose.

When the last reading fails, Hublot keeps the previous one with its age and shows the reason for the failure.

## Refreshing

Click the name of the hypervisor, the iLO or iDRAC card or the Veeam server, then connect. While its tab is open, its figures are updated, except for an iLO or iDRAC card, read again only when you ask. They are kept in `releves.json`, without any password.

## What a client is

**One client =** chooses the folder level: top-level, subfolder or automatic. In automatic mode, a single folder such as “Clients” that contains everything else is skipped.
