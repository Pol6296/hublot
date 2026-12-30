# vCenter und ESXi

Ein vCenter-Eintrag funktioniert wie ein [Proxmox](proxmox.md)-Eintrag: Liste der Maschinen, Anlegen der Einträge, Konsole, Ein- und Ausschalten und Snapshots. Der Host kann ein vCenter oder ein einzelner ESXi sein.

## Den Eintrag anlegen

1. **+ Neu › vCenter**.
2. Host: `vcenter.domaine.lan` oder die Adresse eines ESXi.
3. Benutzer: `administrator@vsphere.local`, oder `root` bei einem ESXi.
4. Passwort: im Tresor oder mit Bitwarden verknüpft.

## Unterschiede zu Proxmox

- Hublot nutzt die SOAP-API von vSphere (`/sdk`), die auf vCenter und ESXi vorhanden ist.
- Adresse, Name und Betriebssystem kommen von VMware Tools. **Herunterfahren** und **Neu starten** brauchen sie ebenfalls.
- Der Name eines Snapshots ist frei wählbar. Snapshots werden als Baum angezeigt.
- **Konsole**: Beim vCenter öffnet sie sich mit einem Einmalticket. Bei einem ESXi öffnet Hublot die Seite der Maschine in der Weboberfläche, wo du dich anmeldest.
- **Weboberfläche**: Die Anmeldeseite von VMware erscheint, und Hublot kann sie ausfüllen.

> Ein ESXi mit der kostenlosen Lizenz erlaubt über die API nur das Lesen: Die Liste wird angezeigt, Aktionen werden abgelehnt.

## Erforderliche Rechte

| Für | vSphere-Rechte |
|---|---|
| Die Liste ansehen | Die Rolle „Read-only“ |
| Eine Konsole öffnen | Virtual machine › Interaction › Console interaction |
| Starten und stoppen | Virtual machine › Interaction › Power On, Power Off, Reset |
| Snapshots | Virtual machine › Snapshot management |

> Dieser Teil wurde an simulierten Servern getestet. Mach deinen ersten Versuch an einer unkritischen Maschine. Siehe [was geprüft wurde](fiabilite.md).
