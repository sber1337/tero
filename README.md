<p align="center"><img src="assets/icons/tero-app.svg" alt="" width="76"></p>

<h1 align="center">Tero</h1>

<p align="center">SSH and SFTP for Windows x64, built with Rust and Slint.<br>Save a workspace on your PC and reconnect to several servers at once.</p>

<p align="center"><strong>English</strong> · <a href="README.ru.md">Русский</a></p>

![Tero on Windows, from the server catalog to split terminals, SFTP, Lua profiles and the MCP activity log](docs/media/tero-en.gif)

[Full-size screenshots](landing/public/screens) · [User guide](docs/GUIDE.md) · [All guides](docs/README.md) · [Build and test](CONTRIBUTING.md) · [Website source](landing/README.md)

## Try Tero

**Preview for Windows x64.** You can try it without an account or a server. With stable Rust, MSVC Build Tools and the Windows SDK installed, run these commands from the repository root in PowerShell.

```powershell
cargo build --locked --release --workspace
.\target\release\Tero.exe --demo --en
```

Demo mode opens an empty, temporary catalog. Start Tero without `--demo` to keep your servers. When you connect for the first time, verify the host fingerprint with the administrator.

## One workspace for several servers

- **Compare two terminals.** Hold Ctrl and click another SSH tab. Drag the divider to resize the panes. Save the layout with Ctrl+Shift+T. Reopening it starts fresh sessions.
- **Move files over SFTP.** Open a local folder and a remote folder side by side. Each pane has its own search and history.
- **Reuse a layout.** Press Ctrl+Shift+L to preview a [Lua profile](PROFILES.md). The [three-pane example](config/tiles.lua) includes the split sizes and terminal theme.
- **Review agent requests.** Press Ctrl+Shift+M to choose which servers an MCP agent can use. Review commands before they run. You can preapprove specific saved commands and revoke access later.

## Local data

Tero protects the catalog with Windows DPAPI for the current Windows user. Encrypted exports omit SSH passwords and key paths. Review saved commands before exporting. They may contain credentials you typed.

[Connection and storage details](docs/GUIDE.md) · [Report a bug](https://github.com/sber1337/tero/issues/new) · [GPL-3.0-only](LICENSE) · [Artwork credits](CONTRIBUTING.md#license-and-artwork)
