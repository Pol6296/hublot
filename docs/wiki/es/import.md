# Venir de RDM ou de mRemoteNG

D'abord Remote Desktop Manager, puis [mRemoteNG](import.md) plus bas.

L'assistant du premier démarrage fait tout à la suite. On le retrouve dans **menu › Migrer depuis RDM…**.

![L'assistant de migration](../img/es/migration.png)

## 1. Exporter depuis RDM

**Fichier › Exporter › Exporter toutes les entrées**, au format `.rdm` (XML) ou CSV.

## 2. Importer dans Hublot

**Menu › Importer des connexions…** accepte `.rdm`, `.xml`, `.csv`, `.rdp`, le `confCons.xml` de mRemoteNG et l'export JSON de Hublot.

![L'aperçu avant l'import](../img/es/import.png)

Rien n'est enregistré avant que tu cliques sur **Importer**. L'aperçu permet de décocher des entrées, de tout ranger dans un dossier et de choisir pour les doublons : les ignorer, compléter la fiche existante ou importer quand même.

| Dans RDM | Dans Hublot |
|---|---|
| RDP | RDP |
| SSH, PuTTY, tunnel SSH | SSH |
| VNC | VNC |
| Navigateur web | Web |
| PowerShell à distance | PowerShell |
| Dossier | Dossier |

Les identifiants, documents et autres types n'ont pas d'équivalent. Ils sont listés, puis laissés de côté.

## 3. Récupérer les mots de passe

Un export `.rdm` contient des mots de passe **chiffrés par RDM**, illisibles ailleurs. Hublot les demande donc à RDM, sur le même PC :

1. Il faut PowerShell 7 et le module officiel de Devolutions : `Install-Module -Name Devolutions.PowerShell -Scope CurrentUser -Force`.
2. **Réglages › Mots de passe › Récupérer depuis Remote Desktop Manager**.
3. Ouvre le coffre si Hublot le demande, puis **Récupérer**.

Les mots de passe passent directement de RDM au coffre, sans fichier intermédiaire. Seules les fiches qui n'en ont pas sont complétées. Si plusieurs entrées du même nom ont des mots de passe différents, la fiche est laissée vide et signalée.

## Venir de mRemoteNG

Importe directement `confCons.xml`, dans `%APPDATA%\mRemoteNG` (ou à côté du programme, en version portable). Hublot ne modifie pas ce fichier.

| Dans mRemoteNG | Dans Hublot |
|---|---|
| RDP | RDP, avec sa passerelle et ses réglages d'écran |
| SSH1, SSH2 | SSH |
| VNC, ARD | VNC |
| HTTP, HTTPS | Web |
| PowerShell | PowerShell |
| Telnet, Rlogin, RAW, programme externe | Non repris, listés |

- **Les mots de passe ne sont pas repris** : mRemoteNG les chiffre et Hublot ne sait pas les lire. L'aperçu dit combien. Un [compte partagé](clients.md) évite de les ressaisir un par un.
- **Réglages non repris** liste ce que Hublot n'a pas, comme l'adresse MAC ou la session PuTTY, avec le nombre de connexions concernées.
- L'héritage des dossiers est appliqué : chaque fiche reçoit la valeur héritée.
- Un fichier chiffré **en entier** est refusé. Désactive cette option dans mRemoteNG, enregistre, importe, puis réactive-la.

## Et KeePass ?

Pas pour l'instant. Lire un `.kdbx` demande un déchiffrement que Hublot n'a pas, et l'export XML de KeePass écrit tous les mots de passe en clair sur le disque.

## Exporter le carnet

**Menu › Exporter le carnet (JSON)…** écrit toutes les fiches, sans aucun mot de passe.
