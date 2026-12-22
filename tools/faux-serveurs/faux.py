#!/usr/bin/env python3
"""Faux serveurs Zabbix 7.0 et Grafana, pour les essais seulement. Voir LISEZMOI.md."""

import argparse
import collections
import html
import http.client
import json
import re
import shutil
import socket
import ssl
import subprocess
import sys
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qsl, quote, urlsplit

JETON_ZABBIX = "jeton-fictif-zabbix"
JETON_GRAFANA = "jeton-fictif-grafana"
SCENARIOS = ("normal", "vide", "gros", "refuse", "lent", "invalide", "version", "coupe", "memeip")
METHODES = ("apiinfo.version", "host.get", "problem.get", "trigger.get")
DELAI_LENT = 30
COOKIE = "grafana_session=session-fictive"
DEPART = int(time.time())

# --- Données fictives ---

# (hostid, nom technique, nom affiché, ip, dns, en maintenance)
HOTES = [
    ("10101", "srv-ad01", "Dubois - Contrôleur de domaine", "192.0.2.10", "", False),
    ("10102", "srv-fichiers", "Dubois - Serveur de fichiers", "192.0.2.11", "fichiers.dubois.test", False),
    ("10103", "fw-dubois", "Dubois - Pare-feu", "192.0.2.1", "", False),
    ("10104", "srv-compta", "Martin - Comptabilité", "192.0.2.20", "", False),
    ("10105", "nas-martin", "Martin - NAS", "192.0.2.21", "", False),
    ("10106", "imp-martin", "Martin - Imprimante accueil", "192.0.2.22", "", False),
    ("10107", "srv-web", "Lefèvre - Site web", "192.0.2.30", "www.lefevre.test", False),
    ("10108", "srv-mail", "Lefèvre - Messagerie", "192.0.2.31", "mail.lefevre.test", False),
    ("10109", "sw-atelier", "Lefèvre - Commutateur atelier", "192.0.2.32", "", False),
    ("10110", "srv-sauvegarde", "Atelier Nord - Sauvegarde", "", "sauvegarde.atelier.test", False),
    ("10111", "srv-hyperv", "Atelier Nord - Hyperviseur", "192.0.2.40", "", True),
    ("10112", "wifi-atelier", "Atelier Nord - Borne Wi-Fi", "192.0.2.41", "", False),
]
SANS_PROBLEME = "10112"

# (hostid, nom, gravité, âge en secondes, acquitté). La maintenance n'en a pas : Zabbix les masque.
PROBLEMES = [
    ("10101", "Service NTDS arrêté", 5, 420, "0"),
    ("10102", "Disque D: presque plein (96 %)", 4, 5400, "0"),
    ("10103", "Perte de paquets sur le lien WAN", 3, 900, "1"),
    ("10104", "Mémoire utilisée au-dessus de 90 %", 2, 1800, "0"),
    ("10105", "Température du disque 2 élevée", 3, 7200, "0"),
    ("10106", "Toner noir bientôt vide", 1, 86400, "1"),
    ("10107", "Certificat <b>www.lefevre.test</b> expire dans 7 jours & plus", 2, 3600, "0"),
    ("10108", "File d'attente des messages en hausse", 4, 300, "0"),
    ("10109", "Port 12 redémarré", 0, 120, "0"),
    ("10110", "Dernière sauvegarde en échec", 4, 25200, "0"),
]
# Problème dont le trigger est désactivé : trigger.get (monitored) ne le renvoie pas, le client l'ignore.
ORPHELIN = ("10102", "Ancienne alerte d'un trigger désactivé", 5, 999999, "0")


def interfaces(ip, dns):
    return [{"ip": ip, "dns": dns}]


def hotes(scenario):
    for hostid, tech, nom, ip, dns, maintenance in HOTES:
        if scenario == "memeip" and hostid == "10104":
            ip = "192.0.2.10"
        yield {"hostid": hostid, "host": tech, "name": nom, "maintenance_status": "1" if maintenance else "0",
               "interfaces": interfaces(ip, dns)}


def problemes(scenario):
    """Couples (problème au format de l'API, hostid du trigger ou None si désactivé)."""
    if scenario == "vide":
        return []
    liste = [(p, p[0]) for p in PROBLEMES] + [(ORPHELIN, None)]
    if scenario == "gros":
        cibles = [h[0] for h in HOTES if not h[5] and h[0] != SANS_PROBLEME]
        liste = [((c, f"Alerte fictive n° {i + 1}", i % 6, 60 + i * 37, str(i % 2)), c)
                 for i, c in ((i, cibles[i % len(cibles)]) for i in range(500))]
    return [({"eventid": str(90001 + i), "objectid": str(20001 + i), "name": nom, "severity": str(gravite),
              "clock": str(DEPART - age), "acknowledged": acquitte}, cible)
            for i, ((_, nom, gravite, age, acquitte), cible) in enumerate(liste)]


DOSSIERS = {"f-dubois": "Cabinet Dubois", "f-martin": "Garage Martin", "f-lefevre": "Imprimerie Lefèvre"}
# (uid, slug, titre, dossier)
TABLEAUX = [
    ("dubois-srv", "serveurs-dubois", "Serveurs du cabinet", "f-dubois"),
    ("dubois-net", "reseau-dubois", "Réseau et pare-feu", "f-dubois"),
    ("martin-nas", "stockage-martin", "Stockage et sauvegardes", "f-martin"),
    ("lefevre-web", "site-web-lefevre", "Site web et messagerie", "f-lefevre"),
    ("lefevre-atelier", "atelier-lefevre", "Atelier : énergie et température", "f-lefevre"),
]


def tableaux(scenario):
    if scenario == "vide":
        return []
    if scenario == "gros":
        dossiers = list(DOSSIERS)
        return [(f"gros-{i:03}", f"tableau-{i:03}", f"Tableau fictif {i:03}", dossiers[i % 3]) for i in range(500)]
    return TABLEAUX


# --- État partagé ---


class Etat:
    def __init__(self):
        self.scenario = "normal"
        self.delai_lent = DELAI_LENT
        self.journal = collections.deque(maxlen=2000)

    def noter(self, serveur, methode, autorisation, refusee=False):
        """Ne reçoit jamais de valeur d'en-tête ni de corps : seulement un nom filtré et un booléen."""
        self.journal.append({"serveur": serveur, "methode": methode, "authorization": autorisation, "refusee": refusee})


# --- Pages HTML ---

STYLE = """
body{margin:0;background:#111217;color:#ccccdc;font:14px system-ui,sans-serif}
header{display:flex;gap:16px;padding:10px 16px;background:#181b1f;border-bottom:1px solid #2c3235}
a{color:#6e9fff}h1{font-size:16px;margin:0}
main{display:grid;grid-template-columns:repeat(2,1fr);gap:10px;padding:10px}
section{background:#181b1f;border:1px solid #2c3235;border-radius:4px;padding:8px}
section h2{font-size:13px;margin:0 0 6px}svg{width:100%;height:36vh;display:block}
.v{font-size:56px;text-anchor:middle}form{margin:15vh auto;width:280px;display:grid;gap:10px}
input,button{padding:8px;background:#0b0c0e;color:#ccccdc;border:1px solid #2c3235}button{background:#3d71d9;color:#fff}
"""

SCRIPT = """
const N=60,alea=(v)=>Math.max(5,Math.min(95,v+(Math.random()-.5)*14));
const series=[...Array(3)].map((_,i)=>{let v=30+20*i;return [...Array(N)].map(()=>v=alea(v))});
const points=(s)=>s.map((v,i)=>(i*400/(N-1)).toFixed(1)+','+(100-v).toFixed(1)).join(' ');
function dessiner(){
 series.forEach(s=>{s.shift();s.push(alea(s[s.length-1]))});
 document.querySelectorAll('polyline').forEach(p=>p.setAttribute('points',points(series[p.dataset.s])));
 document.querySelector('polygon').setAttribute('points','0,100 '+points(series[0])+' 400,100');
 document.querySelectorAll('rect').forEach((r,i)=>{const h=series[i%3][N-1-i*3];r.setAttribute('height',h);r.setAttribute('y',100-h)});
 document.querySelector('.v').textContent=Math.round(series[1][N-1])+' %';
 document.querySelector('#heure').textContent=new Date().toLocaleTimeString('fr-FR');
}
dessiner();setInterval(dessiner,3000);
"""


def page(titre, corps):
    return (f'<!doctype html><html lang="fr"><meta charset="utf-8"><title>{html.escape(titre)}</title>'
            f"<style>{STYLE}</style><body>{corps}</body></html>")


def page_tableau(titre, dossier, kiosque):
    entete = "" if kiosque else (f'<header><a href="/">Grafana fictif</a><h1>{html.escape(dossier)} / {html.escape(titre)}</h1>'
                                 '<a href="/logout">Se déconnecter</a></header>')
    svg = '<svg viewBox="0 0 400 100" preserveAspectRatio="none">'
    grille = "".join(f'<line x1="0" x2="400" y1="{y}" y2="{y}" stroke="#2c3235"/>' for y in (25, 50, 75))
    ligne = lambda s, c: f'<polyline data-s="{s}" fill="none" stroke="{c}" stroke-width="2" vector-effect="non-scaling-stroke"/>'
    barres = "".join(f'<rect x="{i * 40 + 6}" width="28" fill="#73bf69"/>' for i in range(10))
    panneaux = [
        ("Charge processeur (%)", svg + grille + '<polygon fill="#5794f233"/>' + ligne(0, "#5794f2") + "</svg>"),
        ("Trafic réseau", svg + grille + ligne(1, "#73bf69") + ligne(2, "#ff9830") + "</svg>"),
        ("Occupation des disques", svg + grille + barres + "</svg>"),
        ('Disponibilité <span id="heure"></span>', '<svg viewBox="0 0 400 100"><text class="v" x="200" y="70" fill="#73bf69"></text></svg>'),
    ]
    contenu = "".join(f"<section><h2>{t}</h2>{g}</section>" for t, g in panneaux)
    return page(titre, f"{entete}<main>{contenu}</main><script>{SCRIPT}</script>")


def chemin_local(cible):
    """Cible de redirection limitée à ce serveur."""
    return cible if re.fullmatch(r"/(?![/\\])[\w\-./?=&%]*", cible or "", re.ASCII) else "/"


# --- Serveurs ---


class Requete(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    timeout = 15
    server_version = "Faux"
    sys_version = ""

    def log_message(self, *args):
        pass  # La ligne de requête pourrait contenir un secret : rien n'est écrit.

    def do_GET(self):
        self.traiter()

    def do_POST(self):
        self.traiter()

    def traiter(self):
        etat = self.server.etat
        url = urlsplit(self.path)
        try:
            longueur = int(self.headers.get("Content-Length") or 0)
        except ValueError:
            longueur = -1
        if not 0 <= longueur <= 1_000_000:
            self.close_connection = True
            return self.envoyer(400, "")
        corps = self.rfile.read(longueur)

        if url.path.startswith("/_"):
            return self.pilotage(url.path)
        scenario = etat.scenario
        if self.server.nom == "grafana":
            self.grafana(etat, scenario, url, corps)
        else:
            self.zabbix(etat, scenario, url, corps)

    def pilotage(self, chemin):
        etat = self.server.etat
        if self.command == "GET" and chemin == "/_journal":
            return self.json(200, list(etat.journal))
        nom = chemin.removeprefix("/_scenario/")
        if self.command == "GET" and chemin.startswith("/_scenario/") and nom in SCENARIOS:
            etat.scenario = nom
            return self.json(200, {"scenario": nom})
        self.json(404, {"scenarios": SCENARIOS})

    def perturber(self, scenario):
        """Applique `coupe` et `lent`. Renvoie True si la connexion est coupée."""
        if scenario == "coupe":
            self.close_connection = True
            self.connection.shutdown(socket.SHUT_RDWR)
            return True
        if scenario == "lent":
            time.sleep(self.server.etat.delai_lent)
        return False

    def envoyer(self, code, corps, genre="text/html; charset=utf-8", entetes=()):
        donnees = corps.encode()
        self.send_response(code)
        self.send_header("Content-Type", genre)
        self.send_header("Content-Length", str(len(donnees)))
        self.send_header("Cache-Control", "no-store")
        for nom, valeur in entetes:
            self.send_header(nom, valeur)
        if self.close_connection:
            self.send_header("Connection", "close")
        self.end_headers()
        self.wfile.write(donnees)

    def json(self, code, valeur):
        self.envoyer(code, json.dumps(valeur, ensure_ascii=False), "application/json")

    def rediriger(self, cible, entetes=()):
        self.envoyer(302, "", entetes=[("Location", cible), *entetes])

    # Zabbix

    def zabbix(self, etat, scenario, url, corps):
        autorisation = "Authorization" in self.headers
        try:
            demande = json.loads(corps)
        except ValueError:
            demande = None
        methode = demande.get("method") if isinstance(demande, dict) else None
        api = self.command == "POST" and url.path == "/api_jsonrpc.php" and not url.query
        # Un nom de méthode inattendu n'est noté que s'il a la forme d'une méthode.
        if not api:
            nom = "(requête hors API)"
        elif isinstance(methode, str) and re.fullmatch(r"[a-z]{1,20}\.[a-z]{1,20}", methode):
            nom = methode
        else:
            nom = "(illisible)"
        etat.noter(self.server.nom, nom, autorisation, not api or methode not in METHODES)

        if self.perturber(scenario):
            return
        if not api:
            return self.envoyer(404 if url.path != "/api_jsonrpc.php" else 405, "")
        if scenario == "invalide":
            return self.envoyer(200, "<html><body>Ceci n'est pas du JSON {</body></html>", "application/json")
        if self.headers.get_content_type() not in ("application/json-rpc", "application/json"):
            return self.envoyer(412, "")
        if demande is None:
            return self.erreur(None, -32700, "Parse error", "Invalid JSON.")
        identifiant = demande.get("id") if isinstance(demande, dict) else None
        if (not isinstance(demande, dict) or set(demande) != {"jsonrpc", "method", "params", "id"}
                or demande["jsonrpc"] != "2.0" or type(identifiant) not in (int, str)):
            return self.erreur(None, -32600, "Invalid request.", "Expected jsonrpc, method, params, id.")
        if methode not in METHODES:
            return self.erreur(identifiant, -32601, "Method not found.", "Méthode refusée : lecture seule.")
        params = demande["params"]

        if methode == "apiinfo.version":
            if autorisation:
                return self.erreur(identifiant, -32602, "Invalid params.",
                                   'The "apiinfo.version" method must be called without authorization header.')
            if params != []:
                return self.erreur(identifiant, -32602, "Invalid params.", "params must be [].")
            return self.resultat(identifiant, "7.2.1" if scenario == "version" else "7.0.5")

        # Forme du refus non documentée : supposée (voir LISEZMOI.md).
        if scenario == "refuse" or self.headers.get("Authorization") != f"Bearer {JETON_ZABBIX}":
            return self.erreur(identifiant, -32602, "Invalid params.", "Not authorized.")
        if not parametres_valides(methode, params):
            return self.erreur(identifiant, -32602, "Invalid params.", f"Paramètres inattendus pour {methode}.")

        if methode == "host.get":
            return self.resultat(identifiant, list(hotes(scenario)))
        if methode == "problem.get":
            return self.resultat(identifiant, [p for p, _ in problemes(scenario)])
        noms = {h[0]: h[2] for h in HOTES}
        demandes = {str(i) for i in params["triggerids"]}
        self.resultat(identifiant, [{"triggerid": p["objectid"], "hosts": [{"hostid": c, "name": noms[c]}]}
                                    for p, c in problemes(scenario) if c and p["objectid"] in demandes])

    def resultat(self, identifiant, valeur):
        self.json(200, {"jsonrpc": "2.0", "result": valeur, "id": identifiant})

    def erreur(self, identifiant, code, message, data):
        self.json(200, {"jsonrpc": "2.0", "error": {"code": code, "message": message, "data": data}, "id": identifiant})

    # Grafana

    def grafana(self, etat, scenario, url, corps):
        chemin = url.path
        tableau = re.fullmatch(r"/d/([a-z0-9-]{1,40})/[a-z0-9-]{1,60}", chemin)
        connu = chemin in ("/", "/login", "/logout", "/api/search", "/api/health") or tableau
        nom = f"{self.command} {chemin}" if connu and JETON_GRAFANA not in chemin else f"{self.command} (autre)"
        etat.noter("grafana", nom, "Authorization" in self.headers, self.command != "GET" and chemin != "/login")

        if self.perturber(scenario):
            return
        params = parse_qsl(url.query, keep_blank_values=True)
        connecte = COOKIE in [c.strip() for c in self.headers.get("Cookie", "").split(";")]

        if chemin == "/login":
            retour = chemin_local(dict(params).get("redirect"))
            if self.command == "POST":
                return self.rediriger(retour, [("Set-Cookie", f"{COOKIE}; Path=/; Max-Age=604800; HttpOnly; SameSite=Lax")])
            action = html.escape("/login?redirect=" + quote(retour, safe=""))
            return self.envoyer(200, page("Connexion - Grafana fictif",
                                          f'<form method="post" action="{action}"><h1>Grafana fictif</h1>'
                                          '<input value="demo" aria-label="Utilisateur" readonly>'
                                          "<button>Se connecter</button></form>"))
        if self.command != "GET":
            return self.json(405, {"message": "Lecture seule"})
        if chemin == "/api/health":
            return self.json(200, {"commit": "fictif", "database": "ok", "version": "11.0.0"})
        if chemin == "/api/search":
            return self.recherche(scenario, params)
        if chemin == "/logout":
            return self.rediriger("/login", [("Set-Cookie", "grafana_session=; Path=/; Max-Age=0")])
        if not connecte:
            return self.rediriger("/login?redirect=" + quote(self.path, safe=""))
        if chemin == "/":
            liens = "".join(f'<li><a href="/d/{u}/{s}">{html.escape(DOSSIERS[d])} / {html.escape(t)}</a></li>'
                            for u, s, t, d in tableaux(scenario))
            return self.envoyer(200, page("Grafana fictif", f"<ul>{liens}</ul>"))
        trouve = tableau and next((t for t in tableaux(scenario) if t[0] == tableau[1]), None)
        if not trouve:
            return self.envoyer(404, page("Introuvable", "<p>Dashboard introuvable.</p>"))
        self.envoyer(200, page_tableau(trouve[2], DOSSIERS[trouve[3]], "kiosk" in dict(params)))

    def recherche(self, scenario, params):
        if scenario == "refuse" or self.headers.get("Authorization") != f"Bearer {JETON_GRAFANA}":
            return self.json(401, {"message": "Invalid API key"})
        if scenario == "invalide":
            return self.envoyer(200, "[{ ceci n'est pas du JSON", "application/json")
        p = dict(params)
        genre, limite, numero = p.get("type"), p.get("limit", "1000"), p.get("page", "1")
        if (len(p) != len(params) or set(p) - {"type", "limit", "page"} or genre not in (None, "dash-db", "dash-folder")
                or not re.fullmatch(r"[1-9]\d{0,3}", limite) or int(limite) > 5000 or not re.fullmatch(r"[1-9]\d{0,5}", numero)):
            return self.json(400, {"message": "bad request"})
        dossiers = [{"id": i, "uid": u, "title": t, "url": f"/dashboards/f/{u}", "type": "dash-folder", "tags": [], "isStarred": False}
                    for i, (u, t) in enumerate(DOSSIERS.items(), 1)]
        fiches = [{"id": i, "uid": u, "title": t, "url": f"/d/{u}/{s}", "type": "dash-db", "tags": [], "isStarred": False,
                   "folderTitle": DOSSIERS[d], "folderUid": d}
                  for i, (u, s, t, d) in enumerate(tableaux(scenario), 101)]
        liste = {"dash-db": fiches, "dash-folder": dossiers if fiches else [], None: (dossiers + fiches) if fiches else []}[genre]
        debut = (int(numero) - 1) * int(limite)
        self.json(200, liste[debut:debut + int(limite)])


def liste_exacte(valeur, attendus):
    return isinstance(valeur, list) and all(isinstance(v, str) for v in valeur) and sorted(valeur) == sorted(attendus)


def parametres_valides(methode, p):
    """Exactement les paramètres envoyés par Hublot."""
    zero = lambda v: type(v) is int and v == 0
    if not isinstance(p, dict):
        return False
    if methode == "host.get":
        return (set(p) == {"output", "selectInterfaces", "monitored_hosts"} and p["monitored_hosts"] is True
                and liste_exacte(p["output"], ["hostid", "host", "name", "maintenance_status"])
                and liste_exacte(p["selectInterfaces"], ["ip", "dns"]))
    if methode == "problem.get":
        return (set(p) == {"output", "source", "object", "suppressed"} and zero(p["source"]) and zero(p["object"])
                and p["suppressed"] is False
                and liste_exacte(p["output"], ["eventid", "objectid", "name", "severity", "clock", "acknowledged"]))
    ids = p.get("triggerids")
    return (set(p) == {"output", "triggerids", "selectHosts", "monitored"} and p["monitored"] is True
            and liste_exacte(p["output"], ["triggerid"]) and liste_exacte(p["selectHosts"], ["hostid", "name"])
            and isinstance(ids, list) and bool(ids)
            and all(type(i) in (int, str) and re.fullmatch(r"\d+", str(i)) for i in ids)
            and len({str(i) for i in ids}) == len(ids))


class Serveur(ThreadingHTTPServer):
    daemon_threads = True
    # Sous Windows, la réutilisation d'adresse laisserait deux processus écouter le même port.
    allow_reuse_address = sys.platform != "win32"

    def __init__(self, port, nom, etat, tls=None):
        self.nom, self.etat, self.tls = nom, etat, tls
        super().__init__(("127.0.0.1", port), Requete)

    def finish_request(self, request, client_address):
        if not self.tls:
            return super().finish_request(request, client_address)
        # Poignée de main dans le fil de la requête, pour ne pas bloquer les autres.
        request.settimeout(10)
        with self.tls.wrap_socket(request, server_side=True) as chiffre:
            super().finish_request(chiffre, client_address)

    def handle_error(self, request, client_address):
        erreur = sys.exception()
        if not isinstance(erreur, OSError):  # Client parti ou certificat refusé : normal.
            print(f"erreur interne ({self.nom}) : {type(erreur).__name__}", file=sys.stderr)


def trouver_openssl():
    trouve = shutil.which("openssl")
    git = shutil.which("git")
    if not trouve and git:
        racine = Path(git).resolve().parent.parent
        trouve = next((str(c) for c in (racine / "usr/bin/openssl.exe", racine / "mingw64/bin/openssl.exe") if c.is_file()), None)
    if not trouve:
        raise SystemExit("openssl introuvable : ajoute-le au PATH (il est fourni avec Git pour Windows).")
    return trouve


def contexte_tls():
    """Certificat auto-signé neuf ; le dossier temporaire disparaît dès qu'il est chargé."""
    with tempfile.TemporaryDirectory(prefix="faux-tls-") as dossier:
        config, cle, certificat = (Path(dossier) / n for n in ("openssl.cnf", "cle.pem", "cert.pem"))
        config.write_text("[req]\ndistinguished_name=dn\n[dn]\n", encoding="ascii")
        commande = [trouver_openssl(), "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "7", "-config", str(config),
                    "-subj", "/CN=localhost", "-addext", "subjectAltName=DNS:localhost,IP:127.0.0.1",
                    "-keyout", str(cle), "-out", str(certificat)]
        fait = subprocess.run(commande, capture_output=True, text=True, errors="replace", timeout=60)
        if fait.returncode:
            raise SystemExit(f"openssl a échoué : {fait.stderr.strip()[-300:]}")
        contexte = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        contexte.load_cert_chain(certificat, cle)
    return contexte


def demarrer(port_zabbix, port_grafana, port_tls):
    etat = Etat()
    tls = contexte_tls() if port_tls is not None else None
    voulus = [(port_zabbix, "zabbix", None), (port_grafana, "grafana", None), (port_tls, "tls", tls)]
    serveurs = []
    for port, nom, contexte in voulus:
        if port is None:
            continue
        try:
            serveurs.append(Serveur(port, nom, etat, contexte))
        except OSError as e:
            raise SystemExit(f"port {port} ({nom}) indisponible : {e.strerror}")
        threading.Thread(target=serveurs[-1].serve_forever, daemon=True).start()
    return etat, serveurs


# --- Vérification ---


def verifier():
    debut = time.monotonic()
    etat, serveurs = demarrer(0, 0, 0)
    pz, pg, pt = (s.server_address[1] for s in serveurs)
    nombre = 0

    def controle(condition, quoi):
        nonlocal nombre
        if not condition:
            raise SystemExit(f"ÉCHEC [{etat.scenario}] : {quoi}")
        nombre += 1

    def http_(port, verbe, chemin, corps=None, entetes=None, tls=False, delai=10):
        c = (http.client.HTTPSConnection("127.0.0.1", port, timeout=delai, context=ssl._create_unverified_context())
             if tls else http.client.HTTPConnection("127.0.0.1", port, timeout=delai))
        try:
            c.request(verbe, chemin, corps, entetes or {})
            r = c.getresponse()
            return r.status, r.headers, r.read().decode()
        finally:
            c.close()

    def rpc(methode, params, jeton=JETON_ZABBIX, port=pz, **options):
        entetes = {"Content-Type": "application/json-rpc"}
        if jeton and methode != "apiinfo.version":
            entetes["Authorization"] = f"Bearer {jeton}"
        corps = json.dumps({"jsonrpc": "2.0", "method": methode, "params": params, "id": 1})
        return http_(port, "POST", "/api_jsonrpc.php", corps, entetes, **options)

    def lire(methode, params, **options):
        code, _, texte = rpc(methode, params, **options)
        controle(code == 200, f"{methode} : HTTP {code}")
        return json.loads(texte)

    def recherche(requete="type=dash-db&limit=1000&page=1", jeton=JETON_GRAFANA):
        code, _, texte = http_(pg, "GET", f"/api/search?{requete}", entetes={"Authorization": f"Bearer {jeton}"})
        return code, texte

    def scenario(nom, port=pz):
        controle(http_(port, "GET", f"/_scenario/{nom}", tls=port == pt)[0] == 200, f"passage au scénario {nom}")

    h = {"output": ["hostid", "host", "name", "maintenance_status"], "selectInterfaces": ["ip", "dns"], "monitored_hosts": True}
    p = {"output": ["eventid", "objectid", "name", "severity", "clock", "acknowledged"], "source": 0, "object": 0,
         "suppressed": False}

    def triggers(liste):
        return {"output": ["triggerid"], "triggerids": [x["objectid"] for x in liste], "selectHosts": ["hostid", "name"],
                "monitored": True}

    def ips():
        return [x["interfaces"][0]["ip"] for x in lire("host.get", h)["result"]]

    # normal
    controle(lire("apiinfo.version", [])["result"] == "7.0.5", "version 7.0.5")
    liste_hotes = lire("host.get", h)["result"]
    controle(len(liste_hotes) == 12, "12 hôtes")
    adresses = [x["interfaces"][0] for x in liste_hotes]
    controle(all(not a["ip"] or a["ip"].startswith("192.0.2.") for a in adresses), "IP fictives")
    controle(sum(not a["ip"] and a["dns"].endswith(".test") for a in adresses) == 1, "un hôte en DNS seul")
    controle(sum(x["maintenance_status"] == "1" for x in liste_hotes) == 1, "une maintenance")
    controle(len(set(ips())) == 12, "adresses distinctes")
    liste = lire("problem.get", p)["result"]
    controle({x["severity"] for x in liste} == set("012345"), "les 6 gravités")
    controle(any("<b>" in x["name"] for x in liste), "un nom avec <b>")
    controle(all(isinstance(v, str) for x in liste for v in x.values()), "valeurs en texte")
    lies = lire("trigger.get", triggers(liste))["result"]
    controle(len(lies) == len(liste) - 1, "un trigger désactivé absent")
    avec = {t["hosts"][0]["hostid"] for t in lies}
    controle(SANS_PROBLEME not in avec and "10111" not in avec, "hôtes sans problème")

    # Refus : méthodes, paramètres, forme des requêtes, jeton
    controle(lire("host.delete", ["10101"])["error"]["code"] == -32601, "écriture refusée")
    for methode, faux in (("host.get", {**h, "output": "extend"}), ("host.get", {**h, "limit": 1}),
                          ("problem.get", {**p, "suppressed": 0}), ("problem.get", {**p, "source": False}),
                          ("trigger.get", triggers([])), ("trigger.get", {**triggers(liste), "monitored": False}),
                          ("apiinfo.version", {})):
        controle(lire(methode, faux)["error"]["code"] == -32602, f"{methode} : paramètres refusés")
    for jeton in ("mauvais", None):
        controle(lire("host.get", h, jeton=jeton)["error"]["data"] == "Not authorized.", "jeton refusé")
    avec_jeton = http_(pz, "POST", "/api_jsonrpc.php",
                       json.dumps({"jsonrpc": "2.0", "method": "apiinfo.version", "params": [], "id": 1}),
                       {"Content-Type": "application/json", "Authorization": f"Bearer {JETON_ZABBIX}"})[2]
    controle("error" in json.loads(avec_jeton), "apiinfo.version refuse Authorization")
    controle(http_(pz, "POST", "/api_jsonrpc.php", "{}", {"Content-Type": "text/plain"})[0] == 412, "Content-Type")

    # Grafana
    code, texte = recherche()
    fiches = json.loads(texte)
    controle(code == 200 and len(fiches) == 5 and len({f["folderUid"] for f in fiches}) == 3, "5 dashboards, 3 dossiers")
    controle(len(json.loads(recherche("type=dash-db&limit=2&page=3")[1])) == 1, "pagination")
    controle(len(json.loads(recherche("type=dash-folder")[1])) == 3, "dossiers")
    controle(recherche("query=x")[0] == 400, "paramètre inconnu refusé")
    controle(recherche(jeton="mauvais")[0] == 401, "jeton Grafana refusé")
    controle(json.loads(http_(pg, "GET", "/api/health")[2])["database"] == "ok", "health")
    adresse = fiches[0]["url"] + "?kiosk&refresh=1m"
    code, entetes, _ = http_(pg, "GET", adresse)
    controle(code == 302 and entetes["Location"].startswith("/login?redirect="), "redirection vers /login")
    controle(http_(pg, "GET", entetes["Location"])[0] == 200, "page de connexion")
    code, entetes, _ = http_(pg, "POST", entetes["Location"], "")
    controle(code == 302 and entetes["Location"] == adresse and COOKIE in entetes["Set-Cookie"], "cookie et retour")
    controle(http_(pg, "POST", "/login?redirect=%2F%2Fautre.test", "")[1]["Location"] == "/", "pas de redirection externe")
    for fiche in fiches:
        code, _, texte = http_(pg, "GET", fiche["url"], entetes={"Cookie": COOKIE})
        controle(code == 200 and "<header>" in texte and "<svg" in texte and "setInterval" in texte, "page du dashboard")
    controle("<header>" not in http_(pg, "GET", adresse, entetes={"Cookie": COOKIE})[2], "kiosque sans en-tête")

    # TLS
    controle(len(lire("host.get", h, port=pt, tls=True)["result"]) == 12, "même Zabbix en TLS")
    try:
        with socket.create_connection(("127.0.0.1", pt), timeout=5) as brut:
            ssl.create_default_context().wrap_socket(brut, server_hostname="localhost").close()
        controle(False, "certificat auto-signé accepté")
    except ssl.SSLCertVerificationError:
        controle(True, "")

    scenario("vide", pg)
    controle(lire("problem.get", p)["result"] == [] and len(ips()) == 12, "aucun problème")
    controle(json.loads(recherche()[1]) == [], "aucun dashboard")

    scenario("gros")
    liste = lire("problem.get", p)["result"]
    controle(len(liste) == 500 and len(lire("trigger.get", triggers(liste))["result"]) == 500, "500 problèmes")
    controle(len(json.loads(recherche()[1])) == 500, "500 dashboards")

    scenario("refuse", pg)
    controle(lire("apiinfo.version", [])["result"] == "7.0.5", "version sans jeton")
    controle(lire("host.get", h)["error"]["data"] == "Not authorized.", "Zabbix refuse")
    controle(recherche()[0] == 401, "Grafana refuse")

    scenario("lent")
    etat.delai_lent = 2
    for port, chemin in ((pz, "/api_jsonrpc.php"), (pg, "/api/health")):
        try:
            http_(port, "GET", chemin, delai=0.5)
            controle(False, "réponse trop rapide")
        except TimeoutError:
            controle(True, "")
    controle(http_(pg, "GET", "/_journal", delai=1)[0] == 200, "pilotage jamais ralenti")

    scenario("invalide")
    for texte in (rpc("host.get", h)[2], recherche()[1]):
        try:
            json.loads(texte)
            controle(False, "JSON valide")
        except ValueError:
            controle(True, "")

    scenario("version")
    controle(lire("apiinfo.version", [])["result"] == "7.2.1", "autre version")

    scenario("coupe")
    for port, chemin, tls in ((pz, "/api_jsonrpc.php", False), (pg, "/api/search", False), (pg, "/d/dubois-srv/x", False),
                              (pt, "/api_jsonrpc.php", True)):
        try:
            http_(port, "GET", chemin, tls=tls)
            controle(False, f"réponse sur {chemin}")
        except (http.client.RemoteDisconnected, ConnectionError, ssl.SSLEOFError):
            controle(True, "")
    scenario("normal", pt)
    controle(len(lire("host.get", h)["result"]) == 12 and recherche()[0] == 200, "rétablissement")

    scenario("memeip")
    controle(ips().count("192.0.2.10") == 2, "deux hôtes à la même IP")

    controle(http_(pz, "GET", "/_scenario/inconnu")[0] == 404, "scénario inconnu")
    lire(f"{JETON_ZABBIX}.x", [])
    http_(pg, "GET", f"/{JETON_GRAFANA}?t={JETON_GRAFANA}")
    journaux = [http_(port, "GET", "/_journal")[2] for port in (pz, pg)]
    controle(journaux[0] == journaux[1] and "jeton" not in journaux[0], "journal commun, sans jeton")
    journal = json.loads(journaux[0])
    controle({"serveur": "zabbix", "methode": "host.delete", "authorization": True, "refusee": True} in journal, "écriture notée")
    controle({"serveur": "zabbix", "methode": "apiinfo.version", "authorization": False, "refusee": False} in journal,
             "version sans Authorization notée")

    for s in serveurs:
        s.shutdown()
        s.server_close()
    print(f"OK : {nombre} contrôles, {len(SCENARIOS)} scénarios, {time.monotonic() - debut:.1f} s")


def main():
    for flux in (sys.stdout, sys.stderr):
        flux.reconfigure(errors="replace")
    a = argparse.ArgumentParser(description="Faux Zabbix 7.0 et Grafana, sur 127.0.0.1 seulement.")
    a.add_argument("--zabbix", type=int, default=18080, help="port du faux Zabbix (défaut 18080)")
    a.add_argument("--grafana", type=int, default=13000, help="port du faux Grafana (défaut 13000)")
    a.add_argument("--tls", type=int, help="port du même Zabbix en HTTPS auto-signé (demande openssl)")
    a.add_argument("--verifie", action="store_true", help="vérifie chaque scénario puis quitte")
    args = a.parse_args()
    if args.verifie:
        return verifier()
    _, serveurs = demarrer(args.zabbix, args.grafana, args.tls)
    for s in serveurs:
        print(f"{s.nom:8} {'https' if s.tls else 'http'}://127.0.0.1:{s.server_address[1]}")
    print("Ctrl+C pour arrêter.", flush=True)
    try:
        while True:
            time.sleep(1)
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
