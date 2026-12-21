# Relais

Gestionnaire de connexions distantes pour Windows, écrit en Rust.
Un seul `relais.exe` **portable** : rien à installer, la base `data.json` et le
coffre `vault.bin` sont rangés à côté de l'exe. On copie le dossier, tout suit.

## Fonctions (v0.1)

- **Carnet de connexions** : RDP, SSH, VNC, Web, PowerShell Remoting ;
  dossiers (`Clients/Acme`), tags, favoris, notes, recherche instantanée.
- **Lancement natif** : `mstsc` (fichier .rdp généré, options plein écran,
  multi-écran, /admin, presse-papiers, lecteurs), OpenSSH et PowerShell dans
  Windows Terminal, navigateur par défaut, client VNC au choix.
- **Coffre portable chiffré** (`vault.bin`) : mot de passe maître dérivé par
  Argon2id (64 Mio, 3 passes), chiffrement XChaCha20-Poly1305 ; verrouillage
  manuel ou après 15 min d'inactivité ; changement du mot de passe maître.
  Les mots de passe ne sont jamais écrits dans `data.json`. Sans le mot de passe
  maître, ils sont irrécupérables.
- **Outils** : ping, test de ports TCP, DNS, Wake-on-LAN, calculateur de
  sous-réseau, générateur de mots de passe.
- **Import / export** JSON (sans mots de passe).

## Structure

```
crates/
  relais-core/   logique sans UI, testée : modèle, stockage, coffre, lanceurs, outils
  relais-app/    interface egui/eframe, produit relais.exe
```

## Compiler

Deux chaînes possibles :

- **MSVC** (Rust + Build Tools C++ de Visual Studio, demande les droits admin).
  La CRT est liée en statique (`.cargo/config.toml`).
- **GNU, sans droits admin** : `rustup toolchain install stable-x86_64-pc-windows-gnu`,
  `rustup override set stable-x86_64-pc-windows-gnu`, et un MinGW portable dans le
  PATH (`winget install BrechtSanders.WinLibs.POSIX.UCRT`, fournit `dlltool`).

```powershell
cargo test
cargo run -p relais-app
cargo build --release   # -> target\release\relais.exe
```

Si le dossier du projet a un chemin très long, Windows (limite de 260 caractères)
fait échouer la compilation : définir `CARGO_TARGET_DIR` vers un dossier court.

Dans les deux cas l'exe n'importe que des DLL système Windows : il suffit de le copier.

## Feuille de route

- Sessions RDP/SSH **intégrées en onglets** (IronRDP, terminal embarqué)
- Import depuis Remote Desktop Manager (`.rdm`) et mRemoteNG
- Identifiants partagés entre plusieurs entrées, sessions par passerelle / rebond SSH
- Journal des connexions, macros / scripts par entrée
