# Bitwarden

Hublot kann die Anmeldedaten aus deinem Bitwarden-Tresor holen, mit dem offiziellen Programm `bw`.

## Einrichtung

1. Installiere die Bitwarden-CLI (`bw.exe`).
2. Melde dein Konto einmal in einem Terminal an: `bw login`.
3. Gib unter **Einstellungen › Passwörter › Bitwarden** den Pfad zu `bw.exe` an, falls es nicht von selbst gefunden wird, dann **Entsperren…**.
4. Wähle in einem Eintrag das Bitwarden-Element, das verknüpft werden soll.

## Was das verknüpfte Element liefert

| Art des Eintrags | Wirkung |
|---|---|
| RDP, SSH, VNC | Benutzer und Passwort bei der Verbindung, vor dem Tresor von Hublot |
| Proxmox, vCenter | Benutzer und Passwort des Hypervisors |
| Web, iLO, iDRAC | Ausfüllen, wenn die Adresse der Seite zu einer URI des Elements passt |
| PowerShell | Benutzer; das Passwort wird für 30 Sekunden kopiert |

## Sicherheit

- Das Bitwarden-Masterpasswort und der Sitzungsschlüssel bleiben im Arbeitsspeicher. Sie liegen nie auf dem Datenträger und nie in einer Befehlszeile.
- Die Sperre erfolgt automatisch nach der gewählten Zeit. `0` schaltet sie ab.
- Der Eintrag speichert nur die Kennung des Bitwarden-Elements, nie seinen Inhalt.
