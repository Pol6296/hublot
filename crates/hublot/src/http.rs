//! Envoi HTTPS vers un hyperviseur, par WinHTTP. Un certificat que Windows ne
//! reconnaît pas n'est accepté que si son empreinte est celle de la fiche ; la
//! vérification a lieu avant l'envoi des en-têtes, donc du mot de passe.
//! Aussi : lecture d'un fichier public, pour la mise à jour.
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::sync::{Arc, Mutex};

use hublot_core::hyper::{Error, Request, Response, Transport};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::GetLastError;
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::Security::Cryptography::{
    CertFreeCertificateContext, CertGetCertificateContextProperty, CryptBinaryToStringA, CryptHashPublicKeyInfo, CALG_SHA_256,
    CERT_CONTEXT, CERT_HASH_PROP_ID, CERT_SHA256_HASH_PROP_ID, CRYPT_STRING, CRYPT_STRING_BASE64, CRYPT_STRING_NOCRLF, X509_ASN_ENCODING,
};
use zeroize::Zeroizing;

/// Une réponse plus grosse n'est pas un inventaire.
const MAX_BODY: usize = 64 << 20;

struct Handle(*mut c_void);

impl Handle {
    fn new(h: *mut c_void) -> Result<Self, Error> {
        if h.is_null() {
            // SAFETY : lecture du code d'erreur du fil.
            return Err(net_error(unsafe { GetLastError() }.0));
        }
        Ok(Self(h))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY : poignée ouverte par WinHTTP, fermée une seule fois.
            let _ = unsafe { WinHttpCloseHandle(self.0) };
        }
    }
}

fn net_error(code: u32) -> Error {
    match code {
        ERROR_WINHTTP_TIMEOUT => Error::Timeout,
        ERROR_WINHTTP_NAME_NOT_RESOLVED => Error::Unreachable(tr!("nom introuvable").into()),
        ERROR_WINHTTP_CANNOT_CONNECT => Error::Unreachable(tr!("connexion refusée").into()),
        ERROR_WINHTTP_CONNECTION_ERROR => Error::Unreachable(tr!("connexion interrompue").into()),
        ERROR_WINHTTP_INVALID_SERVER_RESPONSE => Error::Unreachable(tr!("il a coupé sans réponse valable").into()),
        ERROR_WINHTTP_RESPONSE_DRAIN_OVERFLOW => Error::Unreachable(tr!("réponse trop volumineuse").into()),
        c => Error::Unreachable(tr!("erreur réseau {c}", c = c)),
    }
}

/// Code laissé par le dernier appel WinHTTP du fil.
fn last<E>(_: E) -> u32 {
    // SAFETY : lecture seule.
    unsafe { GetLastError() }.0
}

/// Ce que la vérification du certificat voit pendant l'envoi.
struct Check {
    /// Empreinte acceptée ; vide : tout certificat est refusé, on relève seulement le sien.
    pinned: String,
    seen: RefCell<Cert>,
    refused: Cell<bool>,
}

pub struct WinHttp {
    // Fermée avant `_session`, dont elle dépend.
    connect: Handle,
    _session: Handle,
    tls: bool,
    pinned: String,
    /// Windows a refusé le certificat : les envois suivants comparent l'empreinte.
    untrusted: Cell<bool>,
    thumb: RefCell<Option<String>>,
    /// Clé publique du certificat accepté par empreinte, pour le navigateur intégré.
    spki: Arc<Mutex<Option<String>>>,
}

// SAFETY : les poignées WinHTTP passent d'un fil à l'autre ; un seul les utilise à la fois.
unsafe impl Send for WinHttp {}

impl WinHttp {
    /// `base` : `https://hôte[:port]`.
    pub fn new(base: &str, pinned: Option<&str>, timeout_ms: i32, spki: Arc<Mutex<Option<String>>>) -> Result<Self, Error> {
        let (scheme, host, port) =
            hublot_core::bitwarden::origin(base).ok_or_else(|| Error::Other(tr!("Adresse invalide : {base}", base = base)))?;
        // SAFETY : chaînes UTF-16 vivantes pendant les appels, poignées vérifiées.
        unsafe {
            let session = Handle::new(WinHttpOpen(w!("Hublot"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
            WinHttpSetTimeouts(session.0, timeout_ms, timeout_ms, timeout_ms, timeout_ms).map_err(|_| net_error(0))?;
            let connect = Handle::new(WinHttpConnect(session.0, &HSTRING::from(host), port, 0))?;
            Ok(Self {
                connect,
                _session: session,
                tls: scheme == "https",
                pinned: pinned.unwrap_or_default().to_lowercase(),
                untrusted: Cell::new(false),
                thumb: RefCell::new(None),
                spki,
            })
        }
    }

    fn once(&self, r: &Request, check: Option<&Check>) -> Result<Response, u32> {
        // SAFETY : tampons et chaînes vivants pendant les appels synchrones ; `check` vit
        // plus longtemps que la requête, seule à appeler `verify`.
        unsafe {
            let flags = if self.tls { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
            let raw = WinHttpOpenRequest(
                self.connect.0,
                &HSTRING::from(r.method),
                &HSTRING::from(r.path.as_str()),
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                flags,
            );
            let mut req = Handle::new(raw).map_err(last)?;
            // Ni redirection (le mot de passe partirait ailleurs), ni cookies gardés, ni compte Windows.
            let off = WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION;
            WinHttpSetOption(Some(req.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&off.to_ne_bytes())).map_err(last)?;
            if let Some(check) = check {
                let ignore = SECURITY_FLAG_IGNORE_UNKNOWN_CA
                    | SECURITY_FLAG_IGNORE_CERT_CN_INVALID
                    | SECURITY_FLAG_IGNORE_CERT_DATE_INVALID
                    | SECURITY_FLAG_IGNORE_CERT_WRONG_USAGE;
                WinHttpSetOption(Some(req.0), WINHTTP_OPTION_SECURITY_FLAGS, Some(&ignore.to_ne_bytes())).map_err(last)?;
                let ctx = check as *const Check as usize;
                WinHttpSetOption(Some(req.0), WINHTTP_OPTION_CONTEXT_VALUE, Some(&ctx.to_ne_bytes())).map_err(last)?;
                WinHttpSetStatusCallback(req.0, Some(verify), WINHTTP_CALLBACK_STATUS_SENDING_REQUEST, 0);
            }
            let mut head = Zeroizing::new(Vec::<u16>::with_capacity(1024));
            for (k, v) in &r.headers {
                if v.contains(['\r', '\n']) {
                    return Err(ERROR_WINHTTP_INVALID_HEADER);
                }
                head.extend(k.encode_utf16().chain(": ".encode_utf16()).chain(v.encode_utf16()).chain("\r\n".encode_utf16()));
            }
            let body = r.body.as_bytes();
            let head = (!head.is_empty()).then_some(head.as_slice());
            let data = (!body.is_empty()).then_some(body.as_ptr().cast());
            let ctx = check.map_or(0, |c| c as *const Check as usize);
            let sent = WinHttpSendRequest(req.0, head, data, body.len() as u32, body.len() as u32, ctx).map_err(last);
            if check.is_some_and(|c| c.refused.get()) {
                // La requête a été fermée par `verify`.
                req.0 = std::ptr::null_mut();
                return Err(ERROR_WINHTTP_SECURE_FAILURE);
            }
            sent?;
            WinHttpReceiveResponse(req.0, std::ptr::null_mut()).map_err(last)?;
            if self.tls && self.thumb.borrow().is_none() {
                *self.thumb.borrow_mut() = cert_hashes(req.0).map(|c| c.sha1);
            }
            let status = header(&req, WINHTTP_QUERY_STATUS_CODE, None).and_then(|s| s.parse().ok()).unwrap_or(0);
            let reason = header(&req, WINHTTP_QUERY_STATUS_TEXT, None).unwrap_or_default();
            let mut cookies = Vec::new();
            let mut index = 0;
            while let Some(c) = header(&req, WINHTTP_QUERY_SET_COOKIE, Some(&mut index)) {
                cookies.push(Zeroizing::new(c));
            }
            let headers = [("X-Auth-Token", w!("X-Auth-Token")), ("Location", w!("Location"))]
                .into_iter()
                .filter_map(|(name, wide)| Some((name, Zeroizing::new(header_named(&req, WINHTTP_QUERY_CUSTOM, wide, None)?))))
                .collect();
            let mut out = Zeroizing::new(Vec::with_capacity(1 << 16));
            let mut chunk = Zeroizing::new(vec![0u8; 1 << 14]);
            loop {
                let mut read = 0;
                WinHttpReadData(req.0, chunk.as_mut_ptr().cast(), chunk.len() as u32, &mut read).map_err(last)?;
                if read == 0 {
                    break;
                }
                out.extend_from_slice(&chunk[..read as usize]);
                if out.len() > MAX_BODY {
                    return Err(ERROR_WINHTTP_RESPONSE_DRAIN_OVERFLOW);
                }
            }
            Ok(Response { status, reason, cookies, headers, body: Zeroizing::new(String::from_utf8_lossy(&out).into_owned()) })
        }
    }
}

/// Fichier public en HTTPS, lu morceau par morceau. Redirections suivies, jamais vers
/// du HTTP ; un certificat que Windows ne reconnaît pas est refusé. Ni compte ni cookie.
/// `sink` renvoie `false` pour arrêter. Renvoie le code HTTP ; `sink` ne voit qu'un 200.
pub fn read_public(url: &str, timeout_ms: i32, mut sink: impl FnMut(&[u8]) -> bool) -> Result<u32, Error> {
    let http = WinHttp::new(url, None, timeout_ms, Default::default())?;
    let path = url.splitn(4, '/').nth(3).unwrap_or_default();
    // SAFETY : tampons et chaînes vivants pendant les appels synchrones, poignées vérifiées.
    unsafe {
        let flags = if http.tls { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
        let req = Handle::new(WinHttpOpenRequest(
            http.connect.0,
            w!("GET"),
            &HSTRING::from(format!("/{path}")),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        ))?;
        let fail = |e: windows::core::Error| match last(e) {
            ERROR_WINHTTP_SECURE_FAILURE => Error::Other(tr!("son certificat n'est pas reconnu par Windows").into()),
            c => net_error(c),
        };
        let off = WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION;
        WinHttpSetOption(Some(req.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&off.to_ne_bytes())).map_err(fail)?;
        WinHttpSendRequest(req.0, None, None, 0, 0, 0).map_err(fail)?;
        WinHttpReceiveResponse(req.0, std::ptr::null_mut()).map_err(fail)?;
        let status = header(&req, WINHTTP_QUERY_STATUS_CODE, None).and_then(|s| s.parse().ok()).unwrap_or(0);
        if status != 200 {
            return Ok(status);
        }
        let mut chunk = vec![0u8; 1 << 16];
        loop {
            let mut read = 0;
            WinHttpReadData(req.0, chunk.as_mut_ptr().cast(), chunk.len() as u32, &mut read).map_err(fail)?;
            if read == 0 || !sink(&chunk[..read as usize]) {
                return Ok(status);
            }
        }
    }
}

/// En-tête de la réponse ; `index` avance d'un `Set-Cookie` à l'autre.
fn header(req: &Handle, what: u32, index: Option<&mut u32>) -> Option<String> {
    header_named(req, what, PCWSTR::null(), index)
}

/// `name` : en-tête cherché, avec `WINHTTP_QUERY_CUSTOM`.
fn header_named(req: &Handle, what: u32, name: PCWSTR, index: Option<&mut u32>) -> Option<String> {
    let index = index.map_or(std::ptr::null_mut(), |i| i as *mut u32);
    let mut size = 0u32;
    // SAFETY : premier appel pour la taille, second dans un tampon de cette taille.
    unsafe {
        let _ = WinHttpQueryHeaders(req.0, what, name, None, &mut size, index);
        if size == 0 {
            return None;
        }
        let mut buf = vec![0u16; size as usize / 2 + 1];
        WinHttpQueryHeaders(req.0, what, name, Some(buf.as_mut_ptr().cast()), &mut size, index).ok()?;
        Some(String::from_utf16_lossy(&buf[..size as usize / 2]))
    }
}

/// Empreintes du certificat présenté.
#[derive(Default)]
struct Cert {
    /// `aabb…`
    sha256: String,
    /// `AA:BB:…`
    sha1: String,
    /// SHA-256 de la clé publique, en base64 (format attendu par Chromium).
    spki: String,
    /// Fin de validité (secondes Unix).
    expires: u64,
}

/// SHA-256 de la clé publique, en base64.
unsafe fn spki_hash(cert: *const CERT_CONTEXT) -> Option<String> {
    let info = (*cert).pCertInfo.as_ref()?;
    let (mut hash, mut len) = ([0u8; 32], 32u32);
    CryptHashPublicKeyInfo(None, CALG_SHA_256, 0, X509_ASN_ENCODING, &info.SubjectPublicKeyInfo, Some(hash.as_mut_ptr()), &mut len).ok()?;
    let (mut text, mut size) = ([0u8; 64], 64u32);
    let flags = CRYPT_STRING(CRYPT_STRING_BASE64.0 | CRYPT_STRING_NOCRLF);
    CryptBinaryToStringA(&hash, flags, Some(windows::core::PSTR(text.as_mut_ptr())), &mut size).ok().ok()?;
    String::from_utf8(text[..size as usize].to_vec()).ok()
}

unsafe fn cert_hashes(req: *mut c_void) -> Option<Cert> {
    let mut cert: *mut CERT_CONTEXT = std::ptr::null_mut();
    let mut size = std::mem::size_of::<*mut CERT_CONTEXT>() as u32;
    WinHttpQueryOption(req, WINHTTP_OPTION_SERVER_CERT_CONTEXT, Some((&raw mut cert).cast()), &mut size).ok()?;
    if cert.is_null() {
        return None;
    }
    let hash = |prop: u32| {
        let mut buf = [0u8; 32];
        let mut len = 32u32;
        CertGetCertificateContextProperty(cert, prop, Some(buf.as_mut_ptr().cast()), &mut len).ok()?;
        Some(buf[..len as usize].to_vec())
    };
    let (sha256, sha1) = (hash(CERT_SHA256_HASH_PROP_ID), hash(CERT_HASH_PROP_ID));
    let spki = spki_hash(cert).unwrap_or_default();
    // Date Windows : centaines de nanosecondes depuis 1601.
    let end = (*cert).pCertInfo.as_ref().map_or(0, |i| u64::from(i.NotAfter.dwHighDateTime) << 32 | u64::from(i.NotAfter.dwLowDateTime));
    let expires = (end / 10_000_000).saturating_sub(11_644_473_600);
    let _ = CertFreeCertificateContext(Some(cert));
    let hex = sha256?.iter().map(|b| format!("{b:02x}")).collect();
    let sha1 = sha1?.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(":");
    Some(Cert { sha256: hex, sha1, spki, expires })
}

/// Appelée par WinHTTP, liaison chiffrée établie et rien encore envoyé : une
/// empreinte différente ferme la requête.
unsafe extern "system" fn verify(req: *mut c_void, ctx: usize, status: u32, _: *mut c_void, _: u32) {
    if status != WINHTTP_CALLBACK_STATUS_SENDING_REQUEST || ctx == 0 {
        return;
    }
    let check = &*(ctx as *const Check);
    if check.refused.get() {
        return;
    }
    let cert = cert_hashes(req).unwrap_or_default();
    let same = !cert.sha256.is_empty() && cert.sha256 == check.pinned;
    check.seen.replace(cert);
    if !same {
        check.refused.set(true);
        let _ = WinHttpCloseHandle(req);
    }
}

/// Clé publique du certificat de `base`, si Windows ne le reconnaît pas ; rien
/// n'est envoyé à un site dont le certificat est refusé.
pub fn untrusted_key(base: &str) -> Option<String> {
    let http = WinHttp::new(base, None, 10_000, Default::default()).ok()?;
    let r = Request { method: "GET", path: "/".into(), headers: Vec::new(), body: Default::default() };
    if !matches!(http.once(&r, None), Err(ERROR_WINHTTP_SECURE_FAILURE)) {
        return None;
    }
    let check = Check { pinned: String::new(), seen: Default::default(), refused: Cell::new(false) };
    let _ = http.once(&r, Some(&check));
    Some(check.seen.take().spki).filter(|k| !k.is_empty())
}

/// Fin de validité du certificat de `base`. La liaison est coupée dès qu'il est lu : rien n'est demandé au site.
pub fn cert_expiry(base: &str) -> Option<u64> {
    let http = WinHttp::new(base, None, 10_000, Default::default()).ok()?;
    let r = Request { method: "GET", path: "/".into(), headers: Vec::new(), body: Default::default() };
    let check = Check { pinned: String::new(), seen: Default::default(), refused: Cell::new(false) };
    let _ = http.once(&r, Some(&check));
    Some(check.seen.take().expires).filter(|e| *e > 0)
}

impl Transport for WinHttp {
    fn send(&self, r: &Request) -> Result<Response, Error> {
        if !self.untrusted.get() {
            match self.once(r, None) {
                // Certificat refusé pendant la négociation : rien n'est parti.
                Err(ERROR_WINHTTP_SECURE_FAILURE) if self.tls => self.untrusted.set(true),
                other => return other.map_err(net_error),
            }
        }
        let check = Check { pinned: self.pinned.clone(), seen: Default::default(), refused: Cell::new(false) };
        let sent = self.once(r, Some(&check));
        let seen = check.seen.take();
        if check.refused.get() && !seen.sha256.is_empty() {
            let sha = seen.sha256;
            return Err(if self.pinned.is_empty() { Error::Certificate(sha) } else { Error::CertificateChanged(sha) });
        }
        if let Ok(mut s) = self.spki.lock() {
            *s = Some(seen.spki).filter(|k| !k.is_empty() && !check.refused.get());
        }
        sent.map_err(|c| match c {
            ERROR_WINHTTP_SECURE_FAILURE => Error::Unreachable(tr!("liaison chiffrée impossible").into()),
            c => net_error(c),
        })
    }

    fn thumbprint(&self) -> Option<String> {
        self.thumb.borrow().clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn http(url: &str, pinned: Option<&str>, ms: i32) -> WinHttp {
        WinHttp::new(url, pinned, ms, Default::default()).unwrap()
    }

    fn get(path: &str) -> Request {
        Request { method: "GET", path: path.into(), headers: vec![("X-Essai", Zeroizing::new("s3cret".into()))], body: Default::default() }
    }

    /// Serveur HTTP sans chiffrement : répond `reply` et rend ce qu'il a reçu.
    fn serve(reply: &'static str) -> (String, std::thread::JoinHandle<String>) {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        let t = std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let mut got = Vec::new();
            let mut buf = [0u8; 4096];
            while !got.windows(4).any(|w| w == b"\r\n\r\n") {
                let n = s.read(&mut buf).unwrap();
                if n == 0 {
                    break;
                }
                got.extend_from_slice(&buf[..n]);
            }
            s.write_all(reply.as_bytes()).unwrap();
            String::from_utf8_lossy(&got).into_owned()
        });
        (url, t)
    }

    #[test]
    fn reponse_complete() {
        let (url, t) = serve("HTTP/1.1 403 Permission check failed\r\nSet-Cookie: a=1; Path=/\r\nSet-Cookie: b=2\r\nContent-Length: 4\r\nConnection: close\r\n\r\nvoil");
        let r = http(&url, None, 3000).send(&get("/x?y=1")).unwrap();
        assert_eq!((r.status, r.reason.as_str(), r.body.as_str()), (403, "Permission check failed", "voil"));
        assert_eq!(r.cookies.iter().map(|c| c.as_str()).collect::<Vec<_>>(), ["a=1; Path=/", "b=2"]);
        let got = t.join().unwrap();
        assert!(got.starts_with("GET /x?y=1 HTTP/1.1\r\n") && got.contains("X-Essai: s3cret"));
    }

    #[test]
    fn redirection_jamais_suivie() {
        let (url, t) = serve("HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        assert_eq!(http(&url, None, 3000).send(&get("/")).unwrap().status, 302);
        t.join().unwrap();
    }

    #[test]
    fn fichier_public_lu_par_morceaux() {
        let (url, t) = serve("HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nabcde");
        let mut got = Vec::new();
        let status = read_public(&format!("{url}/a/b.exe"), 3000, |c| {
            got.extend_from_slice(c);
            true
        });
        assert_eq!((status, got.as_slice()), (Ok(200), &b"abcde"[..]));
        assert!(t.join().unwrap().starts_with("GET /a/b.exe HTTP/1.1\r\n"));
        // Une page d'erreur n'est jamais prise pour le fichier.
        let (url, t) = serve("HTTP/1.1 404 Not Found\r\nContent-Length: 3\r\nConnection: close\r\n\r\nnon");
        assert_eq!(read_public(&url, 3000, |_| panic!("corps d'erreur transmis")), Ok(404));
        t.join().unwrap();
        // Coupé avant la fin : une erreur, ou un fichier que sa taille trahira.
        let (url, t) = serve("HTTP/1.1 200 OK\r\nContent-Length: 9\r\nConnection: close\r\n\r\nabc");
        let mut n = 0;
        let cut = read_public(&url, 3000, |c| {
            n += c.len();
            true
        });
        assert!(cut.is_err() || n == 3, "{cut:?}");
        t.join().unwrap();
        assert!(matches!(read_public("http://127.0.0.1:1", 3000, |_| true), Err(Error::Unreachable(_))));
    }

    #[test]
    fn serveur_muet_ou_absent() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        assert_eq!(http(&url, None, 300).send(&get("/")).err(), Some(Error::Timeout));
        drop(l);
        assert!(matches!(http(&url, None, 3000).send(&get("/")), Err(Error::Unreachable(_))));
    }

    #[test]
    fn en_tete_injecte_refuse() {
        let r = Request { headers: vec![("A", Zeroizing::new("b\r\nC: d".into()))], ..get("/") };
        assert!(http("http://127.0.0.1:1", None, 300).send(&r).is_err());
    }

    /// `HUBLOT_TLS_TEST=https://127.0.0.1:port` : serveur au certificat auto-signé qui
    /// rend le nombre de requêtes reçues dans son corps.
    #[test]
    #[ignore = "demande un serveur HTTPS auto-signé local"]
    fn certificat_verifie_avant_l_envoi() {
        let url = std::env::var("HUBLOT_TLS_TEST").unwrap();
        let first = http(&url, None, 3000).send(&get("/compte")).map(|r| r.status);
        let Err(Error::Certificate(sha)) = first else { panic!("certificat inconnu : {first:?}") };
        assert_eq!(sha.len(), 64);
        let wrong = "0".repeat(64);
        let e = http(&url, Some(&wrong), 3000).send(&get("/compte")).err();
        assert_eq!(e, Some(Error::CertificateChanged(sha.clone())));
        let c = http(&url, Some(&sha), 3000);
        assert_eq!(c.send(&get("/compte")).unwrap().body.as_str(), "1", "les deux refus n'ont rien envoyé");
        assert_eq!(c.send(&get("/compte")).unwrap().body.as_str(), "2");
        assert_eq!(c.thumbprint().unwrap().len(), 59);
        assert_eq!(c.spki.lock().unwrap().as_ref().unwrap().len(), 44);
    }
}
