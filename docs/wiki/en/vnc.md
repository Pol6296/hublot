# VNC and PowerShell

## VNC

The remote screen is shown in a tab, with the mouse, keyboard and clipboard.

- RFB protocol 3.3 to 3.8, Raw, CopyRect and Zlib encodings.
- Authentication: none, or VNC password. Servers that require another method are refused with a message.
- Default port: 5900.

> VNC doesn't encrypt the session. Keep it for the local network or a VPN.

## Remote PowerShell

The tab opens an `Enter-PSSession` session to the host, in a terminal.

- The host must accept remote management (WinRM). On the server, `Enable-PSRemoting` turns it on.
- Outside a domain, Windows may require the host to be listed in `TrustedHosts` on your PC.
- PowerShell asks for the password itself: Hublot only gives it the user name.

## Opening externally

**Settings › Connections › External launch commands** accepts a program and its arguments, with `{host}`, `{port}` and `{user}`. It is run without a shell. An empty field keeps the usual way of opening.
