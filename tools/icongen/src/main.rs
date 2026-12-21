//! `cargo run -p icongen` : rend assets/*.svg en PNG et assemble assets/hublot.ico.
use std::path::Path;

fn render(svg: &Path, size: u32) -> resvg::tiny_skia::Pixmap {
    let data = std::fs::read(svg).expect("lecture du SVG");
    let fonts = resvg::usvg::FontdbResolver::system();
        let resolvers = resvg::usvg::Resolvers { font: &fonts, ..resvg::usvg::Resolvers::default() };
        let tree = resvg::usvg::Tree::from_data(&data, &resvg::usvg::Options::default(), &resolvers).expect("SVG valide");
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size, size).unwrap();
    let scale = size as f32 / tree.size().width();
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    pixmap
}

fn main() {
    // `icongen --render in.svg out.png largeur` : aperçu d'un SVG (bannière du README).
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 5 && args[1] == "--render" {
        let data = std::fs::read(&args[2]).expect("lecture du SVG");
        let fonts = resvg::usvg::FontdbResolver::system();
        let resolvers = resvg::usvg::Resolvers { font: &fonts, ..resvg::usvg::Resolvers::default() };
        let tree = resvg::usvg::Tree::from_data(&data, &resvg::usvg::Options::default(), &resolvers).expect("SVG valide");
        let w: u32 = args[4].parse().expect("largeur");
        let scale = w as f32 / tree.size().width();
        let h = (tree.size().height() * scale).ceil() as u32;
        let mut pm = resvg::tiny_skia::Pixmap::new(w, h).unwrap();
        resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pm.as_mut());
        pm.save_png(&args[3]).unwrap();
        return;
    }
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let big = assets.join("logo.svg");
    let small = assets.join("icon-small.svg");
    let mut icon = ico::IconDir::new(ico::ResourceType::Icon);
    for size in [16u32, 20, 24, 32, 40, 48, 64, 128, 256] {
        let src = if size <= 40 { &small } else { &big };
        let pm = render(src, size);
        let img = ico::IconImage::from_rgba_data(size, size, pm.data().to_vec());
        icon.add_entry(ico::IconDirEntry::encode(&img).unwrap());
    }
    icon.write(std::fs::File::create(assets.join("hublot.ico")).unwrap()).unwrap();
    render(&big, 256).save_png(assets.join("icon-256.png")).unwrap();
    render(&big, 512).save_png(assets.join("logo-512.png")).unwrap();
    render(&assets.join("logo-dark.svg"), 512).save_png(assets.join("logo-dark-512.png")).unwrap();
    println!("icônes générées dans {}", assets.display());
}
