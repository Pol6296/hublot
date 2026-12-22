//! Page « Problèmes » murale : HTML local, sans script ni réseau, lisible à trois mètres.
//!
//! Toutes les tailles dérivent de la hauteur de l'écran (`--u`, un centième), pour
//! rester identiques en 1080p et en 4K quelle que soit la mise à l'échelle de Windows.
use std::fmt::Write;

use hublot_core::supervision::zabbix::severity_label;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::Storage::FileSystem::FileTimeToLocalFileTime;

use super::{duration, Board, Row, ServerView};

/// Emplacements de même hauteur sous l'en-tête : bandeaux d'abord, puis problèmes.
const SLOTS: usize = 9;
/// Bandeaux détaillés ; les serveurs suivants sont comptés sur une ligne.
const BANDS: usize = 3;
/// Au-delà, un texte ne tient de toute façon pas sur la ligne.
const MAX_CHARS: usize = 300;

const STYLE: &str = "
:root{--u:min(1vh,.62vw)}
*{box-sizing:border-box;margin:0;padding:0}
html,body{height:100%;overflow:hidden;background:#0b0e12;color:#f4f6f8;cursor:none}
body{font-family:'Segoe UI',sans-serif;font-variant-numeric:tabular-nums;font-size:calc(var(--u)*2.6);line-height:1.25}
main{height:100%;display:flex;flex-direction:column;padding:calc(var(--u)*1.4) calc(var(--u)*3) 0}
header{flex:none;height:calc(var(--u)*13.6);display:flex;align-items:center;gap:calc(var(--u)*4)}
.total{flex:none;display:flex;align-items:center;gap:calc(var(--u)*1.6);font-size:calc(var(--u)*3.4);line-height:1.15}
.total b{font-size:calc(var(--u)*11.5);line-height:1;font-weight:600}
.split{flex:1;display:grid;grid-template-columns:repeat(3,max-content);gap:calc(var(--u)*1) calc(var(--u)*3.4);min-width:0}
.split div{display:flex;align-items:center;gap:calc(var(--u)*1)}
.split b{font-size:calc(var(--u)*3.4);line-height:1.1}
.time{flex:none;margin-left:auto;text-align:right;color:#c3cad3}
.time b{display:block;font-size:calc(var(--u)*7);line-height:1.05;font-weight:600;color:#f4f6f8}
.g{flex:none;display:inline-flex;align-items:flex-end;gap:calc(var(--u)*.35);height:calc(var(--u)*3)}
.g i{width:calc(var(--u)*.75);border:calc(var(--u)*.16) solid #8d98a5}
.g i:nth-child(1){height:36%}.g i:nth-child(2){height:52%}.g i:nth-child(3){height:68%}.g i:nth-child(4){height:84%}.g i:nth-child(5){height:100%}
.g .on{background:var(--c);border-color:var(--c)}
.s1{--c:#8fbaff}.s2{--c:#ffe08a}.s3{--c:#ffbe4d}.s4{--c:#ff9550}.s5{--c:#ff6f61}
.row,.band,.more{flex:none;height:calc(var(--u)*8.7);display:flex;align-items:center}
.row{gap:calc(var(--u)*2.4);border-top:calc(var(--u)*.16) solid #2b323b}
.sev{flex:none;width:calc(var(--u)*25);display:flex;align-items:center;gap:calc(var(--u)*1.4);font-size:calc(var(--u)*3)}
.what{flex:1;min-width:0}
.name,.where{display:flex;white-space:nowrap}
.name span,.where b,.where span{line-height:1.34;overflow:hidden;text-overflow:ellipsis;unicode-bidi:isolate}
.name{font-size:calc(var(--u)*3.6);font-weight:600}
.where{gap:calc(var(--u)*1.8);font-size:calc(var(--u)*2.7);color:#c3cad3}
.where b{flex:none;max-width:70%;color:#f4f6f8;font-weight:600}
.age{flex:none;text-align:right;white-space:nowrap;font-size:calc(var(--u)*3.4)}
.age span{display:block;font-size:calc(var(--u)*2.5);color:#c3cad3}
.old .name,.old .where,.old .where b,.old .sev,.old .age{color:#b4bdc7;font-weight:400}
.old .g{--c:#b4bdc7}
.old .age span{color:#f4f6f8;font-weight:600}
.band{gap:calc(var(--u)*2.4);margin:0 calc(var(--u)*-3);padding:0 calc(var(--u)*3);background:#f4f6f8;color:#0b0e12;white-space:nowrap;border-bottom:calc(var(--u)*.5) solid #0b0e12}
.band strong{flex:none;font-size:calc(var(--u)*3.8);font-weight:700}
.band b{flex:none;max-width:35%;font-size:calc(var(--u)*3.4);font-weight:600}
.band b,.band span{line-height:1.36;overflow:hidden;text-overflow:ellipsis;unicode-bidi:isolate}
.band span{flex:1;min-width:0;font-size:calc(var(--u)*2.8)}
.band em{flex:none;font-style:normal;font-size:calc(var(--u)*2.8)}
.more{height:calc(var(--u)*5.4);font-size:calc(var(--u)*3.2);font-weight:600;border-top:calc(var(--u)*.16) solid #2b323b}
.calm{flex:1;display:flex;flex-direction:column;align-items:center;justify-content:center;text-align:center;padding-bottom:calc(var(--u)*12);font-size:calc(var(--u)*3.6);color:#c3cad3}
.calm h1{font-size:calc(var(--u)*13);line-height:1.2;font-weight:600;color:#f4f6f8}
.calm .ok{width:calc(var(--u)*9);height:calc(var(--u)*17);margin-bottom:calc(var(--u)*4);border:solid #6fdc9a;border-width:0 calc(var(--u)*2) calc(var(--u)*2) 0;transform:rotate(42deg)}
";

/// Page complète, pour le premier chargement.
pub fn html(board: &Board, now: i64) -> String {
    format!(
        "<!doctype html><html lang=\"fr\"><head><meta charset=\"utf-8\">\
         <meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'\">\
         <title>Problèmes</title><style>{STYLE}</style></head><body>{}</body></html>",
        body(board, now)
    )
}

/// Contenu de `<body>` : la TV le remplace sur place, sans recharger la page.
pub fn body(board: &Board, now: i64) -> String {
    let unknown: Vec<&ServerView> = board.servers.iter().filter(|s| !s.known(now)).collect();
    let mut out = String::with_capacity(16 << 10);
    out.push_str("<main>");
    header(&mut out, board, !unknown.is_empty(), now);

    for s in unknown.iter().take(BANDS) {
        band(&mut out, s, now);
    }
    let mut slots = SLOTS - unknown.len().min(BANDS);
    if let Some(n) = unknown.len().checked_sub(BANDS).filter(|n| *n > 0) {
        slots -= 1;
        let _ =
            write!(out, "<div class=\"band\"><strong>{}</strong></div>", plural(n, "autre serveur sans état", "autres serveurs sans état"));
    }

    for r in board.rows.iter().take(slots) {
        row(&mut out, r, current(r, &board.servers, now), now);
    }
    let hidden = board.rows.len().saturating_sub(slots);
    if hidden > 0 {
        let _ = write!(out, "<div class=\"more\">+ {}</div>", plural(hidden, "autre problème", "autres problèmes"));
    }
    if board.rows.is_empty() {
        empty(&mut out, &board.servers, unknown.len(), now);
    }
    out.push_str("</main>");
    out
}

fn header(out: &mut String, board: &Board, unknown: bool, now: i64) {
    out.push_str("<header>");
    let n = board.rows.len();
    if n > 0 {
        let label = match (n, unknown) {
            (1, false) => "problème",
            (_, false) => "problèmes",
            (1, true) => "dernier<br>problème connu",
            (_, true) => "derniers<br>problèmes connus",
        };
        let _ = write!(out, "<div class=\"total\"><b>{n}</b><span>{label}</span></div><div class=\"split\">");
        for s in (0..=5u8).rev() {
            let n = board.rows.iter().filter(|r| r.severity.min(5) == s).count();
            if n > 0 {
                let _ = write!(out, "<div>{}<b>{n}</b>{}</div>", gauge(s), severity_label(s));
            }
        }
        out.push_str("</div>");
    }
    let t = local(now);
    let _ = write!(out, "<div class=\"time\"><b>{}</b>{}</div></header>", clock(t), date(t));
}

fn band(out: &mut String, s: &ServerView, now: i64) {
    let reason = s.failure.as_deref().unwrap_or(if s.last_ok.is_some() { "relevé trop ancien" } else { "" });
    let age = match s.last_ok {
        Some(t) => format!("dernier relevé il y a {}", duration(now - t)),
        None => "aucun relevé réussi".into(),
    };
    let _ = write!(
        out,
        "<div class=\"band\"><strong>ÉTAT INCONNU</strong><b>{}</b><span>{}</span><em>{age}</em></div>",
        escape(&s.name),
        escape(reason)
    );
}

fn row(out: &mut String, r: &Row, current: bool, now: i64) {
    let note = match (current, r.acknowledged) {
        (false, _) => "<span>à vérifier</span>",
        (true, true) => "<span>acquitté</span>",
        (true, false) => "",
    };
    let s = r.severity.min(5);
    let _ = write!(
        out,
        "<div class=\"row{}\"><div class=\"sev\">{}{}</div><div class=\"what\"><div class=\"name\"><span>{}</span></div>\
         <div class=\"where\"><b>{}</b><span>{}</span></div></div><div class=\"age\">{}{note}</div></div>",
        if current { "" } else { " old" },
        gauge(s),
        severity_label(s),
        escape(&r.name),
        escape(&r.host),
        escape(&r.client),
        duration(now - r.since),
    );
}

/// La ligne vient-elle d'un relevé récent ? Une ligne ne dit pas de quel serveur elle vient :
/// dès qu'un serveur est inconnu, seules celles au nom d'un serveur connu sont sûres.
fn current(r: &Row, servers: &[ServerView], now: i64) -> bool {
    let known = |s: &ServerView| s.known(now);
    let mut same = servers.iter().filter(|s| s.name == r.client).peekable();
    if same.peek().is_some() {
        same.all(known)
    } else {
        !servers.is_empty() && servers.iter().all(known)
    }
}

/// Aucune ligne : tout va bien, rien de configuré, ou rien de sûr.
fn empty(out: &mut String, servers: &[ServerView], unknown: usize, now: i64) {
    if servers.is_empty() {
        out.push_str("<div class=\"calm\"><h1>Aucun serveur Zabbix configuré</h1></div>");
        return;
    }
    if unknown > 0 {
        let _ = write!(
            out,
            "<div class=\"calm unsure\"><h1>État incomplet</h1><p>{} sur {} sans relevé récent : des problèmes peuvent exister.</p></div>",
            unknown,
            plural(servers.len(), "serveur Zabbix", "serveurs Zabbix")
        );
        return;
    }
    // Le relevé le plus ancien : tous les serveurs ont été lus au moins depuis.
    let t = servers.iter().filter_map(|s| s.last_ok).min().unwrap_or(now);
    let _ = write!(
        out,
        "<div class=\"calm\"><div class=\"ok\"></div><h1>Aucun problème</h1><p>{}</p><p>Dernier relevé à {}, il y a {}</p></div>",
        plural(servers.len(), "serveur Zabbix surveillé", "serveurs Zabbix surveillés"),
        clock(local(t)),
        duration(now - t)
    );
}

/// Gravité en cinq barres montantes : lisible sans la couleur.
fn gauge(severity: u8) -> String {
    let bars: String = (1..=5).map(|i| if i <= severity { "<i class=\"on\"></i>" } else { "<i></i>" }).collect();
    format!("<span class=\"g s{severity}\">{bars}</span>")
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().take(MAX_CHARS) {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// Heure Unix décalée à l'heure de Windows.
fn local(unix: i64) -> i64 {
    /// Secondes entre 1601 (FILETIME) et 1970.
    const EPOCH: i64 = 11_644_473_600;
    let ticks = ((unix + EPOCH) * 10_000_000) as u64;
    let utc = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let mut out = FILETIME::default();
    // SAFETY : deux structures valides le temps de l'appel.
    if unsafe { FileTimeToLocalFileTime(&utc, &mut out) }.is_err() {
        return unix;
    }
    ((u64::from(out.dwHighDateTime) << 32 | u64::from(out.dwLowDateTime)) / 10_000_000) as i64 - EPOCH
}

fn clock(local: i64) -> String {
    let s = local.rem_euclid(86_400);
    format!("{:02}:{:02}", s / 3600, s % 3600 / 60)
}

/// « mardi 22 décembre 2026 » (jours → date civile, algorithme de H. Hinnant).
fn date(local: i64) -> String {
    const DAYS: [&str; 7] = ["jeudi", "vendredi", "samedi", "dimanche", "lundi", "mardi", "mercredi"];
    const MONTHS: [&str; 12] =
        ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
    let days = local.div_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    let first = if day == 1 { "er" } else { "" };
    format!("{} {day}{first} {} {year}", DAYS[days.rem_euclid(7) as usize], MONTHS[(month - 1) as usize])
}

#[cfg(test)]
mod tests {
    use super::super::{Row, ServerView};
    use super::*;

    const NOW: i64 = 1_782_000_000;

    fn server(name: &str, failure: Option<&str>, age: Option<i64>) -> ServerView {
        ServerView { name: name.into(), failure: failure.map(Into::into), last_ok: age.map(|a| NOW - a) }
    }

    fn row(severity: u8, host: &str, client: &str, name: &str) -> Row {
        Row { severity, host: host.into(), client: client.into(), name: name.into(), since: NOW - 725, acknowledged: false, entry: None }
    }

    fn count(html: &str, needle: &str) -> usize {
        html.matches(needle).count()
    }

    #[test]
    fn textes_echappes_partout() {
        let evil = "<img src=x onerror=\"a('b')\">&amp;";
        let safe = "&lt;img src=x onerror=&quot;a(&#39;b&#39;)&quot;&gt;&amp;amp;";
        let board = Board { servers: vec![server(evil, Some(evil), Some(10))], rows: vec![row(3, evil, evil, evil)] };
        let h = html(&board, NOW);
        assert!(!h.contains("<img"));
        // Serveur, raison, hôte, client, problème.
        assert_eq!(count(&h, safe), 5);
    }

    #[test]
    fn page_sans_script_ni_ressource() {
        let h = html(&Board { servers: vec![server("Z", None, Some(5))], rows: vec![row(5, "h", "c", "p")] }, NOW);
        assert!(h.starts_with("<!doctype html>"));
        assert!(h.contains("content=\"default-src 'none'; style-src 'unsafe-inline'\""));
        for banned in ["<script", "http://", "https://", "url(", "@import", "animation", "transition", "px"] {
            assert!(!h.contains(banned), "{banned}");
        }
    }

    #[test]
    fn inconnu_jamais_presente_comme_sain() {
        let cases = [
            server("Zbx", Some("serveur injoignable"), Some(20)),
            server("Zbx", None, Some(151)),
            server("Zbx", None, None),
            server("Zbx", Some("jeton refusé"), None),
        ];
        for s in cases {
            for others in [vec![], vec![server("Sain", None, Some(5))]] {
                let servers = others.into_iter().chain([s.clone()]).collect();
                let h = html(&Board { servers, rows: vec![] }, NOW);
                assert!(!h.to_lowercase().contains("aucun problème"), "{s:?}");
                assert!(!h.contains("class=\"calm\""));
                assert_eq!(count(&h, "ÉTAT INCONNU"), 1);
                assert!(h.contains("Zbx"));
            }
        }
    }

    #[test]
    fn bandeau_raison_et_age() {
        let h = html(&Board { servers: vec![server("Zbx", Some("jeton refusé"), Some(725))], rows: vec![] }, NOW);
        assert!(h.contains("jeton refusé") && h.contains("dernier relevé il y a 12 min"));
        let h = html(&Board { servers: vec![server("Zbx", None, None)], rows: vec![] }, NOW);
        assert!(h.contains("aucun relevé réussi"));
        let h = html(&Board { servers: vec![server("Zbx", None, Some(400))], rows: vec![] }, NOW);
        assert!(h.contains("relevé trop ancien") && h.contains("dernier relevé il y a 6 min"));
    }

    #[test]
    fn problemes_anciens_marques() {
        let servers = vec![server("Sain", None, Some(5)), server("Perdu", Some("serveur injoignable"), Some(900))];
        let rows = vec![row(5, "h1", "Perdu", "a"), row(4, "h2", "Sain", "b"), row(3, "h3", "Dossier client", "c")];
        let h = html(&Board { servers: servers.clone(), rows: rows.clone() }, NOW);
        // Un client qui n'est pas le nom d'un serveur connu ne peut pas être garanti à jour.
        assert_eq!(count(&h, "à vérifier"), 2);
        assert_eq!(count(&h, "class=\"row old\""), 2);
        let h = html(&Board { servers: vec![servers[0].clone()], rows }, NOW);
        assert_eq!(count(&h, "à vérifier"), 0);
    }

    #[test]
    fn cinq_cents_problemes() {
        let rows: Vec<Row> = (0..500).map(|i| row((5 - i / 100) as u8, &format!("srv-{i}"), "Z", "p")).collect();
        let board = |servers| Board { servers, rows: rows.clone() };
        let h = html(&board(vec![server("Z", None, Some(5))]), NOW);
        assert_eq!(count(&h, "class=\"row\""), 9);
        assert!(h.contains(">500<") && h.contains("+ 491 autres problèmes"));
        assert!(h.len() < 40_000);
        // Les bandeaux prennent la place de lignes, jamais plus de quatre.
        let h = html(&board((0..10).map(|i| server(&format!("S{i}"), Some("x"), None)).collect()), NOW);
        assert_eq!(count(&h, "class=\"row old\""), 5);
        assert!(h.contains("+ 495 autres problèmes") && h.contains("7 autres serveurs"));
        let h = html(&Board { servers: vec![server("Z", None, Some(5))], rows: rows[..10].to_vec() }, NOW);
        assert!(h.contains("+ 1 autre problème<"));
    }

    #[test]
    fn tout_va_bien() {
        let h = html(&Board { servers: vec![server("A", None, Some(5)), server("B", None, Some(90))], rows: vec![] }, NOW);
        assert!(h.contains("Aucun problème") && h.contains("2 serveurs Zabbix surveillés") && h.contains("il y a 1 min"));
        assert!(!h.contains("INCONNU"));
        let h = html(&Board { servers: vec![server("A", None, Some(5))], rows: vec![] }, NOW);
        assert!(h.contains("1 serveur Zabbix surveillé"));
    }

    #[test]
    fn aucun_serveur() {
        let h = html(&Board::default(), NOW);
        assert!(h.contains("Aucun serveur Zabbix configuré") && !h.contains("Aucun problème"));
        // Des lignes sans serveur ne prouvent rien : elles restent marquées.
        let h = html(&Board { servers: vec![], rows: vec![row(5, "h", "c", "p")] }, NOW);
        assert!(!h.contains("Aucun problème"));
    }

    #[test]
    fn gravite_en_mots_et_en_jauge() {
        for (s, word, on) in [
            (0, "Non classé", 0),
            (1, "Information", 1),
            (2, "Avertissement", 2),
            (3, "Moyen", 3),
            (4, "Haut", 4),
            (5, "Désastre", 5),
            (9, "Désastre", 5),
        ] {
            let h = body(&Board { servers: vec![server("Z", None, Some(5))], rows: vec![row(s, "h", "c", "p")] }, NOW);
            // Une fois dans l'en-tête, une fois sur la ligne.
            assert_eq!(count(&h, word), 2, "{word}");
            assert_eq!(count(&h, "<i class=\"on\">"), 2 * on, "{word}");
        }
    }

    #[test]
    fn date_en_francais() {
        assert_eq!(date(1_782_000_000), "dimanche 21 juin 2026");
        assert_eq!(clock(1_782_000_000), "00:00");
        assert_eq!(date(1_772_323_199), "samedi 28 février 2026");
        assert_eq!(date(1_772_323_200), "dimanche 1er mars 2026");
        assert_eq!(date(951_782_400), "mardi 29 février 2000");
        assert_eq!(clock(951_782_400 + 13 * 3600 + 7 * 60), "13:07");
    }

    #[test]
    fn heure_locale_plausible() {
        let shift = local(NOW) - NOW;
        assert!(shift.abs() <= 14 * 3600 && shift % 900 == 0);
    }
}
