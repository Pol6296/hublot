# VNC und PowerShell

## VNC

Der entfernte Bildschirm wird in einem Tab angezeigt, mit Maus, Tastatur und Zwischenablage.

- Protokoll RFB 3.3 bis 3.8, Kodierungen Raw, CopyRect und Zlib.
- Authentifizierung: keine oder VNC-Passwort. Server, die eine andere Methode verlangen, werden mit einer Meldung abgelehnt.
- Standardport: 5900.

> VNC verschlüsselt die Sitzung nicht. Nutze es nur im lokalen Netzwerk oder über ein VPN.

## PowerShell aus der Ferne

Der Tab öffnet in einem Terminal eine `Enter-PSSession`-Sitzung zum Host.

- Der Host muss die Remoteverwaltung (WinRM) zulassen. Auf dem Server aktiviert `Enable-PSRemoting` sie.
- Außerhalb einer Domäne kann Windows verlangen, dass der Host auf deinem PC in `TrustedHosts` steht.
- PowerShell fragt selbst nach dem Passwort: Hublot übergibt ihm nur den Benutzer.

## Externes Öffnen

**Einstellungen › Verbindungen › Befehle zum externen Öffnen** nimmt ein Programm mit seinen Argumenten an, mit `{host}`, `{port}` und `{user}`. Es wird ohne Shell gestartet. Bei leerem Feld bleibt es beim gewohnten Öffnen.
