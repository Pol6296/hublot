//! Lien WMI vers un hôte Hyper-V ou un serveur Windows, par DCOM : connexion, lecture et appel de
//! méthode. Ce que tout cela veut dire est dans `hublot_core::hyper::hyperv` et `hublot_core::vitals`.
//!
//! Un appel DCOM vers un hôte muet peut durer des minutes et ne s'interrompt
//! pas : COM vit dans son propre fil, abandonné quand la réponse tarde trop.
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use hublot_core::applog;
use hublot_core::hyper::hyperv::{failure, Row, Value, WmiLink, NAMESPACE};
use hublot_core::hyper::Error;
use windows::core::{IUnknown, Interface, Param, BSTR, PCWSTR};
use windows::Win32::Foundation::S_FALSE;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoSetProxyBlanket, CoUninitialize, CLSCTX_INPROC_SERVER, COAUTHIDENTITY, COINIT_MULTITHREADED,
    COLE_DEFAULT_PRINCIPAL, EOAC_NONE, RPC_C_AUTHN_LEVEL_PKT_PRIVACY, RPC_C_IMP_LEVEL_IMPERSONATE, SAFEARRAY,
};
use windows::Win32::System::Ole::{
    SafeArrayCreateVector, SafeArrayGetElement, SafeArrayGetLBound, SafeArrayGetUBound, SafeArrayPutElement,
};
use windows::Win32::System::Rpc::{RPC_C_AUTHN_DEFAULT, RPC_C_AUTHZ_DEFAULT, SEC_WINNT_AUTH_IDENTITY_UNICODE};
use windows::Win32::System::Variant::{VARENUM, VARIANT, VT_ARRAY, VT_BOOL, VT_BSTR, VT_I2, VT_I4, VT_UI1, VT_UNKNOWN};
use windows::Win32::System::Wmi::{
    IWbemClassObject, IWbemLocator, IWbemServices, WbemLocator, WBEM_E_INVALID_PARAMETER, WBEM_E_LOCAL_CREDENTIALS, WBEM_E_TIMED_OUT,
    WBEM_FLAG_CONNECT_USE_MAX_WAIT, WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_NONSYSTEM_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_GENERIC_FLAG_TYPE,
    WBEM_S_TIMEDOUT,
};
use zeroize::{Zeroize, Zeroizing};

/// Attente du port 135, avant tout échange DCOM.
const REACH: Duration = Duration::from_secs(10);
/// Attente d'une réponse.
const LIMIT: Duration = Duration::from_secs(30);
const DCOM_PORT: u16 = 135;

type Win<T> = windows::core::Result<T>;

struct Account {
    host: String,
    namespace: &'static str,
    /// Message pour un code d'erreur : les droits nécessaires dépendent de ce qui est lu.
    explain: fn(u32) -> Error,
    /// Vide : compte Windows de l'utilisateur.
    user: String,
    password: Zeroizing<String>,
}

enum Ask {
    Query(String),
    Call { path: String, method: String, args: Vec<(&'static str, Value)> },
}

type Answer = Result<Vec<Row>, Error>;

/// Fil qui porte COM : une demande à la fois.
struct Line {
    tx: Sender<Ask>,
    rx: Receiver<Answer>,
}

impl Line {
    fn wait(&self, limit: Duration) -> Answer {
        self.rx.recv_timeout(limit).unwrap_or(Err(Error::Timeout))
    }

    fn ask(&self, ask: Ask, limit: Duration) -> Answer {
        self.tx.send(ask).map_err(|_| Error::Timeout)?;
        self.wait(limit)
    }
}

pub struct Link {
    account: Arc<Account>,
    /// `None` après une coupure : rouvert à la demande suivante.
    line: Option<Line>,
}

/// Ouvre `root\virtualization\v2` sur l'hôte. À appeler hors du fil d'affichage.
pub fn connect(host: &str, user: &str, password: &str) -> Result<Link, Error> {
    open(host, user, password, NAMESPACE, failure)
}

/// Ouvre la description générale d'un serveur Windows, pour ses performances.
pub fn connect_system(host: &str, user: &str, password: &str) -> Result<Link, Error> {
    use hublot_core::vitals;
    open(host, user, password, vitals::NAMESPACE, vitals::windows_failure)
}

fn open(host: &str, user: &str, password: &str, namespace: &'static str, explain: fn(u32) -> Error) -> Result<Link, Error> {
    let host = host.trim().trim_matches(['[', ']']);
    if host.is_empty() || host.contains(|c: char| c.is_whitespace() || c.is_control() || "\\/".contains(c)) {
        return Err(Error::Other(tr!("Adresse de l'hôte incorrecte : écris seulement son nom ou son adresse IP").into()));
    }
    let account = Account { host: host.into(), namespace, explain, user: user.trim().into(), password: Zeroizing::new(password.into()) };
    let mut link = Link { account: Arc::new(account), line: None };
    link.line()?;
    Ok(link)
}

/// L'hôte écoute-t-il ? Réponse rapide, là où DCOM attendrait longtemps.
fn reach(host: &str, explain: fn(u32) -> Error) -> Result<(), Error> {
    let closed = || explain(0x8007_06BA);
    let until = Instant::now() + REACH;
    for a in (host, DCOM_PORT).to_socket_addrs().map_err(|_| closed())? {
        let left = until.saturating_duration_since(Instant::now());
        if !left.is_zero() && TcpStream::connect_timeout(&a, left).is_ok() {
            return Ok(());
        }
    }
    Err(closed())
}

impl Link {
    fn line(&mut self) -> Result<&Line, Error> {
        if self.line.is_none() {
            reach(&self.account.host, self.account.explain)?;
            let ((tx, asks), (answers, rx)) = (channel(), channel());
            let account = self.account.clone();
            std::thread::spawn(move || serve(&account, asks, answers));
            let line = Line { tx, rx };
            line.wait(LIMIT)?;
            self.line = Some(line);
        }
        self.line.as_ref().ok_or(Error::Timeout)
    }

    fn ask(&mut self, ask: Ask) -> Answer {
        let r = self.line()?.ask(ask, LIMIT);
        if matches!(r, Err(Error::Timeout | Error::Unreachable(_))) {
            self.line = None;
        }
        r
    }
}

impl WmiLink for Link {
    fn query(&mut self, wql: &str) -> Answer {
        self.ask(Ask::Query(wql.into()))
    }

    fn call(&mut self, path: &str, method: &str, args: &[(&'static str, Value)]) -> Result<Row, Error> {
        let out = self.ask(Ask::Call { path: path.into(), method: method.into(), args: args.to_vec() })?;
        Ok(out.into_iter().next().unwrap_or_default())
    }
}

/// Vie du fil COM : la première réponse dit si la connexion est ouverte.
fn serve(account: &Account, asks: Receiver<Ask>, answers: Sender<Answer>) {
    let failed = |e: windows::core::Error| {
        let code = e.code().0 as u32;
        applog::warn(&format!("WMI vers {} : 0x{code:08X}", account.host));
        (account.explain)(code)
    };
    // SAFETY : COM est initialisé et libéré sur ce fil ; toutes les interfaces sont lâchées avant.
    unsafe {
        if let Err(e) = CoInitializeEx(None, COINIT_MULTITHREADED).ok() {
            let _ = answers.send(Err(failed(e)));
            return;
        }
        match Session::open(account) {
            Err(e) => {
                let _ = answers.send(Err(failed(e)));
            }
            Ok(s) => {
                let _ = answers.send(Ok(Vec::new()));
                for ask in asks {
                    let r = match ask {
                        Ask::Query(wql) => s.query(&wql),
                        Ask::Call { path, method, args } => s.call(&path, &method, &args).map(|r| vec![r]),
                    };
                    if answers.send(r.map_err(failed)).is_err() {
                        break;
                    }
                }
            }
        }
        CoUninitialize();
    }
}

/// Texte confié à COM, effacé de la mémoire ensuite.
struct Secret(BSTR);

impl Drop for Secret {
    fn drop(&mut self) {
        // SAFETY : la chaîne nous appartient, et personne d'autre ne la lit plus.
        unsafe { std::slice::from_raw_parts_mut(self.0.as_ptr().cast_mut(), self.0.len()) }.zeroize();
    }
}

/// Identifiants relus par COM à chaque appel : ils vivent autant que les interfaces.
struct Identity {
    auth: Box<COAUTHIDENTITY>,
    _text: [Zeroizing<Vec<u16>>; 3],
}

impl Identity {
    fn new(user: &str, password: &str) -> Self {
        let (domain, name) = user.split_once('\\').unwrap_or(("", user));
        let mut text = [name, domain, password].map(|s| Zeroizing::new(s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>()));
        let len = |t: &Zeroizing<Vec<u16>>| t.len() as u32 - 1;
        let auth = Box::new(COAUTHIDENTITY {
            UserLength: len(&text[0]),
            DomainLength: len(&text[1]),
            PasswordLength: len(&text[2]),
            User: text[0].as_mut_ptr(),
            Domain: text[1].as_mut_ptr(),
            Password: text[2].as_mut_ptr(),
            Flags: SEC_WINNT_AUTH_IDENTITY_UNICODE.0,
        });
        Self { auth, _text: text }
    }
}

/// Connexion ouverte. L'ordre compte : `services` est lâché avant les identifiants.
struct Session {
    services: IWbemServices,
    identity: Option<Identity>,
}

impl Session {
    unsafe fn open(a: &Account) -> Win<Self> {
        unsafe {
            let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
            let path = BSTR::from(format!(r"\\{}\{}", a.host, a.namespace));
            let none = BSTR::new();
            let enter =
                |user: &BSTR, pw: &BSTR| locator.ConnectServer(&path, user, pw, &none, WBEM_FLAG_CONNECT_USE_MAX_WAIT.0, &none, None);
            let mut identity = (!a.user.is_empty()).then(|| Identity::new(&a.user, &a.password));
            let services = match &identity {
                None => enter(&none, &none)?,
                Some(_) => {
                    let pw = Secret(BSTR::from(a.password.as_str()));
                    match enter(&BSTR::from(a.user.as_str()), &pw.0) {
                        // L'hôte est ce PC : WMI n'y accepte que le compte Windows courant.
                        Err(e) if e.code().0 == WBEM_E_LOCAL_CREDENTIALS.0 => {
                            identity = None;
                            enter(&none, &none)?
                        }
                        r => r?,
                    }
                }
            };
            let s = Self { services, identity };
            s.protect(&s.services)?;
            Ok(s)
        }
    }

    /// Chiffre les échanges de cette interface distante, avec le compte de la fiche.
    /// Elle est passée telle quelle : chaque interface a son réglage, et celui de
    /// l'`IUnknown` rendu par `cast` ne vaudrait que pour lui.
    unsafe fn protect(&self, proxy: impl Param<IUnknown>) -> Win<()> {
        let auth = self.identity.as_ref().map(|i| (&raw const *i.auth).cast());
        unsafe {
            CoSetProxyBlanket(
                proxy,
                RPC_C_AUTHN_DEFAULT as u32,
                RPC_C_AUTHZ_DEFAULT,
                COLE_DEFAULT_PRINCIPAL,
                RPC_C_AUTHN_LEVEL_PKT_PRIVACY,
                RPC_C_IMP_LEVEL_IMPERSONATE,
                auth,
                EOAC_NONE,
            )
        }
    }

    unsafe fn query(&self, wql: &str) -> Win<Vec<Row>> {
        unsafe {
            let flags = WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY;
            let list = self.services.ExecQuery(&BSTR::from("WQL"), &BSTR::from(wql), flags, None)?;
            self.protect(&list)?;
            let mut rows = Vec::new();
            loop {
                let mut page = [const { None }; 16];
                let mut got = 0;
                let r = list.Next(LIMIT.as_millis() as i32, &mut page, &mut got);
                r.ok()?;
                for o in page.iter().flatten() {
                    rows.push(read(o)?);
                }
                if r == S_FALSE {
                    return Ok(rows);
                }
                if r.0 == WBEM_S_TIMEDOUT.0 {
                    return Err(wbem(WBEM_E_TIMED_OUT.0));
                }
            }
        }
    }

    /// Valeurs d'entrée d'une méthode ; `None` si elle n'en a pas.
    unsafe fn arguments(&self, class: &str, method: &BSTR, args: &[(&'static str, Value)]) -> Win<Option<IWbemClassObject>> {
        unsafe {
            let (mut object, mut signature) = (None, None);
            self.services.GetObject(&BSTR::from(class), WBEM_GENERIC_FLAG_TYPE(0), None, Some(&mut object), None)?;
            let object: IWbemClassObject = object.ok_or_else(|| wbem(WBEM_E_INVALID_PARAMETER.0))?;
            object.GetMethod(PCWSTR(method.as_ptr()), 0, &mut signature, std::ptr::null_mut())?;
            let Some(signature) = signature else { return Ok(None) };
            let input = signature.SpawnInstance(0)?;
            for (name, value) in args {
                input.Put(&BSTR::from(*name), 0, &variant(value)?, 0)?;
            }
            Ok(Some(input))
        }
    }

    unsafe fn call(&self, path: &str, method: &str, args: &[(&'static str, Value)]) -> Win<Row> {
        unsafe {
            let method = BSTR::from(method);
            let input = self.arguments(class_of(path), &method, args)?;
            let mut out = None;
            let none = WBEM_GENERIC_FLAG_TYPE(0);
            self.services.ExecMethod(&BSTR::from(path), &method, none, None, input.as_ref(), Some(&mut out), None)?;
            out.as_ref().map_or(Ok(Row::default()), |o| read(o))
        }
    }
}

fn wbem(code: i32) -> windows::core::Error {
    windows::core::HRESULT(code).into()
}

/// `Msvm_X` dans `\\HÔTE\root\virtualization\v2:Msvm_X.Name="…"`.
fn class_of(path: &str) -> &str {
    let local = if path.starts_with(r"\\") { path.split_once(':').map_or(path, |(_, r)| r) } else { path };
    local.split(['.', '=']).next().unwrap_or(local)
}

unsafe fn read(o: &IWbemClassObject) -> Win<Row> {
    let mut row = Row::default();
    unsafe {
        o.BeginEnumeration(WBEM_FLAG_NONSYSTEM_ONLY.0)?;
        loop {
            let (mut name, mut v) = (BSTR::new(), VARIANT::default());
            o.Next(0, &mut name, &mut v, std::ptr::null_mut(), std::ptr::null_mut())?;
            if name.is_empty() {
                break;
            }
            row.0.insert(name.to_string(), value(&v)?);
        }
        o.EndEnumeration()?;
        let mut path = VARIANT::default();
        o.Get(windows::core::w!("__PATH"), 0, &mut path, None, None)?;
        row.0.insert("__PATH".into(), value(&path)?);
    }
    Ok(row)
}

unsafe fn value(v: &VARIANT) -> Win<Value> {
    // SAFETY : le champ lu est celui que `vt` annonce.
    unsafe {
        let (vt, u) = (v.vt(), &v.Anonymous.Anonymous.Anonymous);
        if vt.0 & VT_ARRAY.0 != 0 {
            return items(u.parray, VARENUM(vt.0 & !VT_ARRAY.0));
        }
        Ok(match vt {
            VT_BOOL => Value::Bool(u.boolVal.as_bool()),
            VT_I4 => Value::Int(u.lVal.into()),
            VT_I2 => Value::Int(u.iVal.into()),
            VT_UI1 => Value::Int(u.bVal.into()),
            VT_BSTR => Value::Text(u.bstrVal.to_string()),
            VT_UNKNOWN => match &*u.punkVal {
                Some(o) => Value::Object(read(&o.cast()?)?),
                None => Value::Null,
            },
            _ => Value::Null,
        })
    }
}

unsafe fn items(array: *const SAFEARRAY, kind: VARENUM) -> Win<Value> {
    let mut out = Vec::new();
    unsafe {
        for i in SafeArrayGetLBound(array, 1)?..=SafeArrayGetUBound(array, 1)? {
            // Chaque valeur est copiée dans un VARIANT, qui la libère.
            let mut item = VARIANT::default();
            let inner = &mut *item.Anonymous.Anonymous;
            SafeArrayGetElement(array, &i, (&raw mut inner.Anonymous).cast())?;
            inner.vt = kind;
            out.push(value(&item)?);
        }
    }
    Ok(Value::List(out))
}

/// Seuls les types d'entrée des méthodes utilisées : booléen, entier, texte et liste d'entiers.
unsafe fn variant(v: &Value) -> Win<VARIANT> {
    Ok(match v {
        Value::Bool(b) => VARIANT::from(*b),
        // WMI passe un entier non signé de 32 bits dans un entier signé.
        Value::Int(i) => VARIANT::from(*i as i32),
        Value::Text(s) => VARIANT::from(BSTR::from(s.as_str())),
        Value::List(l) => unsafe {
            let mut out = VARIANT::default();
            let array = SafeArrayCreateVector(VT_I4, 0, l.len() as u32);
            let inner = &mut *out.Anonymous.Anonymous;
            (inner.vt, inner.Anonymous.parray) = (VARENUM(VT_ARRAY.0 | VT_I4.0), array);
            for (i, v) in l.iter().enumerate() {
                let Value::Int(n) = v else { return Err(wbem(WBEM_E_INVALID_PARAMETER.0)) };
                SafeArrayPutElement(array, &(i as i32), (&raw const *n as *const i32).cast())?;
            }
            out
        },
        Value::Null | Value::Object(_) => return Err(wbem(WBEM_E_INVALID_PARAMETER.0)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::CoQueryProxyBlanket;

    #[test]
    fn classe_d_un_chemin() {
        for path in [
            r#"\\HV01\root\virtualization\v2:Msvm_ComputerSystem.CreationClassName="Msvm_ComputerSystem",Name="a.b:c""#,
            r#"Msvm_ComputerSystem.Name="x:y""#,
            "Msvm_ComputerSystem=@",
            "Msvm_ComputerSystem",
        ] {
            assert_eq!(class_of(path), "Msvm_ComputerSystem", "{path}");
        }
    }

    #[test]
    fn adresse_refusee_avant_tout_echange() {
        for host in ["", "  ", r"hv01\root\cimv2", "hv01/x", "hv 01", "hv01\u{0}"] {
            assert!(matches!(connect(host, "", ""), Err(Error::Other(_))), "{host:?}");
        }
    }

    /// Un hôte qui ne répond plus rend la main ; son fil se termine dès qu'il peut.
    #[test]
    fn hote_muet() {
        let ((tx, asks), (answers, rx)) = (channel(), channel());
        let account = Account {
            host: "hote.invalid".into(),
            namespace: NAMESPACE,
            explain: failure,
            user: String::new(),
            password: Default::default(),
        };
        let mut link = Link { account: Arc::new(account), line: None };
        let line = Line { tx, rx };
        assert_eq!(line.ask(Ask::Query("SELECT".into()), Duration::from_millis(20)), Err(Error::Timeout));
        link.line = Some(line);
        answers.send(Err(failure(0x8001_0108))).unwrap();
        assert!(matches!(link.query("SELECT"), Err(Error::Unreachable(_))));
        assert!(link.line.is_none(), "la demande suivante rouvre la liaison");
        assert!(answers.send(Ok(vec![])).is_err(), "le fil abandonné le voit");
        assert_eq!(asks.iter().count(), 2);
    }

    #[test]
    fn identifiants_decoupes() {
        let read = |p: *mut u16, n: u32| String::from_utf16(unsafe { std::slice::from_raw_parts(p, n as usize) }).unwrap();
        for (user, domain, name) in
            [("HV01\\admin", "HV01", "admin"), ("admin@exemple.lan", "", "admin@exemple.lan"), ("admin", "", "admin")]
        {
            let i = Identity::new(user, "secret-fictif");
            let a = &i.auth;
            assert_eq!((read(a.Domain, a.DomainLength), read(a.User, a.UserLength)), (domain.into(), name.into()));
            assert_eq!(read(a.Password, a.PasswordLength), "secret-fictif");
        }
    }

    /// Lecture seule de ce PC : requête, liste, méthode et messages.
    #[test]
    #[ignore = "dépend du poste : service WMI local"]
    fn lecture_locale() {
        let mut link = open("localhost", "", "", r"root\cimv2", failure).unwrap();
        let rows = link.query("SELECT * FROM Win32_ComputerSystem").unwrap();
        let get = |k: &str| rows[0].0[k].clone();
        assert!(matches!(get("NumberOfLogicalProcessors"), Value::Int(n) if n > 0));
        assert!(matches!(get("TotalPhysicalMemory"), Value::Text(n) if n.parse::<u64>().unwrap() > 0));
        assert!(matches!(get("Roles"), Value::List(l) if matches!(l[0], Value::Text(_))));
        assert!(matches!(get("HypervisorPresent"), Value::Bool(_)));
        assert!(matches!(get("__PATH"), Value::Text(p) if class_of(&p) == "Win32_ComputerSystem"));
        // Plusieurs pages, et aucune ligne.
        assert!(link.query("SELECT Name FROM Win32_Service").unwrap().len() > 16);
        assert!(link.query("SELECT Name FROM Win32_Service WHERE Name='absent'").unwrap().is_empty());
        let args = [
            ("sSubKeyName", Value::Text(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion".into())),
            ("sValueName", Value::Text("CurrentBuild".into())),
        ];
        let out = link.call("StdRegProv", "GetStringValue", &args).unwrap();
        assert_eq!(out.0["ReturnValue"], Value::Int(0));
        assert!(matches!(&out.0["sValue"], Value::Text(b) if b.parse::<u32>().is_ok()));
        assert!(link.query("SELECT FROM").is_err());
        assert!(matches!(open("localhost", "", "", r"root\absent", failure), Err(Error::Other(m)) if m.contains("Hyper-V est absent")));
        // Compte explicite sur ce PC : WMI le refuse, le compte Windows courant prend le relais.
        assert!(open("localhost", "fictif", "secret-fictif", r"root\cimv2", failure).is_ok());
    }

    /// Performances de ce PC, deux lectures : toutes les classes existent et donnent des valeurs plausibles.
    #[test]
    #[ignore = "dépend du poste : service WMI local"]
    fn performances_locales() {
        use hublot_core::vitals::{Meter, Source, Windows};
        let mut w = Windows::new(Box::new(connect_system("localhost", "", "").unwrap()));
        let mut m = Meter::default();
        assert!(m.add(w.read(true).unwrap()).is_none());
        std::thread::sleep(Duration::from_secs(1));
        let t = Instant::now();
        let v = m.add(w.read(true).unwrap()).unwrap();
        println!("lecture en {:?} : {v:#?}", t.elapsed());
        assert!(v.machine.system.contains("Windows") && v.machine.cores > 0 && v.machine.uptime > 0);
        assert!(v.memory.0 > 0 && v.memory.0 < v.memory.1 && !v.volumes.is_empty() && v.disk.is_some());
        assert!(!v.flows.is_empty() && v.processes.len() > 3);
    }

    /// Une liste d'entiers arrive telle quelle dans les valeurs d'entrée, sans appeler la méthode,
    /// et la protection porte bien sur les interfaces utilisées.
    #[test]
    #[ignore = "dépend du poste : service WMI local"]
    fn liste_en_entree_et_protection() {
        let account = Account {
            host: "localhost".into(),
            namespace: r"root\cimv2",
            explain: failure,
            user: String::new(),
            password: Default::default(),
        };
        std::thread::spawn(move || unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
            let list = Value::List([0, 4, 101].map(Value::Int).to_vec());
            {
                let s = Session::open(&account).unwrap();
                let args = [("GatewayCostMetric", list.clone())];
                let input = s.arguments("Win32_NetworkAdapterConfiguration", &BSTR::from("SetGateways"), &args).unwrap().unwrap();
                assert_eq!(read(&input).unwrap().0["GatewayCostMetric"], list);
                let flags = WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY;
                let rows = s.services.ExecQuery(&BSTR::from("WQL"), &BSTR::from("SELECT Name FROM Win32_Service"), flags, None).unwrap();
                s.protect(&rows).unwrap();
                let levels = |proxy: &IUnknown| {
                    let (mut level, mut imp) = (0, 0);
                    CoQueryProxyBlanket(proxy, None, None, None, Some(&mut level), Some(&mut imp), None, None).unwrap();
                    (level, imp)
                };
                let want = (RPC_C_AUTHN_LEVEL_PKT_PRIVACY.0, RPC_C_IMP_LEVEL_IMPERSONATE.0);
                assert_eq!(levels(IUnknown::from_raw_borrowed(&s.services.as_raw()).unwrap()), want);
                assert_eq!(levels(IUnknown::from_raw_borrowed(&rows.as_raw()).unwrap()), want);
            }
            CoUninitialize();
        })
        .join()
        .unwrap();
    }
}
