# SSH und Dateien (SFTP)

Hublot hat einen eigenen SSH-Client: Terminal und Dateiübertragung laufen über eine einzige Verbindung, ohne externes Programm.

## Erste Verbindung zu einem Server

Hublot zeigt den Fingerabdruck des Servers an, **bevor** es das Passwort sendet. Vergleiche ihn, wenn du kannst, dann **Vertrauen und fortfahren**. Er wird in `%USERPROFILE%\.ssh\known_hosts` gespeichert, der Datei von OpenSSH.

Hat sich der Schlüssel eines bekannten Servers geändert, wird die Verbindung abgelehnt. Entferne nach einer Neuinstallation den alten mit `ssh-keygen -R nom-du-serveur`.

## Reihenfolge der Authentifizierung

1. Das Passwort des Eintrags, des gemeinsamen Kontos oder aus Bitwarden.
2. Deine Schlüssel `id_ed25519`, `id_ecdsa` und `id_rsa` in `%USERPROFILE%\.ssh`. Nach ihrer Passphrase wird bei Bedarf gefragt.
3. Die Eingabe von Hand, höchstens drei Versuche.

Fragen des Servers, etwa nach einem Einmalcode, erscheinen im Tab.

## Terminal

- Markiere mit der Maus, dann kopiert Strg+C. Ohne Markierung unterbricht Strg+C das Programm auf dem Server.
- Das Mausrad blättert im Verlauf zurück. In `less` oder `vim` sendet es Pfeiltasten.
- Strg+Umschalt+K öffnet die Palette von Hublot.
- `exit` schließt den Tab, außer wenn gerade eine Datei übertragen wird.
- Nach einem Netzwerkausfall [verbindet sich Hublot selbst neu](rdp.md), höchstens fünfmal. Das Programm auf dem Server ist allerdings verloren: Verwende `tmux` oder `screen`, um es zu behalten.

## Gespeicherte Befehle

Über dem Terminal erscheint je eine Schaltfläche pro Befehl. **Ein Klick führt ihn sofort aus.** Eingerichtet werden sie unter **Einstellungen › Verbindungen › SSH-Befehle**, und sie gelten für alle Server.

> Schreibe kein Passwort in einen Befehl: Das Notizbuch ist nicht verschlüsselt.

## Einen Befehl an mehrere Server senden

1. Öffne die SSH-Sitzungen und klicke dann über einem Terminal auf das Ebenen-Symbol.
2. Tippe den Befehl ein oder wähle einen gespeicherten, dann hake die Server an.
3. **Weiter** zeigt den Befehl und die Liste. **Ausführen** sendet ihn, mit Eingabe.

![Die Bestätigung vor dem Senden an mehrere Server](../img/de/groupee.png)

Jedes Terminal muss auf einen Befehl warten: In `vim` oder einem Menü würde der Text dort eingetippt. Eine inzwischen getrennte Sitzung empfängt nichts.

## Über einen anderen Server verbinden

Für einen Server, der nur von einem anderen aus erreichbar ist, dem Bastion-Host:

1. Erstelle einen SSH-Eintrag für den Bastion-Host und prüfe, dass er sich öffnet.
2. Wähle im Eintrag des verborgenen Servers den Bastion-Host unter **Verbinden über**.

| Typ | Was Hublot tut |
|---|---|
| SSH | Es öffnet die Sitzung innerhalb derjenigen des Bastion-Hosts |
| RDP | Es verbindet einen Port dieses PCs über den Bastion-Host mit dem Server |
| Webseite | Die ganze Seite läuft über den Bastion-Host, der auch die internen Namen findet |

- Die Adresse des Eintrags ist die, die **vom Bastion-Host aus** gesehen wird.
- Der Schlüssel jedes Servers wird geprüft, und jede Rückfrage sagt, welcher Server sie stellt. Der Bastion-Host kann selbst wieder über einen anderen laufen.
- Ist der Bastion-Host nicht erreichbar oder gelöscht, schlägt die Verbindung fehl. Hublot versucht es nie direkt.
- Bei RDP warnt Windows, dass die Identität des Servers nicht geprüft wird: Sein Zertifikat enthält nicht die Adresse des Tunnels.
- Der Eintrag öffnet sich immer in Hublot. VNC, PowerShell, Proxmox und vCenter laufen nicht über einen Sprunghost, ebenso wenig ein RDP-Eintrag mit eigenem Gateway oder einer, der `mstsc` verlangt.

> Solange der Tab offen ist, können auch andere Programme dieses PCs den lokalen Port des Tunnels nutzen, wie bei `ssh -L`. Vom Netzwerk aus ist er nicht sichtbar.

## Dateien

Die Schaltfläche **Dateien** öffnet einen SFTP-Bereich neben dem Terminal.

- **Doppelklick**: öffnet einen Ordner oder lädt eine Datei herunter. Du kannst auch einen Pfad eintippen.
- **Dateien hochladen…**: wähle sie auf deinem PC aus. Hublot fragt vor dem Ersetzen.
- **Aus dem Explorer ziehen**: Auf dem Bereich abgelegte Dateien gehen in den angezeigten Ordner. Auf dem Terminal abgelegt, öffnet sich der Bereich und Hublot fragt nach dem Ziel. Ordner lassen sich nicht senden.
- **Rechtsklick**: herunterladen, umbenennen, Pfad kopieren, löschen.
- Das Löschen ist endgültig, und ein Ordner muss leer sein.

## Externes Öffnen

Unter **Einstellungen › Verbindungen › Terminal** wählst du zwischen Windows Terminal, `ssh.exe` und PuTTY. Das Passwort wird nie in die Befehlszeile geschrieben: Das Programm fragt danach.
