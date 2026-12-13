# Tero · Terminal profiles

Open **Lua profiles** with **Ctrl+Shift+L**. Edit a file or choose **Three-pane layout** or **Current layout** to start a new draft. Review colors and pane positions, then choose **Save and apply** or press Ctrl+S in the code editor. **Build** in a connected terminal also opens missing panes on the current server. Detach extra panes first. Saving or restarting alone opens no new sessions. To copy the [agent guide](docs/LUA-AGENTS.md) with a sample profile, open **MCP agents → Guides → Lua profiles for agents** and select **Copy**.

## External editing

Open **Terminal themes → Folder**. Duplicate `tero.lua` in `%LOCALAPPDATA%\Tero\config`, edit the copy in UTF-8 and select **Choose file**. Both `.lua` and `.conf` use Lua 5.4. Press Ctrl+Shift+R after saving edits. All terminal panes use the selected profile. Tero remembers the file name across launches. A failed reload keeps the last working appearance. If startup fails to load the file, the built-in settings apply. Choose a preset or disable the profile to return to the built-in settings. Backups exclude Lua profiles.

```lua
-- Tero · Lua 5.4
-- Edit, save, then press Ctrl+Shift+R in Tero.
local ink = "#d9e3fa"
local base = 15
return {
  theme = "Tokyo Night",
  font = "Cascadia Mono",
  size = base + 1,
  spacing = 5,
  padding = 14,
  cursor = "block",
  colors = {
    background = "#14151e",
    foreground = ink,
    cursor = "#91cfff",
    selection = "#38436a",
    -- ansi = { "#15161e", "#f7768e", "#9ece6a", "#e0af68",
    --          "#7aa2f7", "#bb9af7", "#7dcfff", "#a9b1d6",
    --          "#565f89", "#ff899d", "#b2e484", "#ffc777",
    --          "#8db0ff", "#c7a9ff", "#a4daff", "#c0caf5" },
  },
  -- Ctrl+Shift+P previews the prompt. Only "Open Bash" starts a new shell.
  prompt = {
    style = "blocks", -- clean, blocks, frame
    symbol = "❯", -- ❯, →, $, >
    logo = true, user = true, host = false,
    path = true, short = false, git = true, clock = true,
    status = true, multiline = true, tab = true,
    accents = { 2, 4, 5, 6 }, -- user, path, Git, clock (ANSI 0–15)
  },
  workspace = {
    layout = "manual", -- manual, grid, master, columns, rows
    gap = 6,
    focus = "#91cfff",
    split = "vertical",
    ratio = 0.55,
    compact = false,
    status = true,
  },
}
```

| Field | Values |
| --- | --- |
| `theme` | Tero Black, Mint, Amber, Nord, Tokyo Night, Gruvbox, Catppuccin, Solarized Dark |
| `font` | An installed monospace family |
| `size`, `spacing`, `padding` | 9–40, 0–16 and 0–48 logical pixels respectively |
| `cursor` | `block`, `underline` or `bar` |
| `colors` | `#RRGGBB` for each color. If specified, `ansi` must list all 16 colors from black to bright white. |
| `workspace.split` | `vertical` for side by side or `horizontal` for stacked panes |
| `workspace.ratio` | 0.15–0.85 for the first pane in a manual split or the main pane in a master layout |
| `workspace.layout` | `manual`, `grid`, `master`, `columns` or `rows` |
| `workspace.gap`, `workspace.focus` | Gap of 2–24 pixels and the active pane’s border color |
| `workspace.compact`, `workspace.status` | Set to `true` for compact catalog rows or the terminal status bar, respectively. |

Ctrl+0 restores the configured font size.

Return a table. All fields are optional. Local variables, expressions, functions and control flow are available. The environment has no standard libraries, global functions, file access or networking. Limits are 64 KiB of text, 2 MiB of Lua memory and 100,000 instructions.

Use **Save settings as a new profile** to create and select an editable copy of your appearance settings. **Edit file** opens it in Notepad. This copy includes the current zoom, layout and prompt settings. It excludes host addresses, startup permissions and terminal contents. Disabling a profile leaves the file on disk.

## Panes

Set `workspace = { layout = "grid", panes = 4 }` for four panes. For custom splits, use `workspace.tiles` without `panes` as in the example below. Each step targets an existing pane by creation number. The new pane takes the next number. Ctrl+Shift+X rotates the closest divider. Ctrl+Shift+G balances its two sides. Ctrl+Alt+Arrow moves a divider.

```lua
return {
  workspace = {
    tiles = {
      { pane = 1, split = "vertical", ratio = 0.58 },
      { pane = 2, split = "horizontal", ratio = 0.5 },
    },
  },
}
```

The left pane takes 58% of the width. The second split creates two equal rows on the right.

Use `workspace.layout` to choose `manual`, `grid`, `master` (main pane on the left), `columns` or `rows`. Set `workspace.gap` to 2–24 and `workspace.focus` to a hex color for the focused pane border. Ctrl+Shift+E adds a pane below and switches to manual mode. Each group supports up to eight terminals, subject to server channel limits. **Add an open tab** joins another standalone session. **Detach** keeps the shell running in its own tab. Ctrl+Shift+Arrow focuses an adjacent pane. Hold Alt as well to swap panes. Ctrl+Shift+Enter toggles maximization. The app remembers the preset and gap. The open group and divider positions last for the current sessions.

## Bash prompt

Press Ctrl+Shift+P in a session. Click a swatch to cycle colors. **Open Bash** opens a new tab over the existing SSH connection. The server needs Bash with process substitution, `/dev/fd` and a UTF-8 locale for icons. Bash reads your existing `~/.bashrc`. Tero leaves it unchanged. Review the command under **Show startup command**. Enable **Start Bash when connecting to this server** and save to use this setup on future connections. Clear it and save to restore the normal shell on the next connection.

The `prompt` table supplies editor defaults. Starting Bash requires a separate choice. Settings for the active shell take priority, followed by saved server settings. Existing tabs keep their shell. If Bash is unavailable, you can reopen the editor from the gear menu in the ended session. **From Lua profile** restores the file values in the editor.

- `style` accepts `clean`, `blocks` and `frame`. Set `multiline` for a separate input line. Choose `❯`, `→`, `>` or `$` for `symbol`. The last choice shows `#` for root.
- `logo`, `user`, `host`, `path`, `short`, `git`, `clock` and `status` toggle the OS logo, user, host, current directory, short path, Git branch, server time and nonzero exit code. Git only appears on a branch when Git is installed.
- `tab` enables menu completion. False keeps the existing binding. `accents` uses four ANSI indices from 0 to 15 for identity, path, branch and clock.
