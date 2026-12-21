# Hublot 0.3 : options RDP complètes, multi-ping, scanner réseau, benchmark

## Intention

Pol veut retrouver dans Hublot **toutes les options d'une fiche RDP de Remote
Desktop Manager** (relevées sur ses captures), mesurer les performances du
logiciel par un **benchmark** dans les réglages, surveiller plusieurs hôtes
comme **PingInfoView**, et **scanner des plages réseau** pour lister les
équipements et leurs ports ouverts.

Contraintes inchangées : exe portable unique, sans droits admin, chaîne GNU,
aucun mot de passe hors du coffre, tests verts et clippy sans avertissement,
aucune donnée réelle dans le dépôt (exemples fictifs seulement).

## 1. Options de fiche (relevé des captures RDM)

Toutes les options deviennent des champs d'`Entry` / `RdpOptions`, avec
`#[serde(default)]` pour relire les carnets existants. « Par défaut » = la
propriété n'est pas écrite dans le `.rdp` (mstsc garde son comportement).

### Commun
| RDM | Hublot | Effet |
|---|---|---|
| Nom, Dossier, Hôte, Port, Utilisateur, Domaine, Mot de passe | existants | — |
| Affichage (intégré / externe) | non repris | Hublot lance toujours mstsc (fenêtre externe). Documenté. |
| Identifiants (mode) | `credentials: Stored / AskEachTime / None` | « Toujours demander le mot de passe » = AskEachTime : pas de cmdkey, `prompt for credentials:i:1`. |
| Description | `notes` (existant) | — |
| Étiquettes | `tags` (existant) | — |
| Statut | `status: Normal / Maintenance / Hors service / Verrouillé` + message | Pastille dans l'arbre et la fiche ; Verrouillé bloque la connexion. |
| Date d'expiration + message | `expires: Option<date AAAA-MM-JJ>`, `expire_message` | Fiche expirée : avertissement avant connexion. |
| Fuseau horaire | non repris | Sans objet pour mstsc. |
| Couleur du texte de l'arbre | `color: Option<hex>` | Nom coloré dans l'arbre et l'onglet. |
| Priorité | `priority: i32` | Trie les fiches d'un dossier (plus grande d'abord, puis nom). |
| Onglet titre de la page | `tab_title` | Titre de l'onglet et de la fenêtre de terminal. |
| Groupe d'onglets, visibilité, icône de notification, action de déconnexion | non repris | Propres à l'affichage intégré de RDM. |

### RDP › Général
| RDM | `.rdp` / mstsc |
|---|---|
| Hôte Azure AD / Entra ID | `enablerdsaadauth:i:1` |
| Type RDP (Normal / Hyper-V console) | Hyper-V : `pcb:s:<VMID>` + port 2179 ; champ `vm_id` |
| Ouvrir la console (mode Admin) | `/admin` (existant) |

### RDP › Affichage
| RDM | `.rdp` |
|---|---|
| Mode de calibrage d'écran (smart sizing) | `smart sizing:i:` |
| Taille du bureau : défaut, plein écran, fenêtre ajustée, 1024×768 … 3840×2160, personnalisée | `screen mode id`, `desktopwidth`, `desktopheight`, `dynamic resolution` |
| Multi-écran | `use multimon` (existant) |
| Zoom 100–300 % | `desktopscalefactor:i:` |
| Profondeur de couleur 15/16/24/32 | `session bpp:i:` |
| Désactiver la barre de connexion en plein écran | `displayconnectionbar:i:0` |
| Barre de connexion épinglée | `pinconnectionbar:i:` |

### RDP › Ressources locales
| RDM | `.rdp` |
|---|---|
| Son : sur cet ordinateur / sur le distant / ne pas lire | `audiomode:i:0/1/2` |
| Qualité audio : dynamique / moyenne / haute | `audioqualitymode:i:0/1/2` |
| Enregistrement audio à distance | `audiocapturemode:i:` |
| Combinaisons Windows : local / distant / plein écran seulement | `keyboardhook:i:0/1/2` |
| Disposition du clavier | `keyboardlayout:s:` (code hex, vide = défaut) |
| Imprimantes, presse-papiers, ports série, cartes à puce, emplacement, WebAuthn | `redirectprinters`, `redirectclipboard`, `redirectcomports`, `redirectsmartcards`, `redirectlocation`, `redirectwebauthn` |
| Caméras | `camerastoredirect:s:*` |
| Autres périphériques PnP | `devicestoredirect:s:*` |
| Disques (tous / liste de lettres) | `drivestoredirect:s:*` ou `C:;D:` |
| Périphériques USB RemoteFX | `usbdevicestoredirect:s:*` |

### RDP › Programmes
| RDM | `.rdp` |
|---|---|
| Shell alternatif + dossier de démarrage | `alternate shell:s:`, `shell working directory:s:` |
| RemoteApp (programme, paramètres) | `remoteapplicationmode:i:1`, `remoteapplicationprogram:s:`, `remoteapplicationcmdline:s:`, `remoteapplicationname:s:` |
| Exécuter un programme local après la connexion + délai (ms) | Lancé par Hublot après mstsc (programme validé, sans shell) |

### RDP › Expérience
| RDM | `.rdp` |
|---|---|
| Performance (type de connexion : modem … LAN, auto) | `connection type:i:1–7` |
| Détecter automatiquement le réseau | `networkautodetect:i:` |
| Fond d'écran, lissage des polices, composition, contenu en glissant, animations, styles visuels | `disable wallpaper`, `allow font smoothing`, `allow desktop composition`, `disable full window drag`, `disable menu anims`, `disable themes` |
| Cache persistant des bitmaps | `bitmapcachepersistenable:i:` |
| Rediriger la lecture vidéo | `videoplaybackmode:i:` |
| Reconnecter si la connexion tombe | `autoreconnection enabled:i:` |
| Détecter la bande passante | `bandwidthautodetect:i:` |
| Compression | `compression:i:` |

### RDP › Authentification
| RDM | `.rdp` / mstsc |
|---|---|
| Échec d'authentification du serveur : se connecter sans avertir / avertir / ne pas se connecter | `authentication level:i:0/2/1` |
| NLA (CredSSP) | `enablecredsspsupport:i:` |
| SSO Azure AD / Entra ID | `enablerdsaadauth:i:1` |
| Protection des identifiants à distance | `/remoteGuard` |
| Mode admin restreint | `/restrictedAdmin` |
| Demander les identifiants sur le client | `prompt for credentials on client:i:1` |
| Mode public | `/public` |
| URL du serveur KDC | `kdcproxyname:s:` |
| TLS, SSPI, cartes à puce émulées | non repris (fixés par la politique Windows) |

### RDP › RD Gateway
| RDM | `.rdp` |
|---|---|
| Paramètres : détecter / utiliser / ne pas utiliser | `gatewayusagemethod:i:` (+ `gatewayprofileusagemethod:i:1`) |
| Hôte | `gatewayhostname:s:` |
| Mode de connexion : demander plus tard / mot de passe / carte à puce | `gatewaycredentialssource:i:4/0/1` |
| Jeton d'accès | non repris (secret à usage unique, jamais écrit sur disque) |
| Contourner pour les adresses locales | `gatewayusagemethod:i:2` |
| Mêmes identifiants que l'ordinateur distant | `promptcredentialonce:i:1` |

### RDP › Avancé
| RDM | `.rdp` |
|---|---|
| Version de RDP | non repris (mstsc du système) |
| Garder actif (s) | `keepaliveinterval` non pris en charge par mstsc → non repris |
| Agitateur de souris | **Repris** : option Hublot qui bouge la souris de 1 px toutes les N s tant que la fenêtre mstsc de la fiche est au premier plan (désactivé par défaut) |
| Désactiver le transport UDP | `disableudptransport:i:1` |
| Nom du serveur (voisinage) | `server name:s:` |
| ID d'espace de travail, serveur de redirection, autre adresse complète, info d'équilibrage | `workspace id:s:`, `use redirection server name:i:`, `alternate full address:s:`, `loadbalanceinfo:s:` |

Règle de sécurité : toute valeur texte écrite dans le `.rdp` passe par
`one_line` (pas de caractère de contrôle) ; les programmes locaux lancés après
connexion sont exécutés sans shell, chemin validé.

Import RDM : les balises XML correspondantes sont lues quand elles existent
(`DesktopWidth`, `ScreenColor`, `SoundHook`, `KeyboardHook`, `UsesClipboard`,
`UsesPrinters`, `UsesSerialPorts`, `UsesSmartDevices`, `UsesHardDrives`,
`DisableWallpaper`, `AlternateShell`, `RemoteApplicationProgram`,
`GatewayHostname`, `Description`…), sans échec si absentes.

## 2. Multi-ping (façon PingInfoView)

Onglet « Multi-ping » (menu ≡, palette, outils) :
- Liste d'adresses saisies (une par ligne, IP ou nom), ou ajoutées depuis le
  carnet (dossier courant, sélection) ou depuis le scanner.
- Intervalle réglable (1–3600 s, défaut 5 s), délai d'attente (défaut 1000 ms).
- Ping ICMP sans droits admin via `IcmpSendEcho` / `Icmp6SendEcho2`
  (iphlpapi), un fil par hôte, aucune console ouverte.
- Tableau triable : état (pastille), hôte, IP, temps (ms), TTL, envoyés,
  réussis, échoués, % d'échec, dernier succès, dernier échec, moyenne.
- Démarrer / Pause / Réinitialiser les compteurs, export CSV.
- Le panneau garde l'historique court (60 derniers temps) → mini-courbe.

## 3. Scanner réseau

Onglet « Scanner réseau » :
- Plages : une par ligne, formats `192.168.1.0/24`, `10.0.0.1-10.0.0.50`,
  `10.0.0.1-50`, adresse seule. Plage totale limitée à 65 536 adresses.
- Ports : liste éditable (défaut : 21,22,23,25,53,80,135,139,443,445,3389,
  5900,8080,8443) ; préréglages « Courants », « Web », « Windows ».
- Découverte : ping ICMP puis connexion TCP sur les ports (délai réglable,
  défaut 300 ms) ; un hôte est « trouvé » s'il répond au ping ou a un port
  ouvert. Parallélisme borné (64 fils).
- Pour chaque équipement : IP, nom (DNS inverse), adresse MAC (`SendARP`,
  même sous-réseau), fabricant si connu (petite table OUI intégrée),
  temps de réponse, ports ouverts.
- Progression, annulation, export CSV, « Créer une fiche » (RDP si 3389,
  SSH si 22, Web si 80/443, VNC si 5900) et « Ajouter au multi-ping ».

## 4. Benchmark (Réglages)

Bouton « Lancer le benchmark » dans les réglages, exécuté en tâche de fond :
1. Recherche floue : 20 000 fiches synthétiques × 200 requêtes.
2. Sérialisation/relecture JSON de 10 000 fiches.
3. Construction de l'arbre des dossiers (10 000 fiches).
4. Génération de 10 000 fichiers `.rdp` en mémoire.
5. Chiffrement/déchiffrement du coffre (200 secrets, KDF réelle Argon2id).
6. Analyse d'un export RDM synthétique de 5 000 connexions.

Chaque épreuve donne un temps et un sous-score = 1000 × référence / temps
(référence = temps mesuré sur un poste type, codée en dur). Score global =
moyenne géométrique. Résultat affiché (barres par épreuve), dernier résultat
gardé dans les réglages avec la date, bouton « Copier le rapport ».

## Hors périmètre
Affichage intégré des sessions dans Hublot, version de RDP, TLS/SSPI,
fuseau horaire, groupes d'onglets.
