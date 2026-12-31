# Remote Desktop (RDP)

## In Hublot or in mstsc

By default, the desktop is shown in a tab. Hublot uses the Windows Remote Desktop component, the same engine as `mstsc`. The resolution follows the size of the tab, half a second after the last change.

Some cases always open in `mstsc`, because the component doesn't handle them:

- signed .rdp file;
- RemoteApp;
- multiple monitors;
- Azure AD / Entra ID host, Remote Credential Guard or Restricted Admin;
- console of a Hyper-V machine;
- KDC server.

## End of session and reconnection

| What happens | What Hublot does |
|---|---|
| You disconnect or sign out of your Windows session | The tab closes |
| The network drops | Five attempts at most, after 2, 5, 10, 20 then 30 seconds. **Cancel** stops them |
| Password refused, session taken over elsewhere or closed by an administrator | The tab stays, with the cause and **Reconnect** |
| Unknown cause | The tab stays |

- Hublot **never** retries after a refusal: your account could be locked.
- The same rule applies to [SSH](ssh.md). A [VNC](vnc.md) tab always stays open: that protocol doesn't say who cut the connection.
- If the [client VPN](clients.md) has dropped, Hublot restores it with the first attempt, for a Windows VPN that it opened.
- To keep the tab after disconnecting, clear **Settings › Connections › Close the tab when I disconnect**.
- **Reconnect if the connection is dropped**, set to **No** on the **Experience** page of an entry, also stops the automatic attempts.

![A dropped session, waiting for the next attempt](../img/en/reconnexion.png)

## Server behind another one

For a desktop reachable only from an SSH server, choose that server in **Connect via**, see [SSH](ssh.md). For a Microsoft Remote Desktop gateway, use the **RD Gateway** page.

## Where the password goes

- **Hublot tab**: passed in memory to the Windows component.
- **mstsc**: entrusted to the Windows Credential Manager, target `TERMSRV/hôte`, for the current Windows session. It is removed when `mstsc` closes, after 60 seconds at the latest. If there already was one, it is put back.

The password is never in an .rdp file or on a command line.

## The option pages

| Page | Content |
|---|---|
| General | Console (Admin mode), Entra ID host, Hyper-V machine |
| Display | Desktop size, full screen, multiple monitors, zoom, colors, connection bar |
| Local Resources | Sound, microphone, Windows keys, keyboard, clipboard, printers, drives, smart cards, cameras, USB |
| Programs | RemoteApp, startup program, local program run after connecting |
| Experience | Connection type, desktop background, fonts, animations, cache, compression, reconnection |
| Authentication | NLA, Entra ID, Remote Credential Guard, Restricted Admin, KDC |
| RD Gateway | Gateway server, connection method, bypass for local addresses |
| Advanced | Mouse jiggler, UDP, workspace, load balancing, broker |

**Default** means that Hublot doesn't write the option: Windows keeps its own behavior.

- **Hyper-V**: the virtual machine's identifier sends the connection to port 2179 of the host.
- **Mouse jiggler**: when `mstsc` is in the foreground, it moves the mouse one pixel back and forth, every 60 seconds by default. It is only used for sessions opened in `mstsc`.

## .rdp files

- **Import**: menu, **Import connections…**, then choose the file. Unknown keys, their order and the encoding are kept.
- **Export**: right-click the entry, **Export to .rdp…**. Only the lines you have changed are rewritten.
- **Signed file**: as long as no signed field changes, Hublot uses the original file, byte for byte. If you change one, it warns you before saving, because an RDS broker may refuse a file without a signature.
