# Proxmox

Ein Proxmox-Eintrag öffnet die Liste der virtuellen Maschinen und Container des Servers oder Clusters, ohne Umweg über den Browser.

![Die Maschinen eines Proxmox-Clusters](../img/de/proxmox.png)

## Den Eintrag anlegen

1. **+ Neu › Proxmox**.
2. Host: die Adresse eines Knotens. Gibst du keinen Port an, wird 8006 ergänzt.
3. Benutzer: mit seiner Domäne (Realm), etwa `root@pam`. Ohne Domäne wird `@pam` verwendet.
4. Passwort: im Tresor gespeichert oder mit Bitwarden verknüpft.

Bei einem **API-Token** ist der Benutzer `hublot@pve!nom-du-jeton` und das Passwort sein Secret. Liste und Aktionen funktionieren, die Konsolen aber nicht: Proxmox lehnt dort Token ab. Die Weboberfläche verlangt dann eine Anmeldung.

Die **zweistufige Authentifizierung** per Code (TOTP) wird im Tab abgefragt.

## Zertifikat

Proxmox hat oft ein selbstsigniertes Zertifikat. Hublot zeigt dann dessen SHA-256-Fingerabdruck an und sendet nichts, bevor du ihn akzeptierst. Er wird im Eintrag gespeichert. Ändert sich das Zertifikat, hält Hublot an und warnt dich.

Zum Vergleichen, auf dem Server: `openssl x509 -in /etc/pve/local/pve-ssl.pem -noout -fingerprint -sha256`.

## Die Liste

- Sie wird alle 15 Sekunden neu eingelesen, solange der Tab sichtbar ist.
- Die Adresse einer VM kommt vom QEMU-Gast-Agent: Ohne ihn bleibt sie leer. Die eines Containers wird direkt ausgelesen.
- **Doppelklick**: öffnet den RDP- oder SSH-Eintrag der Maschine, erkannt an ihrer Adresse oder ihrem Namen im selben Ordner.
- Ein ähnlicher Eintrag in einem anderen Ordner wird im Rechtsklickmenü angeboten, aber nie von selbst geöffnet: Zwei Kunden können dieselbe Adresse haben.

## Die Einträge anlegen

**Einträge anlegen…** listet die Maschinen auf, die noch keinen haben. Windows wird als RDP vorgeschlagen, alles andere als SSH. Hake an, wähle den Ordner und lege an.

![Anlegen der fehlenden Einträge](../img/de/creer-fiches.png)

## Konsole

**Konsole** zeigt den Bildschirm der Maschine, auch wenn ihr Netzwerk ausgefallen ist. Sie öffnet sich im privaten Modus: Nichts bleibt im Verlauf zurück.

## Weboberfläche

Die Schaltfläche **Weboberfläche** öffnet die Proxmox-Seite, bereits angemeldet.

## Starten, stoppen, neu starten

Jede Aktion verlangt eine Bestätigung, und Hublot verfolgt den Vorgang bis zum Ende.

- **Herunterfahren** und **Neu starten** laufen über das Betriebssystem der Maschine.
- **Hart ausschalten** ist wie den Stecker zu ziehen. Nimm es nur für eine hängende Maschine.

## Snapshots

![Die Snapshots einer Maschine](../img/de/snapshots.png)

Du kannst Snapshots erstellen, zu ihnen zurückkehren oder sie löschen. Der Name beginnt mit einem Buchstaben und darf nur Buchstaben, Ziffern, `-` und `_` enthalten.

> Ein Snapshot ist keine Sicherung. Das Wiederherstellen löscht endgültig alles, was sich seitdem geändert hat.

## Erforderliche Rechte

| Für | Proxmox-Rechte |
|---|---|
| Die Liste ansehen | `VM.Audit`, `Sys.Audit`, `Datastore.Audit` (die Rolle `PVEAuditor` hat sie) |
| Die Adresse einer VM lesen | `VM.Monitor`, oder `VM.GuestAgent.Audit` ab Proxmox 9 |
| Eine Konsole öffnen | `VM.Console` |
| Starten und stoppen | `VM.PowerMgmt` |
| Snapshots | `VM.Snapshot` und `VM.Snapshot.Rollback` |

Mit einem Konto, das nur lesen darf, zeigt Hublot die Liste an, und der Server lehnt den Rest ab.

> Dieser Teil wurde an simulierten Servern getestet. Mach deinen ersten Versuch an einer unkritischen Maschine. Siehe [was geprüft wurde](fiabilite.md).
