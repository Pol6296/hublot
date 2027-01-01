# Was geprüft wurde, und womit

Diese Seite trennt, was auf echter Hardware gelaufen ist, von dem, was nur an **simulierten** Servern getestet wurde. Ein simulierter Test prüft die in der Herstellerdokumentation beschriebenen Antworten. Er beweist nicht, dass deine Version genauso antwortet.

| Funktion | Automatische Tests | Echter Dienst |
|---|---|---|
| Proxmox VE | Simulierter Server | **Nie getestet** |
| vCenter | Simulierter Server | **Nie getestet** |
| Einzelner ESXi | Simulierter Server | **Nie getestet** |
| Hyper-V | Simulierter Host | **Nie getestet** |
| Veeam Backup & Replication | Simulierter Server | **Nie getestet** |
| Synology- und QNAP-NAS | Nachgebildete Anmeldeseiten | **Nie getestet** |
| iLO und iDRAC, Webseite | Nachgebildete Anmeldeseiten | **Nie getestet** |
| iLO und iDRAC, Zustand | Simulierte Karten | **Nie getestet** |
| SSH, SFTP, Sprunghost und Tunnel | Test-SSH-Server auf diesem PC | Kein echtes Gerät |
| Leistung eines Servers | Windows: dieser PC. Linux: SSH-Testserver | Aus der Ferne **nie geprüft** |
| VNC | Testserver auf diesem PC | Kein echtes Gerät |
| Telnet | Simulierter Server auf diesem PC | **Nie getestet** |
| Serieller Port | Simulierter Port und ein an diesem PC nicht vorhandener Port | **Nie getestet** |
| RDP in einem Tab | Geschlossener Port, Tastatur und Mauszeiger, ohne Remotedesktop | Kein RDP-Server in den Tests |
| OpenVPN | Nachgebildetes OpenVPN GUI und isolierter Tunnel zwischen zwei Programmen dieses PCs | Kein Kunden-VPN, kein Befehl an das echte OpenVPN GUI |
| Import aus RDM, mRemoteNG | Fiktive Dateien | Keine echte mRemoteNG-Datei |
| Import aus KeePass | Fiktive Datenbanken und öffentliche Testdatenbanken von KeePassXC | Keine persönliche Datenbank |
| Windows Hello | Simulierter Signierer | **Nie getestet** |
| Sicherung, Wiederherstellung, verschlüsseltes Notizbuch | Fiktive Dateien, in der Anwendung | Nur Ordner dieses PCs |

## Simulierte Störungen

Für Proxmox, vCenter, ESXi und Veeam decken die Tests auch ab:

- der Server ist nicht erreichbar, zu langsam oder mittendrin getrennt;
- eine Fehlerseite anstelle der erwarteten Antwort, eine leere oder unvollständige Antwort;
- ein abgelehntes Passwort, ein Konto ohne Rechte, eine abgelaufene Sitzung, ein Zwei-Faktor-Code;
- ein unbekanntes oder geändertes Zertifikat.

Nach einem abgelehnten Passwort versucht es Hublot **nie von selbst** erneut: Es fragt noch einmal.

## Erster Test an einem echten Server

1. Nimm ein Konto mit **nur Lesezugriff**.
2. Öffne den Eintrag und vergleiche die Liste mit der Oberfläche des Herstellers.
3. Probiere die Aktionen (Starten, Snapshot…) an einer unkritischen Maschine aus.
4. Bei Abweichungen hält **Menü › Technisches Protokoll** die Meldung fest, ohne Passwort.
