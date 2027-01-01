# Connection diagnostics

When an entry won't connect, **Diagnose** looks for where it gets stuck. The button is on the entry, in the right-click menu in the tree, and above a failed session (**Find the cause**).

![The diagnostics for an entry](../img/en/diagnostic.png)

| Step | What is checked |
|---|---|
| Name (DNS) | The name resolves to an address |
| Network | The machine responds to ping |
| Port | The port accepts a connection, refuses it or doesn't respond |
| Service | RDP, SSH and VNC: it's the right service that responds |
| Certificate | Web pages and hypervisors: recognized by Windows, accepted, or changed |
| Server key | SSH: known, unknown or changed |
| Authentication | A password is ready, missing, or in a closed vault |

Each step says what was **observed**. When Hublot assumes a cause, it writes “probably” and suggests what to check.

- **Stop** interrupts the search. What has already been observed stays on screen.
- For an [OpenVPN](openvpn.md) entry, the steps are the client, the profile, then the state read from the log.
- **No password is sent.** One more attempt could lock the account. A rejection of the credentials therefore comes from the last connection attempt, not from the diagnostics.
- Behind an SSH jump host or an RDP gateway, only that first server is tested. The final machine isn't visible from here.
- A ping with no reply proves nothing: many firewalls block it.
- **Trace route** shows which routers the connection goes through, see [Network tools](outils.md).
- **Copy result** gives a text without any password, with the suggested actions, to paste into a ticket. It contains the server's name and address.
