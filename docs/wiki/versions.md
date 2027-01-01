# Notes de version

Ce que chaque version de Hublot a ajouté, amélioré et corrigé. La plus récente est en haut.

> Essayé seulement sur des simulations : Windows Hello, iLO, iDRAC, Proxmox, vCenter, Hyper-V, Veeam, NAS, Telnet et port série. Voir [Ce qui a été essayé](fiabilite.md).

## 0.21.0 · Performances, pages client et droit à l'erreur

1er janvier 2027

- **Performances d'un serveur** sur sa fiche : processeur, mémoire, disques et réseau, avec les détails techniques. Windows et Linux, sans rien installer.
- **Page client** : contacts, numéro de contrat et consignes, à un clic de chaque fiche.
- **Annuler une suppression** : bouton ou Ctrl+Z, mots de passe compris.
- **Anciens mots de passe** : les cinq précédents de chaque fiche restent dans le coffre, avec leur date.
- **Inventaire d'un client** : la liste de ses serveurs, à imprimer ou à envoyer, sans compte ni mot de passe.
- **Fichiers glissés** de l'Explorateur vers un serveur SSH.
- **Mode discret** : un bouton cache les noms de clients et les adresses pendant un partage d'écran.

## 0.20.0 · Confort de lecture, rapports et alertes

1er janvier 2027

- **Rapport d'intervention** : une page par client, avec dates, durées et serveurs, à envoyer ou à imprimer.
- **Certificats** : Hublot avertit avant la fin de celui d'une page web.
- **Panne d'un hôte** : le multi-ping envoie une notification de Windows quand il tombe ou revient, même Hublot réduit.
- **Taille du texte** réglable, pour l'interface et pour le terminal, gardée d'un démarrage à l'autre.
- **Colonne de gauche** masquée ou rendue avec Ctrl+B.
- **Pages centrées** : Réglages, Tableau de bord, Santé et Import, comme les Outils réseau.

## 0.19.1 · Outils réseau plus clairs

1er janvier 2027

- **Un seul menu** dans les Outils réseau : la page ne répète plus celui du volet de gauche.
- **Page centrée** : son contenu s'adapte à la largeur de la fenêtre et reste au milieu.

## 0.19.0 · Reprendre son travail, et plus de matériel

1er janvier 2027

- **Reprise des sessions** : au démarrage, Hublot propose de rouvrir celles de la dernière fois.
- **Modifier plusieurs fiches** à la fois, avec un aperçu avant et une annulation après. Ctrl+E ouvre la fenêtre.
- **Santé d'un serveur** : disques, RAID, alimentations, ventilateurs et températures, lus dans l'iLO ou l'iDRAC.
- **Hyper-V** : machines, état, snapshots et console, comme pour Proxmox et vCenter.
- **Telnet et port série** : la console d'un switch dans un onglet, avec le signal Break.
- **Traceroute**, dans les Outils réseau, sur chaque fiche et dans le diagnostic.
- **Import KeePass** : une base KDBX 3 ou 4 entre directement dans le coffre.
- **Windows Hello** ouvre le coffre par empreinte, visage ou code PIN. Coupé au départ.
- **Anciennes copies du carnet** : Hublot propose d'en faire le ménage.
- **Notes de version** : cette page.

## 0.18.2 · Huit langues et profils réseau

31 décembre 2026

- **Langues** : français, anglais, allemand, espagnol, portugais, russe, japonais et chinois, wiki compris.
- **Profils réseau** : adresse, passerelle et DNS d'une carte changés en un clic, avec retour en arrière.
- **Venir de RDM** : trois étapes à l'écran. Un export chiffré est reconnu et expliqué.
- **Coffre** : verrouillage après 180 minutes sans activité, réglable avec une jauge.
- **Corrigé** : une cause connue de plantage à la fermeture, liée aux pilotes graphiques.

## 0.18.1 · Le mot de passe maître quand tu veux

30 décembre 2026

- **Délai au choix** : de 5 minutes à 8 heures sans activité, ou seulement au lancement.
- **Corrigé** : un refus OpenVPN qui tarde à arriver s'affiche, au lieu de laisser « Connexion en cours ».

## 0.18.0 · Voir ce qui est ouvert

30 décembre 2026

- **Entrées ouvertes** : un repère dans l'arbre montre les fiches ouvertes et celle affichée.
- **Trois colonnes de gauche** : Classique, Compact ou Confort.
- **Voir un mot de passe** : bouton « Afficher », pendant 30 secondes, coffre ouvert.
- **OpenVPN** : une fiche ouvre le profil d'un client par OpenVPN GUI.
- **Logos** Aruba, HPE, vCenter, ESXi et Hyper-V, dessinés pour Hublot.
- **Sauvegardes** : historique des tentatives, et rappel d'essayer une restauration.
- **Confirmation** avant de fermer une session connectée.
- **Changé** : chaque mot de passe est noté pour lui-même, sans signaler ceux qui servent à plusieurs fiches.

## 0.17.0 · Hublot se met à jour

30 décembre 2026

- **Mise à jour intégrée** : Hublot annonce une nouvelle version, montre les nouveautés, puis télécharge, contrôle et remplace l'exe quand tu cliques.
- **Vérifier les mises à jour** à la demande, à côté du numéro de version.
- **Corrigé** : un programme qui s'arrête aussitôt lancé ne laisse plus son onglet ouvert.

## 0.16.0 · L'arbre rangé à ta main

30 décembre 2026

- **Ranger l'arbre** : glisse une fiche ou un dossier au-dessus, en dessous ou dedans, ou utilise Alt+↑ et Alt+↓.
- **Choisir plusieurs fiches** avec Maj+clic, puis les déplacer, ouvrir ou supprimer ensemble.
- **Supprimer un dossier entier**, après avoir vu la liste de ce qui part.
- **Logos automatiques** selon le type et le nom de la fiche : Windows, Proxmox, VMware, Veeam, Synology, Sophos…
- **Corrigé** : la fenêtre « Icône et couleur » tient dans un petit écran.

## 0.15.0 · Plus fiable

30 décembre 2026

- **Sauvegardes contrôlées** : Hublot signale une sauvegarde absente, ancienne ou abîmée.
- **Carnet chiffré**, au choix : noms, adresses, comptes et commandes.
- **Tableau de bord** par client : serveurs injoignables, sauvegardes en échec, machines éteintes.
- **Diagnostiquer** une connexion : nom, réseau, port, certificat ou clé SSH.
- **Import mRemoteNG**, avec aperçu et doublons.
- **Filtres de recherche**, par client, type, compte ou état.
- **Corrigé** : curseur qui changeait sans arrêt, clavier perdu au retour dans un terminal, fiche fermée sans prévenir, mot de passe refusé renvoyé à Proxmox ou vCenter.

## 0.14.0 · Veeam, NAS et scanner complet

24 décembre 2026

- **Veeam** : travaux de sauvegarde, historique et place restante des dépôts.
- **NAS Synology et QNAP** : identifiant, puis mot de passe remplis page après page.
- **Volet Outils** à côté de Connexions.
- **Scanner réseau** : plusieurs plages en une fois, ports courants ou les 65 535.
- **Clic droit dans le vide** de la colonne de gauche : nouvelle connexion ou nouveau dossier.
- **Corrigé** : le bouton clair/sombre revient à ton dernier thème, OLED compris.

## 0.13.0 · Affichage propre et journal technique

23 décembre 2026

- **Journal technique** : actions, connexions, coupures, erreurs et plantages, avec l'heure.
- **Corrigé** : textes coupés ou superposés dans une dizaine d'écrans, types de fiche impossibles à choisir dans une petite fenêtre, onglet ouvert hors de l'écran.

## 0.12.0 · Moins de comptes répétés

23 décembre 2026

- **Regrouper les comptes** : les fiches qui ont le même compte peuvent le partager.
- **Restaurer une sauvegarde** à la date choisie.
- **Rebond SSH** : passer par un serveur pour joindre ceux qu'il cache, en SSH, RDP ou web.
- **Saisie groupée** : la même commande envoyée à plusieurs sessions SSH.
- **Corrigé** : menu du clic droit caché derrière un bureau RDP, mise en veille qui se lançait malgré l'option.

## 0.11.0 · Moins d'onglets morts

23 décembre 2026

- **L'onglet se ferme** quand tu te déconnectes, en RDP et en SSH.
- **Reconnexion automatique** après une coupure réseau, cinq essais au plus.
- **VPN du client** : ouvert avant la connexion, coupé après la dernière session.
- **État en direct** : une pastille par fiche dit si le serveur répond.
- **Comparer deux scans** réseau, avec export CSV.
- **Coffre** : verrouillé en même temps que Windows, délai réglable.
- **Animations** courtes, qui peuvent se couper.

## 0.10.0 · Hyperviseurs et wiki

23 décembre 2026

- **Proxmox, vCenter et ESXi** : liste des machines, console, démarrage, arrêt et snapshots.
- **Wiki** : F1 ouvre l'aide illustrée, sans connexion Internet.
- **Certificat des pages web** : une option par fiche évite l'avertissement d'une iLO ou d'une iDRAC.

## 0.9.0 · Un compte par client

22 décembre 2026

- **Comptes partagés** : un mot de passe changé une seule fois pour plusieurs fiches.
- **Réglages du dossier** : compte, domaine, passerelle et options RDP repris par ses fiches.
- **Journal des connexions** : qui, quand et combien de temps, avec export CSV.
- **Commandes SSH** : un bouton par commande au-dessus du terminal.
- **Bilan des mots de passe** : faibles, ou inchangés depuis plus d'un an.
- **Retiré** : l'avis de mise à jour de la 0.8, revenu sous une autre forme dans la 0.17.

## 0.8.0 · Avis de mise à jour

22 décembre 2026

- **Avis de mise à jour** en bas à gauche, à côté du numéro de version.

## 0.7.0 · Groupes de lancement

22 décembre 2026

- **Premier démarrage** : une page présente Hublot, puis un assistant reprend les fiches de Remote Desktop Manager.
- **Groupes de lancement** : toutes les fiches d'une intervention ouvertes d'un coup.
- **Modèles** du multi-ping et du scanner, pour refaire un relevé en un clic.
- **Benchmark expliqué**, et cinq optimisations au choix.
- **Réglages** rangés par catégories, Outils réseau redessinés, version affichée en bas à gauche.
- **Corrigé** : colonne de gauche qui bougeait toute seule, température absente de la barre du bas.

## 0.6.0 · iLO, iDRAC et revue complète

22 décembre 2026

- **iLO et iDRAC** : ouvertes dans un onglet, identifiants remplis.
- **Navigateur par fiche web** : Hublot, celui de Windows, Chrome, Edge ou Firefox.
- **Plus rapide** : avec 5 000 fiches, une image se dessine en 0,8 ms au lieu de 61,6 ms.
- **Corrigé** : renommage avec F2, raccourcis du terminal et de VNC, mot de passe copié gardé dans l'historique de Windows, sauvegardes arrêtées quand la fenêtre est réduite.

## 0.5.0 · Aucun autre logiciel requis

22 décembre 2026

- **SSH intégré**, avec l'empreinte du serveur vérifiée avant tout mot de passe.
- **Fichiers SFTP** à côté du terminal.
- **VNC et PowerShell à distance** dans un onglet.
- **Mots de passe RDM** récupérés vers le coffre, sur le même PC.
- **Un seul onglet par entrée** : un clic montre la fiche, un double-clic ouvre la session.
- **Retiré** : les lanceurs de PuTTY, WinSCP, MobaXterm et des autres outils externes.

## 0.4.0 · Les sessions dans la fenêtre

22 décembre 2026

- **RDP et SSH dans un onglet**, avec des zones côte à côte.
- **Navigateur intégré** pour les pages web.
- **Bitwarden** : identifiants des fiches et remplissage des pages.
- **Sauvegardes planifiées** vers plusieurs dossiers, avec vérification.
- **Fichiers RDP** importés et exportés sans perte.
- **Onze thèmes**, icône et couleur par fiche et par dossier.
- **Empêcher la mise en veille** tant que Hublot est ouvert.

## 0.3.0 · Options RDP et outils réseau

21 décembre 2026

- **Options RDP complètes** : affichage, ressources locales, programmes, passerelle.
- **Multi-ping** : statistiques, courbes et export CSV.
- **Scanner réseau** : nom, adresse MAC, fabricant et ports ouverts.
- **Benchmark** du PC, avec six épreuves et un score.

## 0.2.0 · Relais devient Hublot

21 décembre 2026

- **Nouveau nom**, nouveau logo, thèmes clair et sombre.
- **Interface à onglets** : arbre, favoris, récents et palette Ctrl+K.
- **Import de Remote Desktop Manager**, avec aperçu et doublons.
- **Barre du bas** : processeur, mémoire, disque et réseau.
- **Sécurité** : presse-papiers effacé après 30 secondes, adresses contrôlées avant chaque lancement.

## 0.1.0 · Le point de départ

21 décembre 2026

- **Relais**, le premier nom de Hublot : un seul exe, sans installation ni droits administrateur.
- **Carnet de connexions** : RDP, SSH, VNC, web et PowerShell, rangées en dossiers, avec recherche et favoris.
- **Coffre chiffré** par un mot de passe maître, dans un fichier à côté de l'exe.
- **Premiers outils** : ping, ports, DNS, Wake-on-LAN, sous-réseau et générateur de mots de passe.
