//! Réglages › Performances : optimisations de Hublot, une par une, chacune
//! avec ce qu'elle change et ce qu'elle coûte. Rien ne touche à Windows.
use eframe::egui::{self, RichText};
use hublot_core::PerfSettings;
use windows::Win32::System::Threading::{
    GetCurrentProcess, ProcessPowerThrottling, SetPriorityClass, SetProcessInformation, ABOVE_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS,
    PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
};

use crate::app::HublotApp;
use crate::settings_ui::block;
use crate::theme::{self, ic, Palette};

struct Tweak {
    title: &'static str,
    gain: &'static str,
    cost: &'static str,
    field: fn(&mut PerfSettings) -> &mut bool,
}

const TWEAKS: [Tweak; 5] = [
    Tweak {
        title: msg!("Passer Hublot devant les autres programmes"),
        gain: msg!("Hublot répond mieux quand le PC est déjà très occupé."),
        cost: msg!("Les autres programmes peuvent ralentir un peu pendant que Hublot travaille."),
        field: |s| &mut s.high_priority,
    },
    Tweak {
        title: msg!("Garder la pleine vitesse en arrière-plan"),
        gain: msg!(
            "Windows ne ralentit plus Hublot quand sa fenêtre est cachée : scans, multi-ping et sessions continuent au même rythme."
        ),
        cost: msg!("Un peu plus de batterie sur un portable."),
        field: |s| &mut s.no_throttle,
    },
    Tweak {
        title: msg!("Utiliser la carte graphique la plus puissante"),
        gain: msg!("Affichage plus fluide sur un grand écran ou avec plusieurs terminaux qui défilent."),
        cost: msg!("Plus de batterie, de chaleur et de mémoire. Inutile si le PC n'a qu'une puce graphique."),
        field: |s| &mut s.fast_gpu,
    },
    Tweak {
        title: msg!("Couper les animations"),
        gain: msg!("Menus et panneaux s'affichent d'un coup, avec moins d'images à dessiner."),
        cost: msg!("Les ouvertures sont plus sèches à l'œil."),
        field: |s| &mut s.no_animations,
    },
    Tweak {
        title: msg!("Mesurer le PC moins souvent"),
        gain: msg!("Moins de travail au repos : la barre du bas se met à jour toutes les 10 secondes au lieu de 2."),
        cost: msg!("Processeur, mémoire et réseau affichés avec un peu de retard."),
        field: |s| &mut s.slow_monitor,
    },
];

#[cfg(test)]
pub fn titles() -> [&'static str; 5] {
    TWEAKS.map(|t| t.title)
}

/// Applique au programme les optimisations qui relèvent de Windows. Tout s'annule à la fermeture.
pub fn apply_process(s: &PerfSettings) {
    let class = if s.high_priority { ABOVE_NORMAL_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS };
    // Masque vide = Windows décide (réglage d'origine) ; masque sans état = jamais ralenti.
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: if s.no_throttle { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
        StateMask: 0,
    };
    // SAFETY : appels sur le processus courant, avec une structure valide pendant l'appel.
    unsafe {
        let _ = SetPriorityClass(GetCurrentProcess(), class);
        let size = size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32;
        let _ = SetProcessInformation(GetCurrentProcess(), ProcessPowerThrottling, (&raw const state).cast(), size);
    }
}

/// Durée d'une entrée, en secondes ; les sorties vont plus vite ([`EXIT`]).
pub const ENTER: f32 = 0.16;
const EXIT: f32 = 0.12;

/// Durée d'une sortie ; nulle quand les animations sont coupées.
pub fn exit_time(ctx: &egui::Context) -> f32 {
    ctx.style_of(ctx.theme()).animation_time.min(EXIT)
}

/// « Effets d'animation » de Windows. Vrai si Windows ne répond pas.
pub fn windows_animations() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};
    let mut on = windows::core::BOOL(1);
    // SAFETY : Windows écrit un BOOL dans `on`, valide pendant l'appel.
    let ok = unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some((&raw mut on).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).is_ok()
    };
    !ok || on.as_bool()
}

/// Durée des animations, remise d'aplomb si elle ne suit plus le réglage.
pub fn apply_animations(ctx: &egui::Context, on: bool) {
    let wanted = if on { ENTER } else { 0.0 };
    if ctx.style_of(ctx.theme()).animation_time != wanted {
        ctx.all_styles_mut(|st| st.animation_time = wanted);
    }
}

/// Choix de la carte graphique, lu avant l'ouverture de la fenêtre (sans rien migrer ni écrire).
pub fn wants_fast_gpu() -> bool {
    let read = || -> Option<bool> {
        let text = std::fs::read_to_string(hublot_core::Database::default_path().ok()?).ok()?;
        serde_json::from_str::<serde_json::Value>(&text).ok()?.pointer("/settings/perf/fast_gpu")?.as_bool()
    };
    read().unwrap_or(false)
}

impl HublotApp {
    pub fn perf_tweaks_ui(&mut self, ui: &mut egui::Ui, p: &Palette) -> bool {
        let before = self.db.settings.perf;
        let hint = tr!("Rien n'est activé d'office. Ces choix ne changent que Hublot, pas Windows ni tes connexions, \
                    et chacun s'annule en le décochant.");
        block(ui, p, tr!("Optimisations"), hint, |ui| {
            let s = &mut self.db.settings.perf;
            ui.horizontal_wrapped(|ui| {
                let all = PerfSettings { high_priority: true, no_throttle: true, fast_gpu: true, no_animations: true, slow_monitor: true };
                if ui.add_enabled_ui(*s != all, |ui| theme::primary_button(ui, ic::CHECK, tr!("Tout activer"))).inner.clicked() {
                    *s = all;
                }
                let default = PerfSettings::default();
                let back = ui.add_enabled_ui(*s != default, |ui| theme::icon_button(ui, ic::BACK, tr!("Revenir aux réglages d'origine")));
                if back.inner.clicked() {
                    *s = default;
                }
            });
            for t in &TWEAKS {
                ui.add_space(theme::SPACE_ML);
                ui.checkbox((t.field)(s), RichText::new(hublot_core::lang::tr(t.title)).color(p.text));
                ui.indent(t.title, |ui| {
                    ui.label(RichText::new(tr!("Ce que ça fait : {}", hublot_core::lang::tr(t.gain))).small().color(p.muted));
                    ui.label(RichText::new(tr!("Ce que ça coûte : {}", hublot_core::lang::tr(t.cost))).small().color(p.muted));
                });
            }
            if s.fast_gpu != self.gpu_at_start {
                ui.add_space(theme::SPACE_ML);
                ui.label(RichText::new(tr!("La carte graphique changera au prochain démarrage de Hublot.")).color(p.warn));
            }
            ui.add_space(theme::SPACE_ML);
            ui.label(
                RichText::new(
                    tr!("Le chiffrement du coffre n'est pas dans la liste : l'accélérer rendrait ton mot de passe maître plus facile à deviner."),
                )
                .small()
                .color(p.muted),
            );
        });
        let now = self.db.settings.perf;
        if now == before {
            return false;
        }
        apply_process(&now);
        self.sysmon.set_slow(now.slow_monitor);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Threading::GetPriorityClass;

    #[test]
    fn priorite_appliquee_puis_rendue() {
        let class = || unsafe { GetPriorityClass(GetCurrentProcess()) };
        apply_process(&PerfSettings { high_priority: true, no_throttle: true, ..Default::default() });
        assert_eq!(class(), ABOVE_NORMAL_PRIORITY_CLASS.0);
        apply_process(&PerfSettings::default());
        assert_eq!(class(), NORMAL_PRIORITY_CLASS.0);
    }

    #[test]
    fn animations_coupees_puis_rendues() {
        let ctx = egui::Context::default();
        apply_animations(&ctx, false);
        assert_eq!((ctx.style_of(ctx.theme()).animation_time, exit_time(&ctx)), (0.0, 0.0));
        apply_animations(&ctx, true);
        assert_eq!(ctx.style_of(ctx.theme()).animation_time, ENTER);
        assert!(exit_time(&ctx) < ENTER, "une sortie est plus rapide qu'une entrée");
    }
}
