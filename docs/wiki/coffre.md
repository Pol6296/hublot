# Coffre et mots de passe

Le coffre chiffre tous tes mots de passe dans `vault.bin`, avec un **mot de passe maître** que toi seul connais.

![Création du coffre](img/coffre.png)

> Sans le mot de passe maître, les mots de passe sont irrécupérables. Il n'existe aucune porte dérobée.

## Au quotidien

- Hublot demande le mot de passe maître à la première connexion qui en a besoin.
- Le coffre se verrouille seul après **15 minutes** sans activité, quand tu verrouilles Windows, ou tout de suite avec Ctrl+L ou le cadenas.
- Le délai, de 1 à 480 minutes, et le verrouillage avec Windows se règlent dans **Réglages › Mots de passe**.
- Le verrouillage efface les mots de passe de la mémoire. Les sessions ouvertes continuent.
- **Menu › Changer le mot de passe maître…** rechiffre tout le coffre.

## Chiffrement

| Élément | Choix |
|---|---|
| Clé | Argon2id, 64 Mio de mémoire, 3 passes, sel de 16 octets |
| Chiffrement | XChaCha20-Poly1305, nouveau nonce de 24 octets à chaque écriture |
| Écriture | Fichier temporaire, puis remplacement : une coupure ne laisse pas un coffre abîmé |

Un mauvais mot de passe et un fichier altéré donnent la même erreur : le chiffrement ne permet pas de les distinguer.

## Bilan des mots de passe

**Menu › Bilan des mots de passe** examine tout le coffre sur ce PC. Il signale les mots de passe faibles, réutilisés, ou inchangés depuis plus d'un an.

![Le bilan des mots de passe](img/bilan.png)

Un clic sur une ligne ouvre la fiche ou le compte à corriger.
