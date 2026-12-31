//! État du poste pour la barre du bas : CPU (et température si Windows
//! l'expose), RAM, disque système, débit réseau. Mesuré dans un thread.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use eframe::egui;
use sysinfo::{Components, Networks, System};
use windows::core::HSTRING;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

#[derive(Clone, Copy, Debug, Default)]
pub struct Snapshot {
    pub cpu: f32,
    pub temp_c: Option<f32>,
    /// Puce graphique : lisible sans droits, même quand le processeur ne dit rien.
    pub gpu_temp_c: Option<f32>,
    pub ram_used: u64,
    pub ram_total: u64,
    pub disk_free: u64,
    pub disk_total: u64,
    pub net_rx_bps: u64,
    pub net_tx_bps: u64,
}

pub struct SysMon {
    latest: Arc<Mutex<Option<Snapshot>>>,
    /// La barre d'état a été dessinée depuis la dernière mesure.
    seen: Arc<AtomicBool>,
    /// Mesures espacées (Réglages › Performances).
    slow: Arc<AtomicBool>,
}

const PERIOD: Duration = Duration::from_secs(2);
const PERIOD_SLOW: Duration = Duration::from_secs(10);
/// Fenêtre à l'arrière-plan : on mesure moins souvent.
const PERIOD_BACK: Duration = Duration::from_secs(6);

impl SysMon {
    pub fn start(ctx: &egui::Context) -> Self {
        let latest = Arc::new(Mutex::new(None));
        let out = Arc::downgrade(&latest);
        let ctx = ctx.clone();
        let seen = Arc::new(AtomicBool::new(true));
        let shown = seen.clone();
        let slow = Arc::new(AtomicBool::new(false));
        let spaced = slow.clone();
        std::thread::Builder::new().name("sysmon".into()).spawn(move || run(out, shown, spaced, ctx)).ok();
        Self { latest, seen, slow }
    }

    /// Mesures figées, aussi larges que possible à l'écran.
    #[cfg(test)]
    pub fn fixed() -> Self {
        let snap = Snapshot {
            cpu: 100.0,
            temp_c: Some(100.0),
            gpu_temp_c: None,
            ram_used: 127 << 30,
            ram_total: 128 << 30,
            disk_free: 888 << 30,
            disk_total: 999 << 30,
            net_rx_bps: 888 << 20,
            net_tx_bps: 888 << 20,
        };
        Self { latest: Arc::new(Mutex::new(Some(snap))), seen: Default::default(), slow: Default::default() }
    }

    pub fn set_slow(&self, on: bool) {
        self.slow.store(on, Ordering::Relaxed);
    }

    pub fn latest(&self) -> Option<Snapshot> {
        self.seen.store(true, Ordering::Relaxed);
        *self.latest.lock().unwrap()
    }
}

/// (libre, total) du disque système, sans interroger les lecteurs réseau.
fn system_disk() -> (u64, u64) {
    let root = HSTRING::from(format!("{}\\", std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into())));
    let (mut free, mut total) = (0, 0);
    // SAFETY : les deux entiers vivent pendant l'appel.
    let _ = unsafe { GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut total), None) };
    (free, total)
}

fn cpu_temperature(components: &Components) -> Option<f32> {
    let temps: Vec<f32> = components.iter().filter_map(|c| c.temperature()).filter(|t| t.is_finite() && *t > 0.0 && *t < 125.0).collect();
    temps.iter().copied().reduce(f32::max)
}

/// Température la plus haute des puces graphiques, par l'interface que lit le
/// Gestionnaire des tâches (aucun droit particulier).
fn gpu_temperature() -> Option<f32> {
    use windows::Wdk::Graphics::Direct3D::*;
    let mut list = D3DKMT_ENUMADAPTERS2::default();
    let mut hottest = 0;
    // SAFETY : le premier appel donne le nombre d'adaptateurs, le second remplit un tableau de cette
    // taille ; chaque tampon vit pendant l'appel et chaque adaptateur ouvert est refermé.
    unsafe {
        if D3DKMTEnumAdapters2(&mut list).is_err() {
            return None;
        }
        let mut adapters = vec![D3DKMT_ADAPTERINFO::default(); list.NumAdapters as usize];
        list.pAdapters = adapters.as_mut_ptr();
        if D3DKMTEnumAdapters2(&mut list).is_err() {
            return None;
        }
        for a in adapters.iter().take(list.NumAdapters as usize) {
            let mut perf = D3DKMT_ADAPTER_PERFDATA::default();
            let mut query = D3DKMT_QUERYADAPTERINFO {
                hAdapter: a.hAdapter,
                Type: KMTQAITYPE_ADAPTERPERFDATA,
                pPrivateDriverData: (&raw mut perf).cast(),
                PrivateDriverDataSize: size_of::<D3DKMT_ADAPTER_PERFDATA>() as u32,
            };
            if D3DKMTQueryAdapterInfo(&mut query).is_ok() {
                hottest = hottest.max(perf.Temperature);
            }
            let _ = D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: a.hAdapter });
        }
    }
    plausible_tenths(hottest)
}

/// Dixièmes de degré → degrés ; 0 veut dire « pas de capteur ».
fn plausible_tenths(t: u32) -> Option<f32> {
    (1..1250).contains(&t).then_some(t as f32 / 10.0)
}

fn run(out: Weak<Mutex<Option<Snapshot>>>, seen: Arc<AtomicBool>, slow: Arc<AtomicBool>, ctx: egui::Context) {
    let Ok(mut sys) = System::new() else { return };
    let mut networks = Networks::new_with_refreshed_list().ok();
    // La température passe par WMI, souvent refusé sans droits admin : on n'insiste pas.
    let mut components = Components::new_with_refreshed_list().ok();
    let has_temp = components.as_ref().and_then(cpu_temperature).is_some();
    let mut gpu = None;
    let mut last = Instant::now();
    let mut tick: u32 = 0;
    sys.refresh_cpu_usage();
    // Première mesure rapide (le CPU a besoin de deux relevés), puis toutes les 2 s.
    let mut wait = Duration::from_millis(500);
    loop {
        std::thread::sleep(wait);
        // Fenêtre fermée : le fil la garderait en mémoire.
        let Some(out) = out.upgrade() else { return };
        // Barre masquée ou fenêtre réduite : personne ne lit la mesure.
        if !seen.swap(false, Ordering::Relaxed) {
            wait = PERIOD;
            continue;
        }
        wait = match (slow.load(Ordering::Relaxed), ctx.input(|i| i.focused)) {
            (true, _) => PERIOD_SLOW,
            (false, true) => PERIOD,
            (false, false) => PERIOD_BACK,
        };
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        let elapsed = last.elapsed().as_secs_f64().max(0.001);
        last = Instant::now();

        let (mut rx, mut tx) = (0u64, 0u64);
        if let Some(n) = networks.as_mut() {
            n.refresh(true);
            for data in n.values() {
                rx += data.received();
                tx += data.transmitted();
            }
        }
        let (free, total) = system_disk();
        if has_temp && tick.is_multiple_of(5) {
            components = Components::new_with_refreshed_list().ok();
        }
        if !has_temp && tick.is_multiple_of(5) {
            gpu = gpu_temperature();
        }
        tick = tick.wrapping_add(1);

        let snap = Snapshot {
            cpu: sys.global_cpu_usage(),
            temp_c: components.as_ref().and_then(cpu_temperature),
            gpu_temp_c: gpu,
            ram_used: sys.used_memory(),
            ram_total: sys.total_memory(),
            disk_free: free,
            disk_total: total,
            net_rx_bps: (rx as f64 / elapsed) as u64,
            net_tx_bps: (tx as f64 / elapsed) as u64,
        };
        *out.lock().unwrap() = Some(snap);
        ctx.request_repaint();
    }
}

/// Taille lisible en base 1024, à la française (« 7,8 Go »).
pub fn fmt_bytes(n: u64) -> String {
    const UNITS: [&str; 5] = [msg!("o"), msg!("Ko"), msg!("Mo"), msg!("Go"), msg!("To")];
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    let unit = hublot_core::lang::tr(UNITS[i]);
    if i == 0 {
        format!("{n} {unit}")
    } else if v >= 100.0 {
        format!("{v:.0} {unit}")
    } else {
        hublot_core::lang::decimal(format!("{v:.1} {unit}"))
    }
}

/// Débit lisible (« 1,4 Mo/s »).
pub fn fmt_rate(bps: u64) -> String {
    tr!("{}/s", fmt_bytes(bps))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capteur_absent_ou_absurde_ignore() {
        assert_eq!(plausible_tenths(589), Some(58.9));
        assert_eq!((plausible_tenths(0), plausible_tenths(9999)), (None, None));
        // Lecture réelle : une valeur plausible ou rien, sans planter.
        assert!(gpu_temperature().is_none_or(|t| t > 0.0 && t < 125.0));
    }

    /// Les mesures s'arrêtent avec la fenêtre : sinon elles la gardent entière en mémoire.
    #[test]
    fn mesures_arretees_avec_la_fenetre() {
        let mon = SysMon::start(&egui::Context::default());
        let seen = mon.seen.clone();
        drop(mon);
        let t = Instant::now();
        while Arc::strong_count(&seen) > 1 {
            assert!(t.elapsed() < Duration::from_secs(20), "le fil des mesures tourne encore");
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    #[test]
    fn formats_rates_the_french_way() {
        assert_eq!(fmt_rate(1_500_000), "1,4 Mo/s");
        assert_eq!(fmt_rate(512), "512 o/s");
        assert_eq!(fmt_bytes(8 * 1024 * 1024 * 1024), "8,0 Go");
        assert_eq!(fmt_bytes(500 * 1024 * 1024 * 1024), "500 Go");
    }
}
