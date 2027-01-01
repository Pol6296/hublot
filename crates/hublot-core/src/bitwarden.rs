//! Coffre Bitwarden par la CLI officielle `bw`, appelée à la demande.
//!
//! - Le mot de passe maître passe au seul processus `bw unlock` par une
//!   variable d'environnement de ce processus : jamais sur le disque ni dans
//!   la ligne de commande.
//! - La clé de session et les éléments lus restent en mémoire
//!   (`Zeroizing`), vidés au verrouillage, manuel ou automatique.
//! - La sortie de `bw` n'est jamais journalisée ni affichée : en cas d'échec,
//!   seul le code de sortie est rapporté.
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use zeroize::Zeroizing;

/// Élément « identifiant » du coffre, gardé en mémoire tant que le coffre est ouvert.
pub struct Item {
    pub id: String,
    pub name: String,
    pub username: String,
    pub password: Zeroizing<String>,
    pub uris: Vec<String>,
}

impl std::fmt::Debug for Item {
    // Jamais le mot de passe, même dans un Debug.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Item").field("id", &self.id).field("name", &self.name).finish_non_exhaustive()
    }
}

/// État de la CLI (`bw status`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Aucun compte connecté : `bw login` à faire une fois dans un terminal.
    Unauthenticated,
    Locked,
    Unlocked,
}

pub struct Bitwarden {
    exe: PathBuf,
    session: Option<Zeroizing<String>>,
    items: Vec<Item>,
    last_use: Instant,
    pub lock_after: Duration,
}

impl Bitwarden {
    pub fn new(exe: PathBuf, lock_after: Duration) -> Self {
        Self { exe, session: None, items: Vec::new(), last_use: Instant::now(), lock_after }
    }

    /// Coffre fictif ouvert, pour le mode démo (aucun appel à `bw`).
    pub fn demo(items: Vec<Item>) -> Self {
        Self {
            exe: PathBuf::new(),
            session: Some(Zeroizing::new("démo".into())),
            items,
            last_use: Instant::now(),
            lock_after: Duration::from_secs(15 * 60),
        }
    }

    pub fn exe(&self) -> &Path {
        &self.exe
    }

    pub fn is_unlocked(&self) -> bool {
        self.session.is_some()
    }

    fn command(&self) -> Command {
        let mut c = Command::new(&self.exe);
        c.env("BW_NOINTERACTION", "true").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        c
    }

    fn run(&self, mut c: Command, what: &str) -> Result<Zeroizing<Vec<u8>>> {
        let out = c.output().with_context(|| tr!("lancement de {}", self.exe.display()))?;
        if !out.status.success() {
            bail!(tr!("{what} : bw a échoué (code {})", out.status.code().unwrap_or(-1), what = what));
        }
        Ok(Zeroizing::new(out.stdout))
    }

    pub fn status(&self) -> Result<Status> {
        let mut c = self.command();
        c.arg("status");
        if let Some(s) = &self.session {
            c.env("BW_SESSION", s.as_str());
        }
        let out = self.run(c, tr!("état"))?;
        #[derive(Deserialize)]
        struct S {
            status: String,
        }
        let s: S = serde_json::from_slice(&out).context(tr!("réponse de bw status illisible"))?;
        Ok(match s.status.as_str() {
            "unauthenticated" => Status::Unauthenticated,
            "unlocked" if self.session.is_some() => Status::Unlocked,
            _ => Status::Locked,
        })
    }

    /// Déverrouille avec le mot de passe maître, puis charge les identifiants en mémoire.
    pub fn unlock(&mut self, master: &str) -> Result<usize> {
        let mut c = self.command();
        c.args(["unlock", "--passwordenv", "HUBLOT_BW_MASTER", "--raw"]).env("HUBLOT_BW_MASTER", master);
        let out = self.run(c, tr!("déverrouillage"))?;
        let key = Zeroizing::new(String::from_utf8_lossy(&out).trim().to_string());
        if key.is_empty() {
            bail!(tr!("déverrouillage : bw n'a renvoyé aucune clé de session"));
        }
        self.session = Some(key);
        self.last_use = Instant::now();
        match self.reload() {
            Ok(n) => Ok(n),
            Err(e) => {
                self.lock();
                Err(e)
            }
        }
    }

    /// Relit les éléments « identifiant » du coffre local de `bw`.
    pub fn reload(&mut self) -> Result<usize> {
        let Some(session) = &self.session else { bail!(tr!("coffre Bitwarden verrouillé")) };
        let mut c = self.command();
        c.args(["list", "items"]).env("BW_SESSION", session.as_str());
        let out = self.run(c, tr!("lecture du coffre"))?;
        self.items = parse_items(&out)?;
        Ok(self.items.len())
    }

    /// Verrouille : clé de session et éléments effacés de la mémoire.
    pub fn lock(&mut self) {
        if let Some(s) = self.session.take() {
            if !self.exe.as_os_str().is_empty() {
                let mut c = self.command();
                c.arg("lock").env("BW_SESSION", s.as_str());
                // Sans attendre : `bw` met une à deux secondes à répondre.
                let _ = c.spawn();
            }
        }
        self.items.clear();
    }

    /// Verrouillage automatique après `lock_after` sans utilisation. Renvoie `true` s'il a eu lieu.
    pub fn tick(&mut self) -> bool {
        if self.is_unlocked() && !self.lock_after.is_zero() && self.last_use.elapsed() >= self.lock_after {
            self.lock();
            return true;
        }
        false
    }

    pub fn touch(&mut self) {
        self.last_use = Instant::now();
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn get(&mut self, id: &str) -> Option<&Item> {
        self.last_use = Instant::now();
        self.items.iter().find(|i| i.id == id)
    }

    /// Comme [`Self::get`], sans compter comme un usage : ne retarde pas le verrouillage.
    pub fn peek(&self, id: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.id == id)
    }

    /// Éléments dont une URI a exactement l'origine de `page`.
    pub fn for_page(&mut self, page: &str) -> Vec<&Item> {
        self.last_use = Instant::now();
        self.items.iter().filter(|i| i.uris.iter().any(|u| same_origin(u, page))).collect()
    }

    /// Recherche par nom, utilisateur ou URI (insensible à la casse).
    pub fn search(&self, q: &str) -> Vec<&Item> {
        let q = q.trim().to_lowercase();
        self.items
            .iter()
            .filter(|i| {
                q.is_empty()
                    || i.name.to_lowercase().contains(&q)
                    || i.username.to_lowercase().contains(&q)
                    || i.uris.iter().any(|u| u.to_lowercase().contains(&q))
            })
            .collect()
    }
}

impl Drop for Bitwarden {
    fn drop(&mut self) {
        self.items.clear();
    }
}

/// Lit la sortie de `bw list items` ; ne garde que les identifiants (type 1).
pub fn parse_items(json: &[u8]) -> Result<Vec<Item>> {
    #[derive(Deserialize)]
    struct Uri {
        uri: Option<String>,
    }
    #[derive(Deserialize)]
    struct Login {
        username: Option<String>,
        password: Option<String>,
        #[serde(default)]
        uris: Option<Vec<Uri>>,
    }
    #[derive(Deserialize)]
    struct Raw {
        id: String,
        name: String,
        #[serde(rename = "type")]
        kind: u8,
        login: Option<Login>,
    }
    let raw: Vec<Raw> = serde_json::from_slice(json).context(tr!("réponse de bw list illisible"))?;
    Ok(raw
        .into_iter()
        .filter(|r| r.kind == 1)
        .map(|r| {
            let login = r.login;
            let (username, password, uris) = match login {
                Some(l) => (
                    l.username.unwrap_or_default(),
                    Zeroizing::new(l.password.unwrap_or_default()),
                    l.uris.unwrap_or_default().into_iter().filter_map(|u| u.uri).collect(),
                ),
                None => (String::new(), Zeroizing::new(String::new()), Vec::new()),
            };
            Item { id: r.id, name: r.name, username, password, uris }
        })
        .collect())
}

/// Origine (schéma, hôte, port) d'une URL ; sans schéma, `https` est supposé.
pub fn origin(url: &str) -> Option<(String, String, u16)> {
    let url = url.trim();
    let (scheme, rest) = match url.split_once("://") {
        Some((s, r)) => (s.to_ascii_lowercase(), r),
        None => ("https".to_string(), url),
    };
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let authority = authority.rsplit('@').next().unwrap_or("");
    if authority.is_empty() {
        return None;
    }
    let default = if scheme == "https" { 443 } else { 80 };
    let (host, port) = if let Some(v6) = authority.strip_prefix('[') {
        let (h, after) = v6.split_once(']')?;
        let port = after.strip_prefix(':').map(|p| p.parse().ok()).unwrap_or(Some(default))?;
        (format!("[{}]", h.to_ascii_lowercase()), port)
    } else {
        match authority.rsplit_once(':') {
            Some((h, p)) => (h.to_ascii_lowercase(), p.parse().ok()?),
            None => (authority.to_ascii_lowercase(), default),
        }
    };
    if host.is_empty() {
        return None;
    }
    Some((scheme, host, port))
}

/// Correspondance exacte d'origine : schéma, hôte et port identiques.
pub fn same_origin(item_uri: &str, page: &str) -> bool {
    matches!((origin(item_uri), origin(page)), (Some(a), Some(b)) if a == b)
}

/// Page où le mot de passe du coffre d'une fiche peut aller : même origine que
/// la fiche, ou passage de `http` à `https` sur le même hôte (ports standard).
pub fn entry_page(entry_url: &str, page: &str) -> bool {
    match (origin(entry_url), origin(page)) {
        (Some(a), Some(b)) => a == b || (a.0 == "http" && a.2 == 80 && b.0 == "https" && b.2 == 443 && a.1 == b.1),
        _ => false,
    }
}

/// Script de remplissage : champ mot de passe visible et champ texte qui le
/// précède, dans la page ou dans ses cadres de même origine (iLO). Les
/// formulaires affichés après coup (iDRAC) sont attendus 20 s.
/// `auto` : ne remplit que des champs vides, et seulement une page de
/// connexion (un seul mot de passe), jamais un formulaire de changement.
/// Les valeurs sont encodées en JSON (aucune injection possible dans le script).
pub fn fill_script(username: &str, password: &str, auto: bool) -> Zeroizing<String> {
    let u = serde_json::to_string(username).unwrap_or_else(|_| "\"\"".into());
    let p = Zeroizing::new(serde_json::to_string(password).unwrap_or_else(|_| "\"\"".into()));
    Zeroizing::new(format!(
        r#"(function(){{
  var u={u}, p={p}, auto={auto}, home=location.origin, tries=0;
  function set(el,v){{ if(!el||!v||(auto&&el.value)) return; var d=Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value'); d.set.call(el,v);
    el.dispatchEvent(new Event('input',{{bubbles:true}})); el.dispatchEvent(new Event('change',{{bubbles:true}})); }}
  function vis(el){{ return el.getClientRects().length>0 && !el.disabled && !el.readOnly; }}
  function docs(w,out){{ try{{ if(w.location.origin!==home) return out; out.push(w.document);
    for(var i=0;i<w.frames.length;i++) docs(w.frames[i],out); }}catch(e){{}} return out; }}
  function fill(doc){{
    var all=[].slice.call(doc.querySelectorAll('input')).filter(vis);
    var pws=all.filter(function(e){{ return e.type==='password'; }}), pw=pws[0], user=null;
    if(auto&&pws.length>1) return false;
    if(pw) for(var i=0;i<all.length&&all[i]!==pw;i++){{ var t=(all[i].type||'text').toLowerCase();
      if(t==='text'||t==='email'||t==='tel') user=all[i]; }}
    if(!user) user=all.filter(function(e){{ return e.autocomplete==='username'||e.type==='email'; }})[0];
    set(user,u);
    set(pw,p);
    return !!pw;
  }}
  (function step(){{
    if(location.origin!==home) return;
    if(docs(window,[]).some(fill)||++tries>=50) {{ p=u=''; return; }}
    setTimeout(step,400);
  }})();
}})();"#,
        p = p.as_str()
    ))
}

/// Connexion à un NAS (Synology, QNAP) : l'identifiant sur une première page, le mot de
/// passe sur la suivante, que la page se recharge ou se redessine sur place. Les champs
/// sont reconnus à leur rôle. Le mot de passe n'est envoyé qu'une fois par onglet : un NAS
/// bloque l'adresse après plusieurs refus. `auto` : rien n'est écrasé ni renvoyé.
pub fn nas_script(username: &str, password: &str, auto: bool) -> Zeroizing<String> {
    let u = serde_json::to_string(username).unwrap_or_else(|_| "\"\"".into());
    let p = Zeroizing::new(serde_json::to_string(password).unwrap_or_else(|_| "\"\"".into()));
    let head = Zeroizing::new(format!("(function(){{ var u={u}, p={}, auto={auto};", p.as_str()));
    Zeroizing::new(format!("{}{}", head.as_str(), include_str!("nas.js")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Écrit le script avec des identifiants fictifs, pour l'essai dans un vrai navigateur.
    #[test]
    #[ignore]
    fn ecrit_le_script_nas() {
        let path = std::env::var("ESSAI_NAS").unwrap();
        for auto in [true, false] {
            std::fs::write(format!("{path}-{auto}.js"), nas_script("admin-fictif", "mdp \"fictif\" </script>", auto).as_bytes()).unwrap();
        }
    }

    #[test]
    fn origines() {
        assert_eq!(origin("https://Intra.Exemple.fr/login?x=1"), Some(("https".into(), "intra.exemple.fr".into(), 443)));
        assert_eq!(origin("http://10.0.0.5:8080/"), Some(("http".into(), "10.0.0.5".into(), 8080)));
        assert_eq!(origin("exemple.fr"), Some(("https".into(), "exemple.fr".into(), 443)));
        assert_eq!(origin("https://user:pw@exemple.fr"), Some(("https".into(), "exemple.fr".into(), 443)));
        assert_eq!(origin("https://[fe80::1]:8443/"), Some(("https".into(), "[fe80::1]".into(), 8443)));
        assert_eq!(origin("ftp://exemple.fr"), None);
        assert_eq!(origin("https://"), None);
    }

    #[test]
    fn correspondance_exacte() {
        assert!(same_origin("https://pare-feu.lan", "https://pare-feu.lan/ui/#/login"));
        assert!(same_origin("https://pare-feu.lan:443", "https://pare-feu.lan/"));
        assert!(!same_origin("https://pare-feu.lan", "http://pare-feu.lan/"));
        assert!(!same_origin("https://pare-feu.lan", "https://pare-feu.lan:4443/"));
        assert!(!same_origin("https://exemple.fr", "https://exemple.fr.piege.com/"));
        assert!(!same_origin("https://exemple.fr", "https://sous.exemple.fr/"));
    }

    #[test]
    fn lecture_des_elements() {
        let json = br#"[
          {"object":"item","id":"a1","name":"Pare-feu","type":1,"login":{"username":"admin","password":"s3cret","uris":[{"match":null,"uri":"https://pare-feu.lan"}]}},
          {"object":"item","id":"n1","name":"Note","type":2,"login":null},
          {"object":"item","id":"a2","name":"Sans mot de passe","type":1,"login":{"username":null,"password":null,"uris":null}}
        ]"#;
        let items = parse_items(json).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].username, "admin");
        assert_eq!(items[0].password.as_str(), "s3cret");
        assert_eq!(items[0].uris, vec!["https://pare-feu.lan".to_string()]);
        assert_eq!(items[1].password.as_str(), "");
        // Le Debug ne montre jamais le mot de passe.
        assert!(!format!("{:?}", items[0]).contains("s3cret"));
    }

    #[test]
    fn script_sans_injection() {
        let s = fill_script("a\"b", "x');alert(1);//\u{2028}", true);
        assert!(s.contains(r#"var u="a\"b""#));
        // La valeur reste enfermée dans une chaîne JSON entre guillemets doubles.
        assert!(s.contains("p=\"x');alert(1);//"));
    }

    #[test]
    fn page_de_la_fiche() {
        assert!(entry_page("https://10.0.0.9", "https://10.0.0.9/restgui/start.html"));
        assert!(entry_page("http://ilo.lan", "https://ilo.lan/"));
        assert!(!entry_page("https://ilo.lan", "http://ilo.lan/"));
        assert!(!entry_page("http://ilo.lan:8080", "https://ilo.lan/"));
        assert!(!entry_page("https://ilo.lan", "https://ilo.lan.piege.com/"));
    }

    #[test]
    fn verrouillage_automatique_vide_la_memoire() {
        let mut bw = Bitwarden::demo(parse_items(br#"[{"id":"a","name":"n","type":1,"login":{"username":"u","password":"p"}}]"#).unwrap());
        bw.lock_after = Duration::from_millis(1);
        std::thread::sleep(Duration::from_millis(5));
        assert!(bw.tick());
        assert!(!bw.is_unlocked());
        assert!(bw.items().is_empty());
        assert!(!bw.tick());
    }

    #[test]
    fn delai_nul_desactive_le_verrouillage() {
        let mut bw = Bitwarden::demo(Vec::new());
        bw.lock_after = Duration::ZERO;
        assert!(!bw.tick());
        assert!(bw.is_unlocked());
    }

    /// Vrai processus : un faux `bw` vérifie que le mot de passe maître arrive par la
    /// variable d'environnement (et non la ligne de commande) et la session par BW_SESSION.
    #[cfg(windows)]
    #[test]
    fn appels_cli_par_variables_d_environnement() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("bw.cmd");
        std::fs::write(
            &exe,
            "@echo off\r\n\
             if \"%1\"==\"unlock\" (\r\n\
               if not \"%HUBLOT_BW_MASTER%\"==\"maitre-fictif\" exit /b 1\r\n\
               if not \"%2\"==\"--passwordenv\" exit /b 4\r\n\
               echo session-fictive\r\n\
               exit /b 0\r\n\
             )\r\n\
             if \"%1\"==\"list\" (\r\n\
               if not \"%BW_SESSION%\"==\"session-fictive\" exit /b 2\r\n\
               echo [{\"id\":\"a\",\"name\":\"Essai\",\"type\":1,\"login\":{\"username\":\"u\",\"password\":\"p\",\"uris\":[{\"uri\":\"https://x.lan\"}]}}]\r\n\
               exit /b 0\r\n\
             )\r\n\
             if \"%1\"==\"status\" (\r\n\
               echo {\"status\":\"locked\"}\r\n\
               exit /b 0\r\n\
             )\r\n\
             if \"%1\"==\"lock\" exit /b 0\r\n\
             exit /b 3\r\n",
        )
        .unwrap();
        let mut bw = Bitwarden::new(exe.clone(), Duration::from_secs(60));
        assert_eq!(bw.status().unwrap(), Status::Locked);
        // Mauvais mot de passe : échec, sans que le message ne le reprenne.
        // (cmd perd le code de sortie d'un batch ; le vrai bw.exe le rend.)
        let err = bw.unlock("mauvais").unwrap_err().to_string();
        assert!(!err.contains("mauvais"), "{err}");
        assert!(!bw.is_unlocked());
        assert_eq!(bw.unlock("maitre-fictif").unwrap(), 1);
        assert!(bw.is_unlocked());
        assert_eq!(bw.for_page("https://x.lan/login").len(), 1);
        bw.lock();
        assert!(!bw.is_unlocked());
        assert!(bw.items().is_empty());
    }

    #[test]
    fn recherche_et_page() {
        let mut bw = Bitwarden::demo(
            parse_items(
                br#"[{"id":"a","name":"Pare-feu","type":1,"login":{"username":"admin","password":"p","uris":[{"uri":"https://pare-feu.lan"}]}},
                     {"id":"b","name":"NAS","type":1,"login":{"username":"root","password":"q","uris":[{"uri":"https://nas.lan:5001"}]}}]"#,
            )
            .unwrap(),
        );
        assert_eq!(bw.search("nas").len(), 1);
        assert_eq!(bw.search("ADMIN").len(), 1);
        assert_eq!(bw.for_page("https://nas.lan:5001/webman").len(), 1);
        assert!(bw.for_page("https://nas.lan/").is_empty());
    }
}
