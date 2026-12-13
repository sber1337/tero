use super::*;
use std::collections::VecDeque;
use std::io::{Read, Write};
use tero_ssh::SftpSession;
use zip::{ZipWriter, write::SimpleFileOptions};
const MAX_ITEMS: usize = 20_000;
const LARGE: u64 = 100 * 1024 * 1024;
const MANY: usize = 10;

#[derive(Debug)]
pub(super) struct Source {
    pub root: PathBuf,
    pub remote: String,
    pub download: bool,
}
#[derive(Debug)]
pub(super) struct Plan {
    pub source: Source,
    pub entries: Vec<(String, bool)>,
    pub bytes: u64,
}
pub(super) fn safe_part(s: &str) -> bool {
    if s.is_empty()
        || s.ends_with(['.', ' '])
        || s.chars()
            .any(|c| c.is_control() || "<>:\"/\\|?*".contains(c))
    {
        return false;
    }
    let stem = s
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    !matches!(
        stem.as_str(),
        "CON" | "AUX" | "PRN" | "NUL" | "CONIN$" | "CONOUT$"
    ) && !((stem.starts_with("COM") || stem.starts_with("LPT"))
        && stem[3..].chars().count() == 1
        && stem[3..].starts_with([
            '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', '¹', '²', '³',
        ]))
}
impl Source {
    pub async fn plan(self, link: Option<&SftpSession>, names: Vec<String>) -> Result<Plan> {
        ensure!(
            !names.is_empty() && names.len() <= MAX_ITEMS && names.iter().all(|n| safe_part(n)),
            "Invalid selection"
        );
        let mut pending = VecDeque::from(names);
        let mut entries = vec![];
        let mut bytes = 0u64;
        let mut chars = 0usize;
        while let Some(rel) = pending.pop_front() {
            chars += rel.len();
            ensure!(
                chars <= 8 * 1024 * 1024 && rel.len() <= 4096 && rel.matches('/').count() < 64,
                "Folder depth or list size"
            );
            let mut add = |name: String| -> Result<()> {
                ensure!(safe_part(&name), "Invalid name");
                ensure!(
                    entries.len() + pending.len() + 1 < MAX_ITEMS,
                    "Limit: 20000"
                );
                pending.push_back(format!("{rel}/{name}"));
                Ok(())
            };
            let dir = if self.download {
                let s = link.context("SFTP")?;
                let path = format!("{}/{rel}", self.remote);
                let meta = s.symlink_metadata(path.as_str()).await?;
                ensure!(
                    meta.is_dir() || meta.is_regular(),
                    "Only regular files and directories"
                );
                if meta.is_dir() {
                    for entry in s.read_dir(path).await? {
                        let n = entry.file_name().to_string();
                        if n != "." && n != ".." {
                            add(n)?
                        }
                    }
                } else {
                    bytes = bytes.checked_add(meta.len()).context("Size overflow")?
                }
                meta.is_dir()
            } else {
                let path = self.root.join(&rel);
                let meta = tokio::fs::symlink_metadata(&path).await?;
                ensure!(
                    meta.is_dir() || meta.is_file(),
                    "Only regular files and directories"
                );
                if meta.is_dir() {
                    let mut rd = tokio::fs::read_dir(path).await?;
                    while let Some(item) = rd.next_entry().await? {
                        add(item
                            .file_name()
                            .into_string()
                            .map_err(|_| anyhow::anyhow!("UTF-8"))?)?;
                    }
                } else {
                    bytes = bytes.checked_add(meta.len()).context("Size overflow")?
                }
                meta.is_dir()
            };
            entries.push((rel, dir));
        }
        Ok(Plan {
            source: self,
            entries,
            bytes,
        })
    }
}
impl Plan {
    pub fn ask(&self) -> bool {
        self.bytes >= LARGE || self.entries.len() >= MANY
    }
    pub fn filename(&self) -> String {
        let base = if self.entries.len() == 1 {
            self.entries[0].0.as_str()
        } else {
            "Tero"
        };
        format!("{base}.zip")
    }
    fn compress(&self, cancel: &tokio::sync::oneshot::Sender<()>) -> Result<std::fs::File> {
        let mut out = ZipWriter::new(tempfile::tempfile()?);
        let mut buf = vec![0u8; 128 * 1024];
        for (name, dir) in &self.entries {
            ensure!(!cancel.is_closed(), "Cancelled");
            let path = self.source.root.join(name);
            if *dir {
                out.add_directory(name, SimpleFileOptions::default())?;
                continue;
            }
            ensure!(path.symlink_metadata()?.is_file(), "Source changed");
            let mut file = std::fs::File::open(path)?;
            let opts = SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated)
                .large_file(file.metadata()?.len() >= u32::MAX as u64);
            out.start_file(name, opts)?;
            loop {
                ensure!(!cancel.is_closed(), "Cancelled");
                let n = file.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                out.write_all(&buf[..n])?;
            }
        }
        let mut out = out.finish()?;
        std::io::Seek::rewind(&mut out)?;
        Ok(out)
    }
    fn validate_download(&self, file: impl Read + std::io::Seek) -> Result<()> {
        let mut zip = zip::ZipArchive::new(file)?;
        ensure!(zip.len() == self.entries.len(), "ZIP entry count");
        zip.validate_header_consistency()?;
        for (i, (path, folder)) in self.entries.iter().enumerate() {
            let entry = zip.by_index_raw(i)?;
            ensure!(
                entry.name()?.trim_end_matches('/') == path && entry.is_dir() == *folder,
                "ZIP entry mismatch"
            );
        }
        Ok(())
    }
    pub async fn run(
        self,
        link: Arc<Session>,
        archive: bool,
        tx: &Sender<Event>,
        token: u64,
    ) -> Result<()> {
        let local = &self.source.root;
        let remote = &self.source.remote;
        let download = self.source.download;
        let flags =
            tero_ssh::OpenFlags::WRITE | tero_ssh::OpenFlags::CREATE | tero_ssh::OpenFlags::EXCLUDE;
        if archive {
            let name = self.filename();
            if download {
                let mut temp = tempfile::NamedTempFile::new_in(local)?;
                let mut file = tokio::fs::File::from_std(temp.reopen()?);
                let names = self
                    .entries
                    .iter()
                    .map(|e| e.0.as_str())
                    .collect::<Vec<_>>();
                let bound = self
                    .bytes
                    .saturating_add(self.bytes / 16)
                    .saturating_add(32 * 1024 * 1024);
                link.download_zip(remote, &names, &mut file, bound).await?;
                drop(file);
                let destination = local.join(name);
                tokio::task::spawn_blocking(move || -> Result<tempfile::NamedTempFile> {
                    temp.as_file_mut().sync_data()?;
                    self.validate_download(temp.reopen()?)?;
                    Ok(temp)
                })
                .await??
                .persist_noclobber(destination)?;
                return Ok(());
            }
            let dest = format!("{remote}/{name}");
            let (cancel, _guard) = tokio::sync::oneshot::channel();
            let compressed = tokio::task::spawn_blocking(move || self.compress(&cancel)).await??;
            let s = link.sftp().await?;
            let out = s.open_with_flags(dest, flags).await?;
            return files::transfer(tokio::fs::File::from_std(compressed), out, &name, tx, token)
                .await;
        }
        let s = link.sftp().await?;
        let count = self.entries.len();
        for (i, (name, dir)) in self.entries.into_iter().enumerate() {
            let path = local.join(&name);
            let dest = format!("{remote}/{name}");
            let label = format!("{} / {count}   {name}", i + 1);
            if i % 16 == 0 {
                let _ = tx.try_send(Event::Files(files::Update::Progress(token, label.clone())));
            }
            if dir {
                if download {
                    tokio::fs::create_dir(path).await?
                } else {
                    s.create_dir(dest).await?
                }
            } else if download {
                let src = s.open(dest).await?;
                let dst = tokio::fs::File::create_new(path).await?;
                files::transfer(src, dst, &label, tx, token).await?;
            } else {
                ensure!(
                    tokio::fs::symlink_metadata(&path).await?.is_file(),
                    "Source changed"
                );
                let src = tokio::fs::File::open(path).await?;
                let dst = s.open_with_flags(dest, flags).await?;
                files::transfer(src, dst, &label, tx, token).await?;
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn download_checks_both_zip_headers() -> Result<()> {
        use std::io::Cursor;
        let plan = Plan {
            source: Source {
                root: PathBuf::new(),
                remote: String::new(),
                download: true,
            },
            entries: vec![("report.txt".into(), false)],
            bytes: 2,
        };
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        writer.start_file("report.txt", SimpleFileOptions::default())?;
        writer.write_all(b"ok")?;
        let mut bytes = writer.finish()?.into_inner();
        plan.validate_download(Cursor::new(&bytes))?;
        // Only the local header changes. The central directory still matches the plan.
        let name = bytes.windows(10).position(|w| w == b"report.txt").unwrap();
        bytes[name] = b'R';
        assert!(plan.validate_download(Cursor::new(&bytes)).is_err());
        Ok(())
    }
    #[tokio::test]
    async fn archive_thresholds_and_contents() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("docs");
        std::fs::create_dir(&folder).unwrap();
        let source = || Source {
            root: dir.path().into(),
            download: false,
            remote: String::new(),
        };
        for i in 0..10 {
            std::fs::write(folder.join(format!("{i}.txt")), "test").unwrap()
        }
        let mut plan = source().plan(None, vec!["docs".into()]).await.unwrap();
        assert!(plan.ask());
        let (tx, _rx) = tokio::sync::oneshot::channel();
        let mut archive = zip::ZipArchive::new(plan.compress(&tx).unwrap()).unwrap();
        assert_eq!(archive.len(), 11);
        assert_eq!(archive.by_name("docs/2.txt").unwrap().size(), 4);
        plan.entries.truncate(1);
        plan.bytes = LARGE - 1;
        assert!(!plan.ask());
        plan.bytes += 1;
        assert!(plan.ask());
        for name in ["..", r"..\x", "a:b", "NUL", "COM1.txt", "dir/sub"] {
            assert!(!safe_part(name))
        }
    }
}
