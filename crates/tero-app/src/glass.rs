use super::*;
use image::{GenericImageView, ImageBuffer, Rgba, imageops};
use slint::{Rgba8Pixel, SharedPixelBuffer};

pub(super) fn bind(ui: &App) {
    let weak = ui.as_weak();
    ui.global::<Bus>().on_frost(move |x, y, w, h| {
        weak.upgrade()
            .and_then(|ui| backdrop(&ui, x, y, w, h))
            .unwrap_or_default()
    });
}

fn backdrop(ui: &App, x: f32, y: f32, w: f32, h: f32) -> Option<Image> {
    let window = ui.window();
    let size = window.size();
    if w < 1. || h < 1. || size.width.saturating_mul(size.height) > 10_000_000 {
        return None;
    }
    // The Slint renderer contains only this app. Retain just a low-resolution
    // blur of the popover rectangle, never the source pixels.
    let source = window.take_snapshot().ok()?;
    let frame =
        ImageBuffer::<Rgba<u8>, _>::from_raw(source.width(), source.height(), source.as_bytes())?;
    let physical = |n: f32| (n * window.scale_factor()).round() as u32;
    let (left, top) = (physical(x), physical(y));
    let width = physical(w).min(source.width().saturating_sub(left));
    let height = physical(h).min(source.height().saturating_sub(top));
    if width == 0 || height == 0 {
        return None;
    }
    let crop = frame.view(left, top, width, height);
    let small = imageops::thumbnail(&*crop, (w / 5.).ceil() as u32, (h / 5.).ceil() as u32);
    let blurred = imageops::fast_blur(&small, 2.);
    Some(Image::from_rgba8(
        SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
            blurred.as_raw(),
            blurred.width(),
            blurred.height(),
        ),
    ))
}
