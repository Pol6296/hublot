# Remotedesktop (RDP)

## In Hublot oder in mstsc

Standardmäßig wird der Desktop in einem Tab angezeigt. Hublot verwendet die Remotedesktop-Komponente von Windows, dieselbe Technik wie `mstsc`. Die Auflösung folgt der Größe des Tabs, eine halbe Sekunde nach der letzten Änderung.

Manche Fälle öffnen sich immer in `mstsc`, weil die Komponente sie nicht beherrscht:

- signierte .rdp-Datei;
- RemoteApp;
- mehrere Bildschirme;
- Azure AD-/Entra ID-Host, Remote Credential Guard oder eingeschränkter Administratormodus;
- Konsole einer Hyper-V-Maschine;
- KDC-Server.

## Sitzungsende und erneutes Verbinden

| Was passiert | Was Hublot tut |
|---|---|
| Du trennst die Verbindung oder meldest dich von deiner Windows-Sitzung ab | Der Tab schließt sich |
| Das Netzwerk fällt aus | Höchstens fünf Versuche, nach 2, 5, 10, 20 und 30 Sekunden. **Abbrechen** stoppt sie |
| Passwort abgelehnt, Sitzung anderswo übernommen oder von einem Administrator beendet | Der Tab bleibt, mit der Ursache und **Neu verbinden** |
| Ursache unbekannt | Der Tab bleibt |

- Nach einer Ablehnung versucht es Hublot **niemals** erneut: Dein Konto könnte gesperrt werden.
- Dieselbe Regel gilt für [SSH](ssh.md). Ein [VNC](vnc.md)-Tab bleibt immer offen: Dieses Protokoll sagt nicht, wer getrennt hat.
- Ist das [VPN des Kunden](clients.md) abgebrochen, baut Hublot es mit dem ersten Versuch wieder auf, bei einem Windows-VPN, das es selbst geöffnet hat.
- Damit der Tab nach einer Trennung bleibt, entferne den Haken bei **Einstellungen › Verbindungen › Tab schließen, wenn ich mich abmelde**.
- Steht **Verbindung bei Unterbrechung wiederherstellen** auf der Seite **Leistung** eines Eintrags auf **Nein**, entfallen auch die automatischen Versuche.

![Eine getrennte Sitzung, die auf den nächsten Versuch wartet](../img/de/reconnexion.png)

## Server hinter einem anderen

Für einen Desktop, der nur von einem SSH-Server aus erreichbar ist, wählst du diesen Server unter **Verbinden über**, siehe [SSH](ssh.md). Für ein Remotedesktop-Gateway von Microsoft nutzt du die Seite **RD Gateway**.

## Wohin das Passwort geht

- **Hublot-Tab**: wird im Arbeitsspeicher an die Windows-Komponente übergeben.
- **mstsc**: wird der Anmeldeinformationsverwaltung von Windows anvertraut, Ziel `TERMSRV/hôte`, für die laufende Windows-Sitzung. Beim Schließen von `mstsc` wird es entfernt, spätestens nach 60 Sekunden. War dort schon eines vorhanden, wird es wiederhergestellt.

Das Passwort steht nie in einer .rdp-Datei und nie in einer Befehlszeile.

## Die Optionsseiten

| Seite | Inhalt |
|---|---|
| Allgemein | Konsole (Admin-Modus), Entra ID-Host, Hyper-V-Maschine |
| Anzeige | Desktopgröße, Vollbild, mehrere Bildschirme, Zoom, Farben, Verbindungsleiste |
| Lokale Ressourcen | Ton, Mikrofon, Windows-Tasten, Tastatur, Zwischenablage, Drucker, Laufwerke, Smartcards, Kameras, USB |
| Programme | RemoteApp, Startprogramm, lokales Programm nach der Verbindung |
| Leistung | Verbindungstyp, Hintergrundbild, Schriftarten, Animationen, Cache, Komprimierung, erneutes Verbinden |
| Authentifizierung | NLA, Entra ID, Remote Credential Guard, eingeschränkter Administratormodus, KDC |
| RD Gateway | Gatewayserver, Verbindungsmodus, Ausnahme für lokale Adressen |
| Erweitert | Mauszappler, UDP, Arbeitsbereich, Lastenausgleich, Broker |

**Standard** bedeutet, dass Hublot die Option nicht schreibt: Windows behält sein Verhalten.

- **Hyper-V**: Die Kennung der virtuellen Maschine lenkt die Verbindung auf Port 2179 des Hosts.
- **Mauszappler**: Ist `mstsc` im Vordergrund, bewegt er die Maus um ein Pixel hin und zurück, standardmäßig alle 60 Sekunden. Er wirkt nur bei Sitzungen, die in `mstsc` geöffnet sind.

## .rdp-Dateien

- **Importieren**: Menü, **Verbindungen importieren…**, dann die Datei wählen. Unbekannte Schlüssel, ihre Reihenfolge und die Kodierung bleiben erhalten.
- **Exportieren**: Rechtsklick auf den Eintrag, **Als .rdp exportieren…**. Nur die von dir geänderten Zeilen werden neu geschrieben.
- **Signierte Datei**: Solange sich kein signiertes Feld ändert, verwendet Hublot die Originaldatei, Byte für Byte. Änderst du eines, warnt es dich vor dem Speichern, denn ein RDS-Broker kann eine Datei ohne Signatur ablehnen.
