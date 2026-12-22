//! Tests des sauvegardes : tout se passe dans des dossiers temporaires.
use super::*;
use crate::model::{Entry, Protocol};
use crate::vault::{KdfParams, Vault};

const H: u64 = 3600;
const DAY: u64 = 86_400;
/// 2026-03-10 00:00:00 UTC.
const T0: u64 = 1_773_100_800;

#[test]
fn interval_schedule() {
    let s = Schedule::Interval { minutes: 30 };
    assert!(due(T0, 0, None, s), "jamais faite : due tout de suite");
    assert!(!due(T0 + 29 * 60, 0, Some(T0), s));
    assert!(due(T0 + 30 * 60, 0, Some(T0), s));
    // Zéro minute est traité comme une minute, jamais en boucle.
    assert!(!due(T0 + 30, 0, Some(T0), Schedule::Interval { minutes: 0 }));
}

#[test]
fn daily_schedule_waits_for_the_slot() {
    let s = Schedule::Daily { hour: 12, minute: 30 };
    let yesterday_run = T0 - DAY + 12 * H + 1800;
    assert!(!due(T0 + 12 * H, 0, Some(yesterday_run), s), "avant 12:30");
    assert!(due(T0 + 12 * H + 1800, 0, Some(yesterday_run), s), "à 12:30");
    assert!(!due(T0 + 13 * H, 0, Some(T0 + 12 * H + 1800), s), "déjà faite aujourd'hui");
}

#[test]
fn daily_schedule_uses_local_time() {
    // UTC+1 : 12:00 locale = 11:00 UTC.
    let s = Schedule::Daily { hour: 12, minute: 0 };
    let last = T0 - DAY + 11 * H;
    assert!(!due(T0 + 10 * H + 59 * 60, 3600, Some(last), s));
    assert!(due(T0 + 11 * H, 3600, Some(last), s));
}

#[test]
fn missed_backup_is_caught_up_at_startup() {
    let s = Schedule::Daily { hour: 9, minute: 0 };
    // Dernière sauvegarde il y a trois jours, PC éteint depuis.
    let last = T0 - 3 * DAY + 9 * H;
    // Démarrage à 8 h : le créneau d'hier est manqué, la sauvegarde est due.
    assert!(due(T0 + 8 * H, 0, Some(last), s));
    let i = Schedule::Interval { minutes: 60 };
    assert!(due(T0 + 5 * DAY, 0, Some(T0), i));
}

#[test]
fn civil_days() {
    assert_eq!(days_from_civil(1970, 1, 1), 0);
    assert_eq!(days_from_civil(2026, 3, 10) * 86_400, T0 as i64);
    assert_eq!(days_from_civil(2000, 2, 29), 11_016);
}

#[test]
fn backup_names() {
    assert!(is_backup_name("hublot-20260310-120000"));
    assert!(is_backup_name("hublot-20260310-120000-2"));
    assert!(!is_backup_name("hublot-20260310-1200"));
    assert!(!is_backup_name("hublot-photos"));
    assert!(!is_backup_name("autre-20260310-120000"));
    assert!(is_backup_name(&folder_name(T0)));
}

fn snapshot(dir: &Path, with_vault: bool) -> (Snapshot, Option<Vault>) {
    let mut db = Database::default();
    let mut e = Entry::new("srv-test", Protocol::Rdp);
    e.host = "10.0.0.1".into();
    db.upsert(e.clone());
    let vault_path = dir.join("vault.bin");
    let vault = with_vault.then(|| {
        let mut v = Vault::create_with(&vault_path, "maître-fictif", KdfParams { m_cost: 64, t_cost: 1, p_cost: 1 }).unwrap();
        v.set(e.id, "mot-de-passe-fictif").unwrap();
        v
    });
    let icons = dir.join("icons");
    fs::create_dir_all(&icons).unwrap();
    fs::write(icons.join("0123456789abcdef.png"), b"png").unwrap();
    fs::write(dir.join(crate::journal::FILE), b"{}\n").unwrap();
    (Snapshot::of(&db, &vault_path, Some(icons)).unwrap(), vault)
}

#[test]
fn run_writes_a_verified_folder() {
    let src = tempfile::tempdir().unwrap();
    let dest = tempfile::tempdir().unwrap();
    let (snap, vault) = snapshot(src.path(), true);
    let checker = vault.as_ref().unwrap().checker();
    let name = run(dest.path(), &snap, Some(&checker), 5, T0).unwrap();
    let out = dest.path().join(&name);
    for f in ["data.json", "vault.bin", "journal.jsonl", MARKER, "icons/0123456789abcdef.png"] {
        assert!(out.join(f).is_file(), "{f} manquant");
    }
    let db: Database = serde_json::from_slice(&fs::read(out.join("data.json")).unwrap()).unwrap();
    assert_eq!(db.entries[0].name, "srv-test");
    assert_eq!(checker.verify(&fs::read(out.join("vault.bin")).unwrap()).unwrap(), 1);
    // Aucun dossier temporaire ne reste.
    assert_eq!(fs::read_dir(dest.path()).unwrap().count(), 1);
}

#[test]
fn same_second_gets_a_suffix() {
    let src = tempfile::tempdir().unwrap();
    let dest = tempfile::tempdir().unwrap();
    let (snap, _) = snapshot(src.path(), false);
    let a = run(dest.path(), &snap, None, 5, T0).unwrap();
    let b = run(dest.path(), &snap, None, 5, T0).unwrap();
    assert_ne!(a, b);
    assert_eq!(b, format!("{a}-2"));
}

#[test]
fn corrupted_vault_fails_and_leaves_nothing() {
    let src = tempfile::tempdir().unwrap();
    let dest = tempfile::tempdir().unwrap();
    let (snap, vault) = snapshot(src.path(), true);
    let checker = vault.as_ref().unwrap().checker();
    let mut raw = fs::read(src.path().join("vault.bin")).unwrap();
    let last = raw.len() - 1;
    raw[last] ^= 0xFF;
    fs::write(src.path().join("vault.bin"), raw).unwrap();
    assert!(run(dest.path(), &snap, Some(&checker), 5, T0).is_err());
    assert_eq!(fs::read_dir(dest.path()).unwrap().count(), 0);
}

#[test]
fn retention_keeps_the_newest_and_ignores_foreign_folders() {
    let src = tempfile::tempdir().unwrap();
    let dest = tempfile::tempdir().unwrap();
    let (snap, _) = snapshot(src.path(), false);
    // Dossiers à ne jamais toucher : nom proche sans marque, autre nom.
    fs::create_dir_all(dest.path().join("hublot-20000101-000000")).unwrap();
    fs::create_dir_all(dest.path().join("mes-documents")).unwrap();
    fs::write(dest.path().join("mes-documents").join(MARKER), b"{}").unwrap();
    let mut made = Vec::new();
    for i in 0..5 {
        made.push(run(dest.path(), &snap, None, 3, T0 + i * DAY).unwrap());
    }
    assert_eq!(list(dest.path()), made[2..].to_vec());
    assert!(dest.path().join("hublot-20000101-000000").is_dir());
    assert!(dest.path().join("mes-documents").is_dir());
}

#[test]
fn interrupted_tmp_is_cleaned_on_next_run() {
    let src = tempfile::tempdir().unwrap();
    let dest = tempfile::tempdir().unwrap();
    let (snap, _) = snapshot(src.path(), false);
    let stale = dest.path().join("hublot-20260101-000000.tmp");
    fs::create_dir_all(&stale).unwrap();
    fs::write(stale.join("data.json"), b"{").unwrap();
    run(dest.path(), &snap, None, 3, T0).unwrap();
    assert!(!stale.exists());
}

#[test]
fn keep_zero_still_keeps_one() {
    let src = tempfile::tempdir().unwrap();
    let dest = tempfile::tempdir().unwrap();
    let (snap, _) = snapshot(src.path(), false);
    run(dest.path(), &snap, None, 0, T0).unwrap();
    let last = run(dest.path(), &snap, None, 0, T0 + DAY).unwrap();
    assert_eq!(list(dest.path()), [last]);
}

#[test]
fn settings_roundtrip() {
    let d = Destination { path: "D:\\Sauvegardes".into(), schedule: Schedule::Interval { minutes: 90 }, keep: 7, ..Default::default() };
    let back: Destination = serde_json::from_str(&serde_json::to_string(&d).unwrap()).unwrap();
    assert_eq!(back, d);
    let old: Destination = serde_json::from_str(r#"{"path":"E:\\"}"#).unwrap();
    assert_eq!(old.keep, 10);
}
