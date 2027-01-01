# Journaux

Hublot tient deux journaux : un pour les connexions, un pour comprendre un problème.

## Journal des connexions

**Menu › Journal des connexions** montre qui s'est connecté, quand et combien de temps.

![Le journal des connexions](img/journal.png)

- Chaque ligne donne le début, la durée, la fiche, le dossier, le compte utilisé et l'utilisateur Windows.
- Filtre par dossier, par période ou par texte. Le total des durées affichées est calculé.
- **Exporter (CSV)** enregistre les lignes affichées : pratique pour justifier une intervention.
- **Rapport d'intervention** crée une page à envoyer au client, voir ci-dessous.
- Un clic sur une ligne ouvre la fiche, si elle existe encore.

À savoir :

- Une session est notée quand elle est réellement connectée, pas quand elle échoue.
- Une connexion ouverte hors de Hublot est notée aussi, mais seule la durée de `mstsc` peut être suivie. Les autres indiquent « inconnue ».
- Le journal est dans `journal.jsonl`. Il ne contient aucun mot de passe, mais il n'est pas chiffré.

## Rapport d'intervention

1. Choisis le dossier du client, puis la période. La recherche compte aussi.
2. Clique sur **Rapport d'intervention** et enregistre la page. Elle s'ouvre dans ton navigateur.
3. Envoie le fichier, ou clique sur **Imprimer ou enregistrer en PDF**.

Le rapport donne les dates, les durées, le nom des fiches et l'utilisateur Windows de chaque connexion. Il ne contient ni adresse ni compte. Relis-le avant de l'envoyer : les noms des fiches y sont tels que tu les as écrits.

> **Temps de présence** : deux connexions ouvertes en même temps par la même personne comptent une seule fois. Une connexion sans durée connue n'est pas comptée, et le rapport le dit.

## Journal technique

**Menu › Journal technique** garde ce qui se passe dans Hublot : tes actions, les connexions, les erreurs et les plantages. C'est l'endroit où regarder quand quelque chose ne marche pas.

![Le journal technique](img/technique.png)

- Le filtre **Erreurs et plantages** va droit au problème. **Sans les clics** montre ce que Hublot a fait.
- La recherche porte sur le message, la date et l'heure.
- Un clic sur une ligne la copie. **Enregistrer une copie…** crée un fichier texte avec les lignes affichées.
- Ses lignes restent en français quelle que soit la langue choisie, sauf les messages affichés à l'écran : un journal envoyé pour de l'aide se lit toujours pareil.
- Quand tu fermes Hublot, chaque étape est notée : « Fermeture : enregistrement », « Fermeture : onglets »… Si Windows annonce que Hublot a cessé de fonctionner, la dernière ligne dit où.
- Si Hublot s'est fermé brutalement, il te le dit au démarrage suivant, et le journal garde la cause quand elle est connue.

| Type | Ce qui est noté |
|---|---|
| Action | Clic sur un bouton, un menu ou une case, commande de la palette Ctrl+K |
| Info | Onglet ouvert ou fermé, connexion, enregistrement du carnet, coffre ouvert ou verrouillé, sauvegarde |
| Attention | Coupure suivie d'un nouvel essai, coffre refusé, arrêt brutal |
| Erreur | Tout message d'erreur affiché à l'écran |
| Plantage | Erreur interne de Hublot ou d'un composant Windows, avec son emplacement |

À savoir :

- Le fichier est `hublot.log`, à côté de `hublot.exe`. À 2 Mo, il devient `hublot-ancien.log` et un nouveau commence : 4 Mo au plus en tout.
- Ce que tu tapes n'y entre jamais. Ce qui ressemble à un mot de passe ou à un jeton dans un message est remplacé par `***`.
- Il contient des noms et des adresses de serveurs, et il n'est pas chiffré. Relis une copie avant de la transmettre.
- Ce qui se passe dans une session (commandes SSH, clics dans le bureau distant) n'est pas noté.
- Une coupure de courant ou un programme tué par Windows ne laisse pas de cause : seul l'arrêt brutal est signalé.
