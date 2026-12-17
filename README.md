<p align="center"><img src="assets/icons/tero-app.svg" alt="" width="68"></p>

<h1 align="center">Tero</h1>

<p align="center">An SSH and SFTP client for Windows x64, built with Rust and Slint.<br>Save a terminal layout and reconnect to several servers at once. No account required.</p>

<p align="center"><strong>English</strong> · <a href="README.ru.md">Русский</a></p>

<p align="center"><a href="#try-tero">Try Tero</a> · <a href="docs/GUIDE.md">User guide</a> · <a href="landing/public/screens">Full-size screenshots</a> · <a href="https://github.com/sber1337/tero/issues">Issues</a></p>

## Tero SYNC

Your SSH profiles stay on your PC. To use the same catalog on another computer or share a terminal with teammates, run [Tero Server](docs/PLATFORM.md#english-guide) on your own infrastructure. The demos below use sample data.

![Tero desktop tour through the server catalog, personal Vault, system logs and the AI chat beside an SSH terminal](docs/media/tero-en.gif)

### Take your catalog to another PC

Create **My Key** once. On the second PC, open Vault and enter the same server address and My Key. A new key creates a separate vault. Tero encrypts records on the device before sending them. You choose which SSH key files to include.

The web panel lists team servers. Sign in with the **owner key** to register servers and give members access to specific folders or servers. Your personal catalog stays private.

### Share one SSH session

Invite a Vault member to watch your session. Hand over control or let both people type. In this example from the website demo, your teammate runs `pwd`, then you switch to shared input and run `hostname`.

<p align="center"><img src="docs/media/team-en.gif" alt="The session owner hands over control, then enables input for both people. Both commands appear in the same terminal."></p>

### Review the next command in Tero AI

Connect a model with tool support to see a plan and answer questions alongside the terminal. In **Ask** mode, answering a question and approving a command are separate steps. In this demo, you choose Sunday backups and allow a single command to check the schedule.

<p align="center"><img src="docs/media/ai-en.gif" alt="Tero AI asks how often to back up, shows the systemd calendar check and waits for approval."></p>

### Investigate an outage

Open **Logs** to follow a journal or search for a service error. For checks that keep running when the desktop app closes, configure monitoring on Tero Server. A recovery policy limits what the server may do. If a restart needs approval, the Telegram bot offers a one-time decision for five minutes.

## Try Tero

Use Windows x64 with stable Rust, MSVC Build Tools and the Windows SDK. To try the version in your checkout, run these commands in PowerShell from the repository root.

```powershell
cargo build --locked --release --workspace
.\target\release\Tero.exe --demo --en
```

Demo mode opens an empty temporary catalog. Start Tero without `--demo` to save profiles. On your first SSH connection, verify the host fingerprint with the administrator before trusting the key.

- **Split a terminal.** Hold Ctrl and click another SSH tab. Drag the divider to adjust the panes. Save the layout with Ctrl+Shift+T.
- **Transfer files.** Open SFTP from a session to browse local and remote folders side by side.
- **Customize the workspace.** Press Ctrl+Shift+L to preview a [Lua layout](config/tiles.lua). Press Ctrl+Shift+M to review [MCP agent permissions](docs/MCP.md).

[Project on GitHub](https://github.com/sber1337/tero) · [License · GPL-3.0-only](LICENSE) · [Artwork sources](assets/brands/sources.json)
