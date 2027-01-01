use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::model::{Entry, EntryIcon, Protocol};

pub const DB_VERSION: u32 = crate::migrate::LATEST;

/// Apparence d'un dossier (icône et couleur), indexée par son chemin.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FolderMeta {
    #[serde(default)]
    pub icon: Option<EntryIcon>,
    #[serde(default)]
    pub color: Option<String>,
    /// Réglages repris par les fiches du dossier.
    #[serde(default)]
    pub defaults: crate::shared::FolderDefaults,
    /// Créé à la main : affiché même sans fiche.
    #[serde(default)]
    pub kept: bool,
    /// Place choisie à la main parmi ses voisins.
    #[serde(default)]
    pub position: Option<u32>,
    /// Page du client.
    #[serde(default)]
    pub client: crate::client::ClientInfo,
}

/// Normalise un chemin de dossier : `\` → `/`, segments vides et espaces
/// en bord retirés. `""` = racine.
pub fn normalize_folder(folder: &str) -> String {
    folder.replace('\\', "/").split('/').map(str::trim).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("/")
}

/// Écrit `tmp`, attend que le disque l'ait reçu, puis le renomme en `path` :
/// une coupure de courant laisse l'ancien fichier ou le nouveau, jamais un fichier vide.
pub fn write_durable(tmp: &Path, path: &Path, bytes: &[u8]) -> Result<()> {
    let mut f = fs::File::create(tmp).with_context(|| tr!("écriture de {}", tmp.display()))?;
    std::io::Write::write_all(&mut f, bytes)?;
    f.sync_all()?;
    drop(f);
    fs::rename(tmp, path).with_context(|| tr!("écriture de {}", path.display()))
}

pub(crate) fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Mode portable : les données vivent à côté de `hublot.exe`, pour que le
/// dossier puisse être copié tel quel (clé USB, autre poste).
pub fn portable_dir() -> Result<PathBuf> {
    let exe = std::env::current_exe().context(tr!("chemin de l'exécutable introuvable"))?;
    Ok(exe.parent().context(tr!("dossier de l'exécutable introuvable"))?.to_path_buf())
}

/// Thème de l'interface. Les valeurs ajoutées après `Dark` n'existent pas dans
/// les anciennes bases : celles-ci se relisent sans changement.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeChoice {
    /// Suit le thème clair/sombre de Windows.
    #[default]
    System,
    Light,
    Dark,
    /// Noir pur, pour les écrans OLED.
    Oled,
    Lagon,
    Corail,
    Algue,
    NuitPolaire,
    RetroAmbre,
    RetroVert,
    Contraste,
}

impl ThemeChoice {
    pub const ALL: [ThemeChoice; 11] = [
        ThemeChoice::System,
        ThemeChoice::Light,
        ThemeChoice::Dark,
        ThemeChoice::Oled,
        ThemeChoice::Lagon,
        ThemeChoice::Corail,
        ThemeChoice::Algue,
        ThemeChoice::NuitPolaire,
        ThemeChoice::RetroAmbre,
        ThemeChoice::RetroVert,
        ThemeChoice::Contraste,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ThemeChoice::System => tr!("Comme Windows"),
            ThemeChoice::Light => tr!("Clair"),
            ThemeChoice::Dark => tr!("Sombre"),
            ThemeChoice::Oled => "OLED",
            ThemeChoice::Lagon => tr!("Lagon"),
            ThemeChoice::Corail => tr!("Corail"),
            ThemeChoice::Algue => tr!("Algue"),
            ThemeChoice::NuitPolaire => tr!("Nuit polaire"),
            ThemeChoice::RetroAmbre => tr!("Rétro ambre"),
            ThemeChoice::RetroVert => tr!("Rétro vert"),
            ThemeChoice::Contraste => tr!("Contraste élevé"),
        }
    }

    /// Nom court, pour la ligne de commande (`--theme oled`).
    pub fn key(self) -> &'static str {
        match self {
            ThemeChoice::System => "system",
            ThemeChoice::Light => "light",
            ThemeChoice::Dark => "dark",
            ThemeChoice::Oled => "oled",
            ThemeChoice::Lagon => "lagon",
            ThemeChoice::Corail => "corail",
            ThemeChoice::Algue => "algue",
            ThemeChoice::NuitPolaire => "nuit-polaire",
            ThemeChoice::RetroAmbre => "retro-ambre",
            ThemeChoice::RetroVert => "retro-vert",
            ThemeChoice::Contraste => "contraste",
        }
    }

    pub fn from_key(key: &str) -> Option<ThemeChoice> {
        ThemeChoice::ALL.into_iter().find(|t| t.key() == key)
    }
}

/// Multi-ping enregistré, à relancer quand on veut.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PingTemplate {
    pub name: String,
    /// Un hôte par ligne.
    pub hosts: String,
    pub interval_s: u32,
    pub timeout_ms: u32,
}

/// Scan réseau enregistré, à relancer quand on veut.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanTemplate {
    pub name: String,
    /// Une plage par ligne.
    pub ranges: String,
    pub ports: String,
    pub timeout_ms: u32,
}

/// Optimisations choisies dans Réglages › Performances ; tout est coupé au départ.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PerfSettings {
    pub high_priority: bool,
    pub no_throttle: bool,
    pub fast_gpu: bool,
    pub no_animations: bool,
    pub slow_monitor: bool,
}

/// Délai par défaut avant que le coffre se referme.
pub const VAULT_LOCK_MINUTES: u32 = 180;

/// Agrandissements possibles de l'interface, en pour cent, et tailles du texte des terminaux, en points.
pub const TEXT_SCALE: std::ops::RangeInclusive<u16> = 80..=150;
pub const TERMINAL_SIZE: std::ops::RangeInclusive<u16> = 9..=24;

/// Réglages globaux de l'application.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Ouvre SSH / PowerShell dans Windows Terminal si disponible.
    pub use_windows_terminal: bool,
    pub theme: ThemeChoice,
    /// Dernier thème clair et dernier thème sombre utilisés, repris par le bouton clair / sombre.
    pub light_theme: ThemeChoice,
    pub dark_theme: ThemeChoice,
    /// Dernier résultat du benchmark (Réglages › Performances).
    pub last_bench: Option<crate::bench::BenchReport>,
    /// Terminal utilisé pour ouvrir SSH en externe.
    pub ssh_terminal: SshTerminal,
    /// Commande externe par protocole (VNC, Web, PowerShell), avec `{host}`,
    /// `{port}` et `{user}`. Vide = comportement intégré à Hublot.
    pub command_templates: BTreeMap<Protocol, String>,
    /// Destinations des sauvegardes planifiées.
    pub backups: Vec<crate::backup::Destination>,
    /// Chemin de la CLI Bitwarden (`bw.exe`) ; vide = cherchée dans le PATH.
    pub bitwarden_exe: String,
    /// Verrouillage automatique de Bitwarden après N minutes sans usage (0 = jamais).
    pub bitwarden_lock_minutes: u32,
    /// Empêche la mise en veille du PC tant que Hublot est ouvert.
    #[serde(default)]
    pub keep_awake: bool,
    pub ping_templates: Vec<PingTemplate>,
    pub scan_templates: Vec<ScanTemplate>,
    pub perf: PerfSettings,
    /// Commandes proposées dans les terminaux SSH.
    pub ssh_commands: Vec<SavedCommand>,
    /// Ferme l'onglet d'une session que l'utilisateur a lui-même terminée.
    pub close_on_disconnect: bool,
    /// Verrouillage du coffre après N minutes sans activité ; 0 : jamais, il est demandé au lancement.
    pub vault_lock_minutes: u32,
    /// Le délai vient de passer de 15 à 180 minutes : à dire une fois.
    pub vault_delay_notice: bool,
    /// Verrouille le coffre quand la session Windows est verrouillée.
    pub lock_with_windows: bool,
    /// Niveau de dossier d'un client dans le tableau de bord : 1 ou 2 ; 0 : deviné.
    pub client_level: u8,
    /// Présentation de la colonne de gauche.
    #[serde(deserialize_with = "sidebar_or_default")]
    pub sidebar: SidebarStyle,
    /// Demande avant de fermer l'onglet d'une session connectée.
    pub confirm_close: bool,
    /// Chemin d'`openvpn-gui.exe` ; vide = trouvé dans Windows.
    pub openvpn_gui: String,
    /// Dernier essai de restauration réussi (secondes Unix).
    pub restore_tested: Option<u64>,
    /// Profils de carte réseau créés par l'utilisateur.
    pub net_profiles: Vec<crate::netprofile::NetProfile>,
    /// Réglages d'une carte avant le dernier profil appliqué (identifiant de la carte → réglages).
    pub net_previous: BTreeMap<String, crate::netprofile::NetConfig>,
    /// Fiches importées de RDM dont le mot de passe n'est pas encore récupéré.
    pub rdm_pending: Vec<Uuid>,
    /// Sessions de la dernière fois, au démarrage.
    pub reopen_sessions: Reopen,
    /// Version de Hublot qui a déjà proposé de supprimer les anciennes copies du carnet.
    pub copies_asked: String,
    /// Agrandissement de l'interface, en pour cent.
    pub text_scale: u16,
    /// Taille du texte des terminaux, en points.
    pub terminal_size: u16,
    /// Le multi-ping prévient quand un hôte tombe ou revient.
    pub ping_alerts: bool,
    /// Lit les performances d'un serveur quand sa fiche est affichée.
    pub server_vitals: bool,
}

/// Que faire au démarrage des sessions ouvertes la dernière fois.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reopen {
    #[default]
    Ask,
    Always,
    Never,
}

impl Reopen {
    pub const ALL: [Reopen; 3] = [Reopen::Ask, Reopen::Always, Reopen::Never];

    pub fn label(self) -> &'static str {
        match self {
            Reopen::Ask => tr!("Demander"),
            Reopen::Always => tr!("Toujours"),
            Reopen::Never => tr!("Jamais"),
        }
    }
}

/// Présentation de la colonne de gauche.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SidebarStyle {
    #[default]
    Classique,
    Compact,
    Confort,
}

impl SidebarStyle {
    pub const ALL: [SidebarStyle; 3] = [SidebarStyle::Classique, SidebarStyle::Compact, SidebarStyle::Confort];

    pub fn label(self) -> &'static str {
        match self {
            SidebarStyle::Classique => tr!("Classique"),
            SidebarStyle::Compact => tr!("Compact"),
            SidebarStyle::Confort => tr!("Confort"),
        }
    }

    /// Nom court, pour la ligne de commande (`--sidebar compact`).
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| crate::lang::with(crate::lang::Lang::Fr, || s.label()).eq_ignore_ascii_case(key))
    }
}

/// Une présentation inconnue ne doit pas rendre le carnet illisible.
fn sidebar_or_default<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<SidebarStyle, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value(v).unwrap_or_default())
}

/// Terminal de l'ouverture SSH externe.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SshTerminal {
    #[default]
    WindowsTerminal,
    /// `ssh.exe` dans une console classique.
    Console,
}

impl SshTerminal {
    pub const ALL: [SshTerminal; 2] = [SshTerminal::WindowsTerminal, SshTerminal::Console];

    pub fn label(self) -> &'static str {
        match self {
            SshTerminal::WindowsTerminal => "Windows Terminal",
            SshTerminal::Console => "ssh.exe (console)",
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            use_windows_terminal: true,
            theme: ThemeChoice::System,
            light_theme: ThemeChoice::Light,
            dark_theme: ThemeChoice::Dark,
            last_bench: None,
            ssh_terminal: SshTerminal::default(),
            command_templates: BTreeMap::new(),
            backups: Vec::new(),
            bitwarden_exe: String::new(),
            bitwarden_lock_minutes: 15,
            keep_awake: false,
            ping_templates: Vec::new(),
            scan_templates: Vec::new(),
            perf: PerfSettings::default(),
            ssh_commands: Vec::new(),
            close_on_disconnect: true,
            vault_lock_minutes: VAULT_LOCK_MINUTES,
            vault_delay_notice: false,
            lock_with_windows: true,
            client_level: 0,
            sidebar: SidebarStyle::default(),
            confirm_close: true,
            openvpn_gui: String::new(),
            restore_tested: None,
            net_profiles: Vec::new(),
            net_previous: BTreeMap::new(),
            rdm_pending: Vec::new(),
            reopen_sessions: Reopen::default(),
            copies_asked: String::new(),
            text_scale: 100,
            terminal_size: 13,
            ping_alerts: true,
            server_vitals: true,
        }
    }
}

/// Connexions ouvertes ensemble, rangées dans un dossier de l'arbre.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchGroup {
    pub id: Uuid,
    pub name: String,
    #[serde(default)]
    pub folder: String,
    /// Fiches, dans l'ordre d'ouverture.
    #[serde(default)]
    pub entries: Vec<Uuid>,
    /// Place choisie à la main dans son dossier.
    #[serde(default)]
    pub position: Option<u32>,
}

/// Base de connexions, sérialisée en JSON. Les mots de passe n'y sont jamais
/// écrits : ils vivent dans le Gestionnaire d'identification Windows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Database {
    pub version: u32,
    #[serde(default)]
    pub entries: Vec<Entry>,
    #[serde(default)]
    pub settings: Settings,
    /// Icône et couleur des dossiers (chemin normalisé → apparence).
    #[serde(default)]
    pub folders: BTreeMap<String, FolderMeta>,
    /// Groupes de lancement.
    #[serde(default)]
    pub groups: Vec<LaunchGroup>,
    /// Comptes partagés entre plusieurs fiches.
    #[serde(default)]
    pub credentials: Vec<crate::shared::Credential>,
}

/// Commande envoyée dans un terminal SSH en un clic.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SavedCommand {
    pub name: String,
    pub command: String,
}

impl SavedCommand {
    /// Ce que le terminal reçoit : une touche Entrée après chaque ligne.
    pub fn keys(&self) -> Vec<u8> {
        self.command.trim_end().lines().flat_map(|l| [l.trim_end(), "\r"]).collect::<String>().into_bytes()
    }
}

impl Default for Database {
    fn default() -> Self {
        Self {
            version: DB_VERSION,
            entries: Vec::new(),
            settings: Settings::default(),
            folders: BTreeMap::new(),
            groups: Vec::new(),
            credentials: Vec::new(),
        }
    }
}

impl Database {
    /// `data.json` à côté de `hublot.exe`.
    pub fn default_path() -> Result<PathBuf> {
        Ok(portable_dir()?.join("data.json"))
    }

    /// Charge la base ; un fichier absent donne une base vide.
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = crate::sealed::decode(path, fs::read(path).with_context(|| tr!("lecture de {}", path.display()))?)?;
        let mut value: serde_json::Value = serde_json::from_slice(&raw).with_context(|| tr!("JSON invalide dans {}", path.display()))?;
        let migrated = crate::migrate::upgrade(path, &mut value)?;
        let db: Database = serde_json::from_value(value).with_context(|| tr!("JSON invalide dans {}", path.display()))?;
        if migrated {
            db.save(path)?;
        }
        Ok(db)
    }

    /// Écrit via un fichier temporaire pour ne jamais laisser une base tronquée.
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let bytes = crate::sealed::encode(path, serde_json::to_string_pretty(self)?.as_bytes())?;
        write_durable(&path.with_extension("json.tmp"), path, &bytes)
    }

    pub fn get(&self, id: Uuid) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// Ajoute ou remplace l'entrée portant le même identifiant.
    pub fn upsert(&mut self, entry: Entry) {
        match self.entries.iter_mut().find(|e| e.id == entry.id) {
            Some(slot) => *slot = entry,
            None => self.entries.push(entry),
        }
    }

    pub fn remove(&mut self, id: Uuid) -> Option<Entry> {
        let pos = self.entries.iter().position(|e| e.id == id)?;
        self.groups.iter_mut().for_each(|g| g.entries.retain(|e| *e != id));
        Some(self.entries.remove(pos))
    }

    pub fn group(&self, id: Uuid) -> Option<&LaunchGroup> {
        self.groups.iter().find(|g| g.id == id)
    }

    /// Ajoute ou remplace le groupe portant le même identifiant.
    pub fn upsert_group(&mut self, group: LaunchGroup) {
        match self.groups.iter_mut().find(|g| g.id == group.id) {
            Some(slot) => *slot = group,
            None => self.groups.push(group),
        }
    }

    pub fn remove_group(&mut self, id: Uuid) -> Option<LaunchGroup> {
        let pos = self.groups.iter().position(|g| g.id == id)?;
        Some(self.groups.remove(pos))
    }

    /// Tous les dossiers utilisés, triés.
    pub fn folders(&self) -> BTreeSet<String> {
        self.entries.iter().map(|e| e.folder.clone()).collect()
    }

    /// Les `n` entrées ouvertes le plus récemment, la plus récente d'abord.
    pub fn recent(&self, n: usize) -> Vec<&Entry> {
        let mut v: Vec<&Entry> = self.entries.iter().filter(|e| e.last_used.is_some()).collect();
        v.sort_by_key(|e| std::cmp::Reverse(e.last_used));
        v.truncate(n);
        v
    }

    /// Marque l'entrée comme ouverte maintenant.
    pub fn touch(&mut self, id: Uuid) {
        if let Some(e) = self.get_mut(id) {
            e.last_used = Some(now_secs());
        }
    }

    pub fn get_mut(&mut self, id: Uuid) -> Option<&mut Entry> {
        self.entries.iter_mut().find(|e| e.id == id)
    }

    /// Déplace l'entrée dans `folder` (normalisé) ; `false` si l'id est inconnu.
    pub fn move_to_folder(&mut self, id: Uuid, folder: &str) -> bool {
        match self.get_mut(id) {
            Some(e) => {
                e.folder = normalize_folder(folder);
                true
            }
            None => false,
        }
    }

    /// Renomme l'entrée ; `false` si le nom est vide ou l'id inconnu.
    pub fn rename(&mut self, id: Uuid, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() {
            return false;
        }
        match self.get_mut(id) {
            Some(e) => {
                e.name = name.to_string();
                true
            }
            None => false,
        }
    }

    /// Renomme un dossier et ses sous-dossiers ; renvoie le nombre de fiches et de groupes déplacés.
    pub fn rename_folder(&mut self, from: &str, to: &str) -> usize {
        let from = normalize_folder(from);
        let to = normalize_folder(to);
        if from.is_empty() {
            return 0;
        }
        let prefix = format!("{from}/");
        let mut n = 0;
        for folder in self.entries.iter_mut().map(|e| &mut e.folder).chain(self.groups.iter_mut().map(|g| &mut g.folder)) {
            let rest = if *folder == from {
                ""
            } else if let Some(rest) = folder.strip_prefix(&prefix) {
                rest
            } else {
                continue;
            };
            *folder = normalize_folder(&format!("{to}/{rest}"));
            n += 1;
        }
        // L'apparence des dossiers suit le renommage (sous-dossiers compris).
        let moved: Vec<String> = self.folders.keys().filter(|k| **k == from || k.starts_with(&prefix)).cloned().collect();
        for k in moved {
            if let Some(meta) = self.folders.remove(&k) {
                let rest = k.strip_prefix(&from).unwrap_or("");
                self.folders.insert(normalize_folder(&format!("{to}{rest}")), meta);
            }
        }
        n
    }

    /// Apparence d'un dossier (défaut si aucune).
    pub fn folder_meta(&self, folder: &str) -> FolderMeta {
        self.folders.get(&normalize_folder(folder)).cloned().unwrap_or_default()
    }

    /// Enregistre l'apparence d'un dossier ; une apparence vide est retirée.
    pub fn set_folder_meta(&mut self, folder: &str, meta: FolderMeta) {
        let key = normalize_folder(folder);
        if key.is_empty() {
            return;
        }
        if meta == FolderMeta::default() {
            self.folders.remove(&key);
        } else {
            self.folders.insert(key, meta);
        }
    }

    /// Crée un dossier vide ; `false` si le nom est vide ou déjà pris.
    pub fn create_folder(&mut self, folder: &str) -> bool {
        let key = normalize_folder(folder);
        if key.is_empty() || self.folder_tree().iter().any(|f| f.to_lowercase() == key.to_lowercase()) {
            return false;
        }
        self.folders.entry(key).or_default().kept = true;
        true
    }

    /// Aucune fiche ni aucun groupe dans le dossier et ses sous-dossiers.
    pub fn folder_is_empty(&self, folder: &str) -> bool {
        let inside = |f: &str| f == folder || f.strip_prefix(folder).is_some_and(|r| r.starts_with('/'));
        !self.entries.iter().any(|e| inside(&e.folder)) && !self.groups.iter().any(|g| inside(&g.folder))
    }

    /// Supprime un dossier vide et ses sous-dossiers ; `false` s'il contient quelque chose.
    pub fn remove_empty_folder(&mut self, folder: &str) -> bool {
        let key = normalize_folder(folder);
        if key.is_empty() || !self.folder_is_empty(&key) {
            return false;
        }
        self.folders.retain(|k, _| *k != key && !k.strip_prefix(&key).is_some_and(|r| r.starts_with('/')));
        true
    }

    /// Tous les chemins de dossiers, parents intermédiaires compris, triés sans casse.
    pub fn folder_tree(&self) -> Vec<String> {
        let mut set = BTreeSet::new();
        let kept = self.folders.iter().filter(|(_, m)| m.kept).map(|(k, _)| k);
        for folder in self.entries.iter().map(|e| &e.folder).chain(self.groups.iter().map(|g| &g.folder)).chain(kept) {
            let mut path = String::new();
            for seg in folder.split('/').filter(|s| !s.is_empty()) {
                if !path.is_empty() {
                    path.push('/');
                }
                path.push_str(seg);
                set.insert(path.clone());
            }
        }
        let mut v: Vec<String> = set.into_iter().collect();
        // Tri segment par segment : un enfant suit toujours son parent
        // (« Clients/Acme » avant « Clients 2024 »).
        v.sort_by_cached_key(|s| s.split('/').map(str::to_lowercase).collect::<Vec<_>>());
        v
    }

    /// Exporte les entrées (sans mots de passe) dans un fichier JSON.
    pub fn export(&self, path: &Path) -> Result<()> {
        fs::write(path, serde_json::to_string_pretty(&self.entries)?)?;
        Ok(())
    }

    /// Importe des entrées depuis un export Hublot ou Relais ; renvoie le nombre ajouté.
    /// Les identifiants sont régénérés pour éviter toute collision.
    pub fn import(&mut self, path: &Path) -> Result<usize> {
        let raw = fs::read_to_string(path)?;
        let entries: Vec<Entry> = serde_json::from_str(&raw)?;
        let n = entries.len();
        for mut e in entries {
            e.id = Uuid::new_v4();
            self.entries.push(e);
        }
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Protocol;

    #[test]
    fn saved_command_presses_enter_after_each_line() {
        let keys = |c: &str| String::from_utf8(SavedCommand { name: String::new(), command: c.into() }.keys()).unwrap();
        assert_eq!(keys("df -h"), "df -h\r");
        assert_eq!(keys("cd /var\r\nls\n\n"), "cd /var\rls\r");
        assert_eq!(keys("  "), "");
    }

    #[test]
    fn dossier_vide_cree_renomme_puis_supprime() {
        let mut db = Database::default();
        assert!(!db.create_folder("  ") && db.create_folder("Clients / Port\\"));
        assert!(!db.create_folder("clients/port"), "même nom, autre casse");
        assert_eq!(db.folder_tree(), ["Clients", "Clients/Port"]);
        db.rename_folder("Clients", "Sites");
        assert_eq!(db.folder_tree(), ["Sites", "Sites/Port"]);
        // Changer sa couleur ou ses réglages ne le fait pas disparaître.
        let mut meta = db.folder_meta("Sites/Port");
        meta.color = None;
        db.set_folder_meta("Sites/Port", meta);
        assert_eq!(db.folder_tree().len(), 2);
        let mut e = Entry::new("srv", Protocol::Rdp);
        e.folder = "Sites/Port".into();
        let id = e.id;
        db.upsert(e);
        assert!(!db.remove_empty_folder("Sites"), "il contient une fiche");
        db.remove(id);
        assert!(db.remove_empty_folder("Sites") && db.folder_tree().is_empty());
    }

    #[test]
    fn save_and_load_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join("data.json");
        let mut db = Database::default();
        let mut e = Entry::new("srv", Protocol::Rdp);
        e.folder = "Clients/Acme".into();
        db.upsert(e);
        db.save(&path).unwrap();
        assert_eq!(Database::load(&path).unwrap(), db);
    }

    #[test]
    fn settings_theme_defaults_to_system() {
        let db: Database = serde_json::from_str(r#"{"version":1,"settings":{"use_windows_terminal":true}}"#).unwrap();
        assert_eq!(db.settings.theme, ThemeChoice::System);
    }

    #[test]
    fn themes_noms_et_relecture() {
        for t in ThemeChoice::ALL {
            assert_eq!(ThemeChoice::from_key(t.key()), Some(t));
            let json = serde_json::to_string(&t).unwrap();
            assert_eq!(serde_json::from_str::<ThemeChoice>(&json).unwrap(), t);
        }
        // Les valeurs des anciennes bases se relisent telles quelles.
        assert_eq!(serde_json::from_str::<ThemeChoice>("\"Dark\"").unwrap(), ThemeChoice::Dark);
        assert_eq!(ThemeChoice::from_key("inconnu"), None);
    }

    #[test]
    fn missing_file_gives_empty_db() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::load(&dir.path().join("nope.json")).unwrap();
        assert!(db.entries.is_empty());
    }

    #[test]
    fn upsert_replaces_and_remove_deletes() {
        let mut db = Database::default();
        let mut e = Entry::new("a", Protocol::Ssh);
        db.upsert(e.clone());
        e.name = "b".into();
        db.upsert(e.clone());
        assert_eq!(db.entries.len(), 1);
        assert_eq!(db.get(e.id).unwrap().name, "b");
        assert!(db.remove(e.id).is_some());
        assert!(db.entries.is_empty());
    }

    #[test]
    fn export_then_import_regenerates_ids() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("export.json");
        let mut db = Database::default();
        db.upsert(Entry::new("a", Protocol::Ssh));
        db.export(&path).unwrap();
        let original = db.entries[0].id;
        assert_eq!(db.import(&path).unwrap(), 1);
        assert_eq!(db.entries.len(), 2);
        assert_ne!(db.entries[1].id, original);
    }

    fn db_with(names: &[&str]) -> Database {
        let mut db = Database::default();
        for n in names {
            db.upsert(Entry::new(*n, Protocol::Ssh));
        }
        db
    }

    #[test]
    fn recent_orders_by_last_used() {
        let mut db = db_with(&["a", "b", "c", "d"]);
        db.entries[0].last_used = Some(100);
        db.entries[1].last_used = Some(300);
        db.entries[3].last_used = Some(200);
        let names: Vec<_> = db.recent(10).iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["b", "d", "a"]);
        assert_eq!(db.recent(1)[0].name, "b");
        assert!(db.recent(0).is_empty());
        let c = db.entries[2].id;
        db.touch(c);
        assert_eq!(db.recent(1)[0].name, "c");
        assert!(db.entries[2].last_used.unwrap() > 1_700_000_000);
    }

    #[test]
    fn move_to_folder_roundtrip() {
        let mut db = db_with(&["a", "b"]);
        let id = db.entries[0].id;
        assert!(db.move_to_folder(id, "  Clients\\École\\ "));
        assert_eq!(db.get(id).unwrap().folder, "Clients/École");
        assert!(db.move_to_folder(id, "/A//B/"));
        assert_eq!(db.get(id).unwrap().folder, "A/B");
        assert!(db.move_to_folder(id, "A/B"));
        assert_eq!(db.get(id).unwrap().folder, "A/B");
        assert!(db.move_to_folder(id, ""));
        assert_eq!(db.get(id).unwrap().folder, "");
        assert_eq!(db.entries.len(), 2);
        assert_eq!(db.get(id).unwrap().name, "a");
        assert!(!db.move_to_folder(Uuid::new_v4(), "X"));
        assert_eq!(db.entries.len(), 2);
    }

    #[test]
    fn rename_trims_and_rejects_empty() {
        let mut db = db_with(&["a"]);
        let id = db.entries[0].id;
        assert!(db.rename(id, "  srv-01  "));
        assert_eq!(db.get(id).unwrap().name, "srv-01");
        assert!(!db.rename(id, "   "));
        assert_eq!(db.get(id).unwrap().name, "srv-01");
        assert!(!db.rename(Uuid::new_v4(), "x"));
    }

    #[test]
    fn rename_folder_moves_subfolders() {
        let mut db = db_with(&["a", "b", "c", "d"]);
        db.entries[0].folder = "Clients".into();
        db.entries[1].folder = "Clients/Acme".into();
        db.entries[2].folder = "ClientsOld".into();
        db.entries[3].folder = "Autres".into();
        assert_eq!(db.rename_folder("Clients", "Partenaires\\"), 2);
        let f: Vec<_> = db.entries.iter().map(|e| e.folder.as_str()).collect();
        assert_eq!(f, ["Partenaires", "Partenaires/Acme", "ClientsOld", "Autres"]);
        assert_eq!(db.rename_folder("Nope", "X"), 0);
        assert_eq!(db.rename_folder("", "X"), 0);
    }

    #[test]
    fn folder_tree_includes_parents() {
        let mut db = db_with(&["a", "b", "c"]);
        db.entries[0].folder = "b/C/d".into();
        db.entries[1].folder = "A".into();
        let tree = db.folder_tree();
        assert_eq!(tree, ["A", "b", "b/C", "b/C/d"]);
        assert!(Database::default().folder_tree().is_empty());
    }

    #[test]
    fn folder_tree_keeps_children_under_their_parent() {
        let mut db = db_with(&["a", "b", "c"]);
        db.entries[0].folder = "Clients/Acme".into();
        db.entries[1].folder = "Clients 2024".into();
        db.entries[2].folder = "Clients-old".into();
        assert_eq!(db.folder_tree(), ["Clients", "Clients/Acme", "Clients 2024", "Clients-old"]);
    }

    #[test]
    fn old_json_without_last_used_loads() {
        let raw = r#"{"version":1,"entries":[{"id":"6f9619ff-8b86-4d01-b42d-00cf4fc964ff","name":"srv","protocol":"Rdp","host":"h","port":3389}]}"#;
        let db: Database = serde_json::from_str(raw).unwrap();
        assert_eq!(db.entries[0].last_used, None);
        assert!(db.settings.command_templates.is_empty());
    }

    #[test]
    fn folder_appearance_follows_rename() {
        let mut db = Database::default();
        let mut e = Entry::new("srv", crate::model::Protocol::Rdp);
        e.folder = "Clients/Acme/Prod".into();
        db.upsert(e);
        let meta = FolderMeta { icon: Some(EntryIcon::Builtin("server".into())), color: Some("#2E8B78".into()), ..Default::default() };
        db.set_folder_meta("Clients/Acme", meta.clone());
        db.set_folder_meta("Clients/Acme/Prod", FolderMeta { color: Some("#B9472A".into()), ..Default::default() });
        db.set_folder_meta("Clients/Acmeville", meta.clone());
        db.rename_folder("Clients/Acme", "Partenaires/Acme");
        assert_eq!(db.folder_meta("Partenaires/Acme"), meta);
        assert_eq!(db.folder_meta("Partenaires/Acme/Prod").color.as_deref(), Some("#B9472A"));
        assert_eq!(db.folder_meta("Clients/Acme"), FolderMeta::default());
        // Un dossier au nom voisin n'est pas emporté.
        assert_eq!(db.folder_meta("Clients/Acmeville"), meta);
        db.set_folder_meta("Partenaires/Acme", FolderMeta::default());
        assert!(!db.folders.contains_key("Partenaires/Acme"));
    }

    #[test]
    fn entry_without_icon_field_loads() {
        let raw = r#"{"id":"6f9619ff-8b86-4d01-b42d-00cf4fc964ff","name":"srv","protocol":"Rdp","host":"h","port":3389}"#;
        let e: Entry = serde_json::from_str(raw).unwrap();
        assert_eq!(e.icon, None);
    }

    #[test]
    fn groupes_suivent_dossiers_et_suppressions() {
        let mut db = Database::default();
        let (a, b) = (Entry::new("A", crate::Protocol::Rdp), Entry::new("B", crate::Protocol::Ssh));
        let (ia, ib) = (a.id, b.id);
        db.entries.extend([a, b]);
        let g =
            LaunchGroup { id: Uuid::new_v4(), name: "Régie".into(), folder: "Clients/Acme".into(), position: None, entries: vec![ia, ib] };
        let id = g.id;
        db.upsert_group(g);
        assert_eq!(db.folder_tree(), ["Clients", "Clients/Acme"], "un dossier sans fiche mais avec un groupe existe");
        assert_eq!(db.rename_folder("Clients/Acme", "Clients/Beta"), 1);
        assert_eq!(db.group(id).unwrap().folder, "Clients/Beta");
        db.remove(ia);
        assert_eq!(db.group(id).unwrap().entries, [ib]);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data.json");
        db.save(&path).unwrap();
        assert_eq!(Database::load(&path).unwrap(), db);
    }

    /// Enregistrement et relecture du carnet. À lancer en version optimisée :
    /// `cargo test --release -p hublot-core mesure_carnet -- --ignored --nocapture`.
    #[test]
    #[ignore = "mesure, sans critère de réussite"]
    fn mesure_carnet() {
        for n in [100, 1000, 5000, 20_000] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("data.json");
            let mut db = Database::default();
            for i in 0..n {
                let mut e = Entry::new(format!("SRV-{i:05}"), crate::model::Protocol::ALL[i % 5]);
                e.folder = format!("Clients/Client {:03}/Site {}", i / 40, i % 3);
                e.host = format!("srv-{i:05}.exemple.lan");
                db.entries.push(e);
            }
            let median = |f: &mut dyn FnMut()| {
                let mut v: Vec<f64> = (0..15)
                    .map(|_| {
                        let t = std::time::Instant::now();
                        f();
                        t.elapsed().as_secs_f64() * 1000.0
                    })
                    .collect();
                v.sort_by(f64::total_cmp);
                v[7]
            };
            let save = median(&mut || db.save(&path).unwrap());
            let load = median(&mut || drop(Database::load(&path).unwrap()));
            let kb = std::fs::metadata(&path).unwrap().len() / 1024;
            println!("{n:>6} fiches, {kb:>6} Ko : enregistrer {save:>7.2} ms, relire {load:>7.2} ms");
        }
    }
}
