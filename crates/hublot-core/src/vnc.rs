//! Client VNC interne (RFB 3.3 à 3.8) : image, souris, clavier, presse-papiers.
//! Encodages Raw, CopyRect et Zlib ; authentification « aucune » ou mot de passe VNC.
//!
//! VNC ne chiffre pas la session : à réserver au réseau local ou à un VPN.

use std::io::{BufReader, Read, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{bail, Context, Result};
use des::cipher::{BlockCipherEncrypt, KeyInit};
use zeroize::Zeroizing;

/// Rappel appelé quand l'image ou l'état change.
pub type Notify = Arc<dyn Fn() + Send + Sync>;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Souris et clavier partent du fil de l'interface : un serveur bloqué ne doit pas la figer.
const WRITE_TIMEOUT: Duration = Duration::from_secs(3);
/// Bornes sur ce qu'annonce le serveur, qui n'est pas de confiance.
const MAX_PIXELS: usize = 8192 * 8192;
const MAX_TEXT: usize = 1 << 20;

const RAW: i32 = 0;
const COPY_RECT: i32 = 1;
const ZLIB: i32 = 6;
const DESKTOP_SIZE: i32 = -223;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Connecting,
    /// Le serveur exige un mot de passe (absent ou refusé).
    NeedPassword {
        refused: bool,
    },
    Ready,
    Closed,
    Failed(String),
}

/// Image du bureau distant, en RGBA.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
    /// Augmente à chaque mise à jour.
    pub version: u64,
}

impl Frame {
    fn resize(&mut self, width: usize, height: usize) -> Result<()> {
        if width == 0 || height == 0 || width * height > MAX_PIXELS {
            bail!(tr!("taille d'écran refusée : {width} × {height}", width = width, height = height));
        }
        self.width = width;
        self.height = height;
        self.rgba = [0, 0, 0, 255].repeat(width * height);
        self.version += 1;
        Ok(())
    }

    fn check(&self, x: usize, y: usize, w: usize, h: usize) -> Result<()> {
        if x + w > self.width || y + h > self.height {
            bail!(tr!("rectangle hors de l'écran"));
        }
        Ok(())
    }

    /// Pixels reçus en BGRX (format demandé au serveur).
    fn blit(&mut self, x: usize, y: usize, w: usize, bgrx: &[u8]) {
        for (row, line) in bgrx.chunks_exact(w * 4).enumerate() {
            let at = ((y + row) * self.width + x) * 4;
            for (dst, src) in self.rgba[at..at + w * 4].as_chunks_mut::<4>().0.iter_mut().zip(line.as_chunks::<4>().0) {
                dst.copy_from_slice(&[src[2], src[1], src[0], 255]);
            }
        }
    }

    fn copy(&mut self, sx: usize, sy: usize, x: usize, y: usize, w: usize, h: usize) {
        let row = |r: usize, cx: usize| (r * self.width + cx) * 4;
        // Zones superposées : l'ordre des lignes évite d'écraser la source.
        let mut lines: Vec<usize> = (0..h).collect();
        if y > sy {
            lines.reverse();
        }
        for l in lines {
            let (from, to) = (row(sy + l, sx), row(y + l, x));
            self.rgba.copy_within(from..from + w * 4, to);
        }
    }
}

struct Shared {
    status: Mutex<Status>,
    frame: Mutex<Frame>,
    clipboard: Mutex<Option<String>>,
    /// Socket d'écriture, une fois la connexion prête.
    out: Mutex<Option<TcpStream>>,
    stop: std::sync::atomic::AtomicBool,
    notify: Notify,
}

impl Shared {
    fn set(&self, s: Status) {
        *self.status.lock().unwrap() = s;
        (self.notify)();
    }
    fn send(&self, bytes: &[u8]) {
        if let Some(s) = self.out.lock().unwrap().as_mut() {
            // Message coupé en route : le flux n'est plus lisible, on ferme.
            if s.write_all(bytes).is_err() {
                let _ = s.shutdown(Shutdown::Both);
            }
        }
    }
}

/// Connexion VNC vivante ; la lâcher la ferme.
pub struct VncClient {
    shared: Arc<Shared>,
}

impl Drop for VncClient {
    fn drop(&mut self) {
        self.shared.stop.store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some(s) = self.shared.out.lock().unwrap().take() {
            let _ = s.shutdown(Shutdown::Both);
        }
    }
}

impl VncClient {
    pub fn connect(host: &str, port: u16, password: Option<Zeroizing<String>>, notify: Notify) -> Self {
        let shared = Arc::new(Shared {
            status: Mutex::new(Status::Connecting),
            frame: Mutex::default(),
            clipboard: Mutex::default(),
            out: Mutex::default(),
            stop: Default::default(),
            notify,
        });
        let (s, host) = (shared.clone(), host.to_string());
        std::thread::spawn(move || {
            let end = match run(&host, port, password.filter(|p| !p.is_empty()), &s) {
                Ok(Some(end)) => end,
                Ok(None) => Status::Closed,
                Err(e) if *s.status.lock().unwrap() == Status::Ready && e.downcast_ref::<std::io::Error>().is_some() => Status::Closed,
                Err(e) => Status::Failed(format!("{e:#}")),
            };
            s.out.lock().unwrap().take();
            s.set(end);
        });
        Self { shared }
    }

    pub fn status(&self) -> Status {
        self.shared.status.lock().unwrap().clone()
    }

    /// Donne l'image à `f` si elle a changé depuis `seen`.
    pub fn frame<T>(&self, seen: u64, f: impl FnOnce(&Frame) -> T) -> Option<T> {
        let frame = self.shared.frame.lock().unwrap();
        (frame.version != seen && frame.width > 0).then(|| f(&frame))
    }

    /// Texte copié sur le bureau distant depuis le dernier appel.
    pub fn take_clipboard(&self) -> Option<String> {
        self.shared.clipboard.lock().unwrap().take()
    }

    /// Souris : bit 0 gauche, 1 milieu, 2 droit, 3 molette haut, 4 molette bas.
    pub fn pointer(&self, x: u16, y: u16, buttons: u8) {
        let mut m = vec![5, buttons];
        m.extend(x.to_be_bytes());
        m.extend(y.to_be_bytes());
        self.shared.send(&m);
    }

    /// Touche par code X11 (« keysym »).
    pub fn key(&self, keysym: u32, down: bool) {
        let mut m = vec![4, down as u8, 0, 0];
        m.extend(keysym.to_be_bytes());
        self.shared.send(&m);
    }

    pub fn set_clipboard(&self, text: &str) {
        let latin: Vec<u8> = text.chars().filter(|c| *c != '\r').map(|c| u8::try_from(c as u32).unwrap_or(b'?')).collect();
        let mut m = vec![6, 0, 0, 0];
        m.extend((latin.len() as u32).to_be_bytes());
        m.extend(latin);
        self.shared.send(&m);
    }
}

/// Code X11 d'un caractère : Latin-1 tel quel, le reste en Unicode.
pub fn keysym(c: char) -> u32 {
    match c as u32 {
        n @ (0x20..=0x7e | 0xa0..=0xff) => n,
        n => 0x0100_0000 | n,
    }
}

/// Réponse au défi VNC : DES, bits de chaque octet de la clé inversés.
fn vnc_auth(password: &str, challenge: &[u8; 16]) -> [u8; 16] {
    let mut key = Zeroizing::new([0u8; 8]);
    for (k, c) in key.iter_mut().zip(password.chars()) {
        *k = u8::try_from(c as u32).unwrap_or(b'?').reverse_bits();
    }
    let des = des::Des::new(&(*key).into());
    let mut out = *challenge;
    for block in out.as_chunks_mut::<8>().0 {
        des.encrypt_block(block.into());
    }
    out
}

struct Reader(BufReader<TcpStream>);

impl Reader {
    fn bytes(&mut self, n: usize) -> std::io::Result<Vec<u8>> {
        let mut v = vec![0; n];
        self.0.read_exact(&mut v)?;
        Ok(v)
    }
    fn array<const N: usize>(&mut self) -> std::io::Result<[u8; N]> {
        let mut v = [0; N];
        self.0.read_exact(&mut v)?;
        Ok(v)
    }
    fn u8(&mut self) -> std::io::Result<u8> {
        Ok(self.array::<1>()?[0])
    }
    fn u16(&mut self) -> std::io::Result<usize> {
        Ok(u16::from_be_bytes(self.array()?) as usize)
    }
    fn u32(&mut self) -> std::io::Result<u32> {
        Ok(u32::from_be_bytes(self.array()?))
    }
    fn text(&mut self) -> Result<String> {
        let n = self.u32()? as usize;
        if n > MAX_TEXT {
            bail!(tr!("texte trop long annoncé par le serveur"));
        }
        Ok(self.bytes(n)?.into_iter().map(char::from).collect())
    }
}

/// `Some` = fin décidée pendant l'authentification.
fn run(host: &str, port: u16, password: Option<Zeroizing<String>>, shared: &Shared) -> Result<Option<Status>> {
    let addrs = (host, port).to_socket_addrs().with_context(|| tr!("adresse de {host}", host = host))?;
    let mut last = None;
    let stream =
        addrs.into_iter().find_map(|a| TcpStream::connect_timeout(&a, CONNECT_TIMEOUT).map_err(|e| last = Some(e)).ok()).with_context(
            || tr!("connexion à {host}:{port}{}", last.map(|e| format!(" : {e}")).unwrap_or_default(), host = host, port = port),
        )?;
    let _ = stream.set_nodelay(true);
    stream.set_read_timeout(Some(CONNECT_TIMEOUT))?;
    stream.set_write_timeout(Some(WRITE_TIMEOUT))?;
    let mut w = stream.try_clone()?;
    let mut r = Reader(BufReader::with_capacity(1 << 16, stream));

    let hello = r.array::<12>().context(tr!("ce port ne parle pas VNC"))?;
    if !hello.starts_with(b"RFB ") {
        bail!(tr!("ce port ne parle pas VNC"));
    }
    let minor = std::str::from_utf8(&hello[8..11]).ok().and_then(|m| m.parse::<u32>().ok()).unwrap_or(3);
    let minor = match minor {
        0..=6 => 3,
        7 => 7,
        _ => 8,
    };
    w.write_all(format!("RFB 003.00{minor}\n").as_bytes())?;
    let kind = if minor == 3 {
        r.u32()? as u8
    } else {
        let n = r.u8()? as usize;
        let kinds = r.bytes(n)?;
        let kind = match (kinds.contains(&2), kinds.contains(&1)) {
            (_, true) => 1,
            (true, _) => 2,
            _ if n == 0 => 0,
            _ => bail!(tr!("authentification VNC non gérée (types {kinds})", kinds = format_args!("{kinds:?}"))),
        };
        if kind != 0 {
            w.write_all(&[kind])?;
        }
        kind
    };
    match kind {
        0 => bail!(tr!("connexion refusée par le serveur : {}", r.text()?)),
        1 => {}
        2 => {
            let Some(pw) = password else { return Ok(Some(Status::NeedPassword { refused: false })) };
            let challenge = r.array::<16>()?;
            w.write_all(&vnc_auth(&pw, &challenge))?;
        }
        k => bail!(tr!("authentification VNC non gérée (type {k})", k = k)),
    }
    if (kind == 2 || minor == 8) && r.u32()? != 0 {
        if kind == 2 {
            return Ok(Some(Status::NeedPassword { refused: true }));
        }
        bail!(tr!("connexion refusée par le serveur"));
    }

    w.write_all(&[1])?; // Session partagée : ne déconnecte personne.
    let (width, height) = (r.u16()?, r.u16()?);
    r.bytes(16)?;
    r.text()?;
    shared.frame.lock().unwrap().resize(width, height)?;
    // 32 bits, petit-boutiste, rouge en 16, vert en 8, bleu en 0.
    w.write_all(&[0, 0, 0, 0, 32, 24, 0, 1, 0, 255, 0, 255, 0, 255, 16, 8, 0, 0, 0, 0])?;
    let encodings = [ZLIB, COPY_RECT, RAW, DESKTOP_SIZE];
    let mut m = vec![2, 0];
    m.extend((encodings.len() as u16).to_be_bytes());
    encodings.iter().for_each(|e| m.extend(e.to_be_bytes()));
    w.write_all(&m)?;
    r.0.get_ref().set_read_timeout(None)?;
    *shared.out.lock().unwrap() = Some(w);
    if shared.stop.load(std::sync::atomic::Ordering::SeqCst) {
        return Ok(None);
    }
    shared.set(Status::Ready);
    request(shared, false);

    let mut inflate = flate2::Decompress::new(true);
    loop {
        match r.u8()? {
            0 => {
                r.u8()?;
                let n = r.u16()?;
                let mut resized = false;
                for _ in 0..n {
                    resized |= rect(&mut r, shared, &mut inflate)?;
                }
                shared.frame.lock().unwrap().version += 1;
                (shared.notify)();
                request(shared, !resized);
            }
            1 => {
                r.bytes(3)?;
                let n = r.u16()?;
                r.bytes(n * 6)?;
            }
            2 => {}
            3 => {
                r.bytes(3)?;
                let t = r.text()?;
                *shared.clipboard.lock().unwrap() = Some(t);
                (shared.notify)();
            }
            k => bail!(tr!("message VNC inconnu ({k})", k = k)),
        }
    }
}

fn request(shared: &Shared, incremental: bool) {
    let (w, h) = {
        let f = shared.frame.lock().unwrap();
        (f.width as u16, f.height as u16)
    };
    let mut m = vec![3, incremental as u8, 0, 0, 0, 0];
    m.extend(w.to_be_bytes());
    m.extend(h.to_be_bytes());
    shared.send(&m);
}

/// Lit un rectangle ; `true` si l'écran a changé de taille.
fn rect(r: &mut Reader, shared: &Shared, inflate: &mut flate2::Decompress) -> Result<bool> {
    let (x, y, w, h) = (r.u16()?, r.u16()?, r.u16()?, r.u16()?);
    let encoding = r.u32()? as i32;
    if encoding == DESKTOP_SIZE {
        shared.frame.lock().unwrap().resize(w, h)?;
        return Ok(true);
    }
    shared.frame.lock().unwrap().check(x, y, w, h)?;
    let size = w * h * 4;
    match encoding {
        RAW => {
            let px = r.bytes(size)?;
            if size > 0 {
                shared.frame.lock().unwrap().blit(x, y, w, &px);
            }
        }
        COPY_RECT => {
            let (sx, sy) = (r.u16()?, r.u16()?);
            let mut f = shared.frame.lock().unwrap();
            f.check(sx, sy, w, h)?;
            f.copy(sx, sy, x, y, w, h);
        }
        ZLIB => {
            let n = r.u32()? as usize;
            if n > size + 1024 + size / 100 {
                bail!(tr!("bloc compressé trop grand"));
            }
            let packed = r.bytes(n)?;
            let mut px = Vec::with_capacity(size);
            let start = inflate.total_in();
            while px.len() < size {
                let used = (inflate.total_in() - start) as usize;
                let before = px.len();
                inflate
                    .decompress_vec(&packed[used..], &mut px, flate2::FlushDecompress::Sync)
                    .context(tr!("image compressée illisible"))?;
                if px.len() == before && (inflate.total_in() - start) as usize == used {
                    bail!(tr!("image compressée incomplète"));
                }
            }
            // Fin de bloc sans pixel : à consommer pour garder le flux en phase.
            let used = (inflate.total_in() - start) as usize;
            if used < n {
                let mut rest = Vec::with_capacity(64);
                inflate
                    .decompress_vec(&packed[used..], &mut rest, flate2::FlushDecompress::Sync)
                    .context(tr!("image compressée illisible"))?;
            }
            if size > 0 {
                shared.frame.lock().unwrap().blit(x, y, w, &px);
            }
        }
        e => bail!(tr!("encodage VNC non demandé ({e})", e = e)),
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::time::Instant;

    fn wait<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> T {
        let t = Instant::now();
        loop {
            if let Some(v) = f() {
                return v;
            }
            assert!(t.elapsed() < Duration::from_secs(10), "délai dépassé : {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Serveur minimal : authentifie, puis laisse `play` parler au client.
    fn serve(auth: Option<&'static str>, play: impl FnOnce(TcpStream) + Send + 'static) -> u16 {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
            let mut b = [0u8; 64];
            s.write_all(b"RFB 003.008\n").unwrap();
            s.read_exact(&mut b[..12]).unwrap();
            assert_eq!(&b[..12], b"RFB 003.008\n");
            let kind = if auth.is_some() { 2 } else { 1 };
            s.write_all(&[1, kind]).unwrap();
            s.read_exact(&mut b[..1]).unwrap();
            assert_eq!(b[0], kind);
            if let Some(pw) = auth {
                s.write_all(&[7; 16]).unwrap();
                if s.read_exact(&mut b[..16]).is_err() {
                    return; // Client parti demander le mot de passe.
                }
                if b[..16] != vnc_auth(pw, &[7; 16]) {
                    let _ = s.write_all(&[0, 0, 0, 1, 0, 0, 0, 3, b'n', b'o', b'n']);
                    return;
                }
            }
            s.write_all(&[0; 4]).unwrap();
            s.read_exact(&mut b[..1]).unwrap();
            // Écran 4 × 2, format quelconque (le client impose le sien), nom vide.
            s.write_all(&[0, 4, 0, 2]).unwrap();
            s.write_all(&[0; 20]).unwrap();
            // SetPixelFormat, SetEncodings (4), première demande d'image complète.
            s.read_exact(&mut b[..20 + 20 + 10]).unwrap();
            assert_eq!(b[40..42], [3, 0]);
            play(s);
        });
        port
    }

    fn connect(port: u16, pw: Option<&str>) -> VncClient {
        VncClient::connect("127.0.0.1", port, pw.map(|p| Zeroizing::new(p.to_string())), Arc::new(|| {}))
    }

    fn head(x: u16, y: u16, w: u16, h: u16, enc: i32) -> Vec<u8> {
        let mut v: Vec<u8> = [x, y, w, h].iter().flat_map(|n| n.to_be_bytes()).collect();
        v.extend(enc.to_be_bytes());
        v
    }

    fn pixel(f: &Frame, x: usize, y: usize) -> [u8; 4] {
        let i = (y * f.width + x) * 4;
        f.rgba[i..i + 4].try_into().unwrap()
    }

    #[test]
    fn defi_vnc_connu() {
        // DES, clé 0 et bloc 0 : 8CA64DE9C1B123A7 (vecteur classique).
        assert_eq!(vnc_auth("", &[0; 16])[..8], [0x8c, 0xa6, 0x4d, 0xe9, 0xc1, 0xb1, 0x23, 0xa7]);
        // Seuls les 8 premiers caractères comptent.
        assert_eq!(vnc_auth("motdepasse", &[9; 16]), vnc_auth("motdepas", &[9; 16]));
    }

    #[test]
    fn image_brute_compressee_copiee_et_redimensionnee() {
        let port = serve(None, |mut s| {
            let mut z = flate2::Compress::new(flate2::Compression::default(), true);
            let mut pack = |px: &[u8]| {
                let mut out = Vec::with_capacity(256);
                z.compress_vec(px, &mut out, flate2::FlushCompress::Sync).unwrap();
                out
            };
            let mut m = vec![0, 0, 0, 4];
            m.extend(head(0, 0, 1, 1, RAW));
            m.extend([1, 2, 3, 0]); // BGRX
            for x in [1u16, 2] {
                // Deux blocs du même flux zlib.
                let p = pack(&[10 * x as u8, 20, 30, 0].repeat(2));
                m.extend(head(x, 0, 1, 2, ZLIB));
                m.extend((p.len() as u32).to_be_bytes());
                m.extend(p);
            }
            m.extend(head(3, 1, 1, 1, COPY_RECT));
            m.extend([0, 0, 0, 0]);
            s.write_all(&m).unwrap();
            let mut b = [0u8; 10];
            s.read_exact(&mut b).unwrap();
            assert_eq!(b[..2], [3, 1], "demande incrémentale");
            // Presse-papiers, puis nouvelle taille : le client redemande tout.
            s.write_all(&[3, 0, 0, 0, 0, 0, 0, 2, b'o', 0xe9]).unwrap();
            let mut m = vec![0, 0, 0, 1];
            m.extend(head(0, 0, 6, 5, DESKTOP_SIZE));
            s.write_all(&m).unwrap();
            s.read_exact(&mut b).unwrap();
            assert_eq!(b, [3, 0, 0, 0, 0, 0, 0, 6, 0, 5]);
            // Entrées du client.
            let mut b = [0u8; 14];
            s.read_exact(&mut b).unwrap();
            assert_eq!(b, [5, 1, 0, 3, 0, 4, 4, 1, 0, 0, 0, 0, 0xff, 0x0d]);
            s.write_all(&[2]).unwrap();
        });
        let c = connect(port, None);
        // Première image, avant le redimensionnement (ou l'image finale si elle est déjà là).
        wait("taille finale", || {
            c.frame(0, |f| {
                if f.width == 4 && f.version > 1 {
                    assert_eq!(pixel(f, 0, 0), [3, 2, 1, 255]);
                    assert_eq!(pixel(f, 1, 1), [30, 20, 10, 255]);
                    assert_eq!(pixel(f, 2, 0), [30, 20, 20, 255]);
                    assert_eq!(pixel(f, 3, 1), [3, 2, 1, 255]);
                }
                f.width
            })
            .filter(|w| *w == 6)
        });
        assert_eq!(wait("presse-papiers", || c.take_clipboard()), "oé");
        c.pointer(3, 4, 1);
        c.key(0xff0d, true);
        // Le serveur ferme : fin normale.
        wait("fin", || (c.status() == Status::Closed).then_some(()));
    }

    #[test]
    fn mot_de_passe_absent_refuse_puis_accepte() {
        let s = |pw: Option<&str>| {
            let c = connect(serve(Some("secret"), |_| std::thread::sleep(Duration::from_millis(300))), pw);
            wait("état", || Some(c.status()).filter(|s| *s != Status::Connecting))
        };
        assert_eq!(s(None), Status::NeedPassword { refused: false });
        assert_eq!(s(Some("faux")), Status::NeedPassword { refused: true });
        assert_eq!(s(Some("secret")), Status::Ready);
    }

    #[test]
    fn rectangle_hors_ecran_refuse() {
        let port = serve(None, |mut s| {
            let mut m = vec![0, 0, 0, 1];
            m.extend(head(3, 0, 2, 1, RAW));
            m.extend([0; 8]);
            let _ = s.write_all(&m);
            std::thread::sleep(Duration::from_millis(300));
        });
        let c = connect(port, None);
        let e = wait("échec", || match c.status() {
            Status::Failed(e) => Some(e),
            _ => None,
        });
        assert!(e.contains("hors de l'écran"), "{e}");
    }

    #[test]
    fn copie_superposee_dans_les_deux_sens() {
        let mut f = Frame::default();
        f.resize(1, 4).unwrap();
        f.blit(0, 0, 1, &[1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0]);
        let col = |f: &Frame| (0..4).map(|y| pixel(f, 0, y)[2]).collect::<Vec<_>>();
        f.copy(0, 0, 0, 1, 1, 3);
        assert_eq!(col(&f), [1, 1, 2, 3]);
        f.copy(0, 1, 0, 0, 1, 3);
        assert_eq!(col(&f), [1, 2, 3, 3]);
        assert!(f.resize(60_000, 60_000).is_err());
    }

    #[test]
    fn codes_de_touches() {
        assert_eq!(keysym('a'), 0x61);
        assert_eq!(keysym('é'), 0xe9);
        assert_eq!(keysym('€'), 0x0100_20ac);
    }
}
