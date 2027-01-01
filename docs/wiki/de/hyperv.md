# Hyper-V

Ein Hyper-V-Eintrag öffnet die Liste der virtuellen Maschinen eines Windows-Hosts, ohne Webseite und ohne ein Programm zu installieren.

![Die Maschinen eines Hyper-V-Hosts](../img/de/hyperv.png)

> Nur an einem **simulierten** Host getestet. Fang mit einer unkritischen Maschine an. Siehe [Was geprüft wurde](fiabilite.md).

## Den Eintrag anlegen

1. **+ Neu › Hyper-V**.
2. Host: der Name oder die Adresse des Hyper-V-Servers, ohne Port.
3. Benutzer: `SRV-HV01\admin` für einen Host außerhalb der Domäne, sonst ein Domänenkonto. Bleibt das Feld leer, verwendet Hublot dein Windows-Konto.

Auf dem Host muss Windows Server 2012 oder neuer laufen. Cluster werden nicht unterstützt: Lege einen Eintrag pro Host an.

## Was der Host erlauben muss

Hublot ändert nichts am Host. Wird die Verbindung abgelehnt, prüfe auf dem Host:

| Meldung | Zu prüfen |
|---|---|
| Zugriff verweigert | Das Konto ist in den Gruppen „Hyper-V-Administratoren“ und „Distributed COM-Benutzer“ |
| RPC (Port 135) antwortet nicht | Die Firewall lässt „Windows-Verwaltungsinstrumentation (WMI)“ durch |
| Konto kann nicht geprüft werden | Host außerhalb der Domäne: Schreib den Benutzer in der Form `SRV-HV01\admin` |
| Dienst angehalten | Der Hyper-V-Dienst (`vmms`) läuft |

Ein [SSH-Sprunghost](ssh.md) hilft hier nicht: Er leitet diese Art von Verbindung nicht weiter. Nutze ein VPN.

## Die Liste

- Adresse und Betriebssystem einer Maschine kommen von den Integrationsdiensten von Hyper-V. Ohne sie bleiben diese Angaben leer.
- Doppelklick, **Einträge anlegen…** und Rechtsklick funktionieren wie bei [Proxmox](proxmox.md).
- Eine Maschine ohne bekannte Adresse kann trotzdem einen Eintrag bekommen: Er öffnet die Konsole über den Host.

## Konsole

**Konsole** zeigt den Bildschirm der Maschine per RDP über den Port 2179 des Hosts, auch wenn ihr Netzwerk ausgefallen ist. Ein gespeicherter Konsoleneintrag öffnet sich in `mstsc`, der Remotedesktopverbindung von Windows.

## Starten, herunterfahren, neu starten

Jede Aktion verlangt eine Bestätigung.

- **Herunterfahren** und **Neu starten** laufen über das Betriebssystem der Maschine, ohne etwas zu erzwingen: Nicht gespeicherte Arbeit geht nicht verloren.
- **Neu starten** erfordert einen Host mit Windows Server 2016 oder neuer. Hublot sendet den Befehl, sieht aber nicht, wann er abgeschlossen ist.
- **Hart ausschalten** ist wie Stecker ziehen.

## Snapshots

Hyper-V nennt sie auch „Prüfpunkte“. Du kannst sie erstellen, zu ihnen zurückkehren oder sie löschen. Der Typ, mit oder ohne Arbeitsspeicher, ist der an der Maschine eingestellte.

> Ein Snapshot ist keine Sicherung. Das Wiederherstellen löscht endgültig alles, was sich seitdem geändert hat.
