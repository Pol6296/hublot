//! Benchmark : six épreuves sur des données synthétiques (fictives, tirées
//! d'une graine fixe) qui reproduisent le travail réel de Hublot.
//!
//! Chaque épreuve donne un sous-score `1000 × référence / temps` ; le score
//! global est la moyenne géométrique des sous-scores. Les références sont les
//! temps mesurés avec la build release sur le poste de développement (voir
//! [`REFERENCES`]) : ce poste fait donc environ 1000 partout.
//!
//! Écart à la spécification : la recherche floue passe 20 requêtes (et non
//! 200) sur les 20 000 fiches. Une requête y coûte ~65 ms en release ; 200
//! requêtes feraient durer cette seule épreuve une quinzaine de secondes.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::model::{Entry, Protocol};
use crate::store::Database;
use crate::vault::{KdfParams, Vault};

/// Résultat d'une épreuve.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stage {
    /// Identifiant stable (`fuzzy`, `json`…).
    pub name: String,
    /// Libellé affiché, en français.
    pub label: String,
    pub elapsed: Duration,
    pub score: u32,
}

/// Rapport complet, gardé dans les réglages.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BenchReport {
    pub stages: Vec<Stage>,
    /// Moyenne géométrique des sous-scores.
    pub total: u32,
    /// Secondes depuis l'epoch Unix.
    pub date: u64,
    /// Processeur et nombre de cœurs logiques.
    pub machine: String,
}

/// Volume de travail de chaque épreuve. [`Sizes::FULL`] est la mesure
/// officielle ; les tests et les captures utilisent [`Sizes::QUICK`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sizes {
    /// Fiches parcourues par la recherche floue.
    pub fuzzy_entries: usize,
    pub fuzzy_queries: usize,
    /// Fiches pour JSON, arbre des dossiers et fichiers `.rdp`.
    pub entries: usize,
    /// Répétitions de la construction de l'arbre (trop rapide sinon pour être mesurée).
    pub tree_reps: usize,
    pub secrets: usize,
    pub kdf: KdfParams,
    pub rdm_connections: usize,
}

impl Sizes {
    pub const FULL: Self = Self {
        fuzzy_entries: 20_000,
        fuzzy_queries: 20,
        entries: 10_000,
        tree_reps: 5,
        secrets: 200,
        kdf: KdfParams::DEFAULT,
        rdm_connections: 5_000,
    };

    /// Version courte (vraie KDF conservée) : environ un dixième du travail.
    pub const QUICK: Self = Self {
        fuzzy_entries: 2_000,
        fuzzy_queries: 5,
        entries: 1_000,
        tree_reps: 5,
        secrets: 50,
        kdf: KdfParams::DEFAULT,
        rdm_connections: 500,
    };

    /// Part de travail de l'épreuve `i` par rapport à [`Sizes::FULL`], pour
    /// que la référence reste comparable avec une taille réduite.
    fn work_ratio(&self, i: usize) -> f64 {
        let r = |a: usize, b: usize| a as f64 / b as f64;
        let f = Self::FULL;
        match i {
            0 => r(self.fuzzy_entries * self.fuzzy_queries, f.fuzzy_entries * f.fuzzy_queries),
            1 | 3 => r(self.entries, f.entries),
            2 => r(self.entries * self.tree_reps, f.entries * f.tree_reps),
            // La KDF (deux dérivations) domine ; les secrets comptent peu.
            4 => {
                let kdf = r((self.kdf.m_cost * self.kdf.t_cost) as usize, (f.kdf.m_cost * f.kdf.t_cost) as usize);
                0.9 * kdf + 0.1 * r(self.secrets, f.secrets)
            }
            _ => r(self.rdm_connections, f.rdm_connections),
        }
    }
}

/// Identifiant et libellé des six épreuves, dans l'ordre d'exécution.
pub const STAGES: [(&str, &str); 6] = [
    ("fuzzy", msg!("Recherche floue")),
    ("json", msg!("Écriture et relecture JSON")),
    ("tree", msg!("Arbre des dossiers")),
    ("rdp", msg!("Génération de fichiers .rdp")),
    ("vault", msg!("Coffre chiffré (Argon2id)")),
    ("rdm", msg!("Analyse d'un export RDM")),
];

/// Ce que mesure une épreuve et où on le ressent dans Hublot.
pub fn explain(name: &str) -> &'static str {
    match name {
        "fuzzy" => tr!("20 recherches parmi 20 000 fiches. Tu le ressens en tapant dans Ctrl+K ou dans le filtre de l'arbre."),
        "json" => tr!("Enregistre puis relit un carnet de 10 000 fiches. Tu le ressens au démarrage et à chaque modification."),
        "tree" => tr!("Classe 10 000 fiches dans leurs dossiers. Tu le ressens quand l'arbre change."),
        "rdp" => tr!("Prépare 10 000 connexions Bureau à distance. Une seule prend toujours un temps imperceptible."),
        "vault" => tr!("Crée puis déverrouille un coffre. C'est lent exprès : c'est ce qui freine quelqu'un qui essaierait de deviner ton mot de passe maître."),
        "rdm" => tr!("Lit un export Remote Desktop Manager de 5 000 connexions. Tu le ressens seulement pendant une migration."),
        _ => "",
    }
}

/// Lecture du score global, en une phrase.
pub fn verdict(total: u32) -> &'static str {
    match total {
        1200.. => tr!("Plus rapide que le PC de référence : rien à optimiser."),
        800..=1199 => tr!("Au niveau du PC de référence : Hublot est fluide, même avec des milliers de fiches."),
        400..=799 => tr!("Plus lent que le PC de référence, mais fluide avec quelques centaines de fiches. Branche le PC sur secteur et relance pour comparer."),
        _ => tr!("PC lent ou très occupé en ce moment. Ferme les gros programmes, branche-le sur secteur, puis relance."),
    }
}

/// Temps de référence de chaque épreuve en taille [`Sizes::FULL`], en µs.
/// Calibrés le 21/12/2026 (moyenne de deux passes du test `calibrate` en
/// release) sur le poste de développement (Intel Core i7-11800H, 16 cœurs
/// logiques).
pub const REFERENCES: [u64; 6] = [1_280_000, 24_000, 27_500, 16_500, 346_000, 61_000];

/// Sous-score : `1000 × référence / temps`, au moins 1.
pub fn stage_score(reference: Duration, elapsed: Duration) -> u32 {
    let e = elapsed.as_secs_f64().max(1e-6);
    (1000.0 * reference.as_secs_f64() / e).round().clamp(1.0, u32::MAX as f64) as u32
}

/// Moyenne géométrique (0 si vide).
pub fn geometric_mean(scores: &[u32]) -> u32 {
    if scores.is_empty() {
        return 0;
    }
    let mean_ln = scores.iter().map(|&s| f64::from(s.max(1)).ln()).sum::<f64>() / scores.len() as f64;
    mean_ln.exp().round() as u32
}

/// Processeur (variable d'environnement Windows) et cœurs logiques.
pub fn machine() -> String {
    let cpu = std::env::var("PROCESSOR_IDENTIFIER").unwrap_or_else(|_| tr!("processeur inconnu").into());
    with_cores(cpu.trim())
}

/// « nom (N cœurs logiques) ».
pub fn with_cores(cpu: &str) -> String {
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    tr!("{cpu} ({cores} cœurs logiques)", cpu = cpu, cores = cores)
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Lance le benchmark complet. `progress(i, libellé)` est appelé avant
/// chaque épreuve ; `None` si `cancel` passe à `true`.
pub fn run(progress: impl Fn(usize, &str), cancel: &AtomicBool) -> Option<BenchReport> {
    run_with(Sizes::FULL, progress, cancel)
}

pub fn run_with(sizes: Sizes, progress: impl Fn(usize, &str), cancel: &AtomicBool) -> Option<BenchReport> {
    let stop = || cancel.load(Ordering::Relaxed);
    let mut stages = Vec::with_capacity(STAGES.len());
    for (i, (name, label)) in STAGES.iter().enumerate() {
        if stop() {
            return None;
        }
        progress(i, crate::lang::tr(label));
        let elapsed = match i {
            0 => fuzzy_stage(&sizes, cancel)?,
            1 => json_stage(&sizes),
            2 => tree_stage(&sizes),
            3 => rdp_stage(&sizes),
            4 => vault_stage(&sizes)?,
            _ => rdm_stage(&sizes),
        };
        let reference = Duration::from_micros(REFERENCES[i]).mul_f64(sizes.work_ratio(i));
        stages.push(Stage { name: name.to_string(), label: label.to_string(), elapsed, score: stage_score(reference, elapsed) });
    }
    if stop() {
        return None;
    }
    let total = geometric_mean(&stages.iter().map(|s| s.score).collect::<Vec<_>>());
    Some(BenchReport { stages, total, date: now_secs(), machine: machine() })
}

// ---------- Épreuves ----------

fn fuzzy_stage(s: &Sizes, cancel: &AtomicBool) -> Option<Duration> {
    let entries = entries(s.fuzzy_entries);
    let queries = queries(&entries, s.fuzzy_queries);
    let t = Instant::now();
    let mut found = 0usize;
    for q in &queries {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        found += crate::fuzzy::rank(q, &entries, Entry::search_key).len();
    }
    std::hint::black_box(found);
    Some(t.elapsed())
}

fn json_stage(s: &Sizes) -> Duration {
    let db = Database { entries: entries(s.entries), ..Default::default() };
    let t = Instant::now();
    let text = serde_json::to_string_pretty(&db).expect("sérialisation");
    let back: Database = serde_json::from_str(&text).expect("relecture");
    let elapsed = t.elapsed();
    assert_eq!(back.entries.len(), db.entries.len());
    elapsed
}

fn tree_stage(s: &Sizes) -> Duration {
    let db = Database { entries: entries(s.entries), ..Default::default() };
    let t = Instant::now();
    for _ in 0..s.tree_reps.max(1) {
        std::hint::black_box(db.folder_tree());
    }
    t.elapsed()
}

fn rdp_stage(s: &Sizes) -> Duration {
    let entries = entries(s.entries);
    let t = Instant::now();
    let bytes: usize = entries.iter().map(|e| crate::launch::rdp_file(e).len()).sum();
    std::hint::black_box(bytes);
    t.elapsed()
}

/// Création du coffre, enregistrement des secrets un par un (comme dans
/// l'appli), puis réouverture et vérification. Fichier temporaire supprimé.
fn vault_stage(s: &Sizes) -> Option<Duration> {
    // Nom unique : plusieurs benchmarks peuvent tourner en parallèle (tests).
    static RUN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = RUN.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("hublot-bench-{}-{n}-{}", std::process::id(), now_secs()));
    let path = dir.join("vault.bin");
    let mut rng = Rng(0xC0FF_EE00);
    let secrets: Vec<(Uuid, String)> = (0..s.secrets)
        .map(|i| (Uuid::from_u128(rng.next() as u128 | (i as u128) << 64), format!("Fictif-{:08x}!", rng.next() as u32)))
        .collect();
    let t = Instant::now();
    let result = (|| -> anyhow::Result<()> {
        let mut v = Vault::create_with(&path, "maître-benchmark", s.kdf)?;
        v.set_many(secrets.iter().map(|(id, p)| (*id, p.as_str())))?;
        drop(v);
        let v = Vault::open(&path, "maître-benchmark")?;
        anyhow::ensure!(secrets.iter().all(|(id, p)| v.get(*id) == Some(p.as_str())), tr!("secret relu différent"));
        Ok(())
    })();
    let elapsed = t.elapsed();
    let _ = std::fs::remove_dir_all(&dir);
    result.ok().map(|_| elapsed)
}

fn rdm_stage(s: &Sizes) -> Duration {
    let xml = rdm_export(s.rdm_connections);
    let t = Instant::now();
    let r = crate::import::parse_rdm_xml(&xml).expect("export synthétique valide");
    let elapsed = t.elapsed();
    assert_eq!(r.items.len(), s.rdm_connections);
    elapsed
}

// ---------- Données synthétiques (fictives, déterministes) ----------

/// SplitMix64 : petit générateur déterministe, suffisant pour des données de test.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn pick<'a>(&mut self, xs: &[&'a str]) -> &'a str {
        xs[self.below(xs.len())]
    }
}

const COMPANIES: [&str; 12] = [
    "Armateur du Nord",
    "Chantier Naval",
    "Brasserie des Dunes",
    "Coopérative Agricole",
    "Clinique du Port",
    "Mairie de Valbourg",
    "Laboratoire Aster",
    "Imprimerie Lumen",
    "Transports Fictifs",
    "École Saint-Exemple",
    "Hôtel des Brumes",
    "Garage Martel",
];
const SITES: [&str; 6] = ["Siège", "Entrepôt", "Agence Est", "Agence Ouest", "Usine", "Datacenter"];
const ROLES: [&str; 12] = ["AD", "TS", "FIC", "SQL", "EXCH", "WEB", "NAS", "PRX", "IMP", "VEEAM", "ERP", "DHCP"];
const USERS: [&str; 6] = ["admin", "support", "root", "adm-reseau", "technicien", "exploitation"];
const TAGS: [&str; 7] = ["prod", "recette", "critique", "sauvegarde", "linux", "windows", "dmz"];

fn slug(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'é' | 'è' | 'ê' => 'e',
            'ô' => 'o',
            c if c.is_ascii_alphanumeric() => c,
            _ => '-',
        })
        .collect()
}

/// `n` fiches fictives variées (protocoles, dossiers sur trois niveaux, tags).
fn entries(n: usize) -> Vec<Entry> {
    let mut rng = Rng(42);
    (0..n)
        .map(|i| {
            let protocol = Protocol::ALL[rng.below(Protocol::ALL.len())];
            let company = rng.pick(&COMPANIES);
            let site = rng.pick(&SITES);
            let role = rng.pick(&ROLES);
            let name = format!("SRV-{role}{:02}-{}", i % 97, slug(site)[..3].to_uppercase());
            let mut e = Entry::new(name, protocol);
            e.id = Uuid::from_u128(u128::from(rng.next()) << 64 | i as u128);
            e.folder = format!("Clients/{company}/{site}");
            e.host = if rng.below(2) == 0 {
                format!("10.{}.{}.{}", rng.below(256), rng.below(256), 1 + rng.below(254))
            } else {
                format!("{}.{}.lan", e.name.to_lowercase(), slug(company))
            };
            e.username = rng.pick(&USERS).to_string();
            e.domain = if protocol == Protocol::Rdp { slug(company).to_uppercase() } else { String::new() };
            e.tags = (0..rng.below(3)).map(|_| rng.pick(&TAGS).to_string()).collect();
            e.notes = tr!("Fiche fictive n° {i} pour le benchmark.", i = i);
            e.favorite = rng.below(10) == 0;
            e.rdp.fullscreen = rng.below(2) == 0;
            e
        })
        .collect()
}

/// Requêtes réalistes : morceaux de noms, d'hôtes, de dossiers, quelques
/// fautes de frappe et quelques requêtes sans résultat.
fn queries(entries: &[Entry], n: usize) -> Vec<String> {
    let mut rng = Rng(7);
    (0..n)
        .map(|_| {
            if entries.is_empty() || rng.below(10) == 0 {
                return ["zqxw", "kjh", "xyz99"][rng.below(3)].to_string();
            }
            let key: Vec<char> = entries[rng.below(entries.len())].search_key().chars().collect();
            // Sous-séquence de 2 à 6 caractères du texte indexé.
            let len = 2 + rng.below(5);
            let mut pos = rng.below(key.len().saturating_sub(len).max(1));
            let mut q = String::new();
            while q.chars().count() < len && pos < key.len() {
                if !key[pos].is_whitespace() {
                    q.push(key[pos]);
                }
                pos += 1 + rng.below(3);
            }
            q
        })
        .collect()
}

/// Export RDM fictif de `n` connexions (dossiers `Group`, sous-éléments
/// `RDP`/`Terminal`, comme les vrais exports).
fn rdm_export(n: usize) -> String {
    let kinds = ["RDPConfigured", "SSHShell", "VNC", "WebBrowser", "PowerShellRemoteConsole"];
    let mut out = String::with_capacity(n * 420);
    out.push_str("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<RDMExport>\n  <Connections>\n");
    for (i, e) in entries(n).iter().enumerate() {
        let kind = kinds[i % kinds.len()];
        out.push_str(&format!(
            "    <Connection>\n      <ConnectionType>{kind}</ConnectionType>\n      <Group>{}</Group>\n      \
             <ID>{}</ID>\n      <Name>{}</Name>\n      <Url>{}</Url>\n      <Description>{}</Description>\n      \
             <RDP>\n        <UserName>{}</UserName>\n        <Domain>{}</Domain>\n      </RDP>\n    </Connection>\n",
            e.folder.replace('/', "\\"),
            e.id,
            e.name,
            e.host,
            e.notes,
            e.username,
            e.domain,
        ));
    }
    out.push_str("  </Connections>\n</RDMExport>\n");
    out
}

// ---------- Rapport ----------

/// Date UTC `JJ/MM/AAAA HH:MM` (algorithme jours → date civile de H. Hinnant).
pub fn fmt_date(ts: u64) -> String {
    let days = (ts / 86_400) as i64;
    let secs = ts % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{} {:02}:{:02}", crate::lang::date(y, m as u32, d as u32), secs / 3600, secs % 3600 / 60)
}

/// Durée lisible : `850 µs`, `12,4 ms`, `1,32 s`.
pub fn fmt_duration(d: Duration) -> String {
    let us = d.as_micros();
    let s = if us < 1_000 {
        format!("{us} µs")
    } else if us < 1_000_000 {
        format!("{:.1} ms", us as f64 / 1e3)
    } else {
        format!("{:.2} s", us as f64 / 1e6)
    };
    crate::lang::decimal(s)
}

impl BenchReport {
    /// Texte du bouton « Copier le rapport ».
    pub fn to_text(&self) -> String {
        let mut out = tr!(
            "Benchmark Hublot {}\nDate : {} UTC\nMachine : {}\nScore global : {}\n\n",
            env!("CARGO_PKG_VERSION"),
            fmt_date(self.date),
            self.machine,
            self.total
        );
        let width = self.stages.iter().map(|s| crate::lang::tr(&s.label).chars().count()).max().unwrap_or(0);
        for s in &self.stages {
            let label = crate::lang::tr(&s.label);
            let pad = width - label.chars().count();
            out.push_str(&format!("{}{}  {:>10}  {:>6}\n", label, " ".repeat(pad), fmt_duration(s.elapsed), s.score));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_epreuve_est_expliquee() {
        assert!(STAGES.iter().all(|(name, _)| !explain(name).is_empty()));
        assert_ne!(verdict(1000), verdict(300));
    }

    const FAST: KdfParams = KdfParams { m_cost: 64, t_cost: 1, p_cost: 1 };
    const TINY: Sizes =
        Sizes { fuzzy_entries: 200, fuzzy_queries: 10, entries: 100, tree_reps: 2, secrets: 5, kdf: FAST, rdm_connections: 50 };

    #[test]
    fn score_is_reference_over_elapsed() {
        let ms = Duration::from_millis;
        assert_eq!(stage_score(ms(100), ms(100)), 1000);
        assert_eq!(stage_score(ms(100), ms(50)), 2000);
        assert_eq!(stage_score(ms(100), ms(200)), 500);
        assert_eq!(stage_score(ms(100), ms(300)), 333);
        // Jamais 0 ni division par zéro.
        assert_eq!(stage_score(ms(1), Duration::from_secs(100_000)), 1);
        assert!(stage_score(ms(1), Duration::ZERO) > 0);
    }

    #[test]
    fn geometric_mean_basics() {
        assert_eq!(geometric_mean(&[]), 0);
        assert_eq!(geometric_mean(&[1000]), 1000);
        assert_eq!(geometric_mean(&[1000, 1000, 1000]), 1000);
        assert_eq!(geometric_mean(&[500, 2000]), 1000);
        assert_eq!(geometric_mean(&[100, 1000, 10_000]), 1000);
        assert_eq!(geometric_mean(&[0, 100]), 10);
    }

    #[test]
    fn work_ratio_of_full_is_one() {
        for i in 0..STAGES.len() {
            assert!((Sizes::FULL.work_ratio(i) - 1.0).abs() < 1e-9);
        }
        assert!((Sizes::QUICK.work_ratio(0) - 0.025).abs() < 1e-9);
    }

    #[test]
    fn date_formatting() {
        assert_eq!(fmt_date(0), "01/01/1970 00:00");
        assert_eq!(fmt_date(951_782_400), "29/02/2000 00:00");
        assert_eq!(fmt_date(1_797_862_980), "21/12/2026 14:23");
    }

    #[test]
    fn duration_formatting() {
        assert_eq!(fmt_duration(Duration::from_micros(850)), "850 µs");
        assert_eq!(fmt_duration(Duration::from_micros(12_400)), "12,4 ms");
        assert_eq!(fmt_duration(Duration::from_millis(1_320)), "1,32 s");
    }

    #[test]
    fn report_text_lists_every_stage() {
        let report = BenchReport {
            stages: vec![
                Stage { name: "fuzzy".into(), label: "Recherche floue".into(), elapsed: Duration::from_millis(500), score: 2000 },
                Stage { name: "rdp".into(), label: "Fichiers".into(), elapsed: Duration::from_micros(900), score: 500 },
            ],
            total: 1000,
            date: 0,
            machine: "CPU fictif (4 cœurs logiques)".into(),
        };
        let t = report.to_text();
        assert!(t.contains("Date : 01/01/1970 00:00 UTC"), "{t}");
        assert!(t.contains("Machine : CPU fictif (4 cœurs logiques)"));
        assert!(t.contains("Score global : 1000"));
        assert!(t.contains("Recherche floue    500,0 ms    2000"), "{t}");
        assert!(t.contains("Fichiers             900 µs     500"), "{t}");
    }

    #[test]
    fn synthetic_data_is_deterministic_and_valid() {
        let a = entries(50);
        assert_eq!(a, entries(50));
        assert_eq!(queries(&a, 20), queries(&a, 20));
        assert!(a.iter().all(|e| !e.name.is_empty() && !e.host.is_empty() && e.folder.starts_with("Clients/")));
        let r = crate::import::parse_rdm_xml(&rdm_export(25)).unwrap();
        assert_eq!(r.items.len(), 25);
    }

    #[test]
    fn small_run_completes_all_six_stages() {
        let seen = std::sync::Mutex::new(Vec::new());
        let report = run_with(TINY, |i, label| seen.lock().unwrap().push((i, label.to_string())), &AtomicBool::new(false))
            .expect("pas d'annulation");
        assert_eq!(report.stages.len(), 6);
        assert_eq!(report.stages.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), STAGES.map(|s| s.0));
        assert!(report.stages.iter().all(|s| s.score >= 1));
        assert!(report.total >= 1);
        assert!(report.machine.contains("cœurs logiques"));
        assert_eq!(seen.into_inner().unwrap().iter().map(|(i, _)| *i).collect::<Vec<_>>(), [0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn cancel_stops_the_run() {
        let cancel = AtomicBool::new(true);
        let calls = std::sync::atomic::AtomicUsize::new(0);
        assert!(run_with(
            TINY,
            |_, _| {
                calls.fetch_add(1, Ordering::SeqCst);
            },
            &cancel
        )
        .is_none());
        assert_eq!(calls.load(Ordering::SeqCst), 0);

        // Annulation pendant la deuxième épreuve.
        let cancel = AtomicBool::new(false);
        let report = run_with(
            TINY,
            |i, _| {
                if i == 1 {
                    cancel.store(true, Ordering::SeqCst)
                }
            },
            &cancel,
        );
        assert!(report.is_none());
    }

    /// Recalibrage de [`REFERENCES`] :
    /// `cargo test --release -p hublot-core calibrate -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn calibrate() {
        let report = run(|_, label| eprintln!("… {label}"), &AtomicBool::new(false)).unwrap();
        let us: Vec<u128> = report.stages.iter().map(|s| s.elapsed.as_micros()).collect();
        println!("{}\nmicrosecondes : {us:?}", report.to_text());
    }

    #[test]
    fn report_survives_settings_roundtrip() {
        let report = run_with(TINY, |_, _| {}, &AtomicBool::new(false)).unwrap();
        let mut db = Database::default();
        db.settings.last_bench = Some(report);
        let back: Database = serde_json::from_str(&serde_json::to_string(&db).unwrap()).unwrap();
        assert_eq!(back.settings.last_bench, db.settings.last_bench);
        // Anciens fichiers sans benchmark.
        let old: Database = serde_json::from_str(r#"{"version":1,"settings":{"theme":"Dark"}}"#).unwrap();
        assert!(old.settings.last_bench.is_none());
    }
}
