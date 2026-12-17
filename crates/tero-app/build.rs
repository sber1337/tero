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

// Package the server build inputs only. Never copy a checkout, .env or a local build tree.
fn vault_bundle() -> std::io::Result<()> {
    use std::{fs, path::Path};
    let root = Path::new("../..");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let file = fs::File::create(out.join("vault.tar.gz"))?;
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
        file,
        flate2::Compression::fast(),
    ));
    let mut files = vec![
        "Cargo.lock",
        "Cargo.toml",
        "LICENSE",
        "deploy/Dockerfile",
        "deploy/Dockerfile.dockerignore",
        "deploy/compose.yml",
        "deploy/init.sh",
        "deploy/vps.yml",
        "deploy/https.conf",
        "admin/package.json",
        "admin/package-lock.json",
        "admin/index.html",
        "admin/tsconfig.json",
        "admin/src.tsx",
        "admin/login.tsx",
        "admin/telegram.tsx",
        "admin/icons.tsx",
        "admin/signal-map.tsx",
        "admin/style.css",
        "admin/login.css",
        "admin/public/map-licenses.txt",
        "assets/illustrations/rings.svg",
        "crates/tero-ai/providers.json",
        "crates/tero-logs/src/read_file.py",
        "crates/tero-ssh/src/download_zip.py",
        "crates/tero-server/src/schema.sql",
        "recipes/install.sh",
    ]
    .into_iter()
    .map(std::path::PathBuf::from)
    .collect::<Vec<_>>();
    for entry in fs::read_dir(root.join("crates"))? {
        let dir = Path::new("crates").join(entry?.file_name());
        if !root.join(&dir).join("Cargo.toml").is_file() {
            continue;
        }
        files.push(dir.join("Cargo.toml"));
        // Cargo needs the workspace targets to resolve the existing lock file.
        // These packages aren't built by the server.
        match dir.file_name().and_then(|v| v.to_str()) {
            Some("tero-app") => {
                files.push(dir.join("src/main.rs"));
                continue;
            }
            Some("tero-storage" | "tero-terminal" | "tero-mcp") => {
                files.push(dir.join("src/lib.rs"));
                continue;
            }
            _ => (),
        }
        let mut dirs = vec![dir.join("src")];
        while let Some(folder) = dirs.pop() {
            println!("cargo:rerun-if-changed={}", root.join(&folder).display());
            for entry in fs::read_dir(root.join(&folder))? {
                let entry = entry?;
                let path = folder.join(entry.file_name());
                if entry.file_type()?.is_dir() {
                    dirs.push(path);
                } else if path.extension().is_some_and(|s| s == "rs") {
                    files.push(path);
                }
            }
        }
    }
    for entry in fs::read_dir(root.join("assets/icons"))? {
        let path = Path::new("assets/icons").join(entry?.file_name());
        if path.extension().is_some_and(|s| s == "svg") {
            files.push(path);
        }
    }
    files.sort();
    for path in files {
        let src = root.join(&path);
        println!("cargo:rerun-if-changed={}", src.display());
        assert!(src.symlink_metadata()?.is_file());
        let bytes = fs::read_to_string(src)?.replace("\r\n", "\n");
        let mut header = tar::Header::new_gnu();
        header.set_size(bytes.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        tar.append_data(&mut header, path, bytes.as_bytes())?;
    }
    tar.into_inner()?.finish()?;
    Ok(())
}

fn main() {
    vault_bundle().expect("Failed to package Vault server");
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
