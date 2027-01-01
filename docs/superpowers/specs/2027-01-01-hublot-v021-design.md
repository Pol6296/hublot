# Hublot 0.21.0 : performances des serveurs et six ajouts choisis par Pol

Contraintes : aucune nouvelle bibliothèque, un seul exe, format de `vault.bin` inchangé, 8 langues, aucun vrai serveur contacté pendant les essais. Carnet au schéma 20 : une copie automatique est faite avant la conversion.

## 1. Performances sur la page d'une fiche
- Fiches RDP et PowerShell : WMI (`root\cimv2`), la liaison déjà utilisée pour Hyper-V. Fiches SSH : un script lu par `sh`, sur une connexion à part, rebond compris.
- Processeur, mémoire, disques, réseau. « Détails techniques » : programmes, débit des disques, cartes réseau, système.
- Compteurs bruts lus deux fois, calcul dans Hublot (`vitals::Meter`) : mêmes règles pour Windows et Linux, testables sans serveur.
- Lecture une seconde après l'affichage de la page, puis toutes les 3 secondes tant qu'elle est visible. La liaison est fermée dès que la page ne l'est plus. Un réglage coupe la lecture automatique.
- Jamais de question ni de nouvel essai : un mot de passe refusé bloque la lecture automatique de **toutes** les fiches qui l'utilisent, jusqu'à un clic ou un changement de mot de passe. Sinon, parcourir l'arbre verrouillerait un compte partagé.
- Une clé SSH jamais acceptée n'est pas acceptée ici. Coffre, Bitwarden ou VPN fermé : rien n'est ouvert à la place de l'utilisateur.

## 2. Page client
`FolderMeta::client` : contacts, contrat, consignes. Onglet ouvert par le menu d'un dossier.

## 3. Annuler une suppression
`Database::take` rend ce qui est retiré, `Database::put_back` le remet sans toucher au reste. Le mot de passe reste dans le coffre jusqu'à la suppression suivante ou la fermeture ; un arrêt brutal le laisse à la purge faite à l'ouverture du coffre.

## 4. Anciens mots de passe
Cinq par fiche ou compte, avec leur date, rangés dans le coffre sous un identifiant réservé, comme la clé du carnet.

## 5. Inventaire d'un client
Page HTML autonome : nom, type, adresse, dossier, étiquettes. Ni compte, ni mot de passe.

## 6. Glisser des fichiers
Dépôt dans l'onglet SSH. Volet fermé : il s'ouvre et le dossier de destination est demandé. Les dossiers ne sont pas envoyés.

## 7. Mode discret
Un greffon egui masque, dans les formes déjà dessinées, les noms du carnet et les adresses IP : toutes les pages sont couvertes, infobulles comprises. Les bureaux RDP et les pages web ne le sont pas.

## Approches écartées
- PowerShell ou WinRM pour Windows : absent ou fermé sur beaucoup de serveurs ; WMI est déjà dans Hublot.
- Compteurs « formatés » de WMI : calculés par le serveur, parfois à zéro à la première lecture.
- Masquer chaque texte à sa source : un oubli montrerait un client.
- Recopier les mots de passe supprimés en mémoire : les laisser dans le coffre évite une copie.
