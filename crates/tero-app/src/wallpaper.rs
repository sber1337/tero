use super::*;
use design::Rgb;
use serde::Deserialize;
use std::io::Read;

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Wallpaper {
    pub kind: String,
    from: Rgb,
    to: Rgb,
    angle: i32,
    fit: String,
    opacity: f32,
}
impl Default for Wallpaper {
    fn default() -> Self {
        Self {
            kind: "image".into(),
            from: Rgb(0x302339),
            to: Rgb(0x080810),
            angle: 135,
            fit: "cover".into(),
            opacity: 0.25,
        }
    }
}
impl Wallpaper {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            matches!(self.kind.as_str(), "gradient" | "image"),
            "wallpaper.kind · gradient / image"
        );
        ensure!(
            matches!(self.fit.as_str(), "cover" | "contain" | "fill"),
            "wallpaper.fit · cover / contain / fill"
        );
        ensure!(
            (0.0..=1.0).contains(&self.opacity),
            "wallpaper.opacity · 0–1"
        );
        ensure!(
            (-360..=360).contains(&self.angle),
            "wallpaper.angle · -360–360"
        );
        Ok(())
    }
    pub fn apply(&self, ui: &App) {
        let s = ui.global::<Studio>();
        s.set_wall_from(self.from.color());
        s.set_wall_to(self.to.color());
        s.set_wall_angle(self.angle);
        s.set_wall_fit(self.fit.as_str().into());
        s.set_wall_opacity(self.opacity);
        s.set_wall_image(self.kind == "image");
    }
}

const LIMIT: u64 = 24 * 1024 * 1024;
pub(super) type Pixels = image::RgbaImage;

fn decode(path: &std::path::Path) -> Result<Pixels> {
    let meta = path.symlink_metadata()?;
    ensure!(meta.is_file() && meta.len() <= LIMIT, "24 MiB");
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= LIMIT, "24 MiB");
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
    ensure!(
        matches!(
            reader.format(),
            Some(image::ImageFormat::Png | image::ImageFormat::Jpeg)
        ),
        "PNG / JPEG"
    );
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(160 * 1024 * 1024);
    reader.limits(limits);
    let decoder = reader.into_decoder()?;
    use image::ImageDecoder;
    let (w, h) = decoder.dimensions();
    ensure!(
        w > 0 && h > 0 && u64::from(w) * u64::from(h) <= 32_000_000,
        "32 MP"
    );
    let img = image::DynamicImage::from_decoder(decoder)?;
    Ok(if w > 2560 || h > 1600 {
        img.thumbnail(2560, 1600)
    } else {
        img
    }
    .into_rgba8())
}

// Plugins never supply paths. Only Tero writes this normalized, metadata-free copy.
fn load(cache: &std::path::Path, picked: Option<PathBuf>) -> Result<Option<Pixels>> {
    if let Some(path) = picked {
        let pixels = decode(&path)?;
        let dir = cache.parent().context("wallpaper")?;
        std::fs::create_dir_all(dir)?;
        let mut temp = tempfile::NamedTempFile::new_in(dir)?;
        pixels.write_to(temp.as_file_mut(), image::ImageFormat::Png)?;
        temp.persist(cache)?;
        Ok(Some(pixels))
    } else if cache.try_exists()? {
        decode(cache).map(Some)
    } else {
        Ok(None)
    }
}

#[derive(Default)]
pub(super) struct Loader {
    busy: bool,
    requested: bool,
}
impl State {
    pub(super) fn clear_wallpaper(&mut self, ui: &App) -> Result<()> {
        if self.wallpaper.busy {
            return Ok(());
        }
        if self.db.is_some() {
            let cache = profile::dir()?.join("terminal-wallpaper.png");
            if cache.try_exists()? {
                std::fs::remove_file(cache)?;
            }
        }
        ui.global::<Studio>().set_wallpaper(Image::default());
        Ok(())
    }
    pub(super) fn load_wallpaper(&mut self, ui: &App, pick: bool) -> Result<()> {
        let loader = &mut self.wallpaper;
        if loader.busy || (!pick && loader.requested) {
            return Ok(());
        }
        if self.db.is_none() && !pick {
            return Ok(());
        }
        let cache = profile::dir()?.join("terminal-wallpaper.png");
        let picked = if pick {
            let Some(path) = rfd::FileDialog::new()
                .add_filter("PNG / JPEG", &["png", "jpeg", "jpg"])
                .pick_file()
            else {
                return Ok(());
            };
            Some(path)
        } else {
            None
        };
        loader.busy = true;
        loader.requested = true;
        ui.global::<Mcp>().set_wall_loading(true);
        let tx = self.tx.clone();
        let demo = self.db.is_none();
        tokio::spawn(async move {
            let result = tokio::task::spawn_blocking(move || {
                if demo {
                    return picked.as_deref().map(decode).transpose();
                }
                load(&cache, picked)
            })
            .await
            .unwrap_or_else(|e| Err(e.into()));
            let _ = tx.send(Event::Wallpaper(result)).await;
        });
        Ok(())
    }
    pub(super) fn wallpaper_loaded(&mut self, ui: &App, result: Result<Option<Pixels>>) {
        self.wallpaper.busy = false;
        ui.global::<Mcp>().set_wall_loading(false);
        match result {
            Ok(Some(pixels)) => {
                let buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                    pixels.as_raw(),
                    pixels.width(),
                    pixels.height(),
                );
                ui.global::<Studio>().set_wallpaper(Image::from_rgba8(buf));
            }
            Ok(None) => {}
            Err(_) => self.notify(
                ui,
                self.tr(
                    "Не удалось открыть обои. Выберите PNG или JPEG до 24 МиБ и 32 Мп.",
                    "Could not load wallpaper. Choose a PNG or JPEG up to 24 MiB and 32 MP.",
                ),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn import_is_bounded_and_atomic() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let source = dir.path().join("photo.jpg");
        let cache = dir.path().join("wall.png");
        image::RgbImage::new(2800, 100).save(&source)?;
        let image = load(&cache, Some(source.clone()))?.unwrap();
        assert_eq!(image.width(), 2560);
        std::fs::write(&source, b"bad")?;
        assert!(load(&cache, Some(source)).is_err());
        assert_eq!(load(&cache, None)?.unwrap(), image);
        Ok(())
    }
}
