use super::*;
use tero_core::{Prompt, PromptStyle, Symbol};

pub(super) fn run(r: &tero_terminal::Span, styled: bool) -> Run {
    let mark = if styled {
        match r.text.as_str() {
            "\u{e000}" => 1,
            "\u{e001}" => 2,
            "\u{e002}" => 3,
            _ => 0,
        }
    } else {
        0
    };
    Run {
        mark,
        x: r.x as i32,
        y: r.y as i32,
        n: r.n as i32,
        value: r.text.as_str().into(),
        fg: Color::from_argb_encoded(0xff000000 | r.fg),
        bg: Color::from_argb_encoded(0xff000000 | r.bg),
        bold: r.bold,
        underline: r.underline,
        bar: r.bar,
    }
}

// Both the VT preview and Bash use the same segments. Only fixed shell tokens,
// enum variants and bounded numeric palette indices can reach the command.
fn line(p: Prompt, sample: bool) -> String {
    let sgr = |s: &str| {
        if sample {
            format!("\x1b[{s}m")
        } else {
            format!(r"\[\e[{s}m\]")
        }
    };
    let reset = sgr("0");
    let fg = |n: u8| sgr(&format!("38;5;{}", n.min(15)));
    let acc = p.accents.map(|n| n.min(15));
    let blocks = p.style == PromptStyle::Blocks;
    let frame = p.style == PromptStyle::Frame && p.multiline;
    let mut s = String::new();
    if frame {
        s.push_str(&format!("{}╭─ {reset}", fg(acc[3])))
    }
    if p.status {
        let error = if sample { "" } else { "$__tero_error" };
        s.push_str(&format!("{}{error}{reset}", fg(1)));
    }
    let mut user = String::new();
    if p.logo {
        user.push_str(" \u{e000}  ")
    }
    if p.user {
        user.push_str(if sample { "dev" } else { r"\u" })
    }
    if p.host {
        if p.user {
            user.push('@')
        }
        user.push_str(if sample { "atlas" } else { r"\h" })
    }
    let mut parts: Vec<(u8, String)> = vec![];
    if !user.is_empty() {
        parts.push((acc[0], user))
    }
    if p.path {
        let path = match (sample, p.short) {
            (true, false) => "~/apps/api",
            (true, true) => "api",
            (false, false) => r"\w",
            (false, true) => r"\W",
        };
        parts.push((acc[1], format!(" \u{e001}  {path}")))
    }
    if p.clock {
        parts.push((acc[3], if sample { "14:32" } else { r"\A" }.into()))
    }
    for (n, label) in parts {
        let start = if blocks {
            sgr(&format!("48;5;{n};38;5;0"))
        } else {
            fg(n)
        };
        let pad = if label.starts_with(' ') || !blocks {
            ""
        } else {
            " "
        };
        s.push_str(&format!("{start}{pad}{label} {reset}"));
    }
    if p.git {
        let git = if sample {
            " \u{e002}  main "
        } else {
            "$__tero_git"
        };
        let start = if blocks {
            sgr(&format!("48;5;{};38;5;0", acc[2]))
        } else {
            fg(acc[2])
        };
        s.push_str(&format!("{start}{git}{reset}"));
    }
    if p.multiline && !s.is_empty() {
        s.push_str(if sample { "\r\n" } else { r"\n" })
    }
    if frame {
        s.push_str(&format!("{}╰─{reset}", fg(acc[3])))
    }
    let symbol = match p.symbol {
        Symbol::Chevron => "❯",
        Symbol::Arrow => "→",
        Symbol::Shell if !sample => r"\$",
        Symbol::Shell => "$",
        Symbol::Plain => ">",
    };
    s.push_str(&format!("{}{symbol}{reset} ", fg(acc[0])));
    if sample {
        s.push_str("git status")
    }
    s
}
fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}
pub(super) fn command(p: Prompt) -> String {
    // A separate PTY reads the init text from an anonymous pipe. Nothing is
    // typed into the current shell or written to the remote startup files.
    let mut rc =
        String::from("if [[ -r ~/.bashrc ]]; then source ~/.bashrc; fi\nshopt -s promptvars\n");
    if p.status || p.git {
        // Keep dynamic strings out of PS1 source. Expanding one variable also
        // avoids an extra command substitution on every prompt.
        rc.push_str("__tero_info() {\n  local rc=$? g\n");
        if p.status {
            rc.push_str("  __tero_error=\n  if (( rc )); then __tero_error=\"× $rc \"; fi\n");
        }
        if p.git {
            rc.push_str("  __tero_git=\n  if g=$(command git symbolic-ref --quiet --short HEAD 2>/dev/null); then __tero_git=\" \u{e002}  $g \"; fi\n");
        }
        rc.push_str(
            r#"  return "$rc"
}
if (( BASH_VERSINFO[0] > 5 || (BASH_VERSINFO[0] == 5 && BASH_VERSINFO[1] >= 1) )); then
  PROMPT_COMMAND=(__tero_info "${PROMPT_COMMAND[@]}")
else
  PROMPT_COMMAND="__tero_info${PROMPT_COMMAND:+; $PROMPT_COMMAND}"
fi
"#,
        );
    }
    rc.push_str(&format!("PS1={}\n", quote(&line(p, false))));
    if p.tab {
        rc.push_str("bind 'set show-all-if-ambiguous on'\nbind '\"\\C-i\":menu-complete'\n")
    }
    format!(
        r#"exec bash -c 'exec bash --rcfile <(printf "%s\n" "$1") -i' tero {}"#,
        quote(&rc)
    )
}

impl State {
    pub(super) fn prompt_editor(&mut self, ui: &App, id: &str) -> Result<()> {
        let target = if ui.get_tab().is_empty() {
            String::new()
        } else if id.is_empty() {
            ui.get_focused().to_string()
        } else {
            id.to_owned()
        };
        let mut logo = brands::load("ubuntu");
        let mut saved = None;
        let mut live = false;
        let mut title = String::new();
        if !target.is_empty() {
            let t = self.tabs.iter().find(|t| t.id == target).context("SSH")?;
            let h = self.c.host(&t.host)?;
            live = t.link.is_some();
            title = self.host_item(h).title.to_string();
            logo = self.host_item(h).pic;
            saved = h.bash;
        }
        let current = self
            .tabs
            .iter()
            .find(|t| t.id == target)
            .and_then(|t| t.bash);
        self.prompt_draft = current
            .or(saved)
            .or(self.style.prompt())
            .unwrap_or(self.c.prefs.prompt);
        self.sheet(
            ui,
            "prompt",
            &target,
            self.tr("Строка Bash", "Bash prompt"),
            "",
            "",
            vec![],
        );
        let d = ui.global::<PromptUi>();
        d.set_saved(saved.is_some());
        d.set_logo(logo);
        d.set_host(title.into());
        d.set_live(live);
        d.set_has_profile(self.style.prompt().is_some());
        self.prompt_preview(ui);
        Ok(())
    }
    pub(super) fn style_preview(&mut self, ui: &App) {
        let t = self.tabs.iter().find(|t| ui.get_focused() == t.id);
        let host = t.and_then(|t| self.c.host(&t.host).ok());
        self.prompt_draft = t
            .and_then(|t| t.bash)
            .or_else(|| host.and_then(|h| h.bash))
            .or(self.style.prompt())
            .unwrap_or(self.c.prefs.prompt);
        let logo = host
            .map(|h| self.host_item(h).pic)
            .unwrap_or_else(|| brands::load("ubuntu"));
        ui.global::<PromptUi>().set_logo(logo);
        self.prompt_preview(ui)
    }
    fn prompt_preview(&self, ui: &App) {
        let p = self.prompt_draft;
        let d = ui.global::<PromptUi>();
        d.set_style(p.style as i32);
        d.set_symbol(p.symbol as i32);
        d.set_flags(model(vec![
            p.logo,
            p.user,
            p.host,
            p.path,
            p.short,
            p.git,
            p.clock,
            p.status,
            p.multiline,
            p.tab,
        ]));
        let colors = self.style.palette(self.c.prefs.theme);
        d.set_accents(model(
            p.accents
                .map(|n| Color::from_argb_encoded(0xff000000 | colors.ansi[n.min(15) as usize]))
                .to_vec(),
        ));
        let mut screen = Screen::new(64, 4, 0);
        screen.feed(line(p, true).as_bytes());
        let runs: Vec<_> = screen
            .render(&colors, self.style.cursor(self.c.prefs.cursor), true)
            .map(|r| run(r, true))
            .collect();
        d.set_lines(1 + runs.iter().map(|r| r.y).max().unwrap_or_default());
        d.set_preview(model(runs));
        d.set_command(command(p).into());
    }
    pub(super) fn prompt_action(&mut self, ui: &App, op: &str, id: &str) -> Result<()> {
        ensure!(self.dialog.kind == "prompt", "Bash");
        let p = &mut self.prompt_draft;
        match op {
            "prompt-style" => {
                p.style = match id {
                    "0" => PromptStyle::Clean,
                    "1" => PromptStyle::Blocks,
                    _ => PromptStyle::Frame,
                };
                p.multiline = p.style != PromptStyle::Clean;
            }
            "prompt-symbol" => {
                p.symbol = match id {
                    "0" => Symbol::Chevron,
                    "1" => Symbol::Arrow,
                    "2" => Symbol::Shell,
                    _ => Symbol::Plain,
                }
            }
            "prompt-flag" => {
                let f = match id {
                    "0" => &mut p.logo,
                    "1" => &mut p.user,
                    "2" => &mut p.host,
                    "3" => &mut p.path,
                    "4" => &mut p.short,
                    "5" => &mut p.git,
                    "6" => &mut p.clock,
                    "7" => &mut p.status,
                    "8" => &mut p.multiline,
                    "9" => &mut p.tab,
                    _ => bail!("Bash"),
                };
                *f = !*f;
            }
            "prompt-color" => {
                let n = p.accents.get_mut(id.parse::<usize>()?).context("ANSI")?;
                *n = (*n % 15) + 1;
            }
            "prompt-reset" => *p = self.style.prompt().unwrap_or_default(),
            "prompt-save" | "prompt-open" => {
                let p = *p;
                let target = self.dialog.id.clone();
                let mut host = String::new();
                let mut prev = None;
                if !target.is_empty() {
                    let t = self.tab(&target)?;
                    ensure!(op != "prompt-open" || t.link.is_some(), "SSH");
                    host = t.host.clone();
                    let h = self
                        .c
                        .hosts
                        .iter_mut()
                        .find(|h| h.id == host)
                        .context("SSH")?;
                    prev = h.bash;
                    h.bash = ui.global::<PromptUi>().get_saved().then_some(p);
                }
                let old = std::mem::replace(&mut self.c.prefs.prompt, p);
                if let Err(e) = self.save(ui) {
                    self.c.prefs.prompt = old;
                    if let Some(h) = self.c.hosts.iter_mut().find(|h| h.id == host) {
                        h.bash = prev;
                    }
                    return Err(e);
                }
                self.dismiss(ui);
                if op == "prompt-open" && !target.is_empty() {
                    self.focus_tile(ui, &target);
                    self.open_terminal(ui, &host, false, Some(p), true)?;
                } else {
                    self.notify(
                        ui,
                        self.tr("Настройки Bash сохранены", "Bash settings saved"),
                    );
                }
                return Ok(());
            }
            _ => bail!("Bash"),
        }
        self.prompt_preview(ui);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prompt_segments_and_disabled_options() {
        let p = Prompt::default();
        let cmd = command(p);
        assert!(cmd.contains("menu-complete") && cmd.contains("symbolic-ref"));
        assert!(!cmd.contains(">>"));
        let plain = Prompt {
            multiline: false,
            logo: false,
            git: false,
            user: false,
            path: false,
            status: false,
            tab: false,
            clock: false,
            ..p
        };
        let cmd = command(plain);
        assert!(!cmd.contains("git ") && !cmd.contains("bind ") && !cmd.contains('\u{e000}'));
        assert!(line(plain, true).ends_with(" git status"));
    }
    #[test]
    fn interactive_bash_reads_the_prompt_without_typing_it() {
        use std::{
            io::Write,
            process::{Command, Stdio},
        };
        let shell = if cfg!(windows) {
            r"C:\Program Files\Git\bin\bash.exe"
        } else {
            "/bin/bash"
        };
        if !std::path::Path::new(shell).exists() {
            return;
        }
        let home = tempfile::tempdir().unwrap();
        let git = home.path().join(".git");
        std::fs::create_dir_all(git.join("objects")).unwrap();
        std::fs::create_dir_all(git.join("refs/heads")).unwrap();
        std::fs::write(git.join("HEAD"), "ref: refs/heads/tero-branch-check\n").unwrap();
        let init = home.path().join(".bashrc");
        let text = "export TERO_CHECK=loaded\n";
        std::fs::write(&init, text).unwrap();
        let mut process = Command::new(shell)
            .current_dir(home.path())
            .env("HOME", home.path())
            .env("TERM", "xterm-256color")
            .env("LC_ALL", "C.UTF-8")
            .env_remove("BASH_ENV")
            .args(["--noprofile", "--norc", "-c", &command(Prompt::default())])
            .stdin(Stdio::piped())
            .stderr(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        process
            .stdin
            .take()
            .unwrap()
            .write_all(b"echo $TERO_CHECK\nfalse\nexit 0\n")
            .unwrap();
        let result = process.wait_with_output().unwrap();
        let terminal = String::from_utf8_lossy(&result.stderr);
        assert!(
            result.status.success() && String::from_utf8_lossy(&result.stdout).contains("loaded"),
            "{terminal}"
        );
        assert!(
            terminal.contains('\u{e000}')
                && terminal.contains("× 1")
                && terminal.contains("tero-branch-check")
                && !terminal.contains("syntax error")
                && terminal.contains('❯')
                && !terminal.contains("PS1="),
            "{terminal}"
        );
        assert_eq!(std::fs::read_to_string(init).unwrap(), text);
    }
    #[test]
    fn preview_preserves_marker_cells() {
        let mut t = Screen::new(64, 4, 0);
        t.feed(line(Prompt::default(), true).as_bytes());
        let marks = t
            .render(&tero_terminal::Palette::preset(0), 0, true)
            .map(|r| run(r, true).mark)
            .filter(|m| *m != 0)
            .collect::<Vec<_>>();
        assert_eq!(marks, [1, 2, 3])
    }
}
