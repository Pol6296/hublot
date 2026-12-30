# Outils réseau

L'onglet **Outils**, à côté de **Connexions** dans la barre de gauche, donne tous les outils en un clic. Le bouton à droite de **+ Nouvelle** ouvre leur page. Ils sont intégrés à Hublot et ne demandent pas de droits administrateur.

![Le volet Outils](../img/pt/volet-outils.png)

![Les outils réseau](../img/pt/outils.png)

| Outil | Ce qu'il fait |
|---|---|
| Ping | Envoie quatre pings et affiche les temps de réponse |
| Ports | Teste des ports TCP. Écris `22, 80, 443-445` |
| DNS | Donne les adresses IP derrière un nom |
| Wake-on-LAN | Allume une machine à partir de son adresse MAC |
| Sous-réseau | Calcule le masque, la plage, la diffusion et le nombre d'hôtes |
| Mot de passe | Génère un mot de passe aléatoire, sans l'enregistrer |

- **Port gris** : fermé ou filtré par un pare-feu. Hublot ne peut pas les distinguer.
- **Wake-on-LAN** : la machine doit l'autoriser dans son BIOS et sa carte réseau. L'adresse de diffusion `255.255.255.255` ne sort pas du réseau local.

Deux outils plus complets s'ouvrent au même endroit : le [multi-ping](multiping.md) et le [scanner réseau](scanner.md).
