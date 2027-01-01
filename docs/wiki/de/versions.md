# Versionshinweise

Was jede Version von Hublot hinzugefügt, verbessert und behoben hat. Die neueste steht oben.

> Nur an Simulationen geprüft: Windows Hello, iLO, iDRAC, Proxmox, vCenter, Hyper-V, Veeam, NAS, Telnet und serieller Port. Siehe [Was geprüft wurde](fiabilite.md).

## 0.21.0 · Leistung, Kundenseiten und Platz für Fehler

1. Januar 2027

- **Leistung eines Servers** in seinem Eintrag: Prozessor, Arbeitsspeicher, Datenträger und Netzwerk, mit technischen Details. Windows und Linux, ohne Installation.
- **Kundenseite**: Kontakte, Vertragsnummer und Hinweise, von jedem Eintrag aus mit einem Klick.
- **Löschen rückgängig machen**: per Schaltfläche oder Strg+Z, samt Passwörtern.
- **Frühere Passwörter**: Die letzten fünf jedes Eintrags bleiben mit Datum im Tresor.
- **Inventar eines Kunden**: die Liste seiner Server zum Drucken oder Versenden, ohne Konto und ohne Passwort.
- **Dateien ziehen**: aus dem Explorer auf einen SSH-Server.
- **Diskreter Modus**: Eine Schaltfläche verbirgt Kundennamen und Adressen beim Teilen des Bildschirms.

## 0.20.0 · Besser lesbar, mit Berichten und Warnungen

1. Januar 2027

- **Einsatzbericht**: eine Seite pro Kunde mit Datum, Dauer und Servern, zum Senden oder Drucken.
- **Zertifikate**: Hublot warnt, bevor das einer Webseite abläuft.
- **Ausfall eines Hosts**: Der Multi-Ping sendet eine Windows-Benachrichtigung, wenn er ausfällt oder zurückkehrt, auch bei minimiertem Hublot.
- **Textgröße** einstellbar, für die Oberfläche und für das Terminal, und von einem Start zum nächsten behalten.
- **Linke Spalte** mit Strg+B ausblenden oder wieder anzeigen.
- **Zentrierte Seiten**: Einstellungen, Dashboard, Zustand und Import, wie die Netzwerktools.

## 0.19.1 · Übersichtlichere Netzwerktools

1. Januar 2027

- **Nur ein Menü** in den Netzwerktools: Die Seite wiederholt das Menü des linken Bereichs nicht mehr.
- **Zentrierte Seite**: Der Inhalt passt sich der Fensterbreite an und bleibt in der Mitte.

## 0.19.0 · Weitermachen, wo du aufgehört hast, und mehr Hardware

1. Januar 2027

- **Sitzungen wiederherstellen**: Beim Start bietet Hublot an, die Sitzungen vom letzten Mal wieder zu öffnen.
- **Mehrere Einträge bearbeiten**, mit Vorschau davor und Rückgängig danach. Strg+E öffnet das Fenster.
- **Zustand eines Servers**: Festplatten, RAID, Netzteile, Lüfter und Temperaturen, aus iLO oder iDRAC gelesen.
- **Hyper-V**: Maschinen, Status, Snapshots und Konsole, wie bei Proxmox und vCenter.
- **Telnet und serieller Port**: die Konsole eines Switches in einem Tab, mit Break-Signal.
- **Traceroute**, in den Netzwerktools, bei jedem Eintrag und in der Diagnose.
- **KeePass-Import**: Eine KDBX-Datenbank 3 oder 4 kommt direkt in den Tresor.
- **Windows Hello** öffnet den Tresor per Fingerabdruck, Gesicht oder PIN. Anfangs ausgeschaltet.
- **Alte Kopien des Notizbuchs**: Hublot bietet an, sie aufzuräumen.
- **Versionshinweise**: diese Seite.

## 0.18.2 · Acht Sprachen und Netzwerkprofile

31. Dezember 2026

- **Sprachen**: Französisch, Englisch, Deutsch, Spanisch, Portugiesisch, Russisch, Japanisch und Chinesisch, auch im Wiki.
- **Netzwerkprofile**: Adresse, Gateway und DNS einer Netzwerkkarte mit einem Klick geändert, mit Weg zurück.
- **Umstieg von RDM**: drei Schritte auf dem Bildschirm. Ein verschlüsselter Export wird erkannt und erklärt.
- **Tresor**: Sperre nach 180 Minuten ohne Aktivität, mit einem Regler einstellbar.
- **Behoben**: eine bekannte Ursache für Abstürze beim Schließen, durch Grafiktreiber.

## 0.18.1 · Das Masterpasswort, wann du willst

30. Dezember 2026

- **Frist nach Wahl**: von 5 Minuten bis 8 Stunden ohne Aktivität oder nur beim Start.
- **Behoben**: Eine späte Ablehnung durch OpenVPN wird angezeigt, statt bei „Wird verbunden“ zu bleiben.

## 0.18.0 · Sehen, was offen ist

30. Dezember 2026

- **Offene Einträge**: Eine Markierung im Baum zeigt die offenen Einträge und den angezeigten.
- **Drei linke Spalten**: Klassisch, Kompakt oder Komfort.
- **Ein Passwort sehen**: Schaltfläche „Anzeigen“, 30 Sekunden lang, bei offenem Tresor.
- **OpenVPN**: Ein Eintrag öffnet das Profil eines Kunden über OpenVPN GUI.
- **Logos** für Aruba, HPE, vCenter, ESXi und Hyper-V, für Hublot gezeichnet.
- **Sicherungen**: Verlauf der Versuche und Erinnerung, eine Wiederherstellung zu testen.
- **Rückfrage** vor dem Schließen einer verbundenen Sitzung.
- **Geändert**: Jedes Passwort wird für sich bewertet, ohne mehrfach verwendete zu melden.

## 0.17.0 · Hublot aktualisiert sich

30. Dezember 2026

- **Eingebautes Update**: Hublot meldet eine neue Version, zeigt die Neuerungen und lädt, prüft und ersetzt die exe, wenn du klickst.
- **Nach Updates suchen**, jederzeit neben der Versionsnummer.
- **Behoben**: Ein Programm, das sofort nach dem Start endet, lässt seinen Tab nicht mehr offen.

## 0.16.0 · Der Baum, wie du ihn willst

30. Dezember 2026

- **Den Baum ordnen**: Ziehe einen Eintrag oder Ordner darüber, darunter oder hinein, oder nutze Alt+↑ und Alt+↓.
- **Mehrere Einträge auswählen** mit Umschalt+Klick, dann zusammen verschieben, öffnen oder löschen.
- **Einen ganzen Ordner löschen**, nachdem du die Liste gesehen hast.
- **Automatische Logos** nach Typ und Name des Eintrags: Windows, Proxmox, VMware, Veeam, Synology, Sophos…
- **Behoben**: Das Fenster für Symbol und Farbe passt auf einen kleinen Bildschirm.

## 0.15.0 · Zuverlässiger

30. Dezember 2026

- **Geprüfte Sicherungen**: Hublot meldet eine fehlende, alte oder beschädigte Sicherung.
- **Verschlüsseltes Notizbuch**, wahlweise: Namen, Adressen, Konten und Befehle.
- **Dashboard** pro Kunde: unerreichbare Server, fehlgeschlagene Sicherungen, ausgeschaltete Maschinen.
- **Diagnose** einer Verbindung: Name, Netzwerk, Port, Zertifikat oder SSH-Schlüssel.
- **mRemoteNG-Import**, mit Vorschau und Duplikaten.
- **Suchfilter** nach Kunde, Typ, Konto oder Status.
- **Behoben**: ständig wechselnder Mauszeiger, Tastatur nach der Rückkehr ins Terminal verloren, Eintrag ohne Warnung geschlossen, abgelehntes Passwort erneut an Proxmox oder vCenter gesendet.

## 0.14.0 · Veeam, NAS und vollständiger Scanner

24. Dezember 2026

- **Veeam**: Sicherungsjobs, Verlauf und freier Platz der Repositorys.
- **NAS von Synology und QNAP**: Benutzername, dann Passwort, Seite für Seite ausgefüllt.
- **Bereich Tools** neben Verbindungen.
- **Netzwerkscanner**: mehrere Bereiche auf einmal, gängige Ports oder alle 65.535.
- **Rechtsklick ins Leere** der linken Spalte: neue Verbindung oder neuer Ordner.
- **Behoben**: Die Schaltfläche Hell/Dunkel kehrt zu deinem letzten Design zurück, auch OLED.

## 0.13.0 · Saubere Anzeige und technisches Protokoll

23. Dezember 2026

- **Technisches Protokoll**: Aktionen, Verbindungen, Abbrüche, Fehler und Abstürze, mit Uhrzeit.
- **Behoben**: abgeschnittene oder überlappende Texte in rund zehn Ansichten, in kleinen Fenstern nicht wählbare Typen, Tab außerhalb des Bildschirms geöffnet.

## 0.12.0 · Weniger doppelte Konten

23. Dezember 2026

- **Konten bündeln**: Einträge mit demselben Konto können es gemeinsam nutzen.
- **Eine Sicherung wiederherstellen**, vom gewählten Datum.
- **SSH-Sprunghost**: über einen Server die dahinter liegenden erreichen, per SSH, RDP oder Web.
- **Gruppeneingabe**: derselbe Befehl an mehrere SSH-Sitzungen.
- **Behoben**: Rechtsklickmenü hinter einem RDP-Desktop verborgen, Standby trotz der Option.

## 0.11.0 · Weniger tote Tabs

23. Dezember 2026

- **Der Tab schließt sich**, wenn du dich abmeldest, bei RDP und SSH.
- **Automatisches Wiederverbinden** nach einem Netzausfall, höchstens fünf Versuche.
- **VPN des Kunden**: vor der Verbindung geöffnet, nach der letzten Sitzung getrennt.
- **Live-Status**: Ein Punkt pro Eintrag zeigt, ob der Server antwortet.
- **Zwei Netzwerkscans vergleichen**, mit CSV-Export.
- **Tresor**: zusammen mit Windows gesperrt, Frist einstellbar.
- **Kurze Animationen**, die sich abschalten lassen.

## 0.10.0 · Hypervisoren und Wiki

23. Dezember 2026

- **Proxmox, vCenter und ESXi**: Liste der Maschinen, Konsole, Start, Stopp und Snapshots.
- **Wiki**: F1 öffnet die bebilderte Hilfe, ohne Internetverbindung.
- **Zertifikat von Webseiten**: Eine Option pro Eintrag vermeidet die Warnung einer iLO oder iDRAC.

## 0.9.0 · Ein Konto pro Kunde

22. Dezember 2026

- **Gemeinsame Konten**: ein Passwort für mehrere Einträge nur einmal ändern.
- **Ordnereinstellungen**: Konto, Domäne, Gateway und RDP-Optionen, von den Einträgen übernommen.
- **Verbindungsprotokoll**: wer, wann und wie lange, mit CSV-Export.
- **SSH-Befehle**: eine Schaltfläche pro Befehl über dem Terminal.
- **Passwortbericht**: schwache oder seit über einem Jahr unveränderte.
- **Entfernt**: der Update-Hinweis der 0.8, in anderer Form in der 0.17 zurück.

## 0.8.0 · Update-Hinweis

22. Dezember 2026

- **Update-Hinweis** unten links, neben der Versionsnummer.

## 0.7.0 · Startgruppen

22. Dezember 2026

- **Erster Start**: Eine Seite stellt Hublot vor, dann übernimmt ein Assistent die Einträge aus Remote Desktop Manager.
- **Startgruppen**: alle Einträge eines Einsatzes auf einmal geöffnet.
- **Vorlagen** für Multi-Ping und Scanner, um eine Prüfung mit einem Klick zu wiederholen.
- **Benchmark erklärt**, und fünf Optimierungen zur Wahl.
- **Einstellungen** nach Kategorien geordnet, Netzwerktools neu gestaltet, Version unten links angezeigt.
- **Behoben**: linke Spalte, die sich von selbst bewegte, fehlende Temperatur in der unteren Leiste.

## 0.6.0 · iLO, iDRAC und komplette Überprüfung

22. Dezember 2026

- **iLO und iDRAC**: in einem Tab geöffnet, Zugangsdaten ausgefüllt.
- **Browser pro Webeintrag**: Hublot, der von Windows, Chrome, Edge oder Firefox.
- **Schneller**: Mit 5.000 Einträgen wird ein Bild in 0,8 ms statt 61,6 ms gezeichnet.
- **Behoben**: Umbenennen mit F2, Tastenkürzel in Terminal und VNC, kopiertes Passwort im Windows-Verlauf, angehaltene Sicherungen bei minimiertem Fenster.

## 0.5.0 · Keine andere Software nötig

22. Dezember 2026

- **Eingebautes SSH**, mit Prüfung des Server-Fingerabdrucks vor jedem Passwort.
- **SFTP-Dateien** neben dem Terminal.
- **VNC und Remote-PowerShell** in einem Tab.
- **RDM-Passwörter** in den Tresor geholt, auf demselben PC.
- **Ein einziger Tab pro Eintrag**: Ein Klick zeigt den Eintrag, ein Doppelklick öffnet die Sitzung.
- **Entfernt**: die Starter für PuTTY, WinSCP, MobaXterm und die anderen externen Tools.

## 0.4.0 · Sitzungen im Fenster

22. Dezember 2026

- **RDP und SSH in einem Tab**, mit Bereichen nebeneinander.
- **Eingebauter Browser** für Webseiten.
- **Bitwarden**: Zugangsdaten der Einträge und Ausfüllen von Seiten.
- **Geplante Sicherungen** in mehrere Ordner, mit Prüfung.
- **RDP-Dateien** ohne Verlust importiert und exportiert.
- **Elf Designs**, Symbol und Farbe pro Eintrag und pro Ordner.
- **Standby verhindern**, solange Hublot geöffnet ist.

## 0.3.0 · RDP-Optionen und Netzwerktools

21. Dezember 2026

- **Vollständige RDP-Optionen**: Anzeige, lokale Ressourcen, Programme, Gateway.
- **Multi-Ping**: Statistiken, Kurven und CSV-Export.
- **Netzwerkscanner**: Name, MAC-Adresse, Hersteller und offene Ports.
- **Benchmark** des PCs, mit sechs Tests und einer Punktzahl.

## 0.2.0 · Aus Relais wird Hublot

21. Dezember 2026

- **Neuer Name**, neues Logo, helles und dunkles Design.
- **Oberfläche mit Tabs**: Baum, Favoriten, zuletzt verwendete Einträge und Palette Strg+K.
- **Import aus Remote Desktop Manager**, mit Vorschau und Duplikaten.
- **Untere Leiste**: Prozessor, Speicher, Festplatte und Netzwerk.
- **Sicherheit**: Zwischenablage nach 30 Sekunden geleert, Adressen vor jedem Start geprüft.

## 0.1.0 · Der Anfang

21. Dezember 2026

- **Relais**, der erste Name von Hublot: eine einzige exe, ohne Installation und ohne Administratorrechte.
- **Notizbuch der Verbindungen**: RDP, SSH, VNC, Web und PowerShell, in Ordnern, mit Suche und Favoriten.
- **Tresor, verschlüsselt** mit einem Masterpasswort, in einer Datei neben der exe.
- **Erste Tools**: Ping, Ports, DNS, Wake-on-LAN, Subnetz und Passwortgenerator.
