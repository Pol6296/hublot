# Telnet and serial port

For the console of a switch, a router or a PLC. The [terminal](ssh.md) is the same as in SSH: copy, paste, saved commands and sending to multiple servers.

> Only tried against **simulated** servers and ports, see [What was tried](fiabilite.md).

## Telnet

![A Telnet session, with its warning](../img/en/telnet.png)

> Telnet encrypts nothing: password and commands travel in plain text. Use SSH as soon as the device offers it, and keep Telnet for the local network or a VPN.

- Port 23, can be changed in the entry.
- **By default, you type the user name and password yourself.** A checkbox in the entry asks Hublot to send them when the device requests them.
- Hublot sends them only once. If they are refused, it never sends them again on its own, so as not to lock the account. As soon as you press a key, it leaves you in control.
- The recognized prompts are in English and French: “login:”, “Password:”, “Mot de passe :”. When in doubt, Hublot sends nothing.
- `exit` leaves the tab open: Telnet doesn't say who closed the session.

## Serial port

![The serial console of a switch](../img/en/serie.png)

Plug in the cable or USB adapter, then choose the port in the entry. The list shows the ports Windows can see.

| Setting | Default |
|---|---|
| Speed | 9600 baud |
| Data bits | 8 |
| Parity | None |
| Stop bits | 1 |
| Flow control | None |

- **Break**, above the terminal, sends the signal that interrupts the startup of many network devices.
- A port only accepts one program at a time. “COM3 is already in use”: close PuTTY or the other tab, then reconnect.
- Cable unplugged: Hublot says so and retries a few times.
- Unreadable characters almost always come from a wrong speed.
