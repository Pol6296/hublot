# Hyper-V

Une fiche Hyper-V ouvre la liste des machines virtuelles d'un hôte Windows, sans page web ni programme à installer.

![Les machines d'un hôte Hyper-V](img/hyperv.png)

> Essayé seulement contre un hôte **simulé**. Commence par une machine sans risque. Voir [Ce qui a été essayé](fiabilite.md).

## Créer la fiche

1. **+ Nouvelle › Hyper-V**.
2. Hôte : le nom ou l'adresse du serveur Hyper-V, sans port.
3. Utilisateur : `SRV-HV01\admin` pour un hôte hors domaine, sinon un compte du domaine. Vide, Hublot utilise ton compte Windows.

L'hôte doit être sous Windows Server 2012 ou plus récent. Les clusters ne sont pas gérés : crée une fiche par hôte.

## Ce que l'hôte doit autoriser

Hublot ne change rien à l'hôte. Si la connexion est refusée, vérifie sur l'hôte :

| Message | À vérifier |
|---|---|
| Accès refusé | Le compte est dans les groupes « Administrateurs Hyper-V » et « Utilisateurs du modèle COM distribué » |
| RPC (port 135) ne répond pas | Le pare-feu laisse passer « Infrastructure de gestion Windows (WMI) » |
| Compte impossible à vérifier | Hôte hors domaine : écris l'utilisateur sous la forme `SRV-HV01\admin` |
| Service arrêté | Le service Hyper-V (`vmms`) tourne |

Un [rebond SSH](ssh.md) ne sert pas ici : il ne transporte pas ce type de liaison. Passe par un VPN.

## La liste

- L'adresse et le système d'une machine viennent des services d'intégration de Hyper-V. Sans eux, ils restent vides.
- Le double-clic, **Créer les fiches…** et le clic droit marchent comme pour [Proxmox](proxmox.md).
- Une machine sans adresse connue peut quand même avoir sa fiche : elle ouvre la console, par l'hôte.

## Console

**Console** montre l'écran de la machine en RDP, par le port 2179 de l'hôte, même si son réseau est en panne. Une fiche de console enregistrée s'ouvre dans `mstsc`, le Bureau à distance de Windows.

## Démarrer, arrêter, redémarrer

Chaque action demande une confirmation.

- **Arrêter proprement** et **Redémarrer** passent par le système de la machine, sans forcer : un travail non enregistré n'est pas perdu.
- **Redémarrer** demande un hôte sous Windows Server 2016 ou plus récent. Hublot envoie l'ordre mais ne voit pas quand il est fini.
- **Forcer l'arrêt** revient à débrancher la prise.

## Snapshots

Hyper-V les appelle aussi « points de contrôle ». Tu peux en créer, y revenir ou les supprimer. Le type, avec ou sans mémoire, est celui réglé sur la machine.

> Un snapshot n'est pas une sauvegarde. Restaurer efface définitivement tout ce qui a changé depuis.
