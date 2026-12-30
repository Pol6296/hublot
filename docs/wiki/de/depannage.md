# Problemlösung

Scheitert eine Verbindung, beginne mit der **[Diagnose](diagnostic.md)** auf dem Eintrag. Für alles Übrige öffne **Menü › Technisches Protokoll**, Filter **Fehler und Abstürze**, siehe [Protokolle](journal.md).

| Problem | Zu prüfen |
|---|---|
| Hublot fragt bei jeder Verbindung nach einem Passwort | Der Eintrag hat kein Passwort im Tresor. Nach einem Import aus RDM musst du die Passwörter [abrufen](import.md) |
| Der Tresor sperrt sich oft wieder | Stelle die Zeit unter **Einstellungen › Passwörter** ein |
| Der Tab schließt sich, wenn ich mich abmelde | Das ist Absicht. Entferne den Haken unter **Einstellungen › Verbindungen** |
| Hublot verbindet sich nicht von selbst neu | Das tut es nur nach einem Netzwerkausfall, nie nach einer Ablehnung, siehe [RDP](rdp.md) |
| Das VPN öffnet sich nicht | Verbinde es einmal aus Windows heraus und lass das Passwort speichern, siehe [Kunden](clients.md) |
| OpenVPN-Eintrag: „ist nicht installiert“ oder Profil nicht gefunden | Du brauchst OpenVPN GUI mit dem bereits importierten Profil, siehe [OpenVPN](openvpn.md) |
| OpenVPN-Eintrag: bleibt auf „Wird verbunden“ | OpenVPN GUI wartet vielleicht auf deine Anmeldedaten: Schau in sein Fenster |
| Ein RDP-Eintrag öffnet sich in mstsc | Er verwendet eine Option, die der Tab nicht beherrscht, siehe [RDP](rdp.md) |
| SSH: Der Schlüssel des Servers hat sich geändert | Prüfe, ob der Server neu installiert wurde, dann `ssh-keygen -R nom-du-serveur` |
| Sprunghost: „verbietet Sprünge“ | Der Bastion-Host hat `AllowTcpForwarding no` in seiner SSH-Konfiguration |
| Tunnel nicht möglich | Öffne zuerst den Eintrag des Bastion-Hosts allein, siehe [SSH](ssh.md) |
| SSH: keine Methode akzeptiert | Der Server lehnt das Passwort und deine Schlüssel ab. Prüfe seine Konfiguration |
| Die Webseite bleibt leer | Öffne sie mit der Browser-Schaltfläche. Unter Windows 10 fehlt möglicherweise WebView2 |
| „Dies ist keine sichere Verbindung“ | Selbstsigniertes Zertifikat. Du kannst es im Eintrag akzeptieren, siehe [Webseiten](web.md) |
| Das Ausfüllen wird verweigert | Die Adresse der Seite weicht von der des Eintrags ab, siehe [Webseiten](web.md) |
| Proxmox oder vCenter: Zertifikat geändert | Nach einer Erneuerung normal. Andernfalls akzeptiere es nicht |
| Eine VM hat keine Adresse | Der QEMU-Agent oder VMware Tools ist in der Maschine nicht aktiv |
| Eine Aktion auf einer VM wird abgelehnt | Dem Konto fehlt das Recht, siehe [Proxmox](proxmox.md) und [vCenter](vcenter.md) |
| Ein Host ist per Ping nicht erreichbar | Vielleicht blockiert seine Firewall den Ping. Prüfe einen Port |
| Der Scanner liefert keine MAC-Adresse | Das Gerät steht hinter einem Router |
| Die Symbole des Fensters sind falsch platziert | Menü › Layout › Layout zurücksetzen |
| Der PC geht trotzdem in den Standby | Setze den Haken unter **Einstellungen › System › Standby**, dann siehe [Einstellungen](reglages.md) zu den Fällen, die Windows sich vorbehält |
| Windows meldet beim Schließen, dass Hublot nicht mehr funktioniert | Nichts geht verloren: Alles wird vorher gespeichert. Öffne das [technische Protokoll](journal.md), seine letzten Zeilen „Fermeture“ sagen, bei welchem Schritt |
| Hublot sagt, es sei nicht normal beendet worden | Das [technische Protokoll](journal.md) zeigt, was vorausging, und die Ursache, sofern bekannt |
| Das Notizbuch ist nicht lesbar oder verloren | **Einstellungen › Sicherungen › Sicherung wiederherstellen…** |
| „Dein Notizbuch ist verschlüsselt“, und der Tresor wird abgelehnt | `vault.bin` und `data.json` müssen aus demselben Ordner stammen. Andernfalls stelle eine [Sicherung](sauvegardes.md) wieder her |
| Die untere Leiste meldet ein Problem mit einer Sicherung | Klicke darauf: Die Zeile **Prüfung** nennt den Grund |
| Das Update schlägt fehl | Hublot sagt warum, und die vorhandene Version bleibt. Sein Ordner muss beschreibbar und GitHub erreichbar sein. Andernfalls ersetze `hublot.exe` von Hand |
| Das Notizbuch ist schreibgeschützt | Es stammt aus einer neueren Version von Hublot |
