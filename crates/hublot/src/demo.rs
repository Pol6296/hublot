//! Carnet fictif pour la démo et les captures (aucune donnée réelle).
use hublot_core::{Database, Entry, Protocol};

fn e(name: &str, folder: &str, p: Protocol, host: &str, user: &str, fav: bool) -> Entry {
    let mut x = Entry::new(name, p);
    x.folder = folder.into();
    x.host = host.into();
    x.username = user.into();
    x.favorite = fav;
    x
}

pub fn database() -> Database {
    let mut db = Database::default();
    let mut ad = e("SRV-AD01", "Clients/Armateur du Nord", Protocol::Rdp, "srv-ad01.armateur.lan", "admin", true);
    ad.domain = "ARMATEUR".into();
    ad.tags = vec!["prod".into(), "AD".into()];
    ad.notes = "Contrôleur de domaine principal. Sauvegarde Veeam à 22 h.".into();
    for x in [
        ad,
        e("SRV-TS02", "Clients/Armateur du Nord", Protocol::Rdp, "10.20.0.12", "admin", false),
        e("pare-feu", "Clients/Armateur du Nord", Protocol::Web, "https://10.20.0.1:4444", "admin", true),
        e("NAS-SAUVEGARDE", "Clients/Chantier Naval", Protocol::Web, "https://nas.chantier.lan:5001", "", false),
        e("SRV-FICHIERS", "Clients/Chantier Naval", Protocol::Rdp, "srv-fic.chantier.lan", "support", false),
        e("proxmox-01", "Infra/Hyperviseurs", Protocol::Ssh, "192.168.10.5", "root", true),
        e("proxmox-02", "Infra/Hyperviseurs", Protocol::Ssh, "192.168.10.6", "root", false),
        e("SRV-EXCH", "Infra/Messagerie", Protocol::PowerShell, "exch01.interne.lan", "adm-exch", false),
        e("poste-labo", "Lab", Protocol::Vnc, "192.168.50.20", "", false),
        e("routeur-lab", "Lab", Protocol::Ssh, "192.168.50.1", "admin", false),
    ] {
        db.upsert(x);
    }
    db
}
