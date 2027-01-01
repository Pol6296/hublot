//! Migrations versionnées de `data.json`.
//!
//! Chaque palier transforme le JSON brut de la version N à N+1. Avant toute
//! migration, le fichier d'origine est copié en `data.json.v<N>.bak`. Une base
//! plus récente que ce programme est refusée (l'app passe en lecture seule).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};

/// Version de schéma produite par ce programme.
pub const LATEST: u32 = 20;

/// Version d'un JSON brut (`1` si absente).
pub fn version_of(v: &Value) -> u32 {
    v.get("version").and_then(Value::as_u64).map_or(1, |n| n as u32)
}

/// Chemin de la copie faite avant de migrer depuis `version`.
pub fn backup_path(path: &Path, version: u32) -> PathBuf {
    let mut name = path.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(format!(".v{version}.bak"));
    path.with_file_name(name)
}

/// Met `value` à jour vers [`LATEST`]. Sauvegarde d'abord le fichier `path`.
/// Renvoie `true` si une migration a eu lieu (le fichier doit être réécrit).
pub fn upgrade(path: &Path, value: &mut Value) -> Result<bool> {
    let from = version_of(value);
    if from > LATEST {
        bail!(tr!(
            "{} vient d'une version plus récente de Hublot (schéma {from}, ce programme gère {LATEST})",
            path.display(),
            from = from,
            LATEST = LATEST
        ));
    }
    if from == LATEST {
        return Ok(false);
    }
    let bak = backup_path(path, from);
    if !bak.exists() {
        fs::copy(path, &bak).with_context(|| tr!("copie de sauvegarde {}", bak.display()))?;
    }
    migrate_value(value)?;
    Ok(true)
}

/// Applique les paliers sur le JSON brut, sans toucher au disque.
pub fn migrate_value(value: &mut Value) -> Result<()> {
    let mut v = version_of(value);
    while v < LATEST {
        match v {
            1 => migrate_1_to_2(value),
            2 => migrate_2_to_3(value),
            3 => migrate_3_to_4(value),
            4 => migrate_4_to_5(value),
            5 => migrate_5_to_6(value),
            6 => migrate_6_to_7(value),
            7 => migrate_7_to_8(value),
            8 => migrate_8_to_9(value),
            9 => migrate_9_to_10(value),
            10 => migrate_10_to_11(value),
            11 => migrate_11_to_12(value),
            12 => migrate_12_to_13(value),
            13 => migrate_13_to_14(value),
            14 => migrate_14_to_15(value),
            15 => migrate_15_to_16(value),
            16 => migrate_16_to_17(value),
            17 => migrate_17_to_18(value),
            18 => migrate_18_to_19(value),
            19 => migrate_19_to_20(value),
            _ => bail!(tr!("aucune migration depuis le schéma {v}", v = v)),
        }
        v += 1;
        value["version"] = json!(v);
    }
    Ok(())
}

/// v20 : page d'un client, performances des serveurs, anciens mots de passe dans le coffre.
fn migrate_19_to_20(value: &mut Value) {
    if let Some(s) = value.as_object_mut().and_then(|o| o.entry("settings").or_insert_with(|| json!({})).as_object_mut()) {
        s.entry("server_vitals").or_insert(json!(true));
    }
}

/// v19 : Telnet, port série, reprise des sessions, ménage des anciennes copies.
fn migrate_18_to_19(value: &mut Value) {
    if let Some(s) = value.as_object_mut().and_then(|o| o.entry("settings").or_insert_with(|| json!({})).as_object_mut()) {
        for (k, v) in [("reopen_sessions", json!("Ask")), ("copies_asked", json!(""))] {
            s.entry(k).or_insert(v);
        }
    }
}

/// v18 : profils de carte réseau, mots de passe RDM en attente, coffre fermé après 180 minutes par défaut.
fn migrate_17_to_18(value: &mut Value) {
    if let Some(s) = value.as_object_mut().and_then(|o| o.entry("settings").or_insert_with(|| json!({})).as_object_mut()) {
        // 15 minutes était l'ancien défaut ; tout autre délai a été choisi.
        let old_default = s.get("vault_lock_minutes").is_none_or(|m| *m == json!(15));
        if old_default {
            s.insert("vault_lock_minutes".into(), json!(180));
        }
        s.entry("vault_delay_notice").or_insert(json!(old_default));
        for (k, v) in [("net_profiles", json!([])), ("net_previous", json!({})), ("rdm_pending", json!([]))] {
            s.entry(k).or_insert(v);
        }
    }
}

/// v17 : fiches OpenVPN, présentation de la colonne, historique des sauvegardes.
fn migrate_16_to_17(value: &mut Value) {
    if let Some(s) = value.as_object_mut().and_then(|o| o.entry("settings").or_insert_with(|| json!({})).as_object_mut()) {
        for (k, v) in
            [("sidebar", json!("Classique")), ("confirm_close", json!(true)), ("openvpn_gui", json!("")), ("restore_tested", Value::Null)]
        {
            s.entry(k).or_insert(v);
        }
        for d in s.get_mut("backups").and_then(Value::as_array_mut).into_iter().flatten().filter_map(Value::as_object_mut) {
            // La dernière tentative connue ouvre l'historique.
            let known = d.get("last").filter(|l| l.is_object()).map_or(json!([]), |l| json!([l]));
            d.entry("history").or_insert(known);
        }
    }
}

/// v16 : place choisie à la main dans l'arbre.
fn migrate_15_to_16(value: &mut Value) {
    for k in ["entries", "groups"] {
        for x in value.get_mut(k).and_then(Value::as_array_mut).into_iter().flatten().filter_map(Value::as_object_mut) {
            x.entry("position").or_insert(Value::Null);
        }
    }
    for m in value.get_mut("folders").and_then(Value::as_object_mut).into_iter().flat_map(|f| f.values_mut()) {
        if let Some(m) = m.as_object_mut() {
            m.entry("position").or_insert(Value::Null);
        }
    }
}

/// v15 : dernière sauvegarde réussie de chaque destination, regroupement du tableau de bord.
fn migrate_14_to_15(value: &mut Value) {
    if let Some(s) = value.as_object_mut().and_then(|o| o.entry("settings").or_insert_with(|| json!({})).as_object_mut()) {
        s.entry("client_level").or_insert(json!(0));
        for d in s.get_mut("backups").and_then(Value::as_array_mut).into_iter().flatten().filter_map(Value::as_object_mut) {
            // Seule la dernière tentative était notée : elle ne compte que si elle a réussi.
            let ok = d.get("last").filter(|l| l["ok"] == json!(true)).map_or(Value::Null, |l| l["at"].clone());
            d.entry("last_ok").or_insert(ok);
        }
    }
}

/// v14 : thème clair et thème sombre retenus, dossiers créés vides, fiches Veeam et NAS.
fn migrate_13_to_14(value: &mut Value) {
    if let Some(s) = value.as_object_mut().and_then(|o| o.entry("settings").or_insert_with(|| json!({})).as_object_mut()) {
        s.entry("light_theme").or_insert(json!("Light"));
        s.entry("dark_theme").or_insert(json!("Dark"));
    }
    for m in value.get_mut("folders").and_then(Value::as_object_mut).into_iter().flat_map(|f| f.values_mut()) {
        if let Some(m) = m.as_object_mut() {
            m.entry("kept").or_insert(json!(false));
        }
    }
}

/// v13 : rebond SSH.
fn migrate_12_to_13(value: &mut Value) {
    for e in value.get_mut("entries").and_then(Value::as_array_mut).into_iter().flatten().filter_map(Value::as_object_mut) {
        e.entry("via").or_insert(Value::Null);
    }
}

/// v12 : fermeture des onglets, verrouillage du coffre, VPN et état en direct par dossier.
fn migrate_11_to_12(value: &mut Value) {
    if let Some(s) = value.as_object_mut().and_then(|o| o.entry("settings").or_insert_with(|| json!({})).as_object_mut()) {
        s.entry("close_on_disconnect").or_insert(json!(true));
        s.entry("vault_lock_minutes").or_insert(json!(15));
        s.entry("lock_with_windows").or_insert(json!(true));
    }
    for m in value.get_mut("folders").and_then(Value::as_object_mut).into_iter().flat_map(|f| f.values_mut()) {
        if let Some(d) = m.get_mut("defaults").and_then(Value::as_object_mut) {
            d.entry("vpn").or_insert(Value::Null);
            d.entry("live").or_insert(json!(false));
        }
    }
}

/// v11 : hyperviseurs Proxmox et vCenter, certificat accepté par fiche.
fn migrate_10_to_11(value: &mut Value) {
    for e in value.get_mut("entries").and_then(Value::as_array_mut).into_iter().flatten().filter_map(Value::as_object_mut) {
        e.entry("cert_sha256").or_insert(Value::Null);
        e.entry("accept_cert").or_insert(json!(false));
    }
}

/// v10 : comptes partagés, réglages de dossier, commandes SSH ; plus d'avis de nouvelle version.
fn migrate_9_to_10(value: &mut Value) {
    let now = crate::store::now_secs();
    for e in value.get_mut("entries").and_then(Value::as_array_mut).into_iter().flatten().filter_map(Value::as_object_mut) {
        e.entry("credential").or_insert(Value::Null);
        e.entry("inherit").or_insert_with(|| json!(true));
        // Date réelle inconnue : « inchangé depuis au moins » compte à partir d'ici.
        e.entry("password_since").or_insert_with(|| json!(now));
    }
    if let Some(obj) = value.as_object_mut() {
        obj.entry("credentials").or_insert_with(|| json!([]));
        if let Some(s) = obj.entry("settings").or_insert_with(|| json!({})).as_object_mut() {
            s.remove("check_updates");
            s.entry("ssh_commands").or_insert_with(|| json!([]));
        }
    }
}

/// v9 : avis de nouvelle version.
fn migrate_8_to_9(value: &mut Value) {
    if let Some(s) = value.as_object_mut().and_then(|o| o.entry("settings").or_insert_with(|| json!({})).as_object_mut()) {
        s.entry("check_updates").or_insert_with(|| json!(true));
    }
}

/// v8 : groupes de lancement, modèles du multi-ping et du scanner, optimisations.
fn migrate_7_to_8(value: &mut Value) {
    if let Some(obj) = value.as_object_mut() {
        obj.entry("groups").or_insert_with(|| json!([]));
        if let Some(s) = obj.entry("settings").or_insert_with(|| json!({})).as_object_mut() {
            s.entry("ping_templates").or_insert_with(|| json!([]));
            s.entry("scan_templates").or_insert_with(|| json!([]));
            s.entry("perf").or_insert_with(|| json!({}));
        }
    }
}

/// v7 : nature (site, iLO, iDRAC) et navigateur des fiches web.
fn migrate_6_to_7(value: &mut Value) {
    for e in value.get_mut("entries").and_then(Value::as_array_mut).into_iter().flatten() {
        if let Some(e) = e.as_object_mut() {
            e.entry("web_kind").or_insert_with(|| json!("Site"));
            e.entry("browser").or_insert_with(|| json!("System"));
        }
    }
}

/// v6 : plus d'outils tiers. PuTTY laisse la place au terminal par défaut, et
/// un client VNC déjà réglé devient une commande d'ouverture externe.
fn migrate_5_to_6(value: &mut Value) {
    let Some(s) = value.get_mut("settings").and_then(Value::as_object_mut) else { return };
    s.remove("tool_paths");
    if s.get("ssh_terminal").and_then(Value::as_str) == Some("PuTTY") {
        s.insert("ssh_terminal".into(), json!("WindowsTerminal"));
    }
    let viewer = s.remove("vnc_viewer").and_then(|v| v.as_str().map(|v| v.trim().to_string())).unwrap_or_default();
    if !viewer.is_empty() {
        if let Some(t) = s.entry("command_templates").or_insert_with(|| json!({})).as_object_mut() {
            t.entry("Vnc").or_insert_with(|| json!(format!("\"{viewer}\" {{host}}::{{port}}")));
        }
    }
}

/// v5 : élément Bitwarden lié par fiche ; CLI et délai de verrouillage.
fn migrate_4_to_5(value: &mut Value) {
    if let Some(entries) = value.get_mut("entries").and_then(Value::as_array_mut) {
        for e in entries.iter_mut().filter_map(Value::as_object_mut) {
            e.entry("bitwarden_item").or_insert(Value::Null);
        }
    }
    if let Some(obj) = value.as_object_mut() {
        let settings = obj.entry("settings").or_insert_with(|| json!({}));
        if let Some(s) = settings.as_object_mut() {
            s.entry("bitwarden_exe").or_insert_with(|| json!(""));
            s.entry("bitwarden_lock_minutes").or_insert_with(|| json!(15));
            s.entry("keep_awake").or_insert_with(|| json!(false));
        }
    }
}

/// v4 : destinations des sauvegardes planifiées.
fn migrate_3_to_4(value: &mut Value) {
    if let Some(obj) = value.as_object_mut() {
        let settings = obj.entry("settings").or_insert_with(|| json!({}));
        if let Some(s) = settings.as_object_mut() {
            s.entry("backups").or_insert_with(|| json!([]));
        }
    }
}

/// v3 : mode d'ouverture et fichier `.rdp` d'origine par fiche ; terminal
/// SSH (repris de l'ancien choix Windows Terminal) et modèles de commande.
fn migrate_2_to_3(value: &mut Value) {
    if let Some(entries) = value.get_mut("entries").and_then(Value::as_array_mut) {
        for e in entries.iter_mut().filter_map(Value::as_object_mut) {
            e.entry("open_mode").or_insert_with(|| json!("Integrated"));
            e.entry("rdp_file").or_insert(Value::Null);
        }
    }
    if let Some(obj) = value.as_object_mut() {
        let settings = obj.entry("settings").or_insert_with(|| json!({}));
        if let Some(s) = settings.as_object_mut() {
            let wt = s.get("use_windows_terminal").and_then(Value::as_bool).unwrap_or(true);
            s.entry("ssh_terminal").or_insert_with(|| json!(if wt { "WindowsTerminal" } else { "Console" }));
            s.entry("command_templates").or_insert_with(|| json!({}));
        }
    }
}

/// v2 : icône par fiche, apparence des dossiers.
fn migrate_1_to_2(value: &mut Value) {
    if let Some(entries) = value.get_mut("entries").and_then(Value::as_array_mut) {
        for e in entries.iter_mut().filter_map(Value::as_object_mut) {
            e.entry("icon").or_insert(Value::Null);
        }
    }
    if let Some(obj) = value.as_object_mut() {
        obj.entry("folders").or_insert_with(|| json!({}));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Database;

    const V1: &str =
        r#"{"version":1,"entries":[{"id":"6f9619ff-8b86-4d01-b42d-00cf4fc964ff","name":"srv","protocol":"Rdp","host":"h","port":3389}]}"#;

    #[test]
    fn v1_file_is_backed_up_then_migrated() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data.json");
        fs::write(&path, V1).unwrap();
        let db = Database::load(&path).unwrap();
        assert_eq!(db.version, LATEST);
        assert_eq!(db.entries[0].icon, None);
        assert!(db.folders.is_empty());
        // Copie d'origine intacte, fichier réécrit dans la dernière version.
        assert_eq!(fs::read_to_string(backup_path(&path, 1)).unwrap(), V1);
        let raw: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(version_of(&raw), LATEST);
        assert!(raw["folders"].is_object());
        assert_eq!(raw["entries"][0]["open_mode"], "Integrated");
    }

    #[test]
    fn v2_keeps_the_old_terminal_choice() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data.json");
        let v2 = r#"{"version":2,"entries":[],"folders":{},"settings":{"use_windows_terminal":false}}"#;
        fs::write(&path, v2).unwrap();
        let db = Database::load(&path).unwrap();
        assert_eq!(db.settings.ssh_terminal, crate::store::SshTerminal::Console);
        assert!(db.settings.command_templates.is_empty());
        assert_eq!(fs::read_to_string(backup_path(&path, 2)).unwrap(), v2);
    }

    #[test]
    fn v3_gets_an_empty_backup_list() {
        let mut v = json!({"version": 3, "entries": [], "settings": {"theme": "Dark"}});
        migrate_value(&mut v).unwrap();
        assert_eq!(v["settings"]["backups"], json!([]));
        assert_eq!(v["settings"]["theme"], "Dark");
    }

    #[test]
    fn v4_gets_bitwarden_defaults() {
        let mut v = json!({"version": 4, "entries": [{"name": "a"}], "settings": {"theme": "Dark", "backups": []}});
        migrate_value(&mut v).unwrap();
        assert_eq!(v["version"], LATEST);
        assert_eq!(v["entries"][0]["bitwarden_item"], Value::Null);
        assert_eq!(v["settings"]["bitwarden_lock_minutes"], 15);
        assert_eq!(v["settings"]["keep_awake"], false);
        assert_eq!(v["settings"]["bitwarden_exe"], "");
        assert_eq!(v["settings"]["theme"], "Dark");
    }

    #[test]
    fn v15_keeps_the_displayed_order() {
        let mut v = json!({"version": 15, "entries": [{"id": "6f9619ff-8b86-4d01-b42d-00cf4fc964ff", "name": "srv", "folder": "A",
            "protocol": "Rdp", "host": "h", "port": 3389}], "folders": {"A": {}}, "groups": []});
        migrate_value(&mut v).unwrap();
        assert_eq!((&v["entries"][0]["position"], &v["folders"]["A"]["position"]), (&Value::Null, &Value::Null));
        let db: Database = serde_json::from_value(v).unwrap();
        assert!(!db.is_arranged("") && !db.is_arranged("A"), "rien n'est figé : même ordre qu'avant");
    }

    #[test]
    fn migration_is_idempotent() {
        let mut v: Value = serde_json::from_str(V1).unwrap();
        migrate_value(&mut v).unwrap();
        let once = v.clone();
        migrate_value(&mut v).unwrap();
        assert_eq!(v, once);
    }

    #[test]
    fn missing_version_counts_as_v1() {
        let mut v = json!({"entries": []});
        migrate_value(&mut v).unwrap();
        assert_eq!(version_of(&v), LATEST);
    }

    #[test]
    fn future_version_is_refused_and_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data.json");
        let raw = r#"{"version":99,"entries":[]}"#;
        fs::write(&path, raw).unwrap();
        assert!(Database::load(&path).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), raw);
        assert!(!backup_path(&path, 99).exists());
    }

    #[test]
    fn current_version_writes_no_backup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data.json");
        Database::default().save(&path).unwrap();
        Database::load(&path).unwrap();
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn v5_drops_third_party_tools() {
        let mut v = json!({
            "version": 5, "entries": [],
            "settings": { "ssh_terminal": "PuTTY", "vnc_viewer": "C:\\VNC\\v.exe", "tool_paths": { "putty": "C:\\p.exe" }, "theme": "Dark" }
        });
        migrate_value(&mut v).unwrap();
        let s = &v["settings"];
        assert_eq!(s["ssh_terminal"], "WindowsTerminal");
        assert!(s.get("tool_paths").is_none() && s.get("vnc_viewer").is_none());
        assert_eq!(s["command_templates"]["Vnc"], "\"C:\\VNC\\v.exe\" {host}::{port}");
        assert_eq!(s["theme"], "Dark");
        let db: crate::Database = serde_json::from_value(v).unwrap();
        assert_eq!(db.version, LATEST);
    }

    #[test]
    fn v9_gets_shared_accounts_and_loses_the_update_check() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data.json");
        let v9 = r##"{"version":9,"entries":[{"id":"6f9619ff-8b86-4d01-b42d-00cf4fc964ff","name":"srv","protocol":"Rdp","host":"h","port":3389,"username":"u"}],
            "folders":{"A":{"icon":null,"color":"#112233"}},"settings":{"check_updates":true,"theme":"Dark"}}"##;
        fs::write(&path, v9).unwrap();
        let db = Database::load(&path).unwrap();
        assert!(db.credentials.is_empty() && db.settings.ssh_commands.is_empty());
        let e = &db.entries[0];
        assert!(e.inherit && e.credential.is_none() && e.password_since.is_some());
        assert_eq!(db.effective(e, true).entry, *e, "rien ne change à l'ouverture");
        assert_eq!(db.folders["A"].color.as_deref(), Some("#112233"));
        assert_eq!(fs::read_to_string(backup_path(&path, 9)).unwrap(), v9);
        let raw: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert!(raw["settings"].get("check_updates").is_none());
        assert_eq!(raw["version"], LATEST);
    }

    #[test]
    fn v10_accepte_les_hyperviseurs() {
        let mut v = json!({"version": 10, "entries": [{"name": "a", "web_kind": "Ilo"}]});
        migrate_value(&mut v).unwrap();
        assert_eq!(
            v["entries"][0],
            json!({"name": "a", "web_kind": "Ilo", "cert_sha256": null, "accept_cert": false, "position": null, "via": null})
        );
        assert_eq!(v["version"], LATEST);
    }

    #[test]
    fn v7_gets_empty_groups_and_templates() {
        let mut v = json!({"version": 7, "entries": []});
        migrate_value(&mut v).unwrap();
        assert_eq!(v["groups"], json!([]));
        assert_eq!((&v["settings"]["ping_templates"], &v["settings"]["scan_templates"]), (&json!([]), &json!([])));
        assert_eq!(v["version"], LATEST);
    }

    #[test]
    fn v6_gets_web_defaults() {
        let mut v = json!({"version": 6, "entries": [{"name": "a"}], "settings": {}});
        migrate_value(&mut v).unwrap();
        assert_eq!(v["entries"][0]["web_kind"], "Site");
        assert_eq!(v["entries"][0]["browser"], "System");
    }

    #[test]
    fn v13_vers_v14() {
        let mut v = json!({"version": 13, "entries": [], "settings": {"theme": "Oled"}, "folders": {"A": {"color": "#112233"}}});
        migrate_value(&mut v).unwrap();
        assert_eq!(v["version"], LATEST);
        let db: crate::Database = serde_json::from_value(v).unwrap();
        let s = &db.settings;
        assert_eq!((s.theme, s.light_theme, s.dark_theme), (crate::ThemeChoice::Oled, crate::ThemeChoice::Light, crate::ThemeChoice::Dark));
        assert!(!db.folders["A"].kept && db.folder_tree().is_empty(), "une ancienne apparence ne fait pas revenir un dossier");
    }

    #[test]
    fn v16_vers_v17() {
        let last = json!({"at": 7, "ok": false, "message": "absent"});
        let mut v = json!({"version": 16, "entries": [], "settings": {"backups": [{"path": "D:\\a", "last": last}, {"path": "D:\\b", "last": null}]}});
        migrate_value(&mut v).unwrap();
        assert_eq!(v["version"], LATEST);
        let db: crate::Database = serde_json::from_value(v.clone()).unwrap();
        let s = &db.settings;
        assert_eq!((s.sidebar, s.confirm_close, s.restore_tested), (crate::store::SidebarStyle::Classique, true, None));
        assert_eq!(s.backups.iter().map(|d| d.history.len()).collect::<Vec<_>>(), [1, 0]);
        // Présentation d'une version future : le carnet reste lisible.
        for unknown in [json!("Futuriste"), json!(3), Value::Null] {
            v["settings"]["sidebar"] = unknown;
            let db: crate::Database = serde_json::from_value(v.clone()).unwrap();
            assert_eq!(db.settings.sidebar, crate::store::SidebarStyle::Classique);
        }
    }

    #[test]
    fn v17_vers_v18() {
        for (before, after, told) in [(json!(15), 180, true), (json!(0), 0, false), (json!(30), 30, false), (json!(480), 480, false)] {
            let mut v = json!({"version": 17, "entries": [], "settings": {"vault_lock_minutes": before}});
            migrate_value(&mut v).unwrap();
            assert_eq!(v["version"], LATEST);
            let s = serde_json::from_value::<crate::Database>(v).unwrap().settings;
            assert_eq!((s.vault_lock_minutes, s.vault_delay_notice), (after, told));
            assert!(s.net_profiles.is_empty() && s.net_previous.is_empty() && s.rdm_pending.is_empty());
        }
    }

    #[test]
    fn v18_vers_v19() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data.json");
        let v18 = r#"{"version":18,"entries":[{"id":"6f9619ff-8b86-4d01-b42d-00cf4fc964ff","name":"srv","protocol":"Ssh","host":"h","port":2222,"notes":"à garder"}],"settings":{"vault_lock_minutes":30}}"#;
        fs::write(&path, v18).unwrap();
        let db = Database::load(&path).unwrap();
        assert_eq!(fs::read_to_string(backup_path(&path, 18)).unwrap(), v18, "retour à la 0.18.2 possible");
        let e = &db.entries[0];
        assert_eq!((e.port, e.notes.as_str(), e.serial, e.telnet_login), (2222, "à garder", Default::default(), false));
        let s = &db.settings;
        assert_eq!((s.vault_lock_minutes, s.reopen_sessions, s.copies_asked.as_str()), (30, crate::Reopen::Ask, ""));
        assert_eq!(Database::load(&path).unwrap(), db, "relu à l'identique");
    }

    #[test]
    fn v19_vers_v20() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data.json");
        let v19 = r#"{"version":19,"entries":[],"settings":{"ping_alerts":false},"folders":{"Acme":{"kept":true,"position":3}}}"#;
        fs::write(&path, v19).unwrap();
        let db = Database::load(&path).unwrap();
        assert_eq!(fs::read_to_string(backup_path(&path, 19)).unwrap(), v19, "retour à la 0.20 possible");
        let m = &db.folders["Acme"];
        assert!(m.kept && m.position == Some(3) && m.client.is_empty());
        assert!(db.settings.server_vitals && !db.settings.ping_alerts);
        assert_eq!(Database::load(&path).unwrap(), db, "relu à l'identique");
    }

    #[test]
    fn v14_vers_v15() {
        let mut v = json!({"version": 14, "entries": [], "settings": {"backups": [
            {"path": "D:\\a", "last": {"at": 7, "ok": true, "message": ""}},
            {"path": "D:\\b", "last": {"at": 9, "ok": false, "message": "absent"}},
            {"path": "D:\\c", "last": null}]}});
        migrate_value(&mut v).unwrap();
        assert_eq!(v["version"], LATEST);
        let db: crate::Database = serde_json::from_value(v).unwrap();
        assert_eq!(
            db.settings.backups.iter().map(|d| d.last_ok).collect::<Vec<_>>(),
            [Some(7), None, None],
            "un échec n'est pas une réussite"
        );
        assert_eq!(db.settings.client_level, 0);
    }

    #[test]
    fn v11_vers_v12() {
        let mut v = json!({"version": 11, "settings": {}, "folders": {"A": {"defaults": {"domain": "D"}}}});
        migrate_value(&mut v).unwrap();
        assert_eq!(v["version"], LATEST);
        assert_eq!(v["settings"]["close_on_disconnect"], true);
        assert_eq!(v["settings"]["vault_lock_minutes"], 180, "ancien défaut remplacé par le nouveau (v18)");
        assert_eq!(v["folders"]["A"]["defaults"]["live"], false);
        let db: crate::Database = serde_json::from_value(v).unwrap();
        assert_eq!(db.folders["A"].defaults.domain, "D");
        assert!(db.vpn_of("A").is_none() && !db.is_live("A") && db.settings.lock_with_windows);
    }
}
