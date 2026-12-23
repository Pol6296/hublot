# Hublot 0.12.0 — conception et plan

Demande validée le 23/12/2026 : moins répéter les comptes, et atteindre les serveurs cachés derrière un autre.
Aucune nouvelle crate, un seul exe, format de `vault.bin` inchangé, une migration de `data.json` (schéma 12 → 13).

## 1. Regrouper les comptes (`regroup.rs`, `regroup_ui.rs`)
- Un client = le dossier de premier niveau. Une proposition = au moins deux fiches du client avec le même utilisateur, le même domaine **et le même mot de passe** du coffre.
- Exclues : fiches sans mot de passe, liées à Bitwarden, à un compte partagé, « demander à chaque fois », ou importées d'un `.rdp`.
- Rien n'est coché d'avance. Un compte partagé identique existe déjà : les fiches y sont reliées.
- La fiche garde son utilisateur et son mot de passe d'origine : supprimer le compte partagé suffit pour revenir en arrière.

## 2. Restaurer (`restore.rs`, `restore_ui.rs`)
- Liste lue dans chaque destination, ou dans un dossier choisi (utile si le carnet est illisible).
- L'état actuel est d'abord copié, tel quel, dans `avant-restauration/` à côté de l'exe (5 copies gardées), et apparaît dans la liste.
- Remis : carnet, coffre, scans, icônes manquantes. Gardés : journal des connexions et destinations de sauvegarde actuels.
- Une ancienne sauvegarde est convertie en mémoire ; une plus récente que Hublot est refusée. Refus si une session est ouverte.
- Un échec en cours de route remet les fichiers d'origine.

## 3. Rebond et tunnels SSH (`ssh.rs`, `tunnel.rs`, `tunnel_ui.rs`)
- `Entry.via` : fiche SSH par laquelle passer. Plusieurs rebonds possibles, boucle refusée, jamais de connexion directe si le rebond manque.
- SSH : canal `direct-tcpip` dans la connexion du rebond. RDP : port local sur 127.0.0.1. Web : proxy SOCKS5 local, l'adresse et le certificat du site restent les vrais ; profil WebView2 à part.
- La clé d'hôte de chaque serveur est vérifiée ; chaque question dit quel serveur la pose.
- Le tunnel n'écoute que sur 127.0.0.1 et vit autant que l'onglet. Comme `ssh -L`, il est joignable par les autres programmes du PC.
- Non pris en charge : VNC, PowerShell, hyperviseurs, client externe, passerelle RDP en plus du rebond.

## 4. Saisie groupée (`broadcast.rs`)
- Fenêtre ouverte depuis un onglet SSH : commande (ou commande enregistrée), sessions SSH ouvertes à cocher, puis confirmation qui montre la commande et la liste des serveurs.
- Seules les sessions encore connectées au moment de l'envoi reçoivent la commande.

## 5. Corrections de la 0.11.0
Selon les retours d'essai ; aucun reçu à ce jour.

## Plan
1. Cœur : schéma 13, rebond, tunnel, regroupement, restauration, avec tests.
2. Interface de chaque point, avec tests sur l'application dessinée.
3. Exe réel contre des serveurs simulés, copie du carnet, performances, relectures.
4. Wiki, README, captures, PR, fusion, version 0.12.0.
