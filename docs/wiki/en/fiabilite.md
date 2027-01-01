# What was tried, and on what

This page separates what has run on real hardware from what has only been tried on **simulated** servers. A simulated test checks the responses described by the vendor's documentation. It doesn't prove that your version responds the same way.

| Feature | Automated tests | Real service |
|---|---|---|
| Proxmox VE | Simulated server | **Never tried** |
| vCenter | Simulated server | **Never tried** |
| Standalone ESXi | Simulated server | **Never tried** |
| Hyper-V | Simulated host | **Never tried** |
| Veeam Backup & Replication | Simulated server | **Never tried** |
| Synology and QNAP NAS | Imitation sign-in pages | **Never tried** |
| iLO and iDRAC, web page | Imitation sign-in pages | **Never tried** |
| iLO and iDRAC, health | Simulated cards | **Never tried** |
| SSH, SFTP, jump host and tunnels | Test SSH server, on this PC | No real equipment |
| Server performance | Windows: this PC. Linux: test SSH server | **Never tried** remotely |
| VNC | Test server, on this PC | No real equipment |
| Telnet | Simulated server, on this PC | **Never tried** |
| Serial port | Simulated port, and port missing from this PC | **Never tried** |
| RDP in a tab | Closed port, keyboard and cursor, without a remote desktop | No RDP server in the tests |
| OpenVPN | Fake OpenVPN GUI, and isolated tunnel between two programs on this PC | No client VPN, no command given to the real OpenVPN GUI |
| RDM, mRemoteNG import | Fictitious files | No real mRemoteNG file |
| KeePass import | Fictitious databases, and KeePassXC public test databases | No personal database |
| Windows Hello | Simulated signer | **Never tried** |
| Backup, restore, encrypted notebook | Fictitious files, in the application | Folders on this PC only |

## Simulated failures

For Proxmox, vCenter, ESXi and Veeam, the tests also cover:

- the server unreachable, too slow, or cut off midway;
- an error page instead of the expected response, an empty or incomplete response;
- a refused password, an account without rights, an expired session, a two-factor code;
- an unknown or changed certificate.

After a refused password, Hublot **never retries on its own**: it asks again.

## First try on a real server

1. Use a **read-only** account.
2. Open the entry and compare the list with the vendor's interface.
3. Try the actions (start, snapshot…) on a machine where there is no risk.
4. If something differs, **menu › Technical log** keeps the message, without any password.
