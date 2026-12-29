use crate::{
    config::Game,
    detector::{group, running},
};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Component, Path, PathBuf},
};
use tempfile::NamedTempFile;
use uuid::Uuid;
pub const LIMIT: u64 = 128 << 20;
pub fn digest(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
pub fn read(p: &Path) -> Result<Vec<u8>> {
    let meta = fs::symlink_metadata(p).with_context(|| p.display().to_string())?;
    ensure!(
        meta.is_file() && meta.file_attributes() & 1024 == 0 && meta.len() <= LIMIT,
        "File type / 128 MiB limit • {}",
        p.display()
    );
    let mut b = Vec::new();
    fs::File::open(p)?.take(LIMIT + 1).read_to_end(&mut b)?;
    ensure!(b.len() as u64 == meta.len(), "File changed");
    Ok(b)
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    pub path: PathBuf,
    pub size: u64,
    pub hash: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Manifest {
    pub game: Game,
    pub root: PathBuf,
    pub profile: PathBuf,
    pub slot: Option<String>,
    pub operation: String,
    pub time: String,
    pub version: String,
    pub warnings: Vec<String>,
    pub files: Vec<Entry>,
}
#[derive(Clone)]
pub struct Store {
    pub base: PathBuf,
    pub root: PathBuf,
    pub game: Game,
}
#[derive(Clone, PartialEq)]
pub struct Backup {
    pub dir: PathBuf,
    pub manifest: Manifest,
}
fn normal(p: &Path) -> bool {
    !p.as_os_str().is_empty()&&p.components().all(|c|matches!(c,Component::Normal(s) if !s.to_string_lossy().contains(':')&&!s.to_string_lossy().ends_with([' ','.'])))
}
fn safe(root: &Path, relative: &Path) -> Result<PathBuf> {
    ensure!(normal(relative), "Unsafe path");
    let mut p = root.to_owned();
    for c in relative.components() {
        p.push(c);
        ensure!(
            fs::symlink_metadata(&p)?.file_attributes() & 1024 == 0,
            "Reparse point"
        );
    }
    ensure!(
        p.canonicalize()?.starts_with(root.canonicalize()?),
        "Path outside root"
    );
    Ok(p)
}
fn allowed(profile: &Path, rel: &Path) -> bool {
    if rel == Path::new("config.cfg") {
        return profile.as_os_str().is_empty();
    }
    if !normal(profile)
        || profile.components().count() != 2
        || !group(
            &profile
                .components()
                .next()
                .map(|c| c.as_os_str().to_string_lossy())
                .unwrap_or_default(),
        )
    {
        return false;
    }
    let Ok(p) = rel.strip_prefix(profile) else {
        return false;
    };
    normal(p)
        && (p.components().count() == 1 || p.starts_with("save") && p.components().count() == 3)
        && (p.file_name().is_some_and(|v| {
            v.to_string_lossy()
                .split_once(".sii.bak_")
                .is_some_and(|(_, s)| {
                    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit() || b == b'_')
                })
        }) || matches!(
            p.extension().and_then(|v| v.to_str()),
            Some("sii" | "cfg" | "bmp" | "png" | "jpg" | "tga" | "dds" | "mat" | "bak" | "backup")
        ))
}
// A loose game.sii can have a one-file backup only. Its parent is never
// accepted as a game root for arbitrary files from the manifest.
fn loose_game(profile: &Path, rel: &Path, op: &str, count: usize) -> bool {
    profile.as_os_str().is_empty()
        && count == 1
        && matches!(op, "gameText" | "restore")
        && rel.components().count() == 1
        && rel.as_os_str().eq_ignore_ascii_case("game.sii")
}
fn staged(path: &Path, data: &[u8]) -> Result<NamedTempFile> {
    let mut tmp = NamedTempFile::new_in(path.parent().context("parent")?)?;
    tmp.write_all(data)?;
    tmp.as_file().sync_all()?;
    ensure!(read(tmp.path())? == data, "Temporary verification");
    Ok(tmp)
}
impl Store {
    pub fn list_backups(&self) -> Result<(Vec<Backup>, Vec<String>)> {
        let mut list = Vec::new();
        let mut errors = Vec::new();
        if self.base.try_exists()? {
            for item in fs::read_dir(&self.base)? {
                let p = item?.path();
                if p.file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with("tss-"))
                {
                    match self.load(&p) {
                        Ok(m) => {
                            if m.game == self.game && m.root == self.root {
                                list.push(Backup {
                                    dir: p,
                                    manifest: m,
                                })
                            }
                        }
                        Err(e) => errors.push(format!("{} • {e:#}", p.display())),
                    }
                }
            }
        }
        list.sort_by(|a, b| b.manifest.time.cmp(&a.manifest.time));
        Ok((list, errors))
    }
    fn load(&self, p: &Path) -> Result<Manifest> {
        ensure!(
            p.parent() == Some(&self.base)
                && p.file_name()
                    .is_some_and(|v| v.to_string_lossy().starts_with("tss-")),
            "Backup path"
        );
        let file = safe(
            &self.base,
            &p.strip_prefix(&self.base)?.join("manifest.json"),
        )?;
        ensure!(fs::metadata(&file)?.len() < 4 << 20, "Manifest size");
        let m: Manifest = serde_json::from_slice(&read(&file)?)?;
        ensure!(
            !m.files.is_empty() && m.files.len() <= 4096,
            "Manifest count"
        );
        let mut seen = std::collections::HashSet::new();
        let mut total = 0_u64;
        for e in &m.files {
            ensure!(e.size <= LIMIT, "File size");
            total += e.size;
            ensure!(total <= 4_u64 << 30, "Backup size");
            ensure!(
                normal(&e.path)
                    && (allowed(&m.profile, &e.path)
                        || loose_game(&m.profile, &e.path, &m.operation, m.files.len()))
                    && seen.insert(e.path.to_string_lossy().to_lowercase()),
                "Invalid manifest entry"
            );
        }
        Ok(m)
    }
    pub fn create_backup(
        &self,
        profile: &Path,
        slot: Option<String>,
        op: &str,
        paths: &[PathBuf],
        warnings: Vec<String>,
    ) -> Result<Backup> {
        ensure!(!running()?, "Game running");
        ensure!(!paths.is_empty() && paths.len() <= 4096, "Backup count");
        let profile = profile.strip_prefix(&self.root)?.to_path_buf();
        let single = loose_game(
            &profile,
            paths[0].strip_prefix(&self.root)?,
            op,
            paths.len(),
        );
        ensure!(
            single || !self.base.starts_with(&self.root),
            "Backup inside game root"
        );
        fs::create_dir_all(&self.base)?;
        let base = self.base.canonicalize()?;
        let root = self.root.canonicalize()?;
        ensure!(
            if single {
                !root.starts_with(&base)
            } else {
                !base.starts_with(&root)
            },
            "Backup inside game root"
        );
        let mut m = Manifest {
            game: self.game,
            root: self.root.clone(),
            profile,
            slot,
            operation: op.into(),
            time: chrono::Local::now().to_rfc3339(),
            version: env!("CARGO_PKG_VERSION").into(),
            warnings,
            files: Vec::new(),
        };
        let tmp = tempfile::tempdir_in(&self.base)?;
        let mut total = 0;
        for p in paths {
            let rel = p.strip_prefix(&self.root)?;
            ensure!(
                allowed(&m.profile, rel) || single,
                "Unsupported file • {}",
                rel.display()
            );
            let bytes = read(&safe(&self.root, rel)?)?;
            total += bytes.len();
            ensure!(total <= 4usize << 30, "Backup size");
            let dest = tmp.path().join(rel);
            fs::create_dir_all(dest.parent().context("parent")?)?;
            staged(&dest, &bytes)?.persist_noclobber(&dest)?;
            ensure!(read(&dest)? == bytes, "Backup verification");
            m.files.push(Entry {
                path: rel.into(),
                size: bytes.len() as u64,
                hash: digest(&bytes),
            });
        }
        for e in &m.files {
            ensure!(
                digest(&read(&safe(&self.root, &e.path)?)?) == e.hash,
                "Source changed"
            )
        }
        let dest = tmp.path().join("manifest.json");
        staged(&dest, &serde_json::to_vec_pretty(&m)?)?.persist_noclobber(&dest)?;
        let dir = self.base.join(format!("tss-{}", Uuid::new_v4()));
        fs::rename(tmp.path(), &dir)?;
        ensure!(self.load(&dir)? == m, "Backup verification");
        tracing::info!(files = m.files.len(), "backup");
        Ok(Backup { dir, manifest: m })
    }
    pub fn profile_backup(&self, profile: &Path) -> Result<Backup> {
        let mut files = Vec::new();
        for e in walkdir::WalkDir::new(profile).max_depth(8) {
            let e = e?;
            ensure!(e.depth() < 8 && files.len() < 4096, "Profile limit");
            ensure!(!e.path_is_symlink(), "Link in profile");
            if e.file_type().is_file() {
                files.push(e.into_path());
            }
        }
        self.create_backup(profile, None, "profile", &files, vec![])
    }
    fn check(&self, b: &Backup) -> Result<()> {
        ensure!(
            self.load(&b.dir)? == b.manifest
                && b.manifest.game == self.game
                && b.manifest.root == self.root,
            "Backup mismatch"
        );
        Ok(())
    }
    pub fn delete_backup(&self, b: &Backup) -> Result<()> {
        self.check(b)?;
        fs::rename(&b.dir, self.base.join(format!("trash-{}", Uuid::new_v4())))?;
        Ok(())
    }
    pub fn restore_backup(&self, b: &Backup) -> Result<Backup> {
        self.restore_checked(b, None)
    }
    pub fn undo_game_text(&self, b: &Backup, path: &Path, hash: &str) -> Result<Backup> {
        let target = self.for_game_file(path)?;
        ensure!(
            b.manifest.operation == crate::operation::text::OPERATION
                && b.manifest.files.len() == 1
                && target.root.join(&b.manifest.files[0].path) == path,
            "Backup mismatch"
        );
        target.restore_checked(b, Some(hash))
    }
    fn restore_checked(&self, b: &Backup, expected: Option<&str>) -> Result<Backup> {
        self.check(b)?;
        let m = &b.manifest;
        let mut writes = Vec::new();
        for f in &m.files {
            let bytes = read(&safe(&b.dir, &f.path)?)?;
            ensure!(
                bytes.len() as u64 == f.size && digest(&bytes) == f.hash,
                "Damaged backup"
            );
            let dest = safe(&self.root, &f.path)?;
            let old = digest(&read(&dest)?);
            ensure!(expected.is_none_or(|hash| hash == old), "Source changed");
            writes.push((
                dest,
                old,
                staged(&self.root.join(&f.path), &bytes)?,
                f.hash.clone(),
            ));
        }
        self.commit(
            &self.root.join(&m.profile),
            m.slot.clone(),
            "restore",
            writes,
            vec![],
        )
    }
    pub fn replace(
        &self,
        profile: &Path,
        p: &Path,
        op: &str,
        expected: String,
        data: &[u8],
        warnings: Vec<String>,
    ) -> Result<Backup> {
        safe(&self.root, p.strip_prefix(&self.root)?)?;
        let slot = p
            .parent()
            .filter(|d| d.parent() == Some(&profile.join("save")))
            .map(crate::detector::leaf);
        self.commit(
            profile,
            slot,
            op,
            vec![(p.into(), expected, staged(p, data)?, digest(data))],
            warnings,
        )
    }
    fn commit(
        &self,
        profile: &Path,
        slot: Option<String>,
        op: &str,
        writes: Vec<(PathBuf, String, NamedTempFile, String)>,
        warnings: Vec<String>,
    ) -> Result<Backup> {
        let mut locks = Vec::new();
        for (p, h, _, _) in &writes {
            locks.push(fs::OpenOptions::new().read(true).share_mode(1).open(p)?);
            ensure!(digest(&read(p)?) == *h, "Stale plan");
        }
        let backup = self.create_backup(
            profile,
            slot,
            op,
            &writes.iter().map(|w| w.0.clone()).collect::<Vec<_>>(),
            warnings,
        )?;
        ensure!(!running()?, "Game running");
        for (entry, (p, old, _, _)) in backup.manifest.files.iter().zip(&writes) {
            ensure!(
                entry.hash == *old
                    && entry.path == p.strip_prefix(&self.root)?
                    && digest(&read(&safe(&backup.dir, &entry.path)?)?) == *old,
                "Backup verification"
            );
        }
        let mut done = Vec::new();
        let apply = (|| -> Result<()> {
            for ((p, h, tmp, new), lock) in writes.into_iter().zip(locks) {
                ensure!(
                    digest(&read(&p)?) == h && digest(&read(tmp.path())?) == new,
                    "Stale plan"
                );
                drop(lock);
                tmp.persist(&p)?;
                done.push((p.clone(), h, new.clone()));
                ensure!(digest(&read(&p)?) == new, "Verification failed");
            }
            Ok(())
        })();
        if let Err(err) = apply {
            let mut errors = Vec::new();
            for (p, h, new) in done.into_iter().rev() {
                let rollback = (|| -> Result<()> {
                    let original = read(&safe(&backup.dir, p.strip_prefix(&self.root)?)?)?;
                    ensure!(
                        digest(&original) == h && digest(&read(&p)?) == new,
                        "External change"
                    );
                    staged(&p, &original)?.persist(&p)?;
                    ensure!(digest(&read(&p)?) == h, "Rollback failed");
                    Ok(())
                })();
                if let Err(e) = rollback {
                    errors.push(e.to_string())
                }
            }
            bail!(
                "{err:#} • {} • rollback errors {errors:?}",
                backup.dir.display()
            )
        }
        tracing::info!("verified");
        Ok(backup)
    }
}
