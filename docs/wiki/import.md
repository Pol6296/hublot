# Venir de RDM, mRemoteNG ou KeePass

D'abord Remote Desktop Manager (RDM), puis mRemoteNG et KeePass plus bas.

Venir de RDM se fait en trois étapes, dans cet ordre. **Les mots de passe viennent en dernier, à part.**

1. Exporter depuis RDM, sans chiffrer le fichier.
2. Importer ce fichier dans Hublot.
3. Récupérer les mots de passe.

Hublot montre ces trois étapes au premier démarrage, dans **menu › Migrer depuis RDM…**, dans **menu › Importer des connexions…** et dans **Réglages › Mots de passe**. Tu peux t'arrêter après l'étape 2 et reprendre plus tard.

![Les trois étapes](img/migration.png)

## 1. Exporter depuis RDM, sans chiffrer le fichier

1. Dans RDM, ouvre **Fichier › Exporter › Exporter le coffre (.rdm)**.
2. Coche **Inclure les identifiants**.
3. **Ne coche pas « Chiffrer avec la clé maîtresse »** : Hublot ne pourrait rien lire.

Ces noms peuvent varier un peu selon ta version de RDM. En anglais : **File › Export › Export vault (.rdm)**, **Include credentials** et **Encrypt with the master key**. **Exporter le coffre (.xml)** donne le même contenu et convient aussi.

Le fichier n'est pas chiffré : supprime-le quand tu as fini.

## 2. Importer ce fichier dans Hublot

Clique sur **J'ai mon fichier : le choisir**. Rien n'est ajouté avant que tu cliques sur **Importer**.

![L'aperçu avant l'import](img/import.png)

Depuis **menu › Importer des connexions…**, l'aperçu permet de décocher des entrées, de tout ranger dans un dossier et de choisir pour les doublons : les ignorer, compléter la fiche existante ou importer quand même. Cet onglet accepte aussi un fichier `.csv` ou `.rdp`, le `confCons.xml` de mRemoteNG, une base KeePass `.kdbx` et l'export JSON de Hublot.

| Dans RDM | Dans Hublot |
|---|---|
| RDP | RDP |
| SSH, PuTTY, tunnel SSH | SSH |
| VNC | VNC |
| Navigateur web | Web |
| PowerShell à distance | PowerShell |
| Dossier | Dossier |

Les identifiants, documents et autres types n'ont pas d'équivalent. Ils sont listés, puis laissés de côté.

À la fin, Hublot dit ce qu'il reste à faire : « 12 fiches importées, 9 mots de passe à récupérer ».

## 3. Récupérer les mots de passe

C'est une étape à part : l'export ne suffit pas, car RDM y chiffre les mots de passe. Hublot les demande directement à RDM, sur ce PC, et les range dans ton coffre.

Clique sur **Récupérer les mots de passe maintenant**. Hublot ouvre ton coffre, puis vérifie ce PC et dit ce qui manque :

| Il faut | Pour l'installer |
|---|---|
| Remote Desktop Manager | Lance Hublot sur le PC où tu utilises RDM |
| PowerShell 7.6 ou plus récent | Dans le Terminal : `winget install --id Microsoft.PowerShell --source winget` |
| Le module Devolutions | Dans PowerShell 7 : `Install-Module -Name Devolutions.PowerShell -Scope CurrentUser -Force` |

Installe ce qui manque, clique sur **Vérifier à nouveau**, puis sur **Récupérer**.

Les mots de passe passent directement de RDM au coffre, sans fichier intermédiaire. Seules les fiches qui n'en ont pas sont complétées. Si plusieurs entrées du même nom ont des mots de passe différents, la fiche est laissée vide et signalée.

Si la lecture s'arrête en route, ce qui est déjà dans le coffre y reste. **Réessayer** ne demande que ce qui manque.

## Mes mots de passe manquent

C'est normal juste après l'import : il reste l'étape 3.

- **Hublot affiche « 9 mots de passe à récupérer »**, sur l'accueil et dans la barre d'état. Clique dessus et suis l'étape 3. Le rappel reste jusqu'au dernier mot de passe, même si tu fermes Hublot.
- **Tu préfères les saisir toi-même** : clique sur **Je les saisirai moi-même**. Le rappel disparaît. Tu peux toujours changer d'avis dans **Réglages › Mots de passe**.
- **« Ce fichier a l'air chiffré en entier »** : il a sans doute été exporté avec une clé maîtresse, et seul RDM sait l'ouvrir. Refais l'étape 1 en laissant **Chiffrer avec la clé maîtresse** décoché, puis clique sur **Choisir un autre fichier**.
- **« Cet export a été fait sans les identifiants »** : tu peux continuer, l'étape 3 demandera les mots de passe à RDM.
- **« Sans mot de passe trouvé dans RDM »** : aucune entrée de RDM ne porte ce nom avec un mot de passe lisible. Modifie la fiche et saisis-le.
- **Le même compte sert partout** : un [compte partagé](clients.md) évite de le ressaisir fiche par fiche. Les fiches qu'il couvre quittent le rappel.

## Venir de mRemoteNG

Importe directement `confCons.xml`, dans `%APPDATA%\mRemoteNG` (ou à côté du programme, en version portable). Hublot ne modifie pas ce fichier.

| Dans mRemoteNG | Dans Hublot |
|---|---|
| RDP | RDP, avec sa passerelle et ses réglages d'écran |
| SSH1, SSH2 | SSH |
| VNC, ARD | VNC |
| HTTP, HTTPS | Web |
| PowerShell | PowerShell |
| Telnet | Telnet |
| Rlogin, RAW, programme externe | Non repris, listés |

- **Les mots de passe ne sont pas repris** : mRemoteNG les chiffre et Hublot ne sait pas les lire. L'aperçu dit combien. Un [compte partagé](clients.md) évite de les ressaisir un par un.
- **Réglages non repris** liste ce que Hublot n'a pas, comme l'adresse MAC ou la session PuTTY, avec le nombre de connexions concernées.
- L'héritage des dossiers est appliqué : chaque fiche reçoit la valeur héritée.
- Un fichier chiffré **en entier** est refusé. Désactive cette option dans mRemoteNG, enregistre, importe, puis réactive-la.

## Venir de KeePass

Hublot lit une base `.kdbx` directement, sans passer par un export en clair.

![L'ouverture d'une base KeePass](img/keepass.png)

1. **Menu › Importer des connexions…**, puis choisis ta base.
2. Saisis son mot de passe et, si elle en a un, choisis son fichier-clé. Hublot s'en sert une fois et ne les garde pas.
3. Vérifie l'aperçu, puis importe. Les mots de passe vont dans ton coffre.

- Le type vient de l'adresse : `rdp://`, `ssh://`, `https://`… Sans indication, choisis-le dans **Type à donner**.
- Les groupes deviennent des dossiers.
- La corbeille, l'historique, les pièces jointes et les champs personnalisés ne sont pas repris. L'aperçu les compte.
- Une note protégée dans KeePass n'est pas reprise non plus : les notes de Hublot ne sont pas dans le coffre. Garde-la dans KeePass.
- Un mot de passe qui renvoie vers une autre entrée (`{REF:…}`) reste vide.
- Formats acceptés : KDBX 3 et 4. Une base protégée par une YubiKey ou chiffrée en Twofish ne s'ouvre pas.
- L'ouverture peut prendre jusqu'à une minute si la base est réglée pour être lente.

## Exporter le carnet

**Menu › Exporter le carnet (JSON)…** écrit toutes les fiches, sans aucun mot de passe.
