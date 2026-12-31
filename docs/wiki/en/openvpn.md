# OpenVPN

An **OpenVPN** entry opens a client's profile, for example “Shipowner VPN”, from Hublot. It's **OpenVPN GUI** that makes the connection and asks for the sign-in.

![An OpenVPN entry: VPN state and button to disconnect](../img/en/openvpn.png)

## What you need

- **OpenVPN GUI**, installed with OpenVPN for Windows. Hublot installs nothing and doesn't touch its settings.
- The `.ovpn` profile **already imported** into OpenVPN GUI: it appears in its menu.

> **OpenVPN Connect** is not supported: that program documents no way to open a specific profile from other software.

## Creating the entry

1. **+ New › OpenVPN**, then give it a name and a folder.
2. **Profile**: choose it from the list, or with **File…** if it's already in the OpenVPN GUI folders.
3. **Save**.

Hublot only keeps the profile **name**. It doesn't read the `.ovpn` file, doesn't copy it and doesn't modify it. The user name and password stay in OpenVPN GUI.

If several OpenVPN GUI are installed, choose which one to use in **Settings › Connections › OpenVPN**. Its path can also be given there by hand.

## The state shown

| State | What Hublot relies on |
|---|---|
| Disconnected | No OpenVPN program is using this profile's log |
| Connecting | OpenVPN is running, without having confirmed the tunnel, or is reconnecting |
| Connected | The profile's log says the tunnel is up |
| Disconnecting | The command has been given, OpenVPN hasn't finished yet |
| Failed | OpenVPN GUI refused, or OpenVPN stopped before the end |
| Unknown state | The log can't be read. Hublot doesn't guess |

“Connected” means the tunnel is up. A client server may still be down: in that case run [Diagnose](diagnostic.md) on its entry.

## Good to know

- An extra double-click restarts nothing: a profile that is connected, or connecting, is left as it is.
- **Disconnect** only cuts this profile. Your other VPNs stay open, and closing Hublot cuts nothing.
- In a **launch group**, put the OpenVPN entry first: Hublot waits for the connection to finish before opening the next ones.
- To open and close a VPN automatically with a client's sessions, see [Client VPN](clients.md).

> This feature was tried with a fake OpenVPN GUI and an isolated OpenVPN tunnel on a single PC. It hasn't been tried yet with a real client VPN, see [What was tried](fiabilite.md).
