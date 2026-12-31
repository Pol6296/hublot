# Synology- und QNAP-NAS

Ein Eintrag vom Typ **Synology** oder **QNAP** öffnet die Oberfläche des NAS in einem Tab und meldet sich selbst an.

> Dieser Teil wurde auf simulierten Anmeldeseiten getestet, noch nicht an einem echten NAS. Siehe [was geprüft wurde](fiabilite.md).

## Den Eintrag anlegen

1. **+ Neu › Synology** oder **QNAP**.
2. Host: die Adresse des NAS. Ohne Port verwendet Hublot `https` und den Port 5001 für Synology, 443 für QNAP. Andernfalls gib die ganze Adresse an, etwa `http://nas.lan:5000` oder `http://nas.lan:8080`.
3. Benutzer und Passwort: im Tresor oder mit Bitwarden verknüpft.

## Die Anmeldung über zwei Seiten

Das NAS fragt erst nach dem Benutzernamen, dann auf der nächsten Seite nach dem Passwort. Hublot füllt den Benutzernamen aus, geht weiter, wartet auf das Passwortfeld, füllt es aus und bestätigt.

- Das Passwort wird nur **einmal pro Tab** gesendet. Ein NAS sperrt deine Adresse nach mehreren Fehlversuchen.
- Wird es abgelehnt, oder nach einer Abmeldung, korrigiere den Eintrag und klicke dann auf **Ausfüllen**.
- Einen Code für die zweistufige Authentifizierung musst du selbst eintippen.
- Nichts wird ausgefüllt, wenn die Seite nicht die Adresse des Eintrags hat.

## Dies ist keine sichere Verbindung

Ein NAS hat oft ein selbstsigniertes Zertifikat. Wie du diese Warnung abschaltest, steht unter [Webseiten](web.md).
