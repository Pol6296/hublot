# Outils réseau

L'onglet **Outils**, à côté de **Connexions** dans la barre de gauche, donne tous les outils en un clic. Le bouton à droite de **+ Nouvelle** ouvre leur page. Ils sont intégrés à Hublot et ne demandent pas de droits administrateur, sauf pour appliquer un profil réseau.

![Le volet Outils](img/volet-outils.png)

![Les outils réseau](img/outils.png)

| Outil | Ce qu'il fait |
|---|---|
| Ping | Envoie quatre pings et affiche les temps de réponse |
| Ports | Teste des ports TCP. Écris `22, 80, 443-445` |
| DNS | Donne les adresses IP derrière un nom |
| Wake-on-LAN | Allume une machine à partir de son adresse MAC |
| Sous-réseau | Calcule le masque, la plage, la diffusion et le nombre d'hôtes |
| Profils réseau | Change l'adresse, la passerelle et les DNS d'une carte en un clic |
| Mot de passe | Génère un mot de passe aléatoire, sans l'enregistrer |

- **Port gris** : fermé ou filtré par un pare-feu. Hublot ne peut pas les distinguer.
- **Wake-on-LAN** : la machine doit l'autoriser dans son BIOS et sa carte réseau. L'adresse de diffusion `255.255.255.255` ne sort pas du réseau local.

Deux outils plus complets s'ouvrent au même endroit : le [multi-ping](multiping.md) et le [scanner réseau](scanner.md).

## Profils réseau

Un profil garde des réglages de carte réseau : adresse automatique (DHCP) ou fixe, masque, passerelle et DNS. En IPv4 seulement.

![Les profils réseau](img/profils-reseau.png)

Choisis la carte en haut : tu vois ce qu'elle utilise en ce moment. Seules les cartes Ethernet et Wi-Fi actives sont listées. Un VPN y apparaît parfois comme une carte Ethernet : laisse son programme la régler.

**Créer un profil**

1. Clique sur **Nouveau profil** et donne-lui un nom.
2. Choisis **Adresse automatique (DHCP)** ou **Adresse fixe**, puis remplis les champs. Le masque s'écrit `255.255.255.0`, `/24` ou `24`. **Partir de la configuration actuelle** reprend les réglages de la carte choisie.
3. Clique sur **Enregistrer**. La carte ne change pas encore.

Trois profils sont fournis : **DHCP**, **DHCP + DNS Google** et **DHCP + DNS Cloudflare**. Ils ne se modifient pas, mais tu peux les dupliquer.

**Appliquer un profil**

Clique sur **Appliquer** en face du profil. Hublot montre l'avant et l'après, puis attend ta confirmation. Les sessions ouvertes et le VPN peuvent couper.

Windows demande ensuite l'autorisation d'un administrateur. Sur un compte sans droits, il faut saisir un compte administrateur. Hublot lui-même reste sans droits. Si tu refuses, rien ne change.

Hublot relit la carte et n'annonce la réussite que si elle a bien les réglages demandés. En cas d'échec, il remet la configuration d'avant et te dit ce qui a bloqué.

**Rétablir**

**Rétablir la configuration précédente** remet les réglages que la carte avait avant le dernier profil, avec la même confirmation. Si la carte a des réglages que Hublot ne saura pas remettre, il te prévient avant d'appliquer.
