// Intègre l'icône et les métadonnées Windows dans hublot.exe.
fn main() {
    println!("cargo:rerun-if-changed=../../assets/hublot.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/hublot.ico")
            .set("FileDescription", "Hublot - gestionnaire de connexions")
            .set("ProductName", "Hublot");
        res.compile().expect("compilation des ressources Windows (windres requis)");
    }
}
