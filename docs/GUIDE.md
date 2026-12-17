# Tero for Windows

**English** · [Русский](GUIDE.ru.md)

See the [platform guide](PLATFORM.md#english-guide) for sync, Vault administration, shared terminals, Tero AI, logs and recovery.

## First connection

Run Tero from the Start menu or extract the entire portable ZIP. Keep `tero-mcp.exe` next to `Tero.exe`. To explore without changing your saved catalog, run `Tero.exe --demo --en`. Demo mode starts empty. It does not prevent connections to servers you add.

1. Choose **Add**. Enter the address, user and port. Select a key or enter a password. Leave both blank to use the Windows OpenSSH agent.
2. Choose **Connect** to save the profile and start SSH. Double-click a saved server to reconnect.
3. Check each new host fingerprint with the administrator before trusting the key. On a multi-hop route, check which server the prompt identifies.

If a saved key changes, Tero stops the connection before sending the password. Compare the old and new fingerprints. Cancel if the change is unexpected. Accepting a replacement updates the key for all profiles with that address and port and starts a new connection.

Select a server once to inspect its cached overview. Use the pulse button to refresh it. Drag a server into a folder, or open a folder and choose **Select** to add existing servers. A server may belong to several folders. In the grouped view of all servers, Tero shows it once in its primary folder.

## Workspaces and files

Enable **Windows keyboard** in settings to paste with Ctrl+V, select all with Ctrl+A and search with Ctrl+F. Ctrl+C copies a selection. With nothing selected it interrupts the running command. Turn on **Quick actions** to open a copy and paste menu when you select text or right-click.

| Action | Shortcut |
| --- | --- |
| Show or hide the catalog sidebar | Ctrl+B in the catalog |
| Open another tab beside this terminal | Ctrl+click the SSH tab |
| Switch tabs | Ctrl+Tab or Ctrl+Shift+Tab |
| Copy or paste in a terminal | Ctrl+Shift+C or Ctrl+Shift+V |
| Search terminal history | Ctrl+Shift+F |
| Maximize or restore a pane | Ctrl+Shift+Enter |
| Edit a [Lua profile](../PROFILES.md) | Ctrl+Shift+L |
| Open workspaces | Ctrl+Shift+T |

The terminal and SFTP use the full window. Choose **Servers** at the top left to return to the catalog. In a terminal, Ctrl+B goes to the shell. Use Ctrl+K to search the catalog, or Ctrl+Shift+K from a terminal. Ctrl+Comma opens settings. Drafts survive switching tabs until you save or cancel.

Drag tabs by their titles to reorder them. Middle-click a session tab or press Ctrl+Shift+W to close it. Ctrl+Shift+O moves focus to the next pane. When two panes are visible, Ctrl+clicking another tab replaces the inactive pane and keeps that session open.

Press Ctrl+Shift+D for another pane on the current server or Ctrl+Shift+E to split horizontally. Use Ctrl+Shift+Arrow to focus a neighbor and add Alt to swap panes. Rotate the divider with Ctrl+Shift+X, balance with Ctrl+Shift+G and move it with Ctrl+Alt+Arrow. Use Ctrl with plus, minus or the mouse wheel to zoom, then Ctrl+0 to reset.

Open **Workspaces** with Ctrl+Shift+T. To connect once, choose up to eight servers and leave the name blank. If the count matches `workspace.tiles`, Tero uses that layout. Drag a pane by its status bar onto another pane to swap them. A group can contain up to eight terminals. A saved workspace holds up to 16. Opening it starts new sessions with the saved sizes and focus. It does not restore processes or terminal history. Detach graphical panes before saving.

Choose the folder icon to open SFTP. Use Ctrl+L to enter a path, Ctrl+F to search the current folder and Alt+Left or Alt+Right for history. Rename an existing destination before transferring. Canceling may leave a partial copy.

To transfer a selection, mark items on one side and choose **Upload** or **Download**. **Select all** applies to the filtered results. Esc clears the search. Alt+Up opens the parent folder and F5 refreshes the list. The text editor accepts UTF-8 files up to 64 KiB.

For 10 or more items or at least 100 MiB, Tero offers to create a ZIP. The receiver gets an archive. Downloading as ZIP requires Python 3 on the server and access to the same path over SSH.

## Network and remote desktops

A route can use a SOCKS5 or HTTP CONNECT proxy on the first hop. Enter one forwarding rule per line in the network settings. These examples create a local forward, a reverse forward and a dynamic proxy.

```text
L 8080 127.0.0.1:80
R 9900 127.0.0.1:9000
D 1080
```

First-login commands require confirmation. Each line runs in a separate shell. If one fails, resolve the cause and reconnect. Tero remembers which steps completed.

Press Ctrl+Shift+Y for display options. RDP opens the Windows client. Keep Tero open when using an SSH tunnel. VNC uses SSH to reach the remote loopback port and displays the desktop inside Tero. It supports RFB 3.3, 3.7 and 3.8 with Raw encoding and classic VNC authentication or no VNC password.

Use X11 only with servers you trust. It requires server-side `xauth` and X11 forwarding, plus a running local TCP X server with MIT-MAGIC-COOKIE-1. Set `XAUTHORITY`, use `%USERPROFILE%\.Xauthority` or select a local authority file. Launch graphical applications from the new X11 terminal.

The VNC port defaults to 5900. Classic VNC passwords are limited to eight bytes. VeNCrypt and Tight are unsupported. For X11, enter display 0–99. Display 0 uses local TCP port 6000. Tero looks for `XAUTHORITY` or `%USERPROFILE%\.Xauthority`. You can also choose a file manually.

## Terminal profiles and the Bash prompt

Press Ctrl+Shift+L to preview a [Lua profile](../PROFILES.md). Use **Current layout** to capture your pane sizes and appearance in a draft. **Save and apply** updates the appearance. **Build** also opens missing panes on the connected server, subject to its SSH channel limit.

Tero creates sample files in `%LOCALAPPDATA%\Tero\config`. After editing the selected file externally, press Ctrl+Shift+R. Open the Bash prompt editor with Ctrl+Shift+P. **Open Bash** starts a new tab. Automatic startup is a separate choice for each server.

## Agents and monitoring

Enable background monitoring only for selected servers. Linux metrics require access to `/proc`. Container details require Docker permissions. Exiting Tero stops polling.

Press Ctrl+Shift+M and create a separate key for each MCP agent. Start with read-only access to the servers it needs. First connect manually and verify the host key. Keep Tero running. The stdio bridge uses a Windows named pipe. The optional HTTP listener defaults to `http://127.0.0.1:8731/mcp`.

Keep the agent configuration private. It contains a Tero access key. Check the user, server and exact command before approving a request. Revoking a key closes active channels, but a command already sent to a server may keep running. See [MCP tools](MCP.md) and [plugins](PLUGINS.md) for details.

Use the key menu to copy the HTTP or stdio configuration. The MCP client starts `tero-mcp.exe` with `TERO_AGENT_TOKEN` for stdio. Closing the agents tab leaves the server running. To change the port, HTTP startup, stdio access or the command limit, open the settings on that tab. Tero defaults to four concurrent commands with a 90-second timeout. You can set the limit from one to 16.

The activity log holds up to 500 records. Filter by agent or tool and select a row for details. Key labels show the first eight characters of the hash. The log excludes command arguments and output. Session counters reset at launch.

Background checks default to 30 seconds, or five seconds with the overview open. For webhooks, configure an HTTPS URL and signing key. Verify the hex HMAC-SHA256 of the raw request body against `X-Tero-Signature`. Check the Unix timestamp in `at` and reject duplicate `event` values. Tero retries after two and eight seconds. Exiting clears pending retries.

## Server setup

Open **Services** and inspect commands before running them. Package installation needs root or configured sudo. Gitea needs Docker and listens on the remote server at `127.0.0.1:3000`. Use a local tunnel to reach it.

For private repositories, create a dedicated key on the server and grant read access to the repository. Verify the Git host in the server’s known hosts file. Preview clones the project under `~/.tero`. Inspect the source, referenced files, permissions and volumes before building. Run only trusted projects.

## Local data and backups

The catalog is stored in `%LOCALAPPDATA%\Tero\tero.db` using SQLite and Windows DPAPI for the current user. Avoid running two instances against the same catalog. For optional IP-based country lookup, select a local Country database in MMDB format. Address masking does not hide terminal output, server names or values in the editor.

Encrypted exports use Argon2id and XChaCha20-Poly1305. They omit SSH passwords, private keys and their paths, proxy definitions, agent permissions, plugins, saved workspaces, webhook settings and logs. Check saved commands for embedded credentials. **Restoring replaces the catalog.** Back it up first. Recreate any required proxy profiles under their previous names.
