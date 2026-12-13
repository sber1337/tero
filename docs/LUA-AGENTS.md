# Lua 5.4 profiles for Tero agents

Produce one UTF-8 profile. For a code-only request, return plain Lua without Markdown fences. When editing a file, preserve unrelated settings, comments and expressions. Exclude host addresses, credentials, shell commands and session text. Leave other files untouched. Validate locally before applying.

## Three-pane example

```lua
-- Tero · Ctrl+Shift+L
local share = 0.58
return {
  theme = "Tokyo Night",
  font = "Cascadia Mono",
  size = 15,
  spacing = 5,
  padding = 12,
  cursor = "bar",
  workspace = {
    gap = 8, focus = "#91cfff",
    status = true,
    tiles = {
      { pane = 1, split = "vertical", ratio = share },
      { pane = 2, split = "horizontal", ratio = 0.5 },
    },
  },
  prompt = {
    style = "frame", symbol = "❯",
    logo = true, user = true, path = true,
    git = true, clock = true, tab = true,
  },
}
```

Pane 1 takes 58% of the width. Panes 2 and 3 share the right column equally. Pane numbers follow creation order. For four equal panes, set the first ratio to 0.5 and append `{ pane = 1, split = "horizontal" }` as step three.

## Contract

Return a Lua table. All fields are optional. Local variables, arithmetic, conditions, loops and local functions work. The environment starts empty. No standard libraries, global functions, `require`, `io`, `os`, networking or file access. Limits per profile are 64 KiB of source, 2 MiB of Lua memory and 100,000 instructions. When sending a profile through MCP, keep the full source within 32 KiB. Use dense arrays starting at 1. Omit unknown fields.

| Field | Accepted values |
| --- | --- |
| `theme` | `Tero Black`, `Mint`, `Amber`, `Nord`, `Tokyo Night`, `Gruvbox`, `Catppuccin`, `Solarized Dark` |
| `font` | Installed monospace font such as `"Cascadia Mono"` |
| `size`, `spacing`, `padding` | 9–40, 0–16, 0–48. Whole numbers in logical pixels |
| `cursor` | `"block"`, `"bar"`, `"underline"` |
| `colors` | `background`, `foreground`, `cursor`, `selection` in `"#RRGGBB"`. Supply exactly 16 colors in `ansi`. Text and cursor must differ from the background |
| `workspace.layout` | `"manual"`, `"grid"`, `"master"`, `"columns"`, `"rows"` |
| `workspace.panes` | 1–8 panes in a preset |
| `workspace.split` | `"vertical"` side by side, `"horizontal"` stacked |
| `workspace.ratio` | 0.15–0.85. First or master pane share |
| `workspace.gap`, `workspace.focus` | 2–24 px, `"#RRGGBB"`. Gap and focus border |
| `workspace.compact`, `workspace.status` | `true` / `false`. Compact catalog and terminal status bar |
| `workspace.tiles` | 1–7 ordered split steps |
| `prompt.style`, `prompt.symbol` | `"clean"`, `"blocks"`, `"frame"` and `"❯"`, `"→"`, `">"`, `"$"` |
| `prompt` | `logo`, `user`, `host`, `path`, `short`, `git`, `clock`, `status`, `multiline`, `tab` = `true` / `false` |
| `prompt.accents` | 4 ANSI indices from 0 to 15 for user, path, branch and clock |

## Layout

Choose one layout method.

- For a grid use `return { workspace = { layout = "grid", panes = 4 } }`. The master pane sits on the left. Columns share width. Rows share height.
- For a custom tree use `workspace.tiles`. Omit `panes`. Omit `layout` or set it to `"manual"`. At step i, target an existing `pane` from 1 through i. Set `split`. The first part retains its number. The new pane is i + 1. The first part takes `ratio` from 0.1 through 0.9, default 0.5.

## Validation and use

Save a `.lua` or `.conf` file under `%LOCALAPPDATA%\Tero\config`. Run the local check in PowerShell from the folder containing Tero.exe. It leaves settings and sessions untouched. Exit code 0 means success, 2 means failure. Specify `theme` to test against a particular palette. The CLI defaults to Tero Black.

```powershell
$file = Join-Path $env:LOCALAPPDATA 'Tero\config\tiles.lua'
$check = Start-Process -FilePath '.\Tero.exe' -ArgumentList '--check-profile', ('"' + $file + '"') -WindowStyle Hidden -Wait -PassThru
$check.ExitCode
```

Ctrl+Shift+L opens Lua profiles. Current layout captures the current layout and appearance in a new draft. Save and apply updates the appearance without opening sessions. Build in a connected terminal also opens missing panes on the current server. Detach extra panes first. After external edits press Ctrl+Shift+R in Tero. The `prompt` table supplies defaults. The user chooses whether to start Bash in the Ctrl+Shift+P editor.

## Plugins and shortcuts

Use `plugins.validate` and `plugins.install` for UI design, wallpaper, palette actions and terminal shortcuts. Use `docs.read` with `plugins` for the guide, `crimson` for a theme and `windows-keys` for shortcuts, prompts and notices. The user enables each plugin and picks the wallpaper in Tero. Keep plugin fields out of `lua.apply`.
