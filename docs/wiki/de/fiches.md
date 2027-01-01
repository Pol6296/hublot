# Einträge

Ein Eintrag beschreibt eine Verbindung. **+ Neu** bietet sechzehn Typen an: RDP, SSH, VNC, [Telnet, Serieller Port](telnet.md), PowerShell, [OpenVPN](openvpn.md), Web, iLO, iDRAC, Proxmox, vCenter, [Hyper-V](hyperv.md), Veeam, Synology und QNAP.

![Der Editor eines Eintrags](../img/de/editeur.png)

## Die wichtigsten Felder

| Feld | Gut zu wissen |
|---|---|
| Name | Pflichtfeld. Wird im Baum und auf dem Tab angezeigt |
| Host | DNS-Name, IPv4- oder IPv6-Adresse oder Webadresse |
| Port | Je nach Typ vorbelegt: RDP 3389, SSH 22, VNC 5900, Web 443, PowerShell 5985 |
| Ordner | `/` trennt die Ebenen, zum Beispiel `Clients/Acme` |
| Benutzer und Domäne | Bleiben sie leer, können sie vom Ordner oder von einem gemeinsamen Konto kommen |
| Anmeldedaten | Siehe unten |
| Öffnen | Integriert (Tab in Hublot) oder Extern (Windows-Programm) |

## Anmeldedaten

- **Gespeichertes Passwort**: verschlüsselt im [Tresor](coffre.md).
- **Immer nach dem Passwort fragen**: Nichts wird gespeichert.
- **Keine**: Hublot liefert nichts.
- **Gemeinsames Konto**: das in der Liste gewählte, siehe [Kunden und Ordner](clients.md).
- **Bitwarden**: Das verknüpfte Element hat Vorrang vor dem Tresor, siehe [Bitwarden](bitwarden.md).

Der Editor gibt dem Passwort eine **Bewertung** von 0 bis 4 (schwach, mittel oder stark), schätzt, wie lange es zu erraten dauert, und schlägt Verbesserungen vor. Die Bewertung hängt nur von diesem Passwort ab. Alles geschieht auf diesem PC, ohne Netzwerk, siehe [Tresor und Bericht](coffre.md).

## Ordnung halten

- **Tags**: durch Kommas getrennte Wörter, die die Suche findet.
- **Status**: Normal, In Wartung, Außer Betrieb oder Gesperrt, mit einer Meldung. „Gesperrt“ verhindert die Verbindung.
- **Ablaufdatum**: `JJJJ-MM-TT`. Ein abgelaufener Eintrag zeigt vor der Verbindung eine Warnung.
- **Priorität**: Die höchsten zuerst, in einem Ordner, den du nicht von Hand sortiert hast.
- **Titel des Tabs**: ersetzt den Namen auf dem Tab.

## Mehrere Einträge bearbeiten

Wähle in der linken Spalte Einträge mit Umschalt oder Strg+Umschalt aus, dann Rechtsklick › **… Verbindungen bearbeiten…**. Ein Rechtsklick auf einen Ordner bietet das für seinen gesamten Inhalt an.

![Das Fenster zum gemeinsamen Bearbeiten](../img/de/plusieurs.png)

1. Kreuze nur an, was sich ändern soll. Der Rest bleibt, wie er ist.
2. **Vorschau** listet jeden Eintrag mit dem alten und dem neuen Wert auf. Einträge, die eine Einstellung nicht annehmen, bleiben unverändert, mit Angabe des Grunds.
3. **Anwenden** speichert alles auf einmal: Entweder klappt alles, oder nichts ändert sich.

**Änderung rückgängig machen** stellt alles wieder her, auch Passwörter, solange Hublot offen ist und keiner dieser Einträge seitdem geändert wurde. Du findest es auch mit Strg+K.

## Logo, Symbol und Farbe

Jeder Eintrag trägt das Logo seines Typs: Windows für RDP, SSH, VNC, PowerShell, iLO, iDRAC, Proxmox, vCenter, ESXi, Veeam, Synology, QNAP oder OpenVPN. Eine RDP-Verbindung zu einer **Hyper-V**-Konsole, oder deren Name „Hyper-V“ enthält, bekommt das Hyper-V-Logo.

Ein gewöhnlicher **Web**-Eintrag bekommt das Logo des Herstellers, der in seinem Titel genannt ist: „FortiGate Lyon“, „Aruba Central“, „Sophos siège“ oder „UniFi“. Eine Adresse auf Port 4444, dem der Sophos-Konsole, bekommt das Sophos-Logo. Sonst ist es ein Globus.

So änderst du es: **Bearbeiten**, Tab **Oberfläche**. Die weiteren Logos stehen unter den Symbolen. Das erste Feld stellt das automatische Logo wieder her. Ordner können dieselben Logos bekommen.

Aruba, HPE, vCenter, ESXi, Hyper-V, SSH, VNC, iLO und Sophos haben ein **für Hublot gezeichnetes** Zeichen, weil ihr offizielles Logo nicht frei weitergegeben werden darf. Die übrigen stammen von Simple Icons. Alle stecken in der exe: Nichts wird heruntergeladen.

![Die Auswahl eines Symbols oder Logos](../img/de/logos.png)

Wähle ein Symbol aus dem eingebauten Satz oder importiere ein PNG-, SVG- oder ICO-Bild von höchstens 2 MB. Es wird nach `icons/` neben `hublot.exe` kopiert. Die Farbe wählst du aus der Palette oder frei. Ordner haben dieselben Einstellungen, per Rechtsklick.

## Leistung des Servers

Der Eintrag eines RDP-, PowerShell- oder SSH-Servers zeigt Prozessor, Arbeitsspeicher, den vollsten Datenträger und das Netzwerk. **Technische Details** ergänzt die aktivsten Programme, die Datenträgeraktivität, die Netzwerkkarten und die genaue Systemversion.

![Die Leistung eines Servers in seinem Eintrag](../img/de/performances.png)

- Windows wird über WMI gelesen: Nötig sind ein **Administratorkonto** des Servers und die offene Regel „Windows-Verwaltungsinstrumentation (WMI)“ in seiner Firewall. Linux wird über SSH mit dem Konto des Eintrags gelesen; öffne einmal eine Sitzung, um den Schlüssel des Servers zu akzeptieren.
- Auf dem Server wird nichts installiert. Gelesen wird alle 3 Sekunden, **nur solange der Eintrag angezeigt wird**.
- Ein abgelehntes Konto wird nie von selbst erneut gesendet: **Leistung lesen** versucht es noch einmal.
- Hinter einem VPN kommen die Werte, sobald eine Sitzung es nutzt. Über einen SSH-Sprunghost lässt sich nur Linux lesen, über ein RDP-Gateway nichts.
- Unter **Einstellungen › Verbindungen** kannst du festlegen, dass nur auf Klick gelesen wird.

> Nur auf diesem PC und an simulierten Servern geprüft, siehe [Was geprüft wurde](fiabilite.md).

## Das Passwort ansehen

**Anzeigen** neben dem Passwort zeigt es im Klartext, im Eintrag oder im Editor. Ist der Tresor gesperrt, fragt Hublot zuerst nach dem Masterpasswort.

- Es wird nach 30 Sekunden, beim Sperren des Tresors oder mit **Ausblenden** wieder verdeckt.
- Ein Eintrag, der ein gemeinsames Konto nutzt, zeigt das Passwort des Kontos.
- Um es anderswo zu verwenden, nimm lieber **Passwort kopieren**: Was du im Editor von Hand markierst, landet im Windows-Verlauf.

## Frühere Passwörter

Wenn sich ein Passwort ändert, behält der Tresor die fünf vorherigen mit dem Datum der Änderung. **… frühere** neben dem Passwort listet sie auf: Du kannst eines anzeigen oder kopieren oder **Alle löschen…** wählen. Mit dem Eintrag werden auch sie gelöscht.

## Kopiertes Passwort

**Passwort kopieren** legt es für 30 Sekunden in die Zwischenablage. Es gelangt weder in den Zwischenablageverlauf von Windows (Win+V) noch in dessen Synchronisierung.
