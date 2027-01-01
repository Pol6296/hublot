# Coffre et mots de passe

Le coffre chiffre tous tes mots de passe dans `vault.bin`, avec un **mot de passe maître** que toi seul connais.

![Création du coffre](img/coffre.png)

> Sans le mot de passe maître, les mots de passe sont irrécupérables. Il n'existe aucune porte dérobée.

## Au quotidien

- Hublot demande le mot de passe maître à la première connexion qui en a besoin, ou dès le démarrage si la case « seulement au lancement » est cochée.
- Le coffre se verrouille seul après **3 heures** sans activité, quand tu verrouilles Windows, ou tout de suite avec Ctrl+L ou le cadenas.
- Dans **Réglages › Mots de passe**, une jauge règle ce délai, de 5 minutes à 8 heures. La case **Demander le mot de passe maître seulement au lancement** la remplace.
- **Seulement au lancement** : cette case garde le coffre ouvert jusqu'à la fermeture de Hublot, même quand Windows est verrouillé. Verrouille-le avec Ctrl+L si tu laisses le PC à quelqu'un.
- **Afficher** montre le mot de passe d'une fiche pendant 30 secondes, voir [Fiches](fiches.md).
- Le coffre garde aussi les cinq mots de passe précédents de chaque fiche et de chaque compte, chiffrés de la même façon, voir [Fiches](fiches.md).
- Le verrouillage efface les mots de passe de la mémoire. Les sessions ouvertes continuent ; pour en ouvrir une autre, ou rétablir une session coupée, Hublot redemande le mot de passe maître.
- **Menu › Changer le mot de passe maître…** rechiffre tout le coffre.

## Ouvrir avec Windows Hello

**Réglages › Mots de passe › Windows Hello › Activer…** Ton empreinte, ton visage ou ton code PIN Windows ouvre alors le coffre. Facultatif, et coupé au départ.

![L'activation de Windows Hello](img/hello.png)

> **Jamais essayé sur un vrai PC**, seulement en simulation. Garde bien ton mot de passe maître : il ouvre toujours le coffre.

- Hublot demande le mot de passe maître pour activer l'option, puis Windows te demande de confirmer deux ou trois fois.
- La fenêtre du coffre montre ensuite un bouton **Windows Hello**. Annulé, bloqué ou en panne, il te laisse taper le mot de passe maître.
- L'option se coupe seule quand tu changes le mot de passe maître ou que tu restaures une sauvegarde. Elle ne suit pas Hublot sur un autre PC.
- **Couper**, au même endroit, supprime `hello.bin` et la clé gardée par Windows.

Ce que ça change pour la sécurité : voir [Fichiers et sécurité](securite.md).

## Chiffrement

| Élément | Choix |
|---|---|
| Clé | Argon2id, 64 Mio de mémoire, 3 passes, sel de 16 octets |
| Chiffrement | XChaCha20-Poly1305, nouveau nonce de 24 octets à chaque écriture |
| Écriture | Fichier temporaire, puis remplacement : une coupure ne laisse pas un coffre abîmé |

Un mauvais mot de passe et un fichier altéré donnent la même erreur : le chiffrement ne permet pas de les distinguer.

## Bilan des mots de passe

**Menu › Bilan des mots de passe** examine tout le coffre sur ce PC. Chaque mot de passe reçoit un score de 0 à 4, pour lui-même : **Faible** (0 ou 1), **Moyen** (2) ou **Fort** (3 ou 4). Ceux inchangés depuis plus d'un an sont aussi signalés.

![Le bilan des mots de passe](img/bilan.png)

Le score estime combien d'essais il faut pour deviner le mot de passe. Il tient compte de la longueur, des mots courants, des dates, des répétitions et des suites de touches.

- Il ne dépend que du mot de passe : les autres fiches ne comptent pas.
- Tout est calculé sur ce PC. Hublot n'interroge aucun service : il ne sait pas si un mot de passe a déjà fuité.
- Une fiche sans mot de passe dans le coffre n'a pas de score. Coffre verrouillé, rien n'est affiché.

Un clic sur une ligne ouvre la fiche ou le compte à corriger.
