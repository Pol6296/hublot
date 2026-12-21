//! État du poste pour la barre du bas : CPU (et température si Windows
//! l'expose), RAM, disque système, débit réseau. Mesuré dans un thread.
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;
use sysinfo::{Components, Disks, Networks, System};

#[derive(Clone, Copy, Debug, Default)]
pub struct Snapshot {
    pub cpu: f32,
    pub temp_c: Option<f32>,
    pub ram_used: u64,
    pub ram_total: u64,
    pub disk_free: u64,
    pub disk_total: u64,
    pub net_rx_bps: u64,
    pub net_tx_bps: u64,
}

pub struct SysMon {
    latest: Arc<Mutex<Option<Snapshot>>>,
}

const PERIOD: Duration = Duration::from_secs(2);

impl SysMon {
    pub fn start(ctx: &egui::Context) -> Self {
        let latest = Arc::new(Mutex::new(None));
        let out = latest.clone();
        let ctx = ctx.clone();
        std::thread::Builder::new()
            .name("sysmon".into())
            .spawn(move || run(out, ctx))
            .ok();
        Self { latest }
    }

    pub fn latest(&self) -> Option<Snapshot> {
        *self.latest.lock().unwrap()
    }
}

fn cpu_temperature(components: &Components) -> Option<f32> {
    let temps: Vec<f32> = components
        .iter()
        .filter_map(|c| c.temperature())
        .filter(|t| t.is_finite() && *t > 0.0 && *t < 125.0)
        .collect();
    temps.iter().copied().reduce(f32::max)
}

fn run(out: Arc<Mutex<Option<Snapshot>>>, ctx: egui::Context) {
    let Ok(mut sys) = System::new() else { return };
    let mut networks = Networks::new_with_refreshed_list().ok();
    let mut disks = Disks::new_with_refreshed_list().ok();
    // La température passe par WMI, souvent refusé sans droits admin.
    let mut components = Components::new_with_refreshed_list().ok();
    let system_drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    let mut last = Instant::now();
    let mut tick: u32 = 0;
    sys.refresh_cpu_usage();
    // Première mesure rapide (le CPU a besoin de deux relevés), puis toutes les 2 s.
    let mut wait = Duration::from_millis(500);
    loop {
        std::thread::sleep(wait);
        wait = PERIOD;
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
        let (mut free, mut total) = (0, 0);
        if let Some(d) = disks.as_mut() {
            d.refresh(true);
            if let Some(disk) = d.iter().find(|d| d.mount_point().to_string_lossy().starts_with(&system_drive)) {
                free = disk.available_space();
                total = disk.total_space();
            }
        }
        if tick.is_multiple_of(5) {
            components = Components::new_with_refreshed_list().ok();
        }
        tick = tick.wrapping_add(1);

        let snap = Snapshot {
            cpu: sys.global_cpu_usage(),
            temp_c: components.as_ref().and_then(cpu_temperature),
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
    const UNITS: [&str; 5] = ["o", "Ko", "Mo", "Go", "To"];
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{n} o")
    } else if v >= 100.0 {
        format!("{v:.0} {}", UNITS[i])
    } else {
        format!("{v:.1} {}", UNITS[i]).replace('.', ",")
    }
}

/// Débit lisible (« 1,4 Mo/s »).
pub fn fmt_rate(bps: u64) -> String {
    format!("{}/s", fmt_bytes(bps))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_rates_the_french_way() {
        assert_eq!(fmt_rate(1_500_000), "1,4 Mo/s");
        assert_eq!(fmt_rate(512), "512 o/s");
        assert_eq!(fmt_bytes(8 * 1024 * 1024 * 1024), "8,0 Go");
        assert_eq!(fmt_bytes(500 * 1024 * 1024 * 1024), "500 Go");
    }
}
