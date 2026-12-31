//! Arbre des connexions : ordre des fiches, groupes et dossiers, rangement à la
//! main et suppression d'un dossier entier.
//!
//! Un dossier jamais rangé suit l'ordre d'origine (priorité puis nom). Dès qu'on y
//! place quelque chose, chaque élément reçoit un numéro ; un nouveau venu, sans
//! numéro, va à la fin.
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use uuid::Uuid;

use crate::model::Entry;
use crate::store::{normalize_folder, Database, FolderMeta};

/// Élément de l'arbre ; un dossier est désigné par son chemin.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Item {
    Folder(String),
    Group(Uuid),
    Entry(Uuid),
}

/// Où poser un élément dans son dossier d'arrivée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Spot {
    /// Sans place précise : ordre par nom, ou à la fin d'un dossier déjà rangé.
    Auto,
    First,
    Before(Item),
    After(Item),
}

/// Dossier renommé par un déplacement : ancien chemin, nouveau chemin.
pub type Renamed = (String, String);

/// Contenu de chaque dossier, dans l'ordre d'affichage.
pub struct Tree {
    children: HashMap<String, Vec<Item>>,
    /// Fiches de chaque dossier, sous-dossiers compris.
    count: HashMap<String, usize>,
}

impl Tree {
    pub fn children(&self, folder: &str) -> &[Item] {
        self.children.get(folder).map_or(&[], Vec::as_slice)
    }

    pub fn count(&self, folder: &str) -> usize {
        self.count.get(folder).copied().unwrap_or(0)
    }
}

fn parent_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(parent, _)| parent)
}

fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn inside(path: &str, folder: &str) -> bool {
    path.strip_prefix(folder).is_some_and(|r| r.is_empty() || r.starts_with('/'))
}

fn join(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_string()
    } else {
        format!("{parent}/{name}")
    }
}

/// Place, puis genre, puis priorité, puis nom.
type Key = (u32, u8, Reverse<i32>, String);

impl Database {
    pub fn tree(&self) -> Tree {
        let mut sorted: HashMap<String, Vec<(Key, Item)>> = HashMap::new();
        let mut count: HashMap<String, usize> = HashMap::new();
        // Sans place choisie : à la racine les dossiers viennent d'abord, ailleurs ils viennent à la fin.
        let mut add = |parent: &str, position: Option<u32>, kind: u8, priority: i32, name: &str, item: Item| {
            let key = (position.unwrap_or(u32::MAX), kind, Reverse(priority), name.to_lowercase());
            match sorted.get_mut(parent) {
                Some(v) => v.push((key, item)),
                None => drop(sorted.insert(parent.to_string(), vec![(key, item)])),
            }
        };
        for path in self.folder_tree() {
            let parent = parent_of(&path);
            let kind = if parent.is_empty() { 0 } else { 3 };
            add(parent, self.folders.get(&path).and_then(|m| m.position), kind, 0, name_of(&path), Item::Folder(path.clone()));
        }
        for g in &self.groups {
            add(&normalize_folder(&g.folder), g.position, 1, 0, &g.name, Item::Group(g.id));
        }
        for e in &self.entries {
            let folder = normalize_folder(&e.folder);
            add(&folder, e.position, 2, e.priority, &e.name, Item::Entry(e.id));
            for (end, _) in folder.match_indices('/').chain((!folder.is_empty()).then_some((folder.len(), ""))) {
                match count.get_mut(&folder[..end]) {
                    Some(n) => *n += 1,
                    None => drop(count.insert(folder[..end].to_string(), 1)),
                }
            }
        }
        let children = sorted
            .into_iter()
            .map(|(folder, mut v)| {
                v.sort_by(|a, b| a.0.cmp(&b.0));
                (folder, v.into_iter().map(|(_, item)| item).collect())
            })
            .collect();
        Tree { children, count }
    }

    /// Dossier qui contient l'élément ; `None` s'il n'existe plus.
    pub fn parent_folder(&self, item: &Item) -> Option<String> {
        match item {
            Item::Folder(path) => Some(parent_of(path).to_string()),
            Item::Group(id) => self.group(*id).map(|g| normalize_folder(&g.folder)),
            Item::Entry(id) => self.get(*id).map(|e| normalize_folder(&e.folder)),
        }
    }

    fn position(&self, item: &Item) -> Option<u32> {
        match item {
            Item::Folder(path) => self.folders.get(path)?.position,
            Item::Group(id) => self.group(*id)?.position,
            Item::Entry(id) => self.get(*id)?.position,
        }
    }

    fn set_position(&mut self, item: &Item, position: Option<u32>) {
        match item {
            Item::Folder(path) => {
                let meta = FolderMeta { position, ..self.folder_meta(path) };
                self.set_folder_meta(path, meta);
            }
            Item::Group(id) => {
                if let Some(g) = self.groups.iter_mut().find(|g| g.id == *id) {
                    g.position = position;
                }
            }
            Item::Entry(id) => {
                if let Some(e) = self.get_mut(*id) {
                    e.position = position;
                }
            }
        }
    }

    /// Range `items` dans `folder`, à l'endroit demandé. Renvoie les dossiers dont le
    /// chemin a changé, ou `None` si rien n'a bougé. En cas de refus, rien n'est modifié.
    pub fn place(&mut self, items: &[Item], folder: &str, spot: Spot) -> Result<Option<Vec<Renamed>>, String> {
        let folder = normalize_folder(folder);
        let shown = |f: &str| if f.is_empty() { tr!("La racine").to_string() } else { tr!("« {f} »", f = f) };
        let mut taken: HashSet<String> = self.folder_tree().iter().map(|f| f.to_lowercase()).collect();
        let mut renamed: Vec<Renamed> = Vec::new();
        for path in items.iter().filter_map(|i| if let Item::Folder(p) = i { Some(p) } else { None }) {
            if inside(&folder, path) {
                return Err(tr!("Un dossier ne peut pas aller dans lui-même").into());
            }
            if parent_of(path) == folder {
                continue;
            }
            let to = join(&folder, name_of(path));
            if !taken.insert(to.to_lowercase()) {
                return Err(tr!("{} contient déjà un dossier « {} »", shown(&folder), name_of(path)));
            }
            renamed.push((path.clone(), to));
        }
        let from: Vec<String> = items.iter().filter_map(|i| self.parent_folder(i)).collect();
        if from.len() != items.len() {
            return Err(tr!("Cet élément n'existe plus").into());
        }
        let stays = from.iter().all(|f| *f == folder);
        let before: Vec<Item> = self.tree().children(&folder).to_vec();
        let others: Vec<Item> = before.iter().filter(|i| !items.contains(i)).cloned().collect();
        // La cible peut être l'un des éléments déplacés : on prend alors sa voisine qui reste.
        let at = |target: &Item, after: usize| {
            let i = before.iter().position(|x| x == target)?;
            Some(before[..i + after].iter().filter(|x| !items.contains(x)).count())
        };
        let index = match &spot {
            Spot::Auto => None,
            Spot::First => Some(0),
            Spot::Before(t) => Some(at(t, 0).unwrap_or(others.len())),
            Spot::After(t) => Some(at(t, 1).unwrap_or(others.len())),
        };
        let order = index.map(|i| {
            let mut v = others;
            v.splice(i..i, items.iter().cloned());
            v
        });
        if stays && order.as_ref().is_none_or(|o| *o == before) {
            return Ok(None);
        }

        for f in from.iter().filter(|f| !f.is_empty() && **f != folder) {
            // Un dossier vidé en rangeant reste là, prêt à resservir.
            self.folders.entry(f.clone()).or_default().kept = true;
        }
        for item in items {
            match item {
                Item::Folder(_) => {}
                Item::Group(id) => {
                    if let Some(g) = self.groups.iter_mut().find(|g| g.id == *id) {
                        g.folder.clone_from(&folder);
                    }
                }
                Item::Entry(id) => drop(self.move_to_folder(*id, &folder)),
            }
        }
        for (a, b) in &renamed {
            self.rename_folder(a, b);
        }
        let now = |i: &Item| match i {
            Item::Folder(p) => Item::Folder(renamed.iter().find(|(a, _)| a == p).map_or(p, |(_, b)| b).clone()),
            other => other.clone(),
        };
        match order {
            Some(order) => {
                for (i, item) in order.iter().enumerate() {
                    self.set_position(&now(item), Some(i as u32));
                }
            }
            None => {
                for item in items {
                    self.set_position(&now(item), None);
                }
            }
        }
        Ok(Some(renamed))
    }

    /// Monte ou descend un élément d'un cran dans son dossier ; `false` au bout.
    pub fn shift(&mut self, item: &Item, up: bool) -> bool {
        let Some(folder) = self.parent_folder(item) else { return false };
        let tree = self.tree();
        let here = tree.children(&folder);
        let Some(i) = here.iter().position(|x| x == item) else { return false };
        let spot = match if up { i.checked_sub(1).and_then(|n| here.get(n)) } else { here.get(i + 1) } {
            Some(next) if up => Spot::Before(next.clone()),
            Some(next) => Spot::After(next.clone()),
            None => return false,
        };
        matches!(self.place(std::slice::from_ref(item), &folder, spot), Ok(Some(_)))
    }

    /// Le contenu de ce dossier a été rangé à la main.
    pub fn is_arranged(&self, folder: &str) -> bool {
        self.tree().children(folder).iter().any(|i| self.position(i).is_some())
    }

    /// Remet le contenu direct du dossier dans l'ordre d'origine.
    pub fn sort_by_name(&mut self, folder: &str) {
        for item in self.tree().children(folder) {
            self.set_position(item, None);
        }
    }

    /// Fiches d'un dossier et de ses sous-dossiers.
    pub fn entries_in(&self, folder: &str) -> Vec<Uuid> {
        self.entries.iter().filter(|e| inside(&normalize_folder(&e.folder), folder)).map(|e| e.id).collect()
    }

    /// Supprime un dossier et tout ce qu'il contient. Renvoie les fiches supprimées.
    pub fn remove_folder(&mut self, folder: &str) -> Vec<Entry> {
        let folder = normalize_folder(folder);
        if folder.is_empty() {
            return Vec::new();
        }
        let gone = self.entries_in(&folder).into_iter().filter_map(|id| self.remove(id)).collect();
        self.groups.retain(|g| !inside(&normalize_folder(&g.folder), &folder));
        self.folders.retain(|k, _| !inside(k, &folder));
        let parent = parent_of(&folder);
        if !parent.is_empty() {
            self.folders.entry(parent.to_string()).or_default().kept = true;
        }
        gone
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Protocol;
    use crate::store::LaunchGroup;

    fn db(entries: &[(&str, &str)]) -> Database {
        let mut db = Database::default();
        for (folder, name) in entries {
            let mut e = Entry::new(*name, Protocol::Rdp);
            e.folder = (*folder).into();
            db.upsert(e);
        }
        db
    }

    fn entry(db: &Database, name: &str) -> Item {
        Item::Entry(db.entries.iter().find(|e| e.name == name).unwrap().id)
    }

    fn dir(path: &str) -> Item {
        Item::Folder(path.into())
    }

    /// Contenu d'un dossier : noms des fiches et des groupes, dossiers suivis de « / ».
    fn names(db: &Database, folder: &str) -> Vec<String> {
        let tree = db.tree();
        let name = |i: &Item| match i {
            Item::Folder(p) => format!("{}/", name_of(p)),
            Item::Group(id) => db.group(*id).unwrap().name.clone(),
            Item::Entry(id) => db.get(*id).unwrap().name.clone(),
        };
        tree.children(folder).iter().map(name).collect()
    }

    fn arranged(db: &mut Database, items: &[Item], folder: &str, spot: Spot) -> bool {
        db.place(items, folder, spot).unwrap().is_some()
    }

    #[test]
    fn ordre_d_origine_puis_place_choisie() {
        let mut db = db(&[("C", "b"), ("C", "a"), ("C/Sous", "x"), ("", "seule"), ("C", "c")]);
        assert_eq!(names(&db, ""), ["C/", "seule"]);
        assert_eq!(names(&db, "C"), ["a", "b", "c", "Sous/"]);
        assert_eq!((db.tree().count("C"), db.tree().count("C/Sous")), (4, 1));
        assert!(!db.is_arranged("C"));
        let (a, c) = (entry(&db, "a"), entry(&db, "c"));
        assert!(arranged(&mut db, std::slice::from_ref(&c), "C", Spot::Before(a.clone())));
        assert_eq!(names(&db, "C"), ["c", "a", "b", "Sous/"]);
        // Un sous-dossier se met où l'on veut, y compris au-dessus des fiches.
        assert!(arranged(&mut db, &[dir("C/Sous")], "C", Spot::After(c)));
        assert_eq!(names(&db, "C"), ["c", "Sous/", "a", "b"]);
        assert!(db.is_arranged("C") && !db.is_arranged(""));
        // Nouvelle fiche : à la fin d'un dossier rangé.
        let mut e = Entry::new("0 nouvelle", Protocol::Ssh);
        e.folder = "C".into();
        db.upsert(e);
        assert_eq!(names(&db, "C").last().unwrap(), "0 nouvelle");
        db.sort_by_name("C");
        assert_eq!(names(&db, "C"), ["0 nouvelle", "a", "b", "c", "Sous/"]);
        assert!(!db.is_arranged("C"));
        // Poser un élément où il est déjà ne fige rien.
        assert!(!arranged(&mut db, std::slice::from_ref(&a), "C", Spot::Before(a.clone())) && !db.is_arranged("C"));
    }

    #[test]
    fn plusieurs_fiches_vers_un_autre_dossier() {
        let mut db = db(&[("A", "1"), ("A", "2"), ("B", "x"), ("B", "y")]);
        let (one, two, y) = (entry(&db, "1"), entry(&db, "2"), entry(&db, "y"));
        assert!(arranged(&mut db, &[one.clone(), two.clone()], "B", Spot::Before(y)));
        assert_eq!(names(&db, "B"), ["x", "1", "2", "y"]);
        assert_eq!(names(&db, ""), ["A/", "B/"], "un dossier vidé en rangeant reste");
        // Sans place précise, dans un dossier jamais rangé : par nom.
        assert!(arranged(&mut db, &[one], "A", Spot::Auto));
        assert!(!db.is_arranged("A") && !arranged(&mut db, std::slice::from_ref(&two), "B", Spot::Auto));
        // La cible fait partie de ce qu'on déplace.
        let x = entry(&db, "x");
        assert!(arranged(&mut db, &[two.clone(), x], "B", Spot::After(two)));
        assert_eq!(names(&db, "B"), ["2", "x", "y"]);
    }

    #[test]
    fn deplacer_un_dossier() {
        let mut db = db(&[("Clients/Acme/Prod", "srv"), ("Clients/Acme", "ilo"), ("Archives/acme", "vieux"), ("Infra", "sw")]);
        db.set_folder_meta("Clients/Acme", FolderMeta { color: Some("#2E8B78".into()), ..Default::default() });
        let before = db.clone();
        let refused = db.place(&[dir("Clients/Acme")], "Archives", Spot::Auto).unwrap_err();
        assert!(refused.contains("contient déjà un dossier « Acme »"), "{refused}");
        assert!(db.place(&[dir("Clients")], "Clients/Acme", Spot::First).is_err(), "dans lui-même");
        assert!(db.place(&[dir("Clients")], "Clients", Spot::First).is_err());
        assert!(db == before, "un refus ne change rien");
        let renamed = db.place(&[dir("Clients/Acme")], "Infra", Spot::First).unwrap().unwrap();
        assert_eq!(renamed, [("Clients/Acme".to_string(), "Infra/Acme".to_string())]);
        assert_eq!(names(&db, "Infra"), ["Acme/", "sw"]);
        assert_eq!(names(&db, "Infra/Acme"), ["ilo", "Prod/"]);
        assert_eq!(db.folder_meta("Infra/Acme").color.as_deref(), Some("#2E8B78"));
        assert_eq!(names(&db, ""), ["Archives/", "Clients/", "Infra/"]);
        // « Clients 2 » n'est pas dans « Clients ».
        db.create_folder("Clients 2");
        assert!(arranged(&mut db, &[dir("Clients")], "Clients 2", Spot::Auto));
    }

    #[test]
    fn monter_et_descendre() {
        let mut db = db(&[("", "a"), ("", "b"), ("D", "x")]);
        let b = entry(&db, "b");
        assert_eq!(names(&db, ""), ["D/", "a", "b"]);
        assert!(!db.shift(&b, false), "déjà en bas");
        assert!(db.shift(&b, true) && db.shift(&b, true) && !db.shift(&b, true));
        assert_eq!(names(&db, ""), ["b", "D/", "a"]);
        assert!(db.shift(&dir("D"), false));
        assert_eq!(names(&db, ""), ["b", "a", "D/"]);
        assert!(!db.shift(&Item::Entry(Uuid::new_v4()), true));
    }

    #[test]
    fn supprimer_un_dossier_entier() {
        let mut db = db(&[("Clients/Acme", "a"), ("Clients/Acme/Prod", "b"), ("Clients/Acme 2", "c"), ("", "d")]);
        let (Item::Entry(a), Item::Entry(d)) = (entry(&db, "a"), entry(&db, "d")) else { unreachable!() };
        let group = |name: &str, folder: &str| LaunchGroup {
            id: Uuid::new_v4(),
            name: name.into(),
            folder: folder.into(),
            entries: vec![a, d],
            position: None,
        };
        db.upsert_group(group("dedans", "Clients/Acme/Prod"));
        db.upsert_group(group("dehors", ""));
        db.set_folder_meta("Clients/Acme/Prod", FolderMeta { kept: true, ..Default::default() });
        assert_eq!(db.entries_in("Clients/Acme").len(), 2);
        let mut gone: Vec<_> = db.remove_folder("Clients/Acme").into_iter().map(|e| e.name).collect();
        gone.sort();
        assert_eq!(gone, ["a", "b"]);
        assert_eq!(db.folder_tree(), ["Clients", "Clients/Acme 2"], "le voisin au nom proche reste");
        assert_eq!(db.groups.iter().map(|g| (g.name.as_str(), g.entries.clone())).collect::<Vec<_>>(), [("dehors", vec![d])]);
        db.remove_folder("Clients/Acme 2");
        assert_eq!(db.folder_tree(), ["Clients"], "le dossier parent reste");
        assert!(db.remove_folder("").is_empty() && db.entries.len() == 1, "jamais la racine");
    }
}
