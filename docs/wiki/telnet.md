# Telnet et port série

Pour la console d'un commutateur, d'un routeur ou d'un automate. Le [terminal](ssh.md) est le même qu'en SSH : copier, coller, commandes enregistrées et envoi à plusieurs serveurs.

> Essayé seulement contre des serveurs et des ports **simulés**, voir [Ce qui a été essayé](fiabilite.md).

## Telnet

![Une session Telnet, avec son avertissement](img/telnet.png)

> Telnet ne chiffre rien : mot de passe et commandes circulent en clair. Prends SSH dès que l'équipement le propose, et garde Telnet pour le réseau local ou un VPN.

- Port 23, modifiable dans la fiche.
- **Par défaut, tu tapes toi-même l'utilisateur et le mot de passe.** Une case de la fiche demande à Hublot de les envoyer quand l'équipement les réclame.
- Hublot ne les envoie qu'une fois. Refusés, il ne les renvoie jamais seul, pour ne pas bloquer le compte. Dès que tu tapes une touche, il te laisse la main.
- Les questions reconnues sont en anglais et en français : « login: », « Password: », « Mot de passe : ». Dans le doute, Hublot n'envoie rien.
- `exit` laisse l'onglet ouvert : Telnet ne dit pas qui a fermé la session.

## Port série

![La console série d'un commutateur](img/serie.png)

Branche le câble ou l'adaptateur USB, puis choisis le port dans la fiche. La liste montre ceux que Windows voit.

| Réglage | Par défaut |
|---|---|
| Vitesse | 9600 bauds |
| Bits de données | 8 |
| Parité | Aucune |
| Bits d'arrêt | 1 |
| Contrôle de flux | Aucun |

- **Break**, au-dessus du terminal, envoie le signal qui interrompt le démarrage de nombreux équipements réseau.
- Un port n'accepte qu'un programme à la fois. « COM3 est déjà utilisé » : ferme PuTTY ou l'autre onglet, puis reconnecte.
- Câble débranché : Hublot le dit et réessaie quelques fois.
- Des caractères illisibles viennent presque toujours d'une mauvaise vitesse.
