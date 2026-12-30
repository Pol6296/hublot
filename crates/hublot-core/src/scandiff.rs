//! Scans réseau enregistrés (`scans.json`) et comparaison de deux scans.
use std::collections::{HashMap, HashSet};
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::netscan::{self, csv_text, fmt_ports, Device};

pub const FILE: &str = "scans.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedScan {
    pub id: Uuid,
    /// Dossier du client ; vide si le scan n'est rattaché à aucun.
    #[serde(default)]
    pub client: String,
    pub name: String,
    /// Secondes Unix.
    pub when: u64,
    /// Plages et ports tels que saisis au lancement.
    pub ranges: String,
    pub ports: String,
    pub devices: Vec<SavedDevice>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedDevice {
    pub ip: Ipv4Addr,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mac: Option<[u8; 6]>,
    #[serde(default)]
    pub open_ports: Vec<u16>,
}

impl From<&Device> for SavedDevice {
    fn from(d: &Device) -> Self {
        Self { ip: d.ip, name: d.name.clone(), mac: d.mac, open_ports: d.open_ports.clone() }
    }
}

/// Fichier rangé à côté du carnet.
pub fn path_for(db_path: &Path) -> PathBuf {
    db_path.with_file_name(FILE)
}

/// Scans enregistrés ; vide si le fichier n'existe pas encore, erreur s'il est abîmé.
pub fn load(path: &Path) -> Result<Vec<SavedScan>> {
    match std::fs::read(path) {
        Ok(raw) => serde_json::from_slice(&crate::sealed::decode(path, raw)?).with_context(|| tr!("JSON invalide dans {}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e).with_context(|| tr!("lecture de {}", path.display())),
    }
}

/// Écrit via un fichier temporaire. Un fichier existant illisible n'est jamais remplacé.
pub fn save(path: &Path, scans: &[SavedScan]) -> Result<()> {
    load(path).context(tr!("scans enregistrés illisibles, fichier laissé tel quel"))?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    crate::store::write_durable(&path.with_extension("json.tmp"), path, &crate::sealed::encode(path, &serde_json::to_vec(scans)?)?)
}

/// Rattache les scans d'un dossier renommé, sous-dossiers compris. N'écrit que si l'un d'eux change.
pub fn rename_client(path: &Path, from: &str, to: &str) -> Result<()> {
    let mut scans = load(path)?;
    let mut changed = false;
    for s in &mut scans {
        let Some(rest) = s.client.strip_prefix(from).filter(|r| r.is_empty() || r.starts_with('/')) else { continue };
        s.client = format!("{to}{rest}").trim_matches('/').to_string();
        changed = true;
    }
    if changed {
        save(path, &scans)?;
    }
    Ok(())
}

// ---------- Comparaison ----------

/// Ce qui a permis de reconnaître l'équipement d'un scan à l'autre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    Mac,
    Ip,
}

impl By {
    pub fn label(self) -> &'static str {
        match self {
            By::Mac => "MAC",
            By::Ip => "IP",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    Appeared,
    Disappeared,
    Changed { opened: Vec<u16>, closed: Vec<u16>, old_ip: Option<Ipv4Addr> },
}

impl Kind {
    pub fn label(&self) -> &'static str {
        match self {
            Kind::Appeared => tr!("Apparu"),
            Kind::Disappeared => tr!("Disparu"),
            Kind::Changed { .. } => tr!("Modifié"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub ip: Ipv4Addr,
    pub name: Option<String>,
    pub mac: Option<[u8; 6]>,
    /// Ports ouverts, dans le scan le plus récent où l'équipement figure.
    pub open_ports: Vec<u16>,
    pub by: By,
    pub kind: Kind,
}

impl Change {
    /// Ce qui a changé, en une ligne.
    pub fn detail(&self) -> String {
        match &self.kind {
            Kind::Appeared | Kind::Disappeared if self.open_ports.is_empty() => tr!("aucun port ouvert").into(),
            Kind::Appeared => tr!("ports ouverts : {}", fmt_ports(&self.open_ports)),
            Kind::Disappeared => tr!("avait ouvert : {}", fmt_ports(&self.open_ports)),
            Kind::Changed { opened, closed, old_ip } => {
                let mut parts = Vec::new();
                if let Some(ip) = old_ip {
                    parts.push(tr!("ancienne adresse : {ip}", ip = ip));
                }
                if !opened.is_empty() {
                    parts.push(tr!("ouverts : {}", fmt_ports(opened)));
                }
                if !closed.is_empty() {
                    parts.push(tr!("fermés : {}", fmt_ports(closed)));
                }
                parts.join(" · ")
            }
        }
    }
}

/// Adresses et ports couverts par un scan. Texte illisible (fichier retouché) : rien.
fn coverage(s: &SavedScan) -> (HashSet<Ipv4Addr>, HashSet<u16>) {
    let ips = netscan::parse_ranges(&s.ranges).unwrap_or_default();
    let ports = crate::tools::parse_ports(&s.ports).unwrap_or_default();
    (ips.into_iter().collect(), ports.into_iter().collect())
}

/// Les deux scans n'ont pas couvert les mêmes adresses ou les mêmes ports ?
pub fn coverage_differs(old: &SavedScan, new: &SavedScan) -> bool {
    let (a, b) = (coverage(old), coverage(new));
    a != b || a.0.is_empty() || a.1.is_empty()
}

/// Différences entre deux scans, triées par adresse. Un équipement se reconnaît
/// à sa MAC, sinon à son IP. Hors de la partie commune aux deux scans, rien
/// n'est affirmé.
pub fn compare(old: &SavedScan, new: &SavedScan) -> Vec<Change> {
    let ((old_ips, old_ports), (new_ips, new_ports)) = (coverage(old), coverage(new));
    // MAC vue plusieurs fois dans un scan (routeur, proxy ARP) : elle ne désigne personne.
    let mut shared: HashSet<[u8; 6]> = HashSet::new();
    for scan in [old, new] {
        let mut seen = HashSet::new();
        shared.extend(scan.devices.iter().filter_map(|d| d.mac).filter(|m| !seen.insert(*m)));
    }
    let mac = |d: &SavedDevice| d.mac.filter(|m| !shared.contains(m));

    let by_mac: HashMap<[u8; 6], usize> = new.devices.iter().enumerate().filter_map(|(i, d)| Some((mac(d)?, i))).collect();
    let mut pairs: Vec<Option<(usize, By)>> =
        old.devices.iter().map(|d| mac(d).and_then(|m| by_mac.get(&m)).map(|i| (*i, By::Mac))).collect();
    let mut used: HashSet<usize> = pairs.iter().flatten().map(|(i, _)| *i).collect();
    let mut by_ip: HashMap<Ipv4Addr, usize> =
        new.devices.iter().enumerate().filter(|(i, _)| !used.contains(i)).map(|(i, d)| (d.ip, i)).collect();
    for (d, pair) in old.devices.iter().zip(&mut pairs).filter(|(_, p)| p.is_none()) {
        let Some(&i) = by_ip.get(&d.ip) else { continue };
        // Deux MAC connues et différentes : l'adresse a changé de machine.
        if mac(d).is_some() && mac(&new.devices[i]).is_some() {
            continue;
        }
        by_ip.remove(&d.ip);
        used.insert(i);
        *pair = Some((i, By::Ip));
    }

    let alone = |d: &SavedDevice, kind| Change {
        ip: d.ip,
        name: d.name.clone(),
        mac: d.mac,
        open_ports: d.open_ports.clone(),
        by: if mac(d).is_some() { By::Mac } else { By::Ip },
        kind,
    };
    let mut out = Vec::new();
    for (a, pair) in old.devices.iter().zip(pairs) {
        let Some((i, by)) = pair else {
            if new_ips.contains(&a.ip) {
                out.push(alone(a, Kind::Disappeared));
            }
            continue;
        };
        let b = &new.devices[i];
        // Ports de `x` absents de `y`, parmi ceux testés les deux fois.
        let only = |x: &SavedDevice, y: &SavedDevice| {
            let both = |p: &u16| old_ports.contains(p) && new_ports.contains(p);
            x.open_ports.iter().copied().filter(|p| both(p) && !y.open_ports.contains(p)).collect::<Vec<_>>()
        };
        let (opened, closed, old_ip) = (only(b, a), only(a, b), (a.ip != b.ip).then_some(a.ip));
        if !opened.is_empty() || !closed.is_empty() || old_ip.is_some() {
            let name = b.name.clone().or_else(|| a.name.clone());
            out.push(Change { name, by, mac: b.mac.or(a.mac), ..alone(b, Kind::Changed { opened, closed, old_ip }) });
        }
    }
    let news = new.devices.iter().enumerate().filter(|(i, d)| !used.contains(i) && old_ips.contains(&d.ip));
    out.extend(news.map(|(_, d)| alone(d, Kind::Appeared)));
    // Tri stable : à adresse égale, la disparition précède l'apparition.
    out.sort_by_key(|c| c.ip);
    out
}

/// Export CSV (séparateur `;` pour Excel en français).
pub fn changes_csv(changes: &[Change]) -> Result<String> {
    let mut w = csv::WriterBuilder::new().delimiter(b';').from_writer(Vec::new());
    w.write_record([tr!("État"), tr!("Adresse"), tr!("Nom"), "MAC", tr!("Détail"), tr!("Reconnu par")])?;
    for c in changes {
        w.write_record([
            c.kind.label().to_string(),
            c.ip.to_string(),
            csv_text(c.name.as_deref().unwrap_or_default()),
            c.mac.as_ref().map(crate::icmp::fmt_mac).unwrap_or_default(),
            csv_text(&c.detail()),
            c.by.label().to_string(),
        ])?;
    }
    Ok(String::from_utf8(w.into_inner()?)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(last: u8) -> Ipv4Addr {
        Ipv4Addr::new(10, 0, 0, last)
    }

    fn dev(last: u8, mac: Option<u8>, ports: &[u16]) -> SavedDevice {
        SavedDevice { ip: ip(last), name: None, mac: mac.map(|m| [2, 0, 0, 0, 0, m]), open_ports: ports.to_vec() }
    }

    fn scan(devices: Vec<SavedDevice>) -> SavedScan {
        SavedScan {
            id: Uuid::new_v4(),
            client: "Clients/Acme".into(),
            name: "Scan".into(),
            when: 1,
            ranges: "10.0.0.0/24".into(),
            ports: "22, 80, 443".into(),
            devices,
        }
    }

    fn diff(old: Vec<SavedDevice>, new: Vec<SavedDevice>) -> Vec<(u8, By, Kind)> {
        compare(&scan(old), &scan(new)).into_iter().map(|c| (c.ip.octets()[3], c.by, c.kind)).collect()
    }

    fn changed(opened: &[u16], closed: &[u16], old_ip: Option<u8>) -> Kind {
        Kind::Changed { opened: opened.to_vec(), closed: closed.to_vec(), old_ip: old_ip.map(ip) }
    }

    #[test]
    fn fichier_absent_relu_et_abime() {
        let dir = tempfile::tempdir().unwrap();
        let path = path_for(&dir.path().join("data.json"));
        assert_eq!(path.file_name().unwrap(), FILE);
        assert!(load(&path).unwrap().is_empty());
        let d = Device {
            ip: ip(4),
            name: Some("nas".into()),
            mac: Some([1; 6]),
            vendor: None,
            rtt: Some(1),
            open_ports: vec![80],
            banners: vec![(80, "x".into())],
        };
        let all = [scan(vec![SavedDevice::from(&d), dev(5, None, &[])])];
        save(&path, &all).unwrap();
        save(&path, &all).unwrap();
        assert_eq!(load(&path).unwrap(), all);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1, "pas de fichier temporaire oublié");
        for broken in ["", "[{\"id\":", "{}"] {
            std::fs::write(&path, broken).unwrap();
            assert!(load(&path).is_err());
            assert!(save(&path, &all).is_err());
            assert_eq!(std::fs::read_to_string(&path).unwrap(), broken, "un fichier abîmé n'est pas écrasé");
        }
    }

    #[test]
    fn apparu_disparu_modifie_inchange() {
        let old = vec![dev(9, Some(9), &[22]), dev(3, None, &[80]), dev(1, Some(1), &[22, 80]), dev(2, Some(2), &[443])];
        let new = vec![dev(1, Some(1), &[22, 443]), dev(2, Some(2), &[443]), dev(3, None, &[80]), dev(20, None, &[])];
        assert_eq!(
            diff(old, new),
            [(1, By::Mac, changed(&[443], &[80], None)), (9, By::Mac, Kind::Disappeared), (20, By::Ip, Kind::Appeared)]
        );
    }

    #[test]
    fn la_mac_suit_un_changement_d_adresse() {
        // 1 prend l'adresse 2 ; l'ancien occupant de 2, sans MAC, a disparu.
        let got = diff(vec![dev(1, Some(1), &[22]), dev(2, None, &[])], vec![dev(2, Some(1), &[22])]);
        assert_eq!(got, [(2, By::Mac, changed(&[], &[], Some(1))), (2, By::Ip, Kind::Disappeared)]);
        // Échange d'adresses.
        let got = diff(vec![dev(1, Some(1), &[]), dev(2, Some(2), &[])], vec![dev(1, Some(2), &[]), dev(2, Some(1), &[])]);
        assert_eq!(got, [(1, By::Mac, changed(&[], &[], Some(2))), (2, By::Mac, changed(&[], &[], Some(1)))]);
    }

    #[test]
    fn mac_connue_d_un_seul_cote() {
        let got = diff(vec![dev(1, Some(1), &[22]), dev(2, None, &[])], vec![dev(1, None, &[]), dev(2, Some(2), &[80])]);
        assert_eq!(got, [(1, By::Ip, changed(&[], &[22], None)), (2, By::Ip, changed(&[80], &[], None))]);
    }

    #[test]
    fn meme_adresse_autre_machine() {
        let got = diff(vec![dev(1, Some(1), &[])], vec![dev(1, Some(2), &[])]);
        assert_eq!(got, [(1, By::Mac, Kind::Disappeared), (1, By::Mac, Kind::Appeared)]);
    }

    #[test]
    fn mac_en_double_compare_par_adresse() {
        let old = vec![dev(1, Some(7), &[22]), dev(2, Some(7), &[80]), dev(3, Some(7), &[])];
        // Le proxy ARP répond toujours pour deux adresses, et une troisième l'a remplacé.
        let new = vec![dev(2, Some(7), &[80, 443]), dev(1, Some(7), &[22]), dev(4, Some(7), &[])];
        assert_eq!(
            diff(old.clone(), new),
            [(2, By::Ip, changed(&[443], &[], None)), (3, By::Ip, Kind::Disappeared), (4, By::Ip, Kind::Appeared)]
        );
        // En double dans un seul des deux scans : même prudence, dans les deux sens.
        let one = vec![dev(1, Some(7), &[22])];
        assert_eq!(diff(old.clone(), one.clone()), [(2, By::Ip, Kind::Disappeared), (3, By::Ip, Kind::Disappeared)]);
        assert_eq!(diff(one, old.clone()), [(2, By::Ip, Kind::Appeared), (3, By::Ip, Kind::Appeared)]);
        // Le proxy ARP s'arrête : les vraies MAC apparaissent, les machines n'ont pas bougé.
        assert_eq!(diff(old, vec![dev(1, Some(1), &[22]), dev(2, Some(2), &[80]), dev(3, Some(3), &[])]), []);
    }

    #[test]
    fn ports_et_plages_hors_de_la_partie_commune() {
        let old = SavedScan { ports: "20-22,80".into(), ..scan(vec![dev(1, None, &[22, 80]), dev(100, None, &[22])]) };
        let new = SavedScan {
            ranges: "10.0.0.1-50\n10.0.1.0/30".into(),
            ports: "22,443".into(),
            ..scan(vec![dev(1, None, &[443]), SavedDevice { ip: Ipv4Addr::new(10, 0, 1, 1), ..dev(0, None, &[22]) }, dev(30, None, &[443])])
        };
        assert!(coverage_differs(&old, &new));
        let got: Vec<_> = compare(&old, &new).into_iter().map(|c| (c.ip, c.kind)).collect();
        // 80 et 443 n'ont été testés qu'une fois ; .100 et 10.0.1.1 n'étaient que dans un scan.
        assert_eq!(got, [(ip(1), changed(&[], &[22], None)), (ip(30), Kind::Appeared)]);
    }

    #[test]
    fn couverture_comparee_sans_l_ecriture() {
        let a = scan(vec![]);
        let same = SavedScan { ranges: "10.0.0.1-10.0.0.254".into(), ports: "443,80,22,22".into(), ..a.clone() };
        assert!(!coverage_differs(&a, &same));
        assert!(coverage_differs(&a, &SavedScan { ports: "22".into(), ..a.clone() }));
        // Plages illisibles : on ne prétend pas qu'un équipement y manque, et l'interface le dit.
        let broken = SavedScan { ranges: "?".into(), ..a };
        assert!(coverage_differs(&broken, &broken) && compare(&scan(vec![dev(1, None, &[])]), &broken).is_empty());
    }

    #[test]
    fn csv_protege_des_formules() {
        let old = scan(vec![SavedDevice { name: Some("=cmd()".into()), ..dev(1, Some(1), &[22]) }]);
        let new = scan(vec![dev(2, Some(1), &[80]), SavedDevice { name: Some("a;b".into()), ..dev(3, None, &[]) }]);
        let csv = changes_csv(&compare(&old, &new)).unwrap();
        let lines: Vec<_> = csv.lines().collect();
        assert_eq!(
            lines,
            [
                "État;Adresse;Nom;MAC;Détail;Reconnu par",
                "Modifié;10.0.0.2;'=cmd();02-00-00-00-00-01;ancienne adresse : 10.0.0.1 · ouverts : 80 · fermés : 22;MAC",
                "Apparu;10.0.0.3;\"a;b\";;aucun port ouvert;IP",
            ]
        );
    }

    #[test]
    fn dossier_renomme_suivi_par_ses_scans() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE);
        rename_client(&path, "A", "B").unwrap();
        assert!(!path.exists(), "rien à renommer : aucun fichier créé");
        let scan = |client: &str| SavedScan {
            id: Uuid::new_v4(),
            client: client.into(),
            name: "x".into(),
            when: 0,
            ranges: String::new(),
            ports: String::new(),
            devices: vec![],
        };
        save(&path, &[scan("A"), scan("A/Site"), scan("AB")]).unwrap();
        rename_client(&path, "A", "Z/B").unwrap();
        let clients: Vec<_> = load(&path).unwrap().into_iter().map(|s| s.client).collect();
        assert_eq!(clients, ["Z/B", "Z/B/Site", "AB"]);
    }
}
