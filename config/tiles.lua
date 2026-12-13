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
