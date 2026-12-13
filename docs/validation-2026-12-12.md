# Tero validation on Windows x64

**December 12, 2026** · [Русский](validation-2026-12-12.ru.md)

This report covers the release build tested on that date with Rust, Slint and software rendering. The tests used temporary local servers created by `tests/loopback.py`. They used no personal hosts.

## Memory

| Scenario | Median private working set | Target |
| --- | ---: | ---: |
| 20 profiles, catalog | 8.23 MiB | Up to 60 MiB |
| 20 profiles, five open SSH sessions | 9.45 MiB | Up to 120 MiB |

`tests/memory.ps1 -Seconds 6` measured one Tero process. After a six-second pause, the script took five samples one second apart in each scenario. The SSH sessions were idle. These measurements exclude continuous output, file transfers and an external MCP client.

## Input latency

`tests/latency.py` sent 40 lines over local SSH. The median time from input to the reply reaching the Slint model was 0.349 ms. The 95th percentile was 1.186 ms. Timing stopped before frame presentation. A remote network and shell add their own latency.

## Checks

- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` passed. This run covered 35 tests.
- Seven more tests ran against temporary SSH servers. They covered host key and password changes, direct transfers and ZIP transfers in both directions. The download fixture ran the bundled archive helper only on a fixed set of ten files.
- Three local panes exercised focus changes, maximization, layout restoration, joining a tab and restoring the third pane from a Lua profile. Ctrl+Shift with L, X, G and P opened the Lua editor, rotated a divider, balanced the panes and opened the Bash prompt editor. Separate tests checked layout bounds for two through eight panes.
- Git Bash 5.3 on Windows ran an interactive shell with a temporary home and repository. Tests checked the branch name, exit code, absence of the PS1 command in output and preservation of the original `.bashrc`. The temporary SSH server checks channel setup without executing remote Bash commands.
- `tests/first_login.py` exercised first use and a changed host key separately. Both sessions reached a terminal after approval.
- `--check-profile` accepted the two profiles under test in `config` and three documentation examples. Eight invalid profiles returned exit code 2. Cases included sparse lists, string indices, fractional values in integer fields, too many panes, an infinite loop and an oversized file.
- Separate tests reloaded a generated profile and refused to replace a file modified externally.
- The installed client launched with `--demo --ru --snapshot` using the executable path from the Windows shortcut. The test checked the desktop connection window and matched the installed executable’s SHA-256 to the release build. An existing Tero instance kept running.
- The MSI and ZIP checksums matched. ZIP contents matched `dist/Tero`. Upgrading an older MSI installation was outside this run.

## Workspaces and graphical sessions

- `saved_workspaces_and_graphics` opened two local SSH servers in one group. It swapped panes, rotated the divider, resized panes and saved the layout. Reopening from SQLite restored focus and proportions in new SSH sessions. The portable export omitted the workspace.
- A VNC fixture opened over SSH beside a terminal. Tests verified two 480 × 300 frames, input and color after refresh. The fixture used no VNC password. A separate test checked classic VNC authentication selection and a known challenge response for RFB 3.3, 3.7 and 3.8. Password login to a real VNC server remains untested.
- An X11 test application exchanged data with a simulated local display over SSH. Additional tests checked rejection of an invalid cookie and channel closure with the session. Running a full Linux GUI application on Windows still requires a local X server with Xauthority.
- Windows `mstsc` connected to a temporary local TCP port. The test stopped before Windows sign-in. RDP display output and sign-in over an SSH tunnel remain untested.

## Interface

`tests/visual_matrix.py` captured 492 screenshots from 75 states in `crates/tero-app/src/views.rs` and 48 additional scenarios. The test rejected empty frames. For VNC it also checked a reference pixel beside the terminal at all four scales. Catalog and dialog checks used fixtures. Live SSH cases used a local server.

| Language | Logical window size | Scale | Screenshots |
| --- | --- | ---: | ---: |
| Russian | 640 × 480 | 100% | 123 |
| English | 1060 × 680 | 125% | 123 |
| Russian | 1440 × 800 | 150% | 123 |
| English | 640 × 480 | 200% | 123 |

Coverage included the catalog, groups, search, server forms, tabs, confirmations, login errors, terminal and SFTP states, preferences, MCP, Bash and Lua editors. Fixes addressed catalog movement when opening the sidebar, clipped titles and key fields, settings and palette heights and window corners. In narrow windows, the agent list remains visible in MCP settings. The English list heading gained a larger minimum width. The set includes workspaces and RDP, VNC and X11 dialogs before and after SSH connection.

With eight panes at 640 × 480, trust prompts and errors require scrolling. Press Ctrl+Shift+Enter to expand a pane. Screenshots cover selected states. They leave gaps in data combinations, transitions, focus order and keyboard accessibility.

To repeat the capture, use Python with AsyncSSH and Pillow and a release build. The first command writes to `logs/matrix`. The high-DPI run writes to `logs/matrix-high`. Git ignores both directories.

```powershell
python tests/loopback.py python tests/visual_matrix.py target/release/Tero.exe
$env:TERO_HIGH_DPI = '1'
python tests/loopback.py python tests/visual_matrix.py target/release/Tero.exe
Remove-Item Env:TERO_HIGH_DPI
```
