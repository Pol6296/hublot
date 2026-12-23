# Dépannage

| Problème | À vérifier |
|---|---|
| Hublot demande un mot de passe à chaque connexion | La fiche n'a pas de mot de passe dans le coffre. Après un import de RDM, il faut les [récupérer](import.md) |
| Le coffre se referme souvent | C'est normal après 15 minutes d'inactivité |
| Une fiche RDP s'ouvre dans mstsc | Elle utilise une option que l'onglet ne gère pas, voir [RDP](rdp.md) |
| SSH : la clé du serveur a changé | Vérifie que le serveur a été réinstallé, puis `ssh-keygen -R nom-du-serveur` |
| SSH : aucune méthode acceptée | Le serveur refuse le mot de passe et tes clés. Vérifie sa configuration |
| La page web reste vide | Ouvre-la avec le bouton du navigateur. Sous Windows 10, WebView2 peut manquer |
| « Votre connexion n'est pas privée » | Certificat auto-signé. Tu peux l'accepter dans la fiche, voir [Pages web](web.md) |
| Le remplissage est refusé | L'adresse de la page diffère de celle de la fiche, voir [Pages web](web.md) |
| Proxmox ou vCenter : certificat changé | Normal après un renouvellement. Sinon, ne l'accepte pas |
| Une VM n'a pas d'adresse | L'agent QEMU ou VMware Tools n'est pas actif dans la machine |
| Une action sur une VM est refusée | Le compte n'a pas le droit, voir [Proxmox](proxmox.md) et [vCenter](vcenter.md) |
| Un hôte est injoignable au ping | Son pare-feu bloque peut-être le ping. Teste un port |
| Le scanner ne donne pas d'adresse MAC | L'équipement est derrière un routeur |
| Les icônes de la fenêtre sont mal placées | Menu › Disposition › Réinitialiser la disposition |
| Le carnet est en lecture seule | Il vient d'une version plus récente de Hublot |
