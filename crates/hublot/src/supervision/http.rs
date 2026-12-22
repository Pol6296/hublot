//! Envoi HTTP de la supervision, par WinHTTP : aucune redirection suivie, aucun
//! identifiant Windows ni cookie envoyé, durée et taille bornées.
use std::time::{Duration, Instant};

use hublot_core::supervision::{Failure, Request, Response, Transport, Verb};
use windows::core::{Error, HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::*;
use zeroize::Zeroize;

/// Délai de chaque étape (adresse, connexion, envoi, réponse), en millisecondes.
/// WinHTTP l'arrondit au-dessus : 8 s donnent environ 10 s.
const STEP: i32 = 8_000;
/// Délai de l'échange complet, contrôlé entre deux lectures.
const TOTAL: Duration = Duration::from_secs(30);
const MAX_BYTES: usize = 32 << 20;

/// Poignée WinHTTP refermée quoi qu'il arrive.
struct Handle(*mut core::ffi::c_void);

impl Handle {
    fn new(h: *mut core::ffi::c_void) -> Result<Self, Failure> {
        if h.is_null() {
            return Err(failure(&Error::from_thread()));
        }
        Ok(Self(h))
    }

    fn option(&self, option: u32, value: u32) -> Result<(), Failure> {
        // SAFETY : poignée valide, valeur de 4 octets copiée pendant l'appel.
        unsafe { WinHttpSetOption(Some(self.0), option, Some(&value.to_ne_bytes())) }.map_err(|e| failure(&e))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY : poignée valide, créée par `new` et fermée une seule fois.
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn failure(e: &Error) -> Failure {
    match (e.code().0 & 0xFFFF) as u32 {
        ERROR_WINHTTP_TIMEOUT => Failure::Timeout,
        ERROR_WINHTTP_SECURE_FAILURE
        | ERROR_WINHTTP_SECURE_CERT_DATE_INVALID
        | ERROR_WINHTTP_SECURE_CERT_CN_INVALID
        | ERROR_WINHTTP_SECURE_INVALID_CA
        | ERROR_WINHTTP_SECURE_INVALID_CERT
        | ERROR_WINHTTP_SECURE_CERT_WRONG_USAGE
        | ERROR_WINHTTP_SECURE_CERT_REVOKED
        | ERROR_WINHTTP_CLIENT_AUTH_CERT_NEEDED => Failure::Certificate,
        // Dont ERROR_WINHTTP_INVALID_SERVER_RESPONSE : connexion coupée avant toute réponse.
        _ => Failure::Unreachable,
    }
}

/// `http(s)://hôte[:port]/chemin` → (sûr, hôte, port, chemin).
fn split(url: &str) -> Option<(bool, &str, u16, &str)> {
    let (scheme, rest) = url.split_once("://")?;
    let secure = match scheme {
        "https" => true,
        "http" => false,
        _ => return None,
    };
    let at = rest.find('/').unwrap_or(rest.len());
    let (authority, path) = rest.split_at(at);
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) if !p.ends_with(']') => (h, p.parse().ok()?),
        _ => (authority, if secure { 443 } else { 80 }),
    };
    (!host.is_empty()).then_some((secure, host, port, if path.is_empty() { "/" } else { path }))
}

pub struct WinHttp;

impl Transport for WinHttp {
    fn send(&self, r: &Request) -> Result<Response, Failure> {
        send(r, STEP)
    }
}

fn send(r: &Request, step: i32) -> Result<Response, Failure> {
    let started = Instant::now();
    let (secure, host, port, path) = split(&r.url).ok_or(Failure::Unreachable)?;
    let verb = HSTRING::from(match r.verb {
        Verb::Get => "GET",
        Verb::Post => "POST",
    });
    let win = |e: Error| failure(&e);
    // SAFETY : les poignées vivent jusqu'à la fin du bloc et les tampons pendant chaque appel.
    unsafe {
        let agent = HSTRING::from("Hublot");
        let session = Handle::new(WinHttpOpen(&agent, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
        WinHttpSetTimeouts(session.0, step, step, step, step).map_err(win)?;
        let server = Handle::new(WinHttpConnect(session.0, &HSTRING::from(host), port, 0))?;
        let flags = if secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
        let path = HSTRING::from(path);
        let request = Handle::new(WinHttpOpenRequest(server.0, &verb, &path, PCWSTR::null(), PCWSTR::null(), std::ptr::null(), flags))?;
        request
            .option(WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION)?;
        if secure && r.accept_invalid_cert {
            let ignore = SECURITY_FLAG_IGNORE_UNKNOWN_CA
                | SECURITY_FLAG_IGNORE_CERT_CN_INVALID
                | SECURITY_FLAG_IGNORE_CERT_DATE_INVALID
                | SECURITY_FLAG_IGNORE_CERT_WRONG_USAGE;
            request.option(WINHTTP_OPTION_SECURITY_FLAGS, ignore)?;
        }
        let mut headers: Vec<u16> = "Accept: application/json\r\n".encode_utf16().collect();
        if r.verb == Verb::Post {
            headers.extend("Content-Type: application/json-rpc\r\n".encode_utf16());
        }
        if let Some(t) = r.token {
            headers.extend("Authorization: Bearer ".encode_utf16());
            headers.extend(t.expose().encode_utf16());
            headers.extend("\r\n".encode_utf16());
        }
        let body = (!r.body.is_empty()).then_some(r.body.as_ptr().cast());
        let len = r.body.len() as u32;
        let sent = WinHttpSendRequest(request.0, Some(&headers), body, len, len, 0);
        headers.zeroize();
        sent.map_err(win)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(win)?;
        let (mut status, mut size) = (0u32, size_of::<u32>() as u32);
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut status).cast()),
            &mut size,
            std::ptr::null_mut(),
        )
        .map_err(win)?;
        if (300..400).contains(&status) {
            return Err(Failure::Redirected);
        }
        let (mut body, mut chunk) = (Vec::new(), vec![0u8; 64 << 10]);
        loop {
            let mut read = 0;
            WinHttpReadData(request.0, chunk.as_mut_ptr().cast(), chunk.len() as u32, &mut read).map_err(win)?;
            if read == 0 {
                return Ok(Response { status: status as u16, body });
            }
            body.extend_from_slice(&chunk[..read as usize]);
            if body.len() > MAX_BYTES {
                return Err(Failure::TooLarge);
            }
            if started.elapsed() > TOTAL {
                return Err(Failure::Timeout);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hublot_core::supervision::Token;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// Sert une seule réponse et renvoie la requête reçue.
    fn serve(reply: &'static [u8], wait: Duration) -> (String, std::thread::JoinHandle<String>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}/api", l.local_addr().unwrap().port());
        let t = std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            s.set_read_timeout(Some(Duration::from_millis(300))).unwrap();
            let (mut got, mut buf) = (Vec::new(), [0u8; 4096]);
            while let Ok(n) = s.read(&mut buf) {
                if n == 0 {
                    break;
                }
                got.extend_from_slice(&buf[..n]);
            }
            std::thread::sleep(wait);
            let _ = s.write_all(reply);
            String::from_utf8_lossy(&got).into_owned()
        });
        (url, t)
    }

    fn get(url: String, token: Option<&Token>) -> Result<Response, Failure> {
        WinHttp.send(&Request { verb: Verb::Get, url, token, body: vec![], accept_invalid_cert: false })
    }

    #[test]
    fn adresse_decoupee() {
        assert_eq!(split("https://z.test/api?q=1"), Some((true, "z.test", 443, "/api?q=1")));
        assert_eq!(split("http://192.0.2.1:8080"), Some((false, "192.0.2.1", 8080, "/")));
        assert_eq!(split("https://[2001:db8::1]:444/x"), Some((true, "[2001:db8::1]", 444, "/x")));
        assert_eq!(split("https://[2001:db8::1]/x"), Some((true, "[2001:db8::1]", 443, "/x")));
        assert_eq!(split("ftp://x/"), None);
    }

    #[test]
    fn jeton_dans_l_en_tete_et_corps_envoye() {
        let token = Token::new("jeton-fictif").unwrap();
        let (url, t) = serve(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}", Duration::ZERO);
        let r = Request { verb: Verb::Post, url, token: Some(&token), body: b"{\"a\":1}".to_vec(), accept_invalid_cert: false };
        assert_eq!(WinHttp.send(&r), Ok(Response { status: 200, body: b"{}".to_vec() }));
        let got = t.join().unwrap();
        assert!(got.starts_with("POST /api HTTP/1.1\r\n") && got.ends_with("{\"a\":1}"), "{got}");
        assert!(got.contains("Authorization: Bearer jeton-fictif\r\n") && got.contains("application/json-rpc"), "{got}");
    }

    #[test]
    fn redirection_refusee_et_code_transmis() {
        let (url, t) =
            serve(b"HTTP/1.1 302 Found\r\nLocation: http://192.0.2.9/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", Duration::ZERO);
        assert_eq!(get(url, None), Err(Failure::Redirected));
        t.join().unwrap();
        // 401 avec NTLM : rien n'est rejoué avec le compte Windows.
        let ntlm = b"HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: NTLM\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        let (url, t) = serve(ntlm, Duration::ZERO);
        assert_eq!(get(url, None).map(|r| r.status), Ok(401));
        t.join().unwrap();
    }

    #[test]
    fn serveur_absent_lent_ou_muet() {
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        assert_eq!(get(format!("http://127.0.0.1:{port}/"), None), Err(Failure::Unreachable));
        let (url, _t) = serve(b"", Duration::from_secs(20));
        let started = Instant::now();
        let r = Request { verb: Verb::Get, url, token: None, body: vec![], accept_invalid_cert: false };
        assert_eq!(send(&r, 1_000), Err(Failure::Timeout));
        // Windows arrondit les délais et cherche d'abord un proxy : la marge est large.
        assert!(started.elapsed() < Duration::from_secs(15));
    }
}
