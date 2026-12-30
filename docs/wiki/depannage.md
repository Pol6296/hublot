# Dépannage

Pour une connexion qui échoue, commence par **[Diagnostiquer](diagnostic.md)** sur la fiche. Pour le reste, ouvre **Menu › Journal technique**, filtre **Erreurs et plantages**, voir [Journaux](journal.md).

| Problème | À vérifier |
|---|---|
| Hublot demande un mot de passe à chaque connexion | La fiche n'a pas de mot de passe dans le coffre. Après un import de RDM, il faut les [récupérer](import.md) |
| Le coffre se referme souvent | Règle le délai dans **Réglages › Mots de passe** |
| L'onglet se ferme quand je me déconnecte | C'est voulu. Décoche-le dans **Réglages › Connexions** |
| Hublot ne se reconnecte pas tout seul | Il ne le fait qu'après une coupure réseau, jamais après un refus, voir [RDP](rdp.md) |
| Le VPN ne s'ouvre pas | Connecte-le une fois depuis Windows en gardant le mot de passe, voir [Clients](clients.md) |
| Fiche OpenVPN : « n'est pas installé », ou profil introuvable | Il faut OpenVPN GUI, avec le profil déjà importé, voir [OpenVPN](openvpn.md) |
| Fiche OpenVPN : reste sur « Connexion en cours » | OpenVPN GUI attend peut-être ton identifiant : regarde sa fenêtre |
| Une fiche RDP s'ouvre dans mstsc | Elle utilise une option que l'onglet ne gère pas, voir [RDP](rdp.md) |
| SSH : la clé du serveur a changé | Vérifie que le serveur a été réinstallé, puis `ssh-keygen -R nom-du-serveur` |
| Rebond : « interdit les rebonds » | Le bastion a `AllowTcpForwarding no` dans sa configuration SSH |
| Tunnel impossible | Ouvre d'abord la fiche du bastion seule, voir [SSH](ssh.md) |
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
| Le PC se met quand même en veille | Coche **Réglages › Système › Veille**, puis voir [Réglages](reglages.md) pour les cas que Windows garde |
| Windows dit que Hublot a cessé de fonctionner à la fermeture | Rien n'est perdu : tout est enregistré avant. Ouvre le [journal technique](journal.md), ses dernières lignes « Fermeture » disent à quelle étape |
| Hublot dit qu'il ne s'est pas fermé normalement | Le [journal technique](journal.md) montre ce qui précède, et la cause si elle est connue |
| Le carnet est illisible ou perdu | **Réglages › Sauvegardes › Restaurer une sauvegarde…** |
| « Ton carnet est chiffré », et le coffre est refusé | `vault.bin` et `data.json` doivent venir du même dossier. Sinon, restaure une [sauvegarde](sauvegardes.md) |
| La barre du bas signale une sauvegarde | Clique dessus : la ligne **Contrôle** donne la raison |
| La mise à jour échoue | Hublot dit pourquoi, et la version en place reste. Son dossier doit être accessible en écriture, et GitHub joignable. Sinon, remplace `hublot.exe` à la main |
| Le carnet est en lecture seule | Il vient d'une version plus récente de Hublot |
