# Tero plugins

Open **MCP agents → Plugins → New plugin**. Save the Crimson example and choose **Enable**. To use your own image, choose **Set wallpaper** in the preview. Download the full example from **Guides**.

## A theme with two actions

```lua
local rose = rgb(255, 91, 104)
return {
  id = "rose", title = "Rose",
  ui = {
    accent = rose, on_accent = "#1c0b10", tab_active = "#4a2028",
    sidebar = "#180e11", card_radius = 8, sidebar_width = 238,
  },
  terminal = {
    background = "#10070a", foreground = "#ffecea", caret = rose,
    focus = rose, padding = 12, cursor = "bar", ratio = 0.62,
  },
  wallpaper = {
    kind = "image", fit = "cover", opacity = 0.24,
    from = "#8b1832", to = "#16080b", angle = 130,
  },
  actions = {
    { title = "Overview", steps = { "master", "zoom-reset" } },
    { title = "Profiles", icon = "lua", sidebar = true, steps = { "lua" } },
  },
}
```

Include only the sections you need. A wallpaper plugin can use just `id`, `title` and `wallpaper`. The terminal profile stays active. When several plugins set the same `ui` or `terminal` field, the last enabled plugin wins. A new `wallpaper` replaces the whole previous wallpaper. The number beside **Enabled** shows the order. Disable and re-enable a plugin to move it to the top.

Tero saves these choices locally. Editing a plugin disables it until you enable it again. **Disable all** restores the base appearance and removes plugin buttons. Layout and zoom changes made by actions persist until you change them.

If a theme makes the interface hard to use, close Tero and run `Tero.exe --reset-plugins`. Your plugin code stays in the catalog.

## Interface settings

In `ui`, use `"#RRGGBB"` or `rgb(r, g, b)` with whole numbers from 0 to 255. Dimensions are in logical pixels.

- `background`, `surface`, `panel` and `field` set the workspace, surfaces, dialogs and menus, and input fields. Use `sidebar`, `tabs`, `tab_active`, `card` and `status` for the sidebar, tab strip, active tab, server cards and status bar.
- `ink`, `hint` and `muted` set text colors. Use `edge` for borders, `hover` and `selected` for interaction states, `accent` and `on_accent` for the primary button and its label, and `folder` and `tool` for icons.
- `radius` accepts 0–18, `card_radius` 0–24 and `tab_radius` 0–17. Set the expanded `sidebar_width` to 200–320, maximum `tab_width` to 120–280 and target `card_width` to 210–420. Window width limits the available space.
- `font` names an installed font. Set `motion = false` to disable animations. The user’s reduced motion setting takes precedence.

## Terminal settings

- In `terminal`, set `background`, `foreground`, `selection`, `caret` and `focus` for the background, text, selection, cursor color and focused pane border. Supply all 16 ANSI colors in order in `ansi`.
- Set `font`, `size` (9–40), `spacing` (0–16) and `padding` (0–48). Choose `"block"`, `"bar"` or `"underline"` for `cursor`. Set `status = false` to hide the footer.
- `gap` (2–24) sets the space between panes. `ratio` (0.15–0.85) controls new splits and the master pane. Use workspaces or a Lua profile to open more sessions.

## Wallpaper

Set `kind = "image"` to use the shared local image. The user picks a PNG or JPEG up to 24 MiB, 32 megapixels and 8,192 pixels per side. Tero saves a copy at up to 2560 × 1600 in `%LOCALAPPDATA%/Tero/config/terminal-wallpaper.png`. The close button next to **Set wallpaper** removes only that copy. Never put a local path in a plugin.

Choose `fit = "cover"` to crop, `"contain"` to show the entire image or `"fill"` to stretch it. Set `opacity` between 0 and 1. Try 0.2 first. Until the user picks an image, Tero draws a gradient from `from` to `to` at an `angle` of −360 to 360 degrees. Use `kind = "gradient"` to keep that gradient. Each pane draws its own background. Tero hides the wallpaper during SSH verification and in VNC.

## Actions and steps

Define up to 12 entries in `actions`, each with a unique `title`. Search for the plugin or action with Ctrl+K in the catalog or Ctrl+Shift+K in a terminal. Select a terminal tab before running pane actions. A top-level `steps` field adds a **Run** button for compatibility with older plugins.

Supply 1–16 consecutive strings in `steps`. Tero runs them in order.

- `grid`, `columns`, `rows` and `master` change the active group. Use `next` to move focus, `rotate` to turn a divider, `balance` to equalize panes and `maximize` to expand the focused pane.
- Use `focus-left`, `focus-right`, `focus-up` or `focus-down` to move focus. Swap neighbors with `swap-left`, `swap-right`, `swap-up` or `swap-down`.
- `zoom-in`, `zoom-out` and `zoom-reset` adjust terminal zoom.
- Navigation must come last. Destinations include `servers`, `settings`, `appearance`, `lua`, `agents`, `plugins`, `palette`, `style`, `workspaces` and `commands`.

Set `sidebar = true` only for an action with a single navigation step. The sidebar shows the first 12 pinned actions under **Plugins**. Choose an `icon` from `terminal`, `folder`, `branch`, `grid`, `split`, `network`, `settings`, `lua`, `command`, `star`, `pulse` and `display`.

## Terminal shortcuts

Open **MCP agents → Plugins → Ctrl+C / Ctrl+V**. Save and enable Windows Shortcuts. Select text in the terminal and press Ctrl+C. Copy once, remember your choice or send Ctrl+C to the shell. Esc cancels. With no selection, Ctrl+C still interrupts the running command. Tero clears the selection after copying.

Ctrl+V has a separate choice. A newline in pasted text may execute a command. Choose **Ask about shortcuts again** to clear saved choices. Editing, removing or disabling a plugin also clears them.

```lua
return {
  id = "work-keys", title = "Work keys",
  shortcuts = {
    { keys = "Ctrl+C", when = "selection", steps = { "copy" },
      prompt = "Copy selection?" },
    { keys = "Ctrl+V", steps = { "paste" } },
    { keys = "Ctrl+F", steps = { "find" } },
    { keys = "F6", when = "primary", steps = { "scroll-top" } },
    { keys = "Alt+1", steps = { "master", "balance" },
      notice = "Panes balanced" },
  },
}
```

- Define up to 64 rules in `shortcuts`. Use Ctrl or Alt with A–Z or a digit, optionally with Shift. F1–F12 also work alone. Russian keyboard layouts use the same physical keys. Ctrl+Alt is reserved for AltGr. Built-in bindings take priority.
- Set `when` to `always` (default), `selection`, `no-selection`, `primary` (normal screen) or `alternate` (as in Vim). Ctrl+C and `copy` require `selection`. Tero checks the most recently enabled plugin first, then uses its first matching rule.
- Use the regular steps above or a single terminal action from `copy`, `paste`, `find`, `scroll-top`, `scroll-bottom`, `page-up` and `page-down`. These actions work only in shortcuts.
- `prompt` asks the user to choose. Copy and paste always ask until the user saves a choice. `notice` displays feedback. Use `prompt_en` and `notice_en` for English translations. Each string allows up to 240 characters.
- Shortcuts apply only to the focused terminal. They do not run in dialogs, input fields, SFTP or remote desktops. Tero handles clipboard operations locally. Lua receives no keystrokes, selections or clipboard contents.

## MCP agent workflow

1. Check `access.inspect` for plugin permission. Changes require write access. No server is required. Read this guide and the two examples through `docs.read` with IDs `plugins`, `crimson` and `windows-keys`.
2. Call `plugins.list` for each plugin’s `id`, `revision`, `enabled` state and `layer`. Use `plugins.read` before editing. Preserve the ID and unrelated fields.
3. Validate the full `source` with `plugins.validate`. Submit it to `plugins.install` with `revision = "new"` for a new plugin or the current revision for an update. Removal requires `plugins.remove` with `id` and `revision`. The user approves changes in Tero and enables the plugin separately.
4. Tero accepts up to 48 plugins of 32 KiB each. Use 1–32 lowercase ASCII letters, digits or hyphens for `id`. A `title` accepts up to 56 letters, digits, spaces or characters from `. _ - + · ( ) /`. Keep secrets out of the source.
5. Lua 5.4 evaluates a table with local functions, expressions, loops and `rgb`. Limits are 2 MiB of memory and 100,000 instructions. Plugins cannot access the shell, SSH data, network, file paths or terminal output. Portable exports exclude plugins and their state.
