// Intègre l'icône et les métadonnées Windows dans hublot.exe, et prépare le
// chargement différé du chargeur WebView2 avec la chaîne GNU.
fn main() {
    webview2_delay_load();
    println!("cargo:rerun-if-changed=../../assets/hublot.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/hublot.ico").set("FileDescription", "Hublot - gestionnaire de connexions").set("ProductName", "Hublot");
        res.compile().expect("compilation des ressources Windows (windres requis)");
    }
}

/// Avec la chaîne GNU, `webview2-com-sys` lie `WebView2Loader.dll` comme une DLL
/// importée au démarrage : sans elle à côté de l'exe, Windows refuse de lancer
/// Hublot. On fournit à l'éditeur de liens une bibliothèque d'import *différé*
/// (dlltool `--output-delaylib`), placée avant celle de la crate : la DLL n'est
/// alors chargée qu'au premier appel, après que `web_embed` l'a écrite depuis
/// l'exe. La chaîne MSVC lie le chargeur en statique et n'a besoin de rien.
fn webview2_delay_load() {
    let windows = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
    if !windows || std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("gnu") {
        return;
    }
    let machine = match std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("x86_64") => "i386:x86-64",
        _ => return,
    };
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let def = out.join("WebView2Loader.def");
    std::fs::write(
        &def,
        "LIBRARY WebView2Loader.dll\nEXPORTS\n\
         CompareBrowserVersions\n\
         CreateCoreWebView2Environment\n\
         CreateCoreWebView2EnvironmentWithOptions\n\
         GetAvailableCoreWebView2BrowserVersionString\n\
         GetAvailableCoreWebView2BrowserVersionStringWithOptions\n",
    )
    .expect("écriture du .def");
    let lib = out.join("libWebView2Loader.dll.a");
    let dlltool = std::env::var("DLLTOOL").unwrap_or_else(|_| "dlltool".into());
    let status = std::process::Command::new(&dlltool)
        .args(["--machine", machine, "--input-def"])
        .arg(&def)
        .arg("--output-delaylib")
        .arg(&lib)
        .status()
        .unwrap_or_else(|e| panic!("{dlltool} introuvable ({e}) : requis pour le chargement différé de WebView2"));
    assert!(status.success(), "dlltool a échoué ({status})");
    // Même bibliothèque sous le nom que cherche la crate, pour gagner quel que
    // soit l'ordre des dossiers de recherche.
    std::fs::copy(&lib, out.join("WebView2Loader.dll.lib")).expect("copie de la bibliothèque d'import");
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rerun-if-env-changed=DLLTOOL");
}
