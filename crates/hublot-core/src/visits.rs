//! Rapport d'intervention : les connexions faites chez un client, en une page HTML autonome.
//! Le document part chez le client : ni adresse, ni compte, ni mot de passe.
use std::collections::BTreeMap;

use crate::journal::{duration, Record};
use crate::lang;
use crate::multiping::{fmt_local_date, local_parts};

/// Période choisie dans le journal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Period {
    #[default]
    All,
    Week,
    ThisMonth,
    LastMonth,
}

impl Period {
    pub const ALL: [Period; 4] = [Period::All, Period::Week, Period::ThisMonth, Period::LastMonth];

    pub fn label(self) -> &'static str {
        match self {
            Period::All => tr!("Toutes les dates"),
            Period::Week => tr!("7 derniers jours"),
            Period::ThisMonth => tr!("Ce mois-ci"),
            Period::LastMonth => tr!("Le mois dernier"),
        }
    }

    /// Une connexion commencée à `start` en fait-elle partie ? Les mois sont ceux de l'heure locale.
    pub fn holds(self, start: u64, now: u64) -> bool {
        let month = |t: u64| {
            let [y, m, ..] = local_parts(t);
            u32::from(y) * 12 + u32::from(m)
        };
        match self {
            Period::All => true,
            Period::Week => start + 7 * 86_400 >= now,
            Period::ThisMonth => month(start) == month(now),
            Period::LastMonth => month(start) + 1 == month(now),
        }
    }
}

/// Temps de présence : deux connexions simultanées de la même personne ne comptent qu'une fois.
fn presence(records: &[&Record]) -> u64 {
    let mut by_person: BTreeMap<&str, Vec<(u64, u64)>> = BTreeMap::new();
    for r in records {
        if let Some(end) = r.end {
            by_person.entry(&r.windows_user).or_default().push((r.start, end.max(r.start)));
        }
    }
    let mut total = 0;
    for mut spans in by_person.into_values() {
        spans.sort_unstable();
        let mut reached = 0;
        for (start, end) in spans {
            total += end.saturating_sub(start.max(reached));
            reached = reached.max(end);
        }
    }
    total
}

pub(crate) fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

pub(crate) fn row(cells: &[&str], tag: &str) -> String {
    let cells: String = cells.iter().map(|c| format!("<{tag}>{}</{tag}>", escape(c))).collect();
    format!("<tr>{cells}</tr>\n")
}

const STYLE: &str = "body{font:15px/1.5 'Segoe UI',system-ui,sans-serif;color:#1c2430;max-width:860px;margin:40px auto;padding:0 24px}\
h1{font-size:26px;margin:0 0 4px}h2{font-size:17px;margin:32px 0 8px}p{margin:4px 0}\
.sums{display:flex;flex-wrap:wrap;gap:12px 40px;margin:24px 0}.sums b{display:block;font-size:22px}\
table{width:100%;border-collapse:collapse}th,td{text-align:left;padding:7px 12px 7px 0;border-bottom:1px solid #d5dbe3;vertical-align:top}\
th{font-weight:600}td{font-variant-numeric:tabular-nums;overflow-wrap:anywhere}tr{break-inside:avoid}thead{display:table-header-group}\
.note{color:#4d5a6b}button{font:inherit;padding:8px 16px;margin-bottom:24px;cursor:pointer}\
@media print{button{display:none}body{margin:0;max-width:none;padding:0}}";

pub(crate) fn day(t: u64) -> String {
    let [y, m, d, ..] = local_parts(t);
    lang::date(y.into(), m.into(), d.into())
}

/// Début d'un document : titre, client, et de quoi l'imprimer.
pub(crate) fn head(title: &str, client: &str) -> String {
    format!(
        "<!DOCTYPE html>\n<html lang=\"{}\">\n<head>\n<meta charset=\"utf-8\">\n<title>{} - {}</title>\n<style>{STYLE}</style>\n</head>\n<body>\n\
         <button type=\"button\" onclick=\"print()\">{}</button>\n<h1>{}</h1>\n<p><strong>{}</strong></p>\n",
        lang::current().code(),
        escape(title),
        escape(client),
        escape(tr!("Imprimer ou enregistrer en PDF")),
        escape(title),
        escape(client),
    )
}

/// Page du rapport. `live` : connexions encore ouvertes.
pub fn html(client: &str, records: &[&Record], live: &dyn Fn(&Record) -> bool, now: u64) -> String {
    let mut list = records.to_vec();
    list.sort_by_key(|r| r.start);
    let mut out = head(tr!("Rapport d'intervention"), client);
    if let (Some(first), Some(last)) = (list.first(), list.last()) {
        out += &format!("<p>{}</p>\n", escape(&tr!("Du {} au {}", day(first.start), day(last.start))));
    }
    let known: u64 = list.iter().filter_map(|r| r.seconds()).sum();
    out += &format!(
        "<div class=\"sums\"><p>{}<b>{}</b></p><p>{}<b>{}</b></p><p>{}<b>{}</b></p></div>\n",
        escape(tr!("Connexions")),
        list.len(),
        escape(tr!("Temps de présence")),
        duration(presence(&list)),
        escape(tr!("Durée cumulée")),
        duration(known),
    );
    out += &format!("<p class=\"note\">{}</p>\n", escape(tr!("Temps de présence : deux connexions ouvertes en même temps par la même personne comptent une seule fois. Durées en heures:minutes:secondes.")));
    let unknown = list.iter().filter(|r| r.end.is_none()).count();
    if unknown > 0 {
        out += &format!(
            "<p class=\"note\">{}</p>\n",
            escape(&trn!("{} connexion(s) sans durée connue, non comptée(s) dans les totaux.", unknown))
        );
    }

    let mut servers: BTreeMap<String, (&str, usize, u64)> = BTreeMap::new();
    for r in &list {
        let s = servers.entry(format!("{}\n{}", r.name.to_lowercase(), r.entry)).or_insert((&r.name, 0, 0));
        s.1 += 1;
        s.2 += r.seconds().unwrap_or(0);
    }
    out += &format!("<h2>{}</h2>\n<table>\n<thead>", escape(tr!("Par serveur")));
    out += &row(&[tr!("Serveur"), tr!("Connexions"), tr!("Durée cumulée")], "th");
    out += "</thead>\n<tbody>\n";
    for (name, n, seconds) in servers.values() {
        out += &row(&[name, &n.to_string(), &duration(*seconds)], "td");
    }
    out += &format!("</tbody>\n</table>\n<h2>{}</h2>\n<table>\n<thead>", escape(tr!("Détail des connexions")));
    out += &row(&[tr!("Début"), tr!("Durée"), tr!("Serveur"), tr!("Type"), tr!("Technicien")], "th");
    out += "</thead>\n<tbody>\n";
    for r in &list {
        let time = match r.seconds() {
            Some(s) => duration(s),
            None if live(r) => tr!("en cours").into(),
            None => tr!("inconnue").into(),
        };
        out += &row(&[&fmt_local_date(r.start), &time, &r.name, &r.kind, &r.windows_user], "td");
    }
    out += &format!("</tbody>\n</table>\n<p class=\"note\">{}</p>\n</body>\n</html>\n", escape(&tr!("Fait le {}", day(now))));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Entry, Protocol};

    fn record(name: &str, start: u64, end: Option<u64>) -> Record {
        let e = Entry { host: "10.9.8.7".into(), username: "adm-secret".into(), ..Entry::new(name, Protocol::Rdp) };
        Record { start, end, windows_user: "camille".into(), ..Record::new(&e, false) }
    }

    #[test]
    fn periods_follow_local_months() {
        // 15 mars 2026 à midi, loin des changements de mois.
        let now = 1_773_576_000;
        let day = 86_400;
        let held = |p: Period, ago: u64| p.holds(now - ago * day, now);
        assert!(held(Period::All, 4000));
        assert!(held(Period::Week, 6) && !held(Period::Week, 8));
        assert!(held(Period::ThisMonth, 10) && !held(Period::ThisMonth, 20));
        assert!(held(Period::LastMonth, 20) && !held(Period::LastMonth, 10) && !held(Period::LastMonth, 60));
        // Janvier suit décembre.
        let january = now - 60 * day;
        assert!(Period::LastMonth.holds(january - 20 * day, january));
    }

    #[test]
    fn overlapping_sessions_count_once_per_person() {
        let (a, b, c) = (record("a", 100, Some(200)), record("b", 150, Some(260)), record("c", 400, None));
        assert_eq!(presence(&[&b, &a, &c]), 160);
        let other = Record { windows_user: "sacha".into(), ..record("d", 100, Some(200)) };
        assert_eq!(presence(&[&a, &other]), 200);
        // Horloge reculée pendant la connexion.
        assert_eq!(presence(&[&record("e", 500, Some(300))]), 0);
    }

    /// Le client ne voit ni adresse ni compte, et un nom ne peut pas injecter de code dans la page.
    #[test]
    fn page_has_no_address_and_escapes_names() {
        let (a, b) = (record("<script>alert(1)</script>", 1_773_576_000, Some(1_773_579_661)), record("SRV-AD", 1_773_480_000, None));
        let page = html("Acme & fils", &[&a, &b], &|r| r.id == b.id, 1_773_600_000);
        assert!(!page.contains("10.9.8.7") && !page.contains("adm-secret"), "{page}");
        assert!(!page.contains("<script") && page.contains("&lt;script&gt;alert(1)"), "{page}");
        assert!(page.contains("Acme &amp; fils") && page.contains("1:01:01") && page.contains("en cours"));
        assert!(
            page.find("SRV-AD</td><td>RDP").unwrap() < page.find("&lt;/script&gt;</td><td>RDP").unwrap(),
            "de la plus ancienne à la plus récente"
        );
        assert!(page.contains("1 connexion sans durée connue, non comptée dans les totaux."), "{page}");
    }
}
