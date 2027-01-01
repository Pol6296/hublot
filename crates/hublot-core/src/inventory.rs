//! Inventaire d'un client : ses connexions, en une page HTML autonome à imprimer ou à envoyer.
//! Ni compte, ni mot de passe, ni note, ni chemin d'un fichier de ce PC.
use crate::model::{Entry, Protocol};
use crate::visits::{day, escape, head, row};

/// Adresse à écrire : sans le compte ni le jeton qu'une adresse web peut porter.
fn address(e: &Entry) -> String {
    if e.protocol == Protocol::OpenVpn {
        return String::new();
    }
    let full = e.target_label();
    if e.protocol != Protocol::Web {
        return full;
    }
    let full = full.split(['?', '#']).next().unwrap_or_default();
    let (scheme, rest) = full.split_once("://").map_or((String::new(), full), |(s, r)| (format!("{s}://"), r));
    let (host, path) = rest.find('/').map_or((rest, ""), |i| rest.split_at(i));
    format!("{scheme}{}{path}", host.rsplit('@').next().unwrap_or(host))
}

pub fn html(folder: &str, entries: &[&Entry], now: u64) -> String {
    let mut list = entries.to_vec();
    list.sort_by_cached_key(|e| (e.folder.to_lowercase(), e.name.to_lowercase()));
    let client = folder.rsplit('/').next().unwrap_or(folder);
    let mut out = head(tr!("Inventaire"), client);
    out += &format!("<p>{}</p>\n<table>\n<thead>", escape(&trn!("{} connexion(s)", list.len())));
    // Une colonne toujours vide ne s'imprime pas.
    let inner = |e: &Entry| e.folder.strip_prefix(folder).unwrap_or(&e.folder).trim_matches('/').replace('/', " › ");
    let (folders, tags) = (list.iter().any(|e| !inner(e).is_empty()), list.iter().any(|e| !e.tags.is_empty()));
    let cells = |name: &str, kind: &str, host: &str, folder: &str, tag: &str, cell: &str| {
        let mut v = vec![name, kind, host];
        v.extend(folders.then_some(folder));
        v.extend(tags.then_some(tag));
        row(&v, cell)
    };
    out += &cells(tr!("Nom"), tr!("Type"), tr!("Adresse"), tr!("Dossier"), tr!("Étiquettes"), "th");
    out += "</thead>\n<tbody>\n";
    for e in list {
        out += &cells(&e.name, e.type_label(), &address(e), &inner(e), &e.tags.join(", "), "td");
    }
    out += &format!("</tbody>\n</table>\n<p class=\"note\">{}</p>\n</body>\n</html>\n", escape(&tr!("Fait le {}", day(now))));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inventaire_sans_compte_ni_mot_de_passe() {
        let e = |name: &str, protocol, host: &str, folder: &str| Entry {
            host: host.into(),
            folder: folder.into(),
            username: "adm-secret".into(),
            notes: "note-privee".into(),
            ..Entry::new(name, protocol)
        };
        let list = [
            e("<b>web</b>", Protocol::Web, "https://root:motdepasse@10.0.0.9:8443/admin/?token=jeton#x", "Clients/Acme & fils/Siège"),
            e("SRV-AD", Protocol::Rdp, "srv-ad.acme.lan", "Clients/Acme & fils"),
            e("VPN", Protocol::OpenVpn, r"C:\Users\camille\acme.ovpn", "Clients/Acme & fils"),
        ];
        let page = html("Clients/Acme & fils", &list.iter().collect::<Vec<_>>(), 1_773_576_000);
        for secret in ["adm-secret", "note-privee", "motdepasse", "root", "jeton", "camille", "<b>web"] {
            assert!(!page.contains(secret), "{secret} : {page}");
        }
        assert!(page.contains("https://10.0.0.9:8443/admin/</td>") && page.contains("srv-ad.acme.lan:3389"), "{page}");
        assert!(page.contains("Acme &amp; fils") && page.contains("<td>Siège</td>") && page.contains("3 connexions"));
        assert!(page.find("SRV-AD").unwrap() < page.find("&lt;b&gt;web").unwrap(), "par dossier puis par nom");
        assert!(!page.contains("Étiquettes"), "colonne vide");
    }
}
