# Telnet und serieller Port

Für die Konsole eines Switches, eines Routers oder einer Steuerung. Das [Terminal](ssh.md) ist dasselbe wie bei SSH: Kopieren, Einfügen, gespeicherte Befehle und Senden an mehrere Server.

> Nur an **simulierten** Servern und Ports getestet, siehe [Was geprüft wurde](fiabilite.md).

## Telnet

![Eine Telnet-Sitzung mit ihrer Warnung](../img/de/telnet.png)

> Telnet verschlüsselt nichts: Passwort und Befehle werden im Klartext übertragen. Nimm SSH, sobald das Gerät es anbietet, und nutze Telnet nur im lokalen Netzwerk oder über ein VPN.

- Port 23, im Eintrag änderbar.
- **Standardmäßig tippst du die Anmeldedaten selbst ein.** Ein Kästchen im Eintrag lässt Hublot sie senden, wenn das Gerät danach fragt.
- Hublot sendet sie nur ein einziges Mal. Werden sie abgelehnt, sendet es sie nie von selbst erneut, um das Konto nicht zu sperren. Sobald du eine Taste drückst, überlässt es dir die Eingabe.
- Erkannt werden englische und französische Aufforderungen: „login:“, „Password:“, „Mot de passe :“. Im Zweifel sendet Hublot nichts.
- `exit` lässt den Tab offen: Telnet teilt nicht mit, wer die Sitzung geschlossen hat.

## Serieller Port

![Die serielle Konsole eines Switches](../img/de/serie.png)

Schließe das Kabel oder den USB-Adapter an und wähle dann den Port im Eintrag. Die Liste zeigt die Ports, die Windows erkennt.

| Einstellung | Standard |
|---|---|
| Baudrate | 9600 Baud |
| Datenbits | 8 |
| Parität | Keine |
| Stoppbits | 1 |
| Flusssteuerung | Keine |

- **Break**, über dem Terminal, sendet das Signal, das den Start vieler Netzwerkgeräte unterbricht.
- Ein Port lässt nur ein Programm gleichzeitig zu. „COM3 wird schon verwendet“: Schließe PuTTY oder den anderen Tab und verbinde neu.
- Kabel abgezogen: Hublot meldet es und versucht es einige Male erneut.
- Unlesbare Zeichen kommen fast immer von einer falschen Baudrate.
