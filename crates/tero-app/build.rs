#[cfg(windows)]
fn windows_icon() -> Result<(), Box<dyn std::error::Error>> {
    use image::codecs::ico::{IcoEncoder, IcoFrame};
    use resvg::{tiny_skia, usvg};

    const SOURCE: &str = "../../assets/icons/tero-app.svg";
    println!("cargo:rerun-if-changed={SOURCE}");
    let tree = usvg::Tree::from_data(&std::fs::read(SOURCE)?, &usvg::Options::default())?;
    let mut surface = tiny_skia::Pixmap::new(512, 512).ok_or("Invalid icon dimensions")?;
    let scale = surface.width() as f32 / tree.size().width();
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut surface.as_mut(),
    );
    let source = image::RgbaImage::from_raw(
        surface.width(),
        surface.height(),
        surface.take_demultiplied(),
    )
    .ok_or("Invalid icon pixels")?;
    let mut frames = Vec::new();
    for size in [16, 20, 24, 28, 32, 40, 48, 64, 96, 128, 256] {
        let pixels = image::imageops::resize(&source, size, size, image::imageops::Lanczos3);
        frames.push(IcoFrame::as_png(
            &pixels,
            size,
            size,
            image::ExtendedColorType::Rgba8,
        )?);
    }
    let path = std::path::PathBuf::from(std::env::var("OUT_DIR")?).join("Tero.ico");
    IcoEncoder::new(std::fs::File::create(&path)?).encode_images(&frames)?;
    winresource::WindowsResource::new()
        .set("ProductName", "Tero")
        .set("FileDescription", "Tero")
        .set("OriginalFilename", "Tero.exe")
        .set_icon(path.to_str().ok_or("Invalid icon path")?)
        .compile_for("Tero")?;
    Ok(())
}

fn main() {
    #[cfg(windows)]
    windows_icon().expect("Failed to embed the Tero Windows icon");

    let root = std::path::Path::new("../../assets/brands")
        .canonicalize()
        .unwrap();
    println!("cargo:rerun-if-changed={}", root.display());
    let mut data = String::from("static BRANDS:&[(&str,&[u8])]=&[\n");
    let mut names = std::fs::read_dir(root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect::<Vec<_>>();
    names.sort();
    for p in names {
        if p.extension().is_some_and(|ext| ext == "svg") {
            let n = p.file_stem().unwrap().to_str().unwrap();
            data.push_str(&format!("({n:?},include_bytes!({p:?})),\n"));
        }
    }
    data.push_str("];\npub(super) static FLAGS:&[(&str,&str,&str,&[u8])]=&[\n");
    let flags = std::path::Path::new("../../assets/flags")
        .canonicalize()
        .unwrap();
    println!("cargo:rerun-if-changed={}", flags.display());
    for line in std::fs::read_to_string(flags.join("names.tsv"))
        .unwrap()
        .lines()
    {
        let mut f = line.split('\t');
        let code = f.next().unwrap();
        let ru = f.next().unwrap();
        let en = f.next().unwrap();
        let p = flags.join(format!("{}.svg", code.to_ascii_lowercase()));
        data.push_str(&format!(
            "({code:?},{ru:?},{en:?},include_bytes!({p:?})),\n"
        ));
    }
    data.push_str("];\n");
    std::fs::write(
        std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("brands.rs"),
        data,
    )
    .unwrap();
    slint_build::compile("../../ui/app.slint").unwrap();
}
