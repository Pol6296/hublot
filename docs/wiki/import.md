# Venir de Remote Desktop Manager

L'assistant du premier démarrage fait tout à la suite. On le retrouve dans **menu › Migrer depuis RDM…**.

![L'assistant de migration](img/migration.png)

## 1. Exporter depuis RDM

**Fichier › Exporter › Exporter toutes les entrées**, au format `.rdm` (XML) ou CSV.

## 2. Importer dans Hublot

**Menu › Importer des connexions…** accepte `.rdm`, `.xml`, `.csv`, `.rdp` et l'export JSON de Hublot.

![L'aperçu avant l'import](img/import.png)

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

## Exporter le carnet

**Menu › Exporter le carnet (JSON)…** écrit toutes les fiches, sans aucun mot de passe.
