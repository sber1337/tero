use super::*;
use crate::batch::{Plan, Source};
use forms::{button, entry, field};
use tero_ssh::SftpSession;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
#[derive(Default)]
struct Trail {
    all: ModelRc<Item>,
    paths: Vec<String>,
    index: usize,
    token: u64,
    task: Option<tokio::task::JoinHandle<()>>,
}
impl Trail {
    fn commit(&mut self, path: &str, index: Option<usize>) {
        if let Some(i) = index {
            self.index = i;
            self.paths[i] = path.into();
        } else if self.paths.get(self.index).is_none_or(|p| p != path) {
            self.paths.truncate(self.index + 1);
            self.paths.push(path.into());
            if self.paths.len() > 64 {
                self.paths.remove(0);
            }
            self.index = self.paths.len() - 1;
        }
    }
}
type Listing = (String, Vec<(String, bool)>);
fn drives() -> ModelRc<Item> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLogicalDrives() -> u32;
    }
    let mask = unsafe { GetLogicalDrives() };
    model(
        (0..26)
            .filter(|i| mask & (1 << i) != 0)
            .map(|i| {
                let letter = (b'A' + i) as char;
                Item {
                    id: format!("l{letter}:\\").into(),
                    title: format!("{letter}:").into(),
                    ..Default::default()
                }
            })
            .collect(),
    )
}
fn crumbs(path: &str, remote: bool) -> ModelRc<Item> {
    let mut parts = vec![];
    if remote {
        let mut dest = String::new();
        parts.push(Item {
            id: "r/".into(),
            title: "/".into(),
            ..Default::default()
        });
        for name in path.split('/').filter(|v| !v.is_empty()) {
            dest.push('/');
            dest.push_str(name);
            parts.push(Item {
                id: format!("r{dest}").into(),
                title: name.into(),
                ..Default::default()
            });
        }
    } else {
        let mut dest = PathBuf::new();
        for part in std::path::Path::new(path).components() {
            dest.push(part);
            if matches!(part, std::path::Component::RootDir) {
                continue;
            }
            let label = part.as_os_str().to_string_lossy();
            let id = if matches!(part, std::path::Component::Prefix(_)) {
                format!("l{label}\\")
            } else {
                format!("l{}", dest.display())
            };
            parts.push(Item {
                id: id.into(),
                title: label.as_ref().into(),
                ..Default::default()
            })
        }
    }
    model(parts)
}
#[derive(Default)]
pub(super) struct Browser {
    pub(super) tab: String,
    trails: [Trail; 2],
    sequence: u64,
    transfer_id: u64,
    local: PathBuf,
    remote: String,
    plan: Option<Plan>,
    task: Option<tokio::task::JoinHandle<()>>,
    original: Option<Vec<u8>>,
}
pub(super) enum Update {
    Prepared(u64, Result<Plan>),
    List(bool, u64, Option<usize>, Result<Listing>),
    Refresh(String, bool),
    Progress(u64, String),
    Complete(u64, Result<()>),
    Edit(String, String, String, Vec<u8>),
    Failed(String),
}
fn safe(s: &str) -> bool {
    !s.is_empty() && !matches!(s, "." | "..") && !s.contains(['/', ':', '\\', '\0'])
}
fn file_brand(name: &str, folder: bool) -> &'static str {
    let name = name.to_lowercase();
    match name.as_str() {
        "dockerfile"
        | "docker-compose.yml"
        | "compose.yml"
        | "compose.yaml"
        | "docker-compose.yaml" => return "docker",
        ".git" | ".gitignore" | ".gitattributes" => return "git",
        ".github" => return "githubactions",
        ".vscode" => return "vscode",
        "package.json" | "node_modules" | "package-lock.json" => return "nodejs",
        "cargo.toml" | "cargo.lock" => return "rust",
        "nginx.conf" => return "nginx",
        "requirements.txt" | "pyproject.toml" => return "python",
        "go.mod" | "go.sum" => return "go",
        _ if folder => return "",
        _ => {}
    }
    match name.rsplit_once('.').map(|x| x.1).unwrap_or_default() {
        "js" | "cjs" | "mjs" => "javascript",
        "ts" | "mts" | "cts" => "typescript",
        "jsx" | "tsx" => "react",
        "vue" => "vuejs",
        "py" | "pyi" | "pyw" => "python",
        "rb" => "ruby",
        "php" => "php",
        "go" => "go",
        "swift" => "swift",
        "rs" => "rust",
        "java" | "jar" => "java",
        "kt" | "kts" => "kotlin",
        "lua" => "lua",
        "c" | "h" => "c",
        "cpp" | "cc" | "hpp" | "cxx" => "cplusplus",
        "cs" => "csharp",
        "dart" => "dart",
        "ex" | "exs" => "elixir",
        "zig" => "zig",
        "gradle" => "gradle",
        "tf" => "terraform",
        "ps1" | "psm1" => "powershell",
        "html" | "htm" => "html5",
        "css" => "css3",
        "json" | "jsonc" => "json",
        "yaml" | "yml" => "yaml",
        "md" => "markdown",
        "sh" | "bash" | "zsh" => "bash",
        "sqlite" | "db" | "sqlite3" => "sqlite",
        "sql" => "postgresql",
        _ => "",
    }
}
fn list(entries: Vec<(String, bool)>, prefix: &str) -> ModelRc<Item> {
    let v = entries;
    let mut icons = HashMap::new();
    model(
        std::iter::once(("..".into(), true))
            .chain(v)
            .map(|(name, d)| {
                let brand = file_brand(&name, d);
                Item {
                    id: format!("{prefix}{name}").into(),
                    auth: brand.into(),
                    pic: icons
                        .entry(brand)
                        .or_insert_with_key(|k| brands::load(k))
                        .clone(),
                    meta: match name
                        .rsplit('.')
                        .next()
                        .unwrap_or("")
                        .to_ascii_lowercase()
                        .as_str()
                    {
                        "zip" | "tar" | "7z" | "gz" | "rar" | "xz" => "archive",
                        "png" | "webp" | "jpg" | "jpeg" | "ico" | "gif" | "svg" => "image",
                        "md" | "txt" | "log" | "toml" | "cfg" | "ini" | "conf" => "text",
                        _ => "file",
                    }
                    .into(),
                    title: name.into(),
                    mark: d,
                    ..Default::default()
                }
            })
            .collect(),
    )
}
async fn load_remote(link: Arc<Session>, path: String) -> Result<Listing> {
    let s = link.sftp().await?;
    let path = s.canonicalize(path).await?;
    let mut entries = Vec::new();
    for item in Iterator::take(s.read_dir(path.as_str()).await?, 20000) {
        let name = item.file_name().to_string();
        if safe(&name) {
            entries.push((name, item.metadata().is_dir()))
        }
    }
    entries.sort_by_cached_key(|(name, d)| (!d, name.to_lowercase()));
    Ok((path, entries))
}
fn load_local(path: String) -> Result<Listing> {
    let p = std::path::absolute(path)?;
    let mut entries = Vec::new();
    for entry in std::fs::read_dir(&p)?.flatten().take(20000) {
        entries.push((
            entry.file_name().to_string_lossy().into_owned(),
            entry.file_type().is_ok_and(|t| t.is_dir()),
        ));
    }
    entries.sort_by_cached_key(|(name, d)| (!d, name.to_lowercase()));
    Ok((p.to_string_lossy().into_owned(), entries))
}
pub(super) async fn transfer(
    mut r: impl tokio::io::AsyncRead + Unpin,
    mut w: impl tokio::io::AsyncWrite + Unpin,
    name: &str,
    tx: &Sender<Event>,
    transfer_id: u64,
) -> Result<()> {
    let mut buf = vec![0; 65536];
    let mut bytes = 0;
    let mut time = Instant::now();
    loop {
        let n = r.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        w.write_all(&buf[..n]).await?;
        bytes += n;
        if time.elapsed().as_millis() > 200 {
            let _ = tx
                .send(Event::Files(Update::Progress(
                    transfer_id,
                    format!("{name}    {} KiB", bytes / 1024),
                )))
                .await;
            time = Instant::now();
        }
    }
    w.shutdown().await?;
    Ok(())
}
impl State {
    fn filter_files(&self, ui: &App, remote: bool, query: &str) {
        let q = query.trim().to_lowercase();
        let data = &self.files.trails[remote as usize].all;
        let entries = model(
            data.iter()
                .filter(|row| row.title == ".." || row.title.to_lowercase().contains(&q))
                .map(|mut row| {
                    row.chosen = false;
                    row
                })
                .collect(),
        );
        if remote {
            ui.set_remote_picked(0);
            ui.set_remote_files(entries);
        } else {
            ui.set_local_picked(0);
            ui.set_local_files(entries);
        }
    }
    pub(super) fn file_preview(&mut self, ui: &App) {
        self.files.tab = ui.get_focused().to_string();
        self.render(ui);
        let home = r"C:\Users\Alex\Projects\Tero";
        ui.set_browser(true);
        ui.set_local_path(home.into());
        ui.set_local_crumbs(crumbs(home, false));
        ui.set_local_back(true);
        ui.set_remote_crumbs(crumbs("/srv/apps/atlas", true));
        ui.set_remote_path("/srv/apps/atlas".into());
        ui.set_drives(drives());
        ui.set_local_files(list(
            vec![
                ("assets".into(), true),
                ("src".into(), true),
                ("Cargo.toml".into(), false),
                ("main.py".into(), false),
                ("index.ts".into(), false),
                ("README.md".into(), false),
            ],
            "l",
        ));
        ui.set_remote_files(list(
            vec![
                ("config".into(), true),
                ("compose.yaml".into(), false),
                ("app.js".into(), false),
                ("main.go".into(), false),
                ("logs.zip".into(), false),
            ],
            "r",
        ));
        self.files.trails[0].all = ui.get_local_files();
        self.files.trails[1].all = ui.get_remote_files();
    }
    pub(super) fn reload(&mut self, ui: &App) -> Result<()> {
        self.navigate(ui, false, self.files.local.display().to_string(), None)?;
        self.navigate(ui, true, self.files.remote.clone(), None)
    }
    fn navigate(
        &mut self,
        ui: &App,
        remote: bool,
        path: String,
        index: Option<usize>,
    ) -> Result<()> {
        let link = if remote {
            let id = self.files.tab.clone();
            Some(self.tab(&id)?.link.clone().context("SSH offline")?)
        } else {
            None
        };
        let tx = self.tx.clone();
        let trail = &mut self.files.trails[remote as usize];
        if let Some(task) = trail.task.take() {
            task.abort()
        }
        self.files.sequence += 1;
        let token = self.files.sequence;
        trail.token = token;
        if remote {
            ui.set_remote_busy(true)
        } else {
            ui.set_local_busy(true)
        }
        trail.task = Some(tokio::spawn(async move {
            let result = if let Some(link) = link {
                tokio::time::timeout(Duration::from_secs(20), load_remote(link, path))
                    .await
                    .unwrap_or_else(|_| Err(anyhow::anyhow!("SFTP timeout")))
            } else {
                tokio::task::spawn_blocking(move || load_local(path))
                    .await
                    .unwrap_or_else(|e| Err(e.into()))
            };
            let _ = tx
                .send(Event::Files(Update::List(remote, token, index, result)))
                .await;
        }));
        Ok(())
    }
    pub(super) fn file_action(&mut self, ui: &App, op: &str, id: &str) -> Result<()> {
        if op == "files" {
            if id == self.files.tab && !id.is_empty() {
                ui.set_prefs_active(false);
                ui.set_mcp_active(false);
                ui.set_lua_active(false);
                ui.set_browser(true);
                if self.files.plan.is_some() {
                    self.archive_question(ui)
                }
                return Ok(());
            }
            ensure!(self.tab(id)?.link.is_some(), "SSH offline");
            if id != self.files.tab {
                ensure!(
                    self.files.task.is_none() && self.files.plan.is_none(),
                    "{}",
                    self.tr(
                        "Дождитесь окончания передачи",
                        "Wait for the transfer to finish"
                    )
                );
                for trail in &mut self.files.trails {
                    if let Some(task) = trail.task.take() {
                        task.abort()
                    }
                }
                self.files.trails = Default::default();
                ui.set_local_search(Default::default());
                ui.set_remote_search(Default::default());
                self.files.tab = id.into();
                ui.set_local_picked(0);
                ui.set_remote_picked(0);
                ui.set_local_crumbs(Default::default());
                ui.set_remote_crumbs(Default::default());
                ui.set_local_path("".into());
                ui.set_remote_path("".into());
                ui.set_local_back(false);
                ui.set_local_next(false);
                ui.set_remote_back(false);
                ui.set_remote_next(false);
                self.files.local = dirs::home_dir().context("Home")?;
                self.files.remote = ".".into();
                ui.set_local_files(Default::default());
                ui.set_remote_files(Default::default());
            }
            ui.set_drives(drives());
            ui.set_prefs_active(false);
            ui.set_mcp_active(false);
            ui.set_browser(true);
            ui.set_lua_active(false);
            self.render(ui);
            return self.reload(ui);
        }
        if op == "fs-exit" {
            ui.set_browser(false);
            if let Some(t) = self.tabs.iter().find(|t| t.id == self.files.tab) {
                let key = t.id.clone();
                self.show_tab(ui, &key, false);
            }
            self.changes = true;
            ui.invoke_take_focus();
            return Ok(());
        }
        if op == "fs-cancel" {
            self.files.transfer_id += 1;
            self.files.plan = None;
            if self.dialog.kind == "fs-archive" {
                self.dismiss(ui)
            }
            if let Some(job) = self.files.task.take() {
                job.abort()
            }
            ui.set_progress("".into());
            return self.reload(ui);
        }
        if matches!(op, "fs-zip" | "fs-direct") {
            self.dismiss(ui);
            return self.send_plan(ui, op == "fs-zip");
        }
        let (side, name) = id.split_at_checked(1).context("Folder")?;
        ensure!(matches!(side, "r" | "l"), "Panel");
        let remote = side == "r";
        if op == "fs-filter" {
            self.filter_files(ui, remote, name);
            return Ok(());
        }
        if matches!(
            op,
            "fs-create" | "fs-rename" | "fs-info" | "fs-mode" | "fs-edit"
        ) {
            let trail = &self.files.trails[remote as usize];
            ensure!(
                trail.task.is_none() && !trail.paths.is_empty(),
                "Wait for folder"
            );
        }
        ensure!(
            name != ".." || matches!(op, "fs-dir" | "fs-path"),
            "Parent directory"
        );
        match op {
            "fs-dir" | "fs-path" | "fs-back" | "fs-next" | "fs-home" | "fs-refresh" => {
                ensure!(
                    self.files.task.is_none() && self.files.plan.is_none(),
                    "{}",
                    self.tr(
                        "Дождитесь окончания передачи",
                        "Wait for transfers to finish"
                    )
                );
                let trail = &self.files.trails[remote as usize];
                let index = match op {
                    "fs-back" => Some(trail.index.saturating_sub(1)),
                    "fs-next" => Some(trail.index + 1),
                    _ => None,
                };
                let base = if remote {
                    self.files.remote.clone()
                } else {
                    self.files.local.display().to_string()
                };
                let target = if let Some(i) = index {
                    trail.paths.get(i).context("Folder")?.clone()
                } else if op == "fs-home" {
                    if remote {
                        ".".into()
                    } else {
                        dirs::home_dir().context("Home")?.display().to_string()
                    }
                } else if op == "fs-refresh" {
                    base
                } else if op == "fs-path" {
                    ensure!(!name.trim().is_empty(), "Folder");
                    if remote {
                        if name.starts_with('/') {
                            name.to_string()
                        } else {
                            format!("{base}/{name}")
                        }
                    } else {
                        let p = name.trim_matches('"');
                        if p.len() == 2 && p.ends_with(':') {
                            format!("{p}\\")
                        } else {
                            self.files.local.join(p).display().to_string()
                        }
                    }
                } else if remote {
                    format!("{base}/{name}")
                } else {
                    let mut dst = self.files.local.clone();
                    if name == ".." {
                        dst.pop();
                    } else {
                        dst.push(name)
                    }
                    dst.display().to_string()
                };
                self.navigate(ui, remote, target, index)?
            }
            "fs-check" | "fs-all" => {
                let entries = if remote {
                    ui.get_remote_files()
                } else {
                    ui.get_local_files()
                };
                let target = !entries.iter().skip(1).all(|e| e.chosen);
                for (i, mut row) in entries.iter().enumerate().skip(1) {
                    if row.id == id || op == "fs-all" {
                        row.chosen = if op == "fs-all" { target } else { !row.chosen };
                        entries.set_row_data(i, row);
                    }
                }
                let n = entries.iter().filter(|e| e.chosen).count() as i32;
                if remote {
                    ui.set_remote_picked(n)
                } else {
                    ui.set_local_picked(n)
                }
            }
            "fs-copy" | "fs-send" => {
                ensure!(
                    !ui.get_remote_busy()
                        && !ui.get_local_busy()
                        && self.files.trails.iter().all(|t| !t.paths.is_empty()),
                    "Wait for both folders"
                );
                ensure!(
                    self.files.task.is_none() && self.files.plan.is_none(),
                    "{}",
                    self.tr(
                        "Дождитесь окончания передачи",
                        "Wait for the transfer to finish"
                    )
                );
                let names = if op == "fs-copy" {
                    vec![name.to_owned()]
                } else {
                    let entries = if remote {
                        ui.get_remote_files()
                    } else {
                        ui.get_local_files()
                    };
                    entries
                        .iter()
                        .filter(|e| e.chosen)
                        .map(|e| e.title.to_string())
                        .collect()
                };
                let source = Source {
                    root: self.files.local.clone(),
                    remote: self.files.remote.clone(),
                    download: remote,
                };
                let link = self
                    .tab(&self.files.tab.clone())?
                    .link
                    .clone()
                    .context("SSH offline")?;
                let tx = self.tx.clone();
                self.files.transfer_id += 1;
                let token = self.files.transfer_id;
                ui.set_progress(self.tr("Проверяем размер…", "Checking size…").into());
                self.files.task = Some(tokio::spawn(async move {
                    let result = async {
                        let s = if remote {
                            Some(link.sftp().await?)
                        } else {
                            None
                        };
                        source.plan(s.as_ref(), names).await
                    }
                    .await;
                    let _ = tx.send(Event::Files(Update::Prepared(token, result))).await;
                }));
            }
            "fs-create" | "fs-rename" | "fs-mode" => {
                let title = match op {
                    "fs-create" => self.tr("Новая папка", "New folder"),
                    "fs-mode" => "chmod",
                    _ => self.tr("Переименовать", "Rename"),
                };
                self.sheet(
                    ui,
                    op,
                    id,
                    title,
                    "",
                    self.tr("Сохранить", "Save"),
                    vec![entry(
                        if op == "fs-mode" {
                            "Octal"
                        } else {
                            self.tr("Имя", "Name")
                        },
                        if op == "fs-mode" { "644" } else { name },
                    )],
                )
            }
            "fs-info" => {
                let mut f = vec![button(self.tr("Переименовать", "Rename"), "fs-rename", id)];
                if remote {
                    f.push(button(self.tr("Права", "Permissions"), "fs-mode", id));
                    f.push(button(
                        self.tr("Изменить текст", "Edit text"),
                        "fs-edit",
                        id,
                    ));
                }
                self.sheet(ui, op, id, name, "", "", f)
            }
            "fs-edit" => return self.file_submit(ui, op, id, &[]),
            _ => bail!("Unknown file action"),
        }
        Ok(())
    }
    pub(super) fn close_files(&mut self, ui: &App) -> Result<()> {
        for trail in &mut self.files.trails {
            if let Some(task) = trail.task.take() {
                task.abort()
            }
        }
        if let Some(task) = self.files.task.take() {
            task.abort()
        }
        self.files = Browser {
            sequence: self.files.sequence + 1,
            transfer_id: self.files.transfer_id + 1,
            ..Default::default()
        };
        ui.set_browser(false);
        ui.set_progress("".into());
        ui.set_local_files(Default::default());
        ui.set_remote_files(Default::default());
        ui.set_local_picked(0);
        ui.set_remote_picked(0);
        ui.invoke_take_focus();
        self.changes = true;
        self.render(ui);
        Ok(())
    }
    pub(super) fn archive_question(&mut self, ui: &App) {
        let Some(plan) = &self.files.plan else { return };
        if !ui.get_browser() || !self.dialog.kind.is_empty() {
            return;
        }
        let mut msg = format!(
            "{} · {:.1} MiB\n{}",
            plan.entries.len(),
            plan.bytes as f64 / 1048576.,
            self.tr(
                "Передать одним архивом или сохранить структуру файлов?",
                "Transfer one ZIP or keep the files and folders separate?"
            )
        );
        if plan.source.download {
            msg.push_str(self.tr(
                "\nДля ZIP Tero запустит python3 на сервере.",
                "\nFor ZIP, Tero will run python3 on the server.",
            ));
        }
        let fields = vec![
            button(
                self.tr("Создать ZIP и передать", "Transfer as ZIP"),
                "fs-zip",
                "",
            ),
            button(
                self.tr("Передать без архива", "Transfer as is"),
                "fs-direct",
                "",
            ),
        ];
        self.sheet(
            ui,
            "fs-archive",
            "",
            self.tr(
                "Как передать файлы?",
                "How should Tero transfer these files?",
            ),
            &msg,
            "",
            fields,
        );
    }
    fn send_plan(&mut self, ui: &App, archive: bool) -> Result<()> {
        let plan = self.files.plan.take().context("Transfer")?;
        let link = self
            .tab(&self.files.tab.clone())?
            .link
            .clone()
            .context("SSH offline")?;
        let token = self.files.transfer_id;
        let tx = self.tx.clone();
        ui.set_progress(
            if archive {
                self.tr("Создаём ZIP…", "Creating ZIP…")
            } else {
                self.tr("Передача…", "Transferring…")
            }
            .into(),
        );
        let ru = self.c.prefs.ru;
        self.files.task = Some(tokio::spawn(async move {
            let result=plan.run(link,archive,&tx,token).await.map_err(|e|if archive{
                e.context(if ru{"Не удалось передать ZIP. Проверьте имя архива или передайте файлы без упаковки."}else{"ZIP transfer failed. Check the archive name or transfer without compression."})
            }else{e});
            let _ = tx.send(Event::Files(Update::Complete(token, result))).await;
        }));
        Ok(())
    }
    pub(super) fn file_update(&mut self, ui: &App, update: Update) -> Result<()> {
        match update {
            Update::List(remote, token, index, result) => {
                let trail = &mut self.files.trails[remote as usize];
                if trail.token != token {
                    return Ok(());
                }
                trail.task = None;
                if remote {
                    ui.set_remote_busy(false)
                } else {
                    ui.set_local_busy(false)
                }
                let (path, entries) = result?;
                let changed = trail.paths.get(trail.index) != Some(&path);
                trail.all = list(entries, if remote { "r" } else { "l" });
                trail.commit(&path, index);
                let back = trail.index > 0;
                let next = trail.index + 1 < trail.paths.len();
                if remote {
                    self.files.remote = path.clone();
                    ui.set_remote_crumbs(crumbs(&path, true));
                    ui.set_remote_path(path.into());
                    ui.set_remote_picked(0);
                    if changed {
                        ui.set_remote_search(Default::default());
                    }
                    self.filter_files(ui, true, &ui.get_remote_search());
                    ui.set_remote_back(back);
                    ui.set_remote_next(next);
                } else {
                    self.files.local = PathBuf::from(&path);
                    ui.set_local_crumbs(crumbs(&path, false));
                    ui.set_local_path(path.into());
                    ui.set_local_picked(0);
                    if changed {
                        ui.set_local_search(Default::default());
                    }
                    self.filter_files(ui, false, &ui.get_local_search());
                    ui.set_local_back(back);
                    ui.set_local_next(next);
                }
            }
            Update::Refresh(tab, remote) => {
                if tab == self.files.tab {
                    self.file_action(ui, "fs-refresh", if remote { "r" } else { "l" })?
                }
            }
            Update::Prepared(id, _) | Update::Progress(id, _) | Update::Complete(id, _)
                if id != self.files.transfer_id =>
            {
                return Ok(());
            }
            Update::Prepared(_, result) => {
                self.files.task = None;
                ui.set_progress("".into());
                let plan = result?;
                let ask = plan.ask();
                self.files.plan = Some(plan);
                if ask {
                    self.archive_question(ui)
                } else {
                    self.send_plan(ui, false)?
                }
            }
            Update::Progress(_, s) => ui.set_progress(s.into()),
            Update::Complete(_, r) => {
                self.files.task = None;
                ui.set_progress("".into());
                self.reload(ui)?;
                r?;
                self.notify(ui, self.tr("Передача завершена", "Transfer complete"))
            }
            Update::Edit(tab, path, id, bytes) => {
                if !ui.get_browser()
                    || tab != self.files.tab
                    || path != self.files.remote
                    || !self.dialog.kind.is_empty()
                {
                    return Ok(());
                }
                let text = std::str::from_utf8(&bytes)?;
                self.sheet(
                    ui,
                    "fs-save",
                    &id,
                    &id[1..],
                    "",
                    self.tr("Сохранить", "Save"),
                    vec![field("", text, "multi")],
                );
                self.files.original = Some(bytes)
            }
            Update::Failed(e) => bail!("{e}"),
        }
        Ok(())
    }
    pub(super) fn file_submit(
        &mut self,
        ui: &App,
        op: &str,
        id: &str,
        values: &[String],
    ) -> Result<()> {
        let tab = self.files.tab.clone();
        let link = self.tab(&tab)?.link.clone().context("SSH offline")?;
        let tx = self.tx.clone();
        let id = id.to_string();
        let op = op.to_string();
        let value = values.first().cloned().unwrap_or_default();
        let base = self.files.remote.clone();
        let local = self.files.local.clone();
        let original = self.files.original.take();
        if op == "fs-create" || op == "fs-rename" {
            ensure!(safe(&value), "Invalid name")
        }
        self.dismiss(ui);
        tokio::spawn(async move {
            let r = async {
                let name = &id[1..];
                let path = format!("{base}/{name}");
                let dst = format!("{base}/{value}");
                if id.starts_with('l') {
                    if op == "fs-create" {
                        tokio::fs::create_dir(local.join(value)).await?
                    } else {
                        let dest = local.join(&value);
                        ensure!(!dest.exists(), "File exists");
                        tokio::fs::rename(local.join(name), dest).await?
                    }
                } else {
                    let s = link.sftp().await?;
                    match op.as_str() {
                        "fs-create" => s.create_dir(dst).await?,
                        "fs-rename" => s.rename(path, dst).await?,
                        "fs-mode" => {
                            let bits = u32::from_str_radix(&value, 8)?;
                            ensure!(bits <= 0o777, "Invalid mode");
                            s.set_metadata(
                                path,
                                tero_ssh::FileAttributes {
                                    permissions: Some(bits),
                                    ..Default::default()
                                },
                            )
                            .await?
                        }
                        "fs-edit" => {
                            return Ok(Update::Edit(tab, base, id, read_small(&s, &path).await?));
                        }
                        "fs-save" => {
                            ensure!(
                                original == Some(read_small(&s, &path).await?),
                                "File changed on server"
                            );
                            let mut f = s.create(path).await?;
                            f.write_all(value.as_bytes()).await?;
                            f.shutdown().await?
                        }
                        _ => bail!("Invalid operation"),
                    }
                }
                Ok(Update::Refresh(tab, id.starts_with('r')))
            }
            .await;
            let _ = tx
                .send(Event::Files(
                    r.unwrap_or_else(|e| Update::Failed(e.to_string())),
                ))
                .await;
        });
        Ok(())
    }
}
pub(super) async fn read_small(s: &SftpSession, path: &str) -> Result<Vec<u8>> {
    let mut b = vec![];
    s.open(path).await?.take(65537).read_to_end(&mut b).await?;
    ensure!(b.len() <= 65536, "Text limit 64 KiB");
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history_truncates_forward_only_after_a_new_destination() {
        let mut h = Trail::default();
        h.commit("/", None);
        h.commit("/srv", None);
        h.commit("/srv/one", None);
        h.commit("/srv", Some(1));
        h.commit("/srv", None);
        assert_eq!(h.paths[2], "/srv/one");
        h.commit("/srv/two", None);
        assert_eq!(h.paths, ["/", "/srv", "/srv/two"]);
        for i in 0..100 {
            h.commit(&format!("/{i}"), None);
        }
        assert_eq!(h.paths.len(), 64);
        assert_eq!(h.paths[h.index], "/99");
    }
    #[test]
    fn locations_preserve_root_and_unicode() {
        let local = crumbs(r"D:\Данные\Reports", false);
        assert_eq!(local.row_data(0).unwrap().id.as_str(), r"lD:\");
        assert_eq!(local.row_data(1).unwrap().id.as_str(), r"lD:\Данные");
        let remote = crumbs("/srv/data", true);
        assert_eq!(remote.row_data(0).unwrap().id.as_str(), "r/");
        assert_eq!(remote.row_data(2).unwrap().id.as_str(), "r/srv/data");
    }
    #[tokio::test]
    #[ignore = "Run via tests/loopback.py"]
    async fn sftp_folders() -> Result<()> {
        let host = Host {
            addr: "127.0.0.1".into(),
            port: std::env::var("TERO_TEST_PORTS")?
                .split(',')
                .next()
                .unwrap()
                .parse()?,
            name: "temporary".into(),
            user: "test".into(),
            secret: "local-fixture".into(),
            ..Host::default()
        };
        let pins = [(host.endpoint(), std::env::var("TERO_TEST_KEY")?)].into();
        let session = Arc::new(Session::connect(&[host], &pins, false).await?);
        let s = session.sftp().await?;
        s.create_dir("reports").await?;
        let (root, entries) = load_remote(session.clone(), ".".into()).await?;
        assert!(entries.contains(&("reports".into(), true)));
        let (child, _) = load_remote(session.clone(), format!("{root}/reports")).await?;
        assert!(child.ends_with("/reports"));
        let (parent, _) = load_remote(session.clone(), format!("{child}/..")).await?;
        assert_eq!(parent, root);
        assert!(load_remote(session, "/missing".into()).await.is_err());
        Ok(())
    }
}
