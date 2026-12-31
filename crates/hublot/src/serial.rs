//! Port série de Windows : ports présents, ouverture et réglages.
use std::fs::File;
use std::io::{Error, ErrorKind, Read, Result, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use hublot_core::serial::{port_name, Flow, Parity, SerialOptions, StopBits};
use hublot_core::session_end::End;
use hublot_core::ssh::{Notify, Output};
use hublot_core::telnet::Status;
use windows::core::{w, PWSTR};
use windows::Win32::Devices::Communication::*;
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_INVALID_PARAMETER, ERROR_SEM_TIMEOUT, HANDLE};
use windows::Win32::System::Registry::{RegCloseKey, RegEnumValueW, RegOpenKeyExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_SZ};

use crate::term_embed::{Link, Writer};

/// Attente d'un octet : assez courte pour qu'une frappe parte sans retard visible.
const READ_WAIT: u32 = 20;
/// Une écriture bloquée par le contrôle de flux rend la main, l'onglet peut donc toujours se fermer.
const WRITE_WAIT: u32 = 200;
const QUEUE: u32 = 16 * 1024;
const BREAK: Duration = Duration::from_millis(400);
/// Un port que l'on vient de fermer met un instant à se libérer.
const BUSY_WAIT: Duration = Duration::from_secs(1);

/// Ports série que Windows connaît en ce moment, dans l'ordre de leur numéro.
pub fn ports() -> Vec<String> {
    let mut names = Vec::new();
    let mut key = HKEY::default();
    // SAFETY : tampons locaux, tailles données avec eux ; la clé est refermée.
    unsafe {
        // La clé n'existe pas quand aucun port n'a été vu depuis le démarrage.
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, w!(r"HARDWARE\DEVICEMAP\SERIALCOMM"), None, KEY_READ, &mut key).is_err() {
            return names;
        }
        for i in 0.. {
            let (mut name, mut data) = ([0u16; 256], [0u16; 64]);
            let (mut name_len, mut size, mut kind) = (name.len() as u32, size_of_val(&data) as u32, 0);
            let got = RegEnumValueW(
                key,
                i,
                Some(PWSTR(name.as_mut_ptr())),
                &mut name_len,
                None,
                Some(&mut kind),
                Some(data.as_mut_ptr().cast()),
                Some(&mut size),
            );
            if got.is_err() {
                break;
            }
            if kind == REG_SZ.0 {
                let text = String::from_utf16_lossy(&data[..size as usize / 2]);
                names.extend(port_name(text.trim_end_matches('\0')));
            }
        }
        let _ = RegCloseKey(key);
    }
    names.sort_by_key(|n| (n.len(), n.clone()));
    names.dedup();
    names
}

/// Ce que la liaison demande à un port. Les essais en donnent un simulé.
trait Port {
    /// Octets reçus ; `0` : rien pour l'instant.
    fn read(&mut self, buf: &mut [u8]) -> Result<usize>;
    /// Octets partis ; `0` : le contrôle de flux retient l'envoi.
    fn write(&mut self, bytes: &[u8]) -> Result<usize>;
    fn send_break(&mut self) -> Result<()>;
}

struct ComPort(File);

fn os(e: windows::core::Error) -> Error {
    Error::from_raw_os_error(e.code().0 & 0xffff)
}

impl ComPort {
    fn open(name: &str, o: &SerialOptions) -> Result<Self> {
        let file = File::options().read(true).write(true).share_mode(0).open(format!(r"\\.\{name}"))?;
        let port = Self(file);
        let mut dcb = DCB { DCBlength: size_of::<DCB>() as u32, ..Default::default() };
        let times = COMMTIMEOUTS {
            // Rend tout de suite ce qui est arrivé, sinon attend le premier octet au plus `READ_WAIT`.
            ReadIntervalTimeout: u32::MAX,
            ReadTotalTimeoutMultiplier: u32::MAX,
            ReadTotalTimeoutConstant: READ_WAIT,
            WriteTotalTimeoutMultiplier: 0,
            WriteTotalTimeoutConstant: WRITE_WAIT,
        };
        // SAFETY : la poignée vit autant que `port`, les structures sont locales.
        unsafe {
            GetCommState(port.handle(), &mut dcb).map_err(os)?;
            configure(&mut dcb, o);
            SetCommState(port.handle(), &dcb).map_err(|_| Error::from_raw_os_error(ERROR_INVALID_PARAMETER.0 as i32))?;
            SetCommTimeouts(port.handle(), &times).map_err(os)?;
            // Taille conseillée : un pilote peut la refuser sans gêner la liaison.
            let _ = SetupComm(port.handle(), QUEUE, QUEUE);
        }
        Ok(port)
    }

    fn handle(&self) -> HANDLE {
        HANDLE(self.0.as_raw_handle())
    }
}

impl Port for ComPort {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        let n = self.0.read(buf)?;
        if n == 0 {
            // Certains adaptateurs USB débranchés se taisent sans erreur : l'état du port, lui, échoue.
            let mut flags = CLEAR_COMM_ERROR_FLAGS::default();
            // SAFETY : poignée ouverte, structure locale.
            unsafe { ClearCommError(self.handle(), Some(&mut flags), None) }.map_err(os)?;
        }
        Ok(n)
    }

    fn write(&mut self, bytes: &[u8]) -> Result<usize> {
        match self.0.write(bytes) {
            Err(e) if e.raw_os_error() == Some(ERROR_SEM_TIMEOUT.0 as i32) => Ok(0),
            r => r,
        }
    }

    fn send_break(&mut self) -> Result<()> {
        // SAFETY : poignée ouverte.
        unsafe {
            SetCommBreak(self.handle()).map_err(os)?;
            std::thread::sleep(BREAK);
            ClearCommBreak(self.handle()).map_err(os)
        }
    }
}

impl Drop for ComPort {
    fn drop(&mut self) {
        // Sans cela, fermer attendrait le départ d'octets retenus par le contrôle de flux.
        // SAFETY : poignée encore ouverte.
        let _ = unsafe { PurgeComm(self.handle(), PURGE_TXABORT | PURGE_RXABORT | PURGE_TXCLEAR | PURGE_RXCLEAR) };
    }
}

/// Écrit les réglages de la fiche ; tout le reste revient à un état connu.
fn configure(dcb: &mut DCB, o: &SerialOptions) {
    const BINARY: u32 = 1;
    const PARITY: u32 = 1 << 1;
    const CTS_FLOW: u32 = 1 << 2;
    const DTR_ON: u32 = 1 << 4;
    const XON_XOFF: u32 = 1 << 8 | 1 << 9;
    const RTS_ON: u32 = 1 << 12;
    const RTS_HANDSHAKE: u32 = 2 << 12;
    dcb.BaudRate = o.baud;
    dcb.ByteSize = o.data_bits;
    dcb.Parity = match o.parity {
        Parity::None => NOPARITY,
        Parity::Odd => ODDPARITY,
        Parity::Even => EVENPARITY,
        Parity::Mark => MARKPARITY,
        Parity::Space => SPACEPARITY,
    };
    dcb.StopBits = match o.stop_bits {
        StopBits::One => ONESTOPBIT,
        StopBits::OneAndHalf => ONE5STOPBITS,
        StopBits::Two => TWOSTOPBITS,
    };
    dcb._bitfield = BINARY | DTR_ON | if o.parity == Parity::None { 0 } else { PARITY };
    dcb._bitfield |= match o.flow {
        Flow::None => RTS_ON,
        Flow::Hardware => CTS_FLOW | RTS_HANDSHAKE,
        Flow::Software => RTS_ON | XON_XOFF,
    };
    (dcb.XonChar, dcb.XoffChar) = (0x11, 0x13);
    (dcb.XonLim, dcb.XoffLim) = (2048, 2048);
}

/// Pourquoi le port ne s'est pas ouvert. Absent, il peut être rebranché : un nouvel essai a un sens.
fn refusal(port: &str, e: &Error) -> End {
    let code = e.raw_os_error().unwrap_or_default() as u32;
    if code == ERROR_FILE_NOT_FOUND.0 {
        End::Network(tr!("{port} est absent de ce PC : branche le câble ou choisis un autre port", port = port))
    } else if code == ERROR_ACCESS_DENIED.0 {
        End::Other(tr!("{port} est déjà utilisé : ferme l'autre programme, puis reconnecte", port = port))
    } else if code == ERROR_INVALID_PARAMETER.0 {
        End::Other(tr!("{port} refuse ces réglages : vérifie la vitesse et le format dans la fiche", port = port))
    } else {
        End::Other(tr!("{port} ne s'ouvre pas : {e}", port = port, e = e))
    }
}

enum Cmd {
    Keys(Vec<u8>),
    Break,
}

struct Shared {
    status: Mutex<Status>,
    stop: AtomicBool,
    notify: Notify,
}

impl Shared {
    fn set(&self, s: Status) {
        *self.status.lock().unwrap() = s;
        (self.notify)();
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }
}

/// Liaison série vivante ; la lâcher ferme le port.
pub struct SerialLink {
    shared: Arc<Shared>,
    tx: Sender<Cmd>,
}

impl Drop for SerialLink {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
    }
}

impl SerialLink {
    pub fn open(port: &str, o: SerialOptions, output: Output, notify: Notify) -> Self {
        let name = port_name(port);
        let shown = name.clone().unwrap_or_default();
        Self::start(shown, o.baud, output, notify, move || match &name {
            Some(n) => ComPort::open(n, &o),
            None => Err(ErrorKind::InvalidInput.into()),
        })
    }

    fn start<P: Port>(name: String, baud: u32, output: Output, notify: Notify, open: impl FnMut() -> Result<P> + Send + 'static) -> Self {
        let shared = Arc::new(Shared { status: Mutex::new(Status::Connecting), stop: AtomicBool::new(false), notify });
        let (tx, rx) = channel();
        let s = shared.clone();
        std::thread::spawn(move || {
            let end = run(&name, baud, &s, &rx, &output, open);
            s.set(Status::Ended(end));
        });
        Self { shared, tx }
    }
}

impl Link for SerialLink {
    fn write(&self, keys: Vec<u8>) {
        let _ = self.tx.send(Cmd::Keys(keys));
    }

    fn writer(&self) -> Writer {
        let tx = self.tx.clone();
        Box::new(move |b| drop(tx.send(Cmd::Keys(b))))
    }

    fn send_break(&self) {
        let _ = self.tx.send(Cmd::Break);
    }

    fn status(&self) -> Status {
        self.shared.status.lock().unwrap().clone()
    }
}

/// Tient le port jusqu'à la fin de la liaison et en rend la cause. Le port est fermé au retour.
fn run<P: Port>(name: &str, baud: u32, shared: &Shared, rx: &Receiver<Cmd>, output: &Output, mut open: impl FnMut() -> Result<P>) -> End {
    if name.is_empty() {
        return End::Other(tr!("Nom de port incorrect : écris COM et son numéro, par exemple COM3").into());
    }
    let start = Instant::now();
    let mut port = loop {
        match open() {
            Ok(p) => break p,
            Err(e) => {
                let busy = e.raw_os_error() == Some(ERROR_ACCESS_DENIED.0 as i32);
                if !busy || start.elapsed() > BUSY_WAIT || shared.stopped() {
                    return refusal(name, &e);
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    };
    if !shared.stopped() {
        shared.set(Status::Ready);
    }
    match pump(&mut port, baud, shared, rx, output) {
        Ok(()) => End::ByUser,
        Err(_) => End::Network(tr!("{port} a été débranché", port = name)),
    }
}

/// `Ok` : l'onglet a été fermé. Toute erreur d'un port ouvert veut dire qu'il n'est plus là.
fn pump(port: &mut impl Port, baud: u32, shared: &Shared, rx: &Receiver<Cmd>, output: &Output) -> Result<()> {
    // 50 ms d'envoi à la fois : la réponse de l'appareil se lit entre deux morceaux.
    let piece = (baud / 200).clamp(16, 4096) as usize;
    let mut pending = Vec::new();
    let mut buf = vec![0; 4096];
    while !shared.stopped() {
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                Cmd::Keys(keys) => pending.extend(keys),
                Cmd::Break => port.send_break()?,
            }
        }
        if !pending.is_empty() {
            let n = port.write(&pending[..pending.len().min(piece)])?;
            pending.drain(..n);
        }
        let n = port.read(&mut buf)?;
        if n > 0 {
            output(&buf[..n]);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::RecvTimeoutError;

    /// Appareil simulé : ce que Hublot envoie sort d'un canal, ce qu'il reçoit entre par l'autre.
    struct Fake {
        input: Receiver<Vec<u8>>,
        sent: Sender<Vec<u8>>,
        /// Octets acceptés par écriture : 0 imite un contrôle de flux qui retient tout.
        room: usize,
    }

    impl Port for Fake {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
            match self.input.recv_timeout(Duration::from_millis(2)) {
                Ok(b) => {
                    buf[..b.len()].copy_from_slice(&b);
                    Ok(b.len())
                }
                Err(RecvTimeoutError::Timeout) => Ok(0),
                Err(RecvTimeoutError::Disconnected) => Err(Error::from_raw_os_error(22)),
            }
        }
        fn write(&mut self, bytes: &[u8]) -> Result<usize> {
            let n = bytes.len().min(self.room);
            let _ = self.sent.send(bytes[..n].to_vec());
            Ok(n)
        }
        fn send_break(&mut self) -> Result<()> {
            let _ = self.sent.send(b"<break>".to_vec());
            Ok(())
        }
    }

    struct Bench {
        link: SerialLink,
        device: Sender<Vec<u8>>,
        sent: Receiver<Vec<u8>>,
        text: Arc<Mutex<Vec<u8>>>,
    }

    fn bench(room: usize) -> Bench {
        let (device, input) = channel();
        let (tx, sent) = channel();
        let text = Arc::new(Mutex::new(Vec::new()));
        let t = text.clone();
        let mut fake = Some(Fake { input, sent: tx, room });
        let link = SerialLink::start(
            "COM3".into(),
            9600,
            Arc::new(move |b: &[u8]| t.lock().unwrap().extend_from_slice(b)),
            Arc::new(|| ()),
            move || fake.take().ok_or_else(|| ErrorKind::NotFound.into()),
        );
        Bench { link, device, sent, text }
    }

    fn failing(code: i32, times: usize) -> Status {
        let (_device, input) = channel::<Vec<u8>>();
        let mut fake = Some(Fake { input, sent: channel().0, room: 1 });
        let mut left = times;
        let link = SerialLink::start("COM3".into(), 9600, Arc::new(|_: &[u8]| ()), Arc::new(|| ()), move || {
            if left > 0 {
                left -= 1;
                return Err(Error::from_raw_os_error(code));
            }
            fake.take().ok_or_else(|| ErrorKind::NotFound.into())
        });
        until("ouverture décidée", || link.status() != Status::Connecting);
        link.status()
    }

    fn until(what: &str, mut ok: impl FnMut() -> bool) {
        let start = Instant::now();
        while !ok() {
            assert!(start.elapsed() < Duration::from_secs(60), "{what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn liaison_simulee_dans_les_deux_sens() {
        let b = bench(5);
        until("ouverte", || b.link.status() == Status::Ready);
        b.device.send(b"switch>".to_vec()).unwrap();
        until("texte reçu", || b.text.lock().unwrap().as_slice() == b"switch>");
        b.link.write(b"show run\r".to_vec());
        let mut got = Vec::new();
        while got.len() < 9 {
            got.extend(b.sent.recv_timeout(Duration::from_secs(60)).unwrap());
        }
        assert_eq!(got, b"show run\r", "une écriture partielle est reprise où elle s'est arrêtée");
        b.link.send_break();
        assert_eq!(b.sent.recv_timeout(Duration::from_secs(60)).unwrap(), b"<break>");
    }

    #[test]
    fn debranche_en_route() {
        let b = bench(5);
        until("ouverte", || b.link.status() == Status::Ready);
        drop(b.device);
        until("fin", || b.link.status() == Status::Ended(End::Network("COM3 a été débranché".into())));
    }

    /// Le contrôle de flux retient tout : fermer l'onglet libère quand même le fil et le port.
    #[test]
    fn fermer_libere_un_port_bloque() {
        let b = bench(0);
        b.link.write(vec![b'x'; 1000]);
        b.sent.recv_timeout(Duration::from_secs(60)).unwrap();
        drop(b.link);
        // Le port simulé lâche son canal quand il est fermé.
        let start = Instant::now();
        while b.sent.recv_timeout(Duration::from_secs(60)).is_ok() {
            assert!(start.elapsed() < Duration::from_secs(60), "le port reste ouvert");
        }
    }

    #[test]
    fn occupe_absent_ou_mal_regle() {
        let text = |s: Status| match s {
            Status::Ended(End::Other(m)) => format!("refus {m}"),
            Status::Ended(End::Network(m)) => format!("coupure {m}"),
            s => format!("{s:?}"),
        };
        assert!(text(failing(5, usize::MAX)).starts_with("refus COM3 est déjà utilisé"));
        assert_eq!(failing(5, 1), Status::Ready, "libéré entre-temps");
        assert!(text(failing(2, usize::MAX)).starts_with("coupure COM3 est absent"));
        assert!(text(failing(87, usize::MAX)).starts_with("refus COM3 refuse ces réglages"));
        assert!(text(failing(31, usize::MAX)).starts_with("refus COM3 ne s'ouvre pas"));
    }

    /// Par Windows, sans matériel : COM256 n'existe pas, et un autre nom n'est jamais ouvert.
    #[test]
    fn vrai_port_absent_et_nom_piege() {
        let open = |port: &str| {
            let link = SerialLink::open(port, SerialOptions::default(), Arc::new(|_: &[u8]| ()), Arc::new(|| ()));
            until("ouverture décidée", || link.status() != Status::Connecting);
            link.status()
        };
        assert!(matches!(open("com256"), Status::Ended(End::Network(m)) if m.starts_with("COM256 est absent")));
        assert!(matches!(open(r"PIPE\x"), Status::Ended(End::Other(m)) if m.starts_with("Nom de port incorrect")));
        assert!(ports().iter().all(|p| port_name(p).as_ref() == Some(p)));
    }

    #[test]
    fn reglages_transmis_a_windows() {
        let mut dcb = DCB { _bitfield: u32::MAX, ..Default::default() };
        configure(&mut dcb, &SerialOptions::default());
        assert_eq!((dcb.BaudRate, dcb.ByteSize, dcb.Parity, dcb.StopBits), (9600, 8, NOPARITY, ONESTOPBIT));
        assert_eq!(dcb._bitfield, 0x1011, "binaire, DTR et RTS actifs");
        let o = SerialOptions { baud: 115_200, data_bits: 7, parity: Parity::Even, stop_bits: StopBits::Two, flow: Flow::Hardware };
        configure(&mut dcb, &o);
        assert_eq!((dcb.BaudRate, dcb.ByteSize, dcb.Parity, dcb.StopBits), (115_200, 7, EVENPARITY, TWOSTOPBITS));
        assert_eq!(dcb._bitfield, 0x2017, "parité vérifiée, CTS et RTS suivis");
        configure(&mut dcb, &SerialOptions { flow: Flow::Software, ..Default::default() });
        assert_eq!((dcb._bitfield, dcb.XonChar, dcb.XoffChar), (0x1311, 0x11, 0x13));
    }
}
