# Troubleshooting

For a connection that fails, start with **[Diagnose](diagnostic.md)** on the entry. For everything else, open **Menu › Technical log**, filter **Errors and crashes**, see [Logs](journal.md).

| Problem | What to check |
|---|---|
| Hublot asks for a password at every connection | The entry has no password in the vault. After an RDM import, you need to [retrieve them](import.md) |
| The vault keeps locking | Set the delay in **Settings › Passwords** |
| The tab closes when I sign out | That's intentional. Turn it off in **Settings › Connections** |
| Hublot doesn't reconnect on its own | It only does so after a network drop, never after a refusal, see [RDP](rdp.md) |
| The VPN doesn't open | Connect it once from Windows and save the password, see [Clients](clients.md) |
| OpenVPN entry: “isn't installed”, or profile not found | You need OpenVPN GUI, with the profile already imported, see [OpenVPN](openvpn.md) |
| OpenVPN entry: stays on “Connecting” | OpenVPN GUI may be waiting for your sign-in: look at its window |
| An RDP entry opens in mstsc | It uses an option the tab doesn't handle, see [RDP](rdp.md) |
| SSH: the server key has changed | Check that the server was reinstalled, then `ssh-keygen -R nom-du-serveur` |
| Jump host: “forbids jumps” | The bastion has `AllowTcpForwarding no` in its SSH configuration |
| Tunnel impossible | Open the bastion's entry on its own first, see [SSH](ssh.md) |
| SSH: no method accepted | The server refuses the password and your keys. Check its configuration |
| The web page stays blank | Open it with the browser button. On Windows 10, WebView2 may be missing |
| “Your connection isn't private” | Self-signed certificate. You can accept it in the entry, see [Web pages](web.md) |
| Autofill is refused | The page address differs from the entry's, see [Web pages](web.md) |
| Proxmox or vCenter: certificate changed | Normal after a renewal. Otherwise, don't accept it |
| A VM has no address | The QEMU agent or VMware Tools isn't running in the machine |
| An action on a VM is refused | The account doesn't have the right, see [Proxmox](proxmox.md) and [vCenter](vcenter.md) |
| A host is unreachable by ping | Its firewall may be blocking ping. Test a port |
| The scanner gives no MAC address | The device is behind a router |
| The window icons are misplaced | Menu › Layout › Reset layout |
| The PC still goes to sleep | Tick **Settings › System › Sleep**, then see [Settings](reglages.md) for the cases Windows keeps for itself |
| Windows says Hublot has stopped working on closing | Nothing is lost: everything is saved beforehand. Open the [technical log](journal.md), its last “Fermeture” lines tell at which step |
| Hublot says it did not close normally | The [technical log](journal.md) shows what came before, and the cause if it is known |
| The notebook is unreadable or lost | **Settings › Backups › Restore a backup…** |
| “Your notebook is encrypted”, and the vault is refused | `vault.bin` and `data.json` must come from the same folder. Otherwise, restore a [backup](sauvegardes.md) |
| The bottom bar reports a backup problem | Click it: the **Check** line gives the reason |
| The update fails | Hublot says why, and the current version stays. Its folder must be writable, and GitHub reachable. Otherwise, replace `hublot.exe` by hand |
| The notebook is read-only | It comes from a newer version of Hublot |
