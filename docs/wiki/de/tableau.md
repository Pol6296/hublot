# Dashboard

**Menü › Dashboard** zeigt eine Karte pro Kunde: was Hublot schon weiß, und seit wann.

![Das Dashboard](../img/de/tableau.png)

> Das Öffnen dieser Seite sendet nichts ins Netzwerk. Sie zeigt erneut, was Hublot zuletzt gesehen hat.

| Zeile | Woher die Information stammt |
|---|---|
| Server | Der [Live-Status](clients.md), falls für den Ordner aktiviert |
| Ein Hypervisor | Das letzte Auslesen seines Eintrags vom Typ [Proxmox](proxmox.md), [vCenter](vcenter.md) oder [Hyper-V](hyperv.md) |
| Eine iLO oder eine iDRAC | Der letzte Abruf des [Zustands](web.md), aus ihrem Eintrag angefordert |
| Ein Veeam-Server | Das letzte Auslesen seines [Veeam](veeam.md)-Eintrags |
| Zertifikate | Die von Webseiten, die abgelaufen sind oder bald ablaufen, siehe [Webseiten](web.md) |
| Letzte Besuche | Die drei letzten Verbindungen bei diesem Kunden |

## Die Farben lesen

- **Rot**: ein festgestellter Fehler. Ein Server, der nicht antwortet, eine fehlgeschlagene Sicherung, ein Repository oder Knoten, der offline ist, ein abgelaufenes Zertifikat. Die Karte ist dann rot umrandet.
- **Orange**: eine Warnung, ein Zertifikat, das in weniger als 30 Tagen abläuft, ein nicht möglicher Abruf oder ein Stand, der älter als 24 Stunden ist.
- **Grau**: fehlende Daten. „Noch nie ausgelesen“ oder „Live-Status für diesen Ordner nicht aktiviert“ heißen nicht, dass alles in Ordnung ist.
- **Eine ausgeschaltete Maschine** wird aufgeführt, zählt aber nicht als Fehler: Vielleicht ist das Absicht.

Schlägt der letzte Abruf fehl, behält Hublot den vorherigen Stand mit seinem Alter und zeigt den Grund des Fehlers an.

## Aktualisieren

Klicke auf den Namen des Hypervisors, der iLO- oder iDRAC-Karte oder des Veeam-Servers und verbinde dich. Solange sein Tab offen ist, werden seine Zahlen aktualisiert, außer bei einer iLO- oder iDRAC-Karte, die nur auf deine Anforderung neu ausgelesen wird. Sie werden in `releves.json` gespeichert, ohne Passwort.

## Was ein Kunde ist

**Ein Kunde =** legt die Ordnerebene fest: Hauptordner, Unterordner oder automatisch. Bei „automatisch“ wird ein einzelner Ordner wie „Clients“, der alles Übrige enthält, übersprungen.
