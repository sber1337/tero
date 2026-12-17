use super::*;
use slint::winit_030::{WinitWindowAccessor, winit::platform::windows::WindowExtWindows};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};
pub(super) fn chrome(ui: &App, op: &str) {
    use slint::winit_030::winit::window::ResizeDirection::*;
    let win = ui.window();
    match op {
        "quit" => {
            let _ = slint::quit_event_loop();
        }
        "min" => win.set_minimized(true),
        "max" => win.set_maximized(!win.is_maximized()),
        _ => {
            win.with_winit_window(|w| {
                if op == "drag" {
                    let _ = w.drag_window();
                    return;
                }
                let direction = match op {
                    "n" => North,
                    "s" => South,
                    "e" => East,
                    "w" => West,
                    "nw" => NorthWest,
                    "ne" => NorthEast,
                    "sw" => SouthWest,
                    "se" => SouthEast,
                    _ => return,
                };
                let _ = w.drag_resize_window(direction);
            });
        }
    }
}
pub(super) fn tray() -> Option<TrayIcon> {
    let icon = Image::load_from_svg_data(include_bytes!("../../../assets/icons/tero-app.svg"))
        .ok()?
        .to_rgba8()?;
    let ico = Icon::from_rgba(icon.as_bytes().to_vec(), icon.width(), icon.height()).ok()?;
    TrayIconBuilder::new()
        .with_tooltip("Tero")
        .with_icon(ico)
        .build()
        .ok()
}
pub(super) fn update(ui: &App, hidden: &mut bool) {
    if !*hidden && ui.window().is_minimized() {
        ui.window().with_winit_window(|w| {
            w.set_skip_taskbar(true);
        });
        *hidden = true;
    }
    while let Ok(event) = TrayIconEvent::receiver().try_recv() {
        if matches!(
            event,
            TrayIconEvent::Click {
                button_state: tray_icon::MouseButtonState::Up,
                ..
            }
        ) {
            ui.window().with_winit_window(|w| {
                w.set_skip_taskbar(false);
                w.set_minimized(false);
                w.focus_window();
            });
            *hidden = false;
        }
    }
    if *hidden && !ui.window().is_minimized() {
        ui.window().with_winit_window(|w| w.set_skip_taskbar(false));
        *hidden = false
    }
}

pub(super) fn open_text(path: std::path::PathBuf) -> std::io::Result<()> {
    let windows = std::env::var_os("SystemRoot").ok_or(std::io::ErrorKind::NotFound)?;
    std::process::Command::new(
        std::path::PathBuf::from(windows)
            .join("System32")
            .join("notepad.exe"),
    )
    .arg(path)
    .spawn()?;
    Ok(())
}
pub(super) fn open_vault(origin: &str) -> std::io::Result<()> {
    let windows = std::env::var_os("SystemRoot").ok_or(std::io::ErrorKind::NotFound)?;
    std::process::Command::new(std::path::PathBuf::from(windows).join("explorer.exe"))
        .arg(format!("{origin}/"))
        .spawn()?;
    Ok(())
}
pub(super) fn open_folder(path: std::path::PathBuf) -> std::io::Result<()> {
    std::process::Command::new("explorer.exe")
        .arg(path)
        .spawn()?;
    Ok(())
}

fn rdp_target(host: &str, port: u16) -> Result<String> {
    ensure!(port != 0 && !host.is_empty() && host.len() <= 253, "RDP");
    let name = if let Ok(v6) = host.parse::<std::net::Ipv6Addr>() {
        format!("[{v6}]")
    } else {
        ensure!(
            host.split('.').all(|label| !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.chars().all(|c| c.is_alphanumeric() || c == '-')),
            "RDP · DNS / IP"
        );
        host.to_owned()
    };
    Ok(format!("/v:{name}:{port}"))
}
pub(super) fn rdp(host: &str, port: u16, full: bool) -> Result<tokio::process::Child> {
    let windows = std::env::var_os("SystemRoot").context("Windows")?;
    let path = PathBuf::from(windows).join("System32").join("mstsc.exe");
    let mut command = tokio::process::Command::new(path);
    command
        .arg(rdp_target(host, port)?)
        .args(["/prompt", "/public"]);
    if full {
        command.arg("/f");
    }
    Ok(command.spawn()?)
}
#[test]
fn rdp_addresses_are_data() {
    assert_eq!(rdp_target("::1", 3389).unwrap(), "/v:[::1]:3389");
    assert_eq!(rdp_target("pc.test", 3390).unwrap(), "/v:pc.test:3390");
    for input in [
        "",
        "--help",
        "host /admin",
        "/v:other",
        "abc\r\n",
        "c:\\a.rdp",
        "a:123",
        "\\\\other",
    ] {
        assert!(rdp_target(input, 3389).is_err());
    }
}
