//! Suppression que l'on peut annuler : ce qui est retiré du carnet est gardé à part, puis remis tel quel.
use std::collections::HashSet;

use uuid::Uuid;

use crate::model::Entry;
use crate::store::{normalize_folder, Database, FolderMeta, LaunchGroup};

/// Ce qu'une suppression a retiré du carnet.
#[derive(Debug, Clone, Default)]
pub struct Removed {
    pub entries: Vec<Entry>,
    /// Dossier supprimé avec son contenu.
    pub folder: Option<String>,
    groups: Vec<LaunchGroup>,
    metas: Vec<(String, FolderMeta)>,
    /// Groupes restants qui contenaient une de ces fiches, avec leur ordre d'avant.
    members: Vec<(Uuid, Vec<Uuid>)>,
    /// Le dossier parent n'existait que par son contenu.
    parent: Option<String>,
}

impl Removed {
    pub fn has(&self, id: Uuid) -> bool {
        self.entries.iter().any(|e| e.id == id)
    }
}

impl Database {
    /// Retire des fiches.
    pub fn take_entries(&mut self, ids: &[Uuid]) -> Removed {
        let members = self.members();
        let entries: Vec<Entry> = ids.iter().filter_map(|id| self.remove(*id)).collect();
        self.removed(entries, members)
    }

    /// Retire un dossier et tout son contenu.
    pub fn take_folder(&mut self, folder: &str) -> Removed {
        let folder = normalize_folder(folder);
        let inside = |f: &str| f == folder || f.strip_prefix(&folder).is_some_and(|r| r.starts_with('/'));
        let members = self.members();
        let groups = self.groups.iter().filter(|g| inside(&normalize_folder(&g.folder))).cloned().collect();
        let metas = self.folders.iter().filter(|(k, _)| inside(k)).map(|(k, m)| (k.clone(), m.clone())).collect();
        let parent = folder.rsplit_once('/').map(|(p, _)| p.to_string()).filter(|p| !self.folders.get(p).is_some_and(|m| m.kept));
        let entries = self.remove_folder(&folder);
        Removed { groups, metas, parent, folder: Some(folder), ..self.removed(entries, members) }
    }

    fn members(&self) -> Vec<(Uuid, Vec<Uuid>)> {
        self.groups.iter().map(|g| (g.id, g.entries.clone())).collect()
    }

    fn removed(&self, entries: Vec<Entry>, mut members: Vec<(Uuid, Vec<Uuid>)>) -> Removed {
        let gone: HashSet<Uuid> = entries.iter().map(|e| e.id).collect();
        members.retain(|(g, before)| self.group(*g).is_some() && before.iter().any(|e| gone.contains(e)));
        Removed { entries, members, ..Default::default() }
    }

    /// Remet ce qui a été retiré. Ce qui a été créé ou changé depuis n'est pas touché.
    pub fn put_back(&mut self, r: Removed) {
        let gone: HashSet<Uuid> = r.entries.iter().map(|e| e.id).collect();
        for e in r.entries {
            if self.get(e.id).is_none() {
                self.entries.push(e);
            }
        }
        for (path, meta) in r.metas {
            let now = self.folders.entry(path).or_default();
            if *now == FolderMeta::default() || (now.kept && *now == FolderMeta { kept: true, ..Default::default() }) {
                *now = meta;
            }
        }
        for g in r.groups {
            if self.group(g.id).is_none() {
                self.groups.push(g);
            }
        }
        for (id, before) in r.members {
            let Some(at) = self.groups.iter().position(|g| g.id == id) else { continue };
            // Ordre d'avant, sans les fiches retirées du groupe depuis, puis celles ajoutées.
            let now = std::mem::take(&mut self.groups[at].entries);
            let mut list: Vec<Uuid> = before.iter().copied().filter(|e| now.contains(e) || gone.contains(e)).collect();
            list.extend(now.iter().filter(|e| !before.contains(e)));
            self.groups[at].entries = list;
        }
        if let Some(m) = r.parent.and_then(|p| self.folders.get_mut(&p)) {
            m.kept = false;
        }
        self.folders.retain(|_, m| *m != FolderMeta::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Protocol;

    fn lab() -> (Database, Vec<Uuid>) {
        let mut db = Database::default();
        let mut ids = vec![];
        for (folder, name) in [("Acme", "a"), ("Acme/Paris", "b"), ("Beta", "c"), ("Beta", "d")] {
            let e = Entry { folder: folder.into(), ..Entry::new(name, Protocol::Rdp) };
            ids.push(e.id);
            db.upsert(e);
        }
        db.folders.insert("Acme".into(), FolderMeta { position: Some(4), ..Default::default() });
        db.folders.insert("Acme/Paris".into(), FolderMeta { color: Some("#102030".into()), ..Default::default() });
        for (folder, entries) in [("Acme/Paris", vec![ids[0]]), ("Beta", vec![ids[2], ids[1], ids[3]])] {
            db.groups.push(LaunchGroup { id: Uuid::new_v4(), name: folder.into(), folder: folder.into(), entries, position: None });
        }
        (db, ids)
    }

    fn sorted(mut db: Database) -> Database {
        db.entries.sort_by_key(|e| e.id);
        db.groups.sort_by_key(|g| g.id);
        db
    }

    #[test]
    fn annuler_remet_tout_a_l_identique() {
        let (before, ids) = lab();
        for folder in [Some("Acme"), Some("Acme/Paris"), None] {
            let mut db = before.clone();
            let gone = match folder {
                Some(f) => db.take_folder(f),
                None => db.take_entries(&ids[1..3]),
            };
            assert!(gone.has(ids[1]) && db.get(ids[1]).is_none() && db != before);
            db.put_back(gone);
            assert_eq!(sorted(db), sorted(before.clone()), "{folder:?}");
        }
    }

    /// Ce que l'utilisateur a fait entre-temps reste.
    #[test]
    fn annuler_garde_les_changements_faits_depuis() {
        let (mut db, ids) = lab();
        let gone = db.take_folder("Acme");
        let new = Entry { folder: "Acme".into(), ..Entry::new("nouvelle", Protocol::Ssh) };
        let new_id = new.id;
        db.upsert(new);
        db.folders.insert("Acme".into(), FolderMeta { color: Some("#ffffff".into()), ..Default::default() });
        // Groupe de Beta : « d » retirée, « nouvelle » ajoutée.
        db.groups[0].entries = vec![ids[2], new_id];
        db.put_back(gone);
        assert_eq!(db.groups[0].entries, [ids[2], ids[1], new_id]);
        assert_eq!(db.folders["Acme"].color.as_deref(), Some("#ffffff"), "nouvelle couleur gardée");
        assert_eq!((db.entries.len(), db.groups.len()), (5, 2));
        assert!(db.take_folder("").entries.is_empty(), "jamais la racine");
    }
}
