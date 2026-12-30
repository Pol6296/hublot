# Veeam

Ein Veeam-Eintrag zeigt die Sicherungsjobs, ihr letztes Ergebnis und den Zustand der Repositorys, ohne die Veeam-Konsole zu öffnen.

![Die Jobs eines Veeam-Servers](../img/de/veeam.png)

> Dieser Teil wurde an simulierten Servern getestet, noch nicht an einem echten Veeam-Server. Siehe [was geprüft wurde](fiabilite.md).

## Den Eintrag anlegen

1. **+ Neu › Veeam**.
2. Host: die Adresse des Servers mit Veeam Backup & Replication. Gibst du keinen Port an, wird 9419 ergänzt, der Port seiner API.
3. Benutzer: ein Windows-Konto mit einer Rolle in Veeam, etwa `SERVEUR\administrateur`.
4. Passwort: im Tresor gespeichert oder mit Bitwarden verknüpft.

Nur zum Ansehen genügt die Rolle **Veeam Backup Viewer**. Nötig sind Veeam 11 oder neuer und der offene Port 9419 zwischen deinem PC und dem Server.

## Zertifikat

Veeam hat oft ein selbstsigniertes Zertifikat. Hublot zeigt dessen Fingerabdruck an und sendet nichts, bevor du ihn akzeptierst. Ändert sich das Zertifikat, hält Hublot an und warnt dich.

## Was du siehst

- **Jobs**: Status, letztes Ergebnis, letzter und nächster Lauf. Zuerst stehen die laufenden, dann die fehlgeschlagenen Jobs.
- **Verlauf**: die letzten 100 Läufe, mit der Meldung von Veeam.
- **Repositorys**: belegter Speicherplatz, ab 90 % in Rot.

Die Uhrzeiten sind die, die der Server liefert. Die Seite wird alle 30 Sekunden neu eingelesen, solange der Tab sichtbar ist.

## Starten, wiederholen, stoppen

Wähle einen Job aus. Jede Aktion verlangt eine Bestätigung.

- **Starten**: Der Job läuft sofort, mit seinen üblichen Einstellungen.
- **Fehler wiederholen**: Nur die fehlgeschlagenen Objekte werden erneut bearbeitet.
- **Stoppen**: Veeam beendet das laufende Objekt und hält dann an.

## Wenn die Verbindung abgelehnt wird

Das Passwort wird nur einmal gesendet, damit das Konto nicht gesperrt wird. Korrigiere es im Tab und dann im Eintrag. Ein Konto mit der zweistufigen Authentifizierung von Veeam kann abgelehnt werden: Verwende dann ein Dienstkonto.
