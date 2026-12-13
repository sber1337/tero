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
