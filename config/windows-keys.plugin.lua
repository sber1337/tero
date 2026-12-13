return {
  id = "windows-keys",
  title = "Windows Shortcuts",
  shortcuts = {
    {
      keys = "Ctrl+C", when = "selection",
      steps = { "copy" },
      prompt = "В Windows так копируют текст. В терминале Ctrl+C прерывает команду. Скопировать выделение как по Ctrl+Shift+C?",
      prompt_en = "In Windows this copies text. In a terminal Ctrl+C interrupts a command. Copy the selection as with Ctrl+Shift+C?",
    },
    {
      keys = "Ctrl+V",
      steps = { "paste" },
      prompt = "В Windows так вставляют текст. Вставить его в терминал как по Ctrl+Shift+V?",
      prompt_en = "In Windows this pastes text. Paste into the terminal as with Ctrl+Shift+V?",
    },
  },
}
