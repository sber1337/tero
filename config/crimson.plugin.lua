local red = rgb(255, 91, 104)
return {
  id = "crimson", title = "Crimson",
  ui = {
    background = "#10090c", surface = "#1a0e13",
    sidebar = "#190e12", tabs = "#150c10", card = "#211117",
    panel = "#25151a", field = "#120a0e", edge = "#44242d",
    selected = "#41212a", hover = "#392029", tab_active = "#50232d",
    ink = "#fff1ea", hint = "#e9c2c1", muted = "#cb9c9f",
    accent = red, on_accent = "#1f070b", folder = "#ffb48e",
    tool = "#fb838d", status = "#1c0d12",
    radius = 7, tab_radius = 6, card_radius = 9, card_width = 265,
  },
  terminal = {
    background = "#11070a", foreground = "#ffecea", caret = red,
    selection = "#70323e", focus = red, cursor = "bar",
    padding = 14, gap = 8, ratio = 0.62,
    ansi = {
      "#23141b", red, "#8fdaac", "#efbd69", "#98b6f9", "#d399ee", "#70d6cc", "#ecdce0",
      "#906575", "#ff8e97", "#aaf5be", "#ffd99a", "#b9cbff", "#efb4ff", "#affaf1", "#ffffff",
    },
  },
  wallpaper = {
    kind = "image", fit = "cover", opacity = 0.26,
    from = "#a41d35", to = "#16080b", angle = 125,
  },
  actions = {
    { title = "Master 62", steps = { "master" } },
    { title = "Review", steps = { "grid", "balance", "zoom-reset" } },
    { title = "Crimson Studio", sidebar = true, icon = "star", steps = { "style" } },
  },
}