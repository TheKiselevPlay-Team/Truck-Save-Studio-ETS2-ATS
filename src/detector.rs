use crate::config::{Config, Game};
use anyhow::{Result, ensure};
use chrono::{DateTime, Local};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    time::SystemTime,
};
use sysinfo::{ProcessesToUpdate, System};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Text,
    ScsC,
    Bsii,
    ThreeNk,
    Unknown,
}
impl Format {
    pub fn detect(b: &[u8]) -> Self {
        let s = b
            .strip_prefix(&[239, 187, 191])
            .unwrap_or(b)
            .trim_ascii_start();
        if s.starts_with(b"SiiNunit") {
            Self::Text
        } else if b.starts_with(b"ScsC") {
            Self::ScsC
        } else if b.starts_with(b"BSII") {
            Self::Bsii
        } else if b.starts_with(b"3nK\x01") {
            Self::ThreeNk
        } else {
            Self::Unknown
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Text => "SiiNunit",
            Self::ScsC => "ScsC",
            Self::Bsii => "BSII",
            Self::ThreeNk => "3nK",
            Self::Unknown => "?",
        }
    }
}
pub fn detect_format(p: &Path) -> Result<Format> {
    let mut b = [0; 128];
    let n = fs::File::open(p)?.read(&mut b)?;
    Ok(Format::detect(&b[..n]))
}
#[derive(Clone)]
pub struct Slot {
    pub path: PathBuf,
    pub date: String,
    pub format: Format,
    pub files: Vec<String>,
}
pub struct Profile {
    pub name: String,
    pub path: PathBuf,
    pub date: String,
    pub cloud: bool,
    pub slots: Vec<Slot>,
    pub has_profile: bool,
}
#[derive(Default)]
pub struct Scan {
    pub places: Box<crate::places::Places>,
    pub profiles: Vec<Profile>,
    pub errors: Vec<String>,
    pub install: Option<PathBuf>,
    pub version: String,
    pub dlc: Vec<String>,
    pub running: bool,
    pub log_mods: Vec<String>,
}
pub fn running() -> Result<bool> {
    let mut s = System::new();
    ensure!(
        s.refresh_processes(ProcessesToUpdate::All, true) > 0,
        "Process list unavailable"
    );
    Ok(s.processes().values().any(|p| {
        ["eurotrucks2.exe", "amtrucks.exe"]
            .iter()
            .any(|exe| p.name().eq_ignore_ascii_case(exe))
    }))
}
pub fn leaf(p: &Path) -> String {
    p.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
fn display(p: &Path) -> String {
    let n = leaf(p);
    if n.is_ascii() && n.len().is_multiple_of(2) {
        let bytes = (0..n.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&n[i..i + 2], 16))
            .collect::<Result<Vec<_>, _>>();
        if let Ok(b) = bytes
            && let Ok(s) = String::from_utf8(b)
            && !s.chars().any(char::is_control)
        {
            return s;
        }
    }
    n
}
fn date(p: &Path) -> String {
    fs::metadata(p)
        .and_then(|m| m.modified())
        .map(|t| {
            DateTime::<Local>::from(t)
                .format("%Y-%m-%d %H:%M")
                .to_string()
        })
        .unwrap_or_else(|_| "—".into())
}
pub fn group(name: &str) -> bool {
    ["profiles", "steam_profiles"].iter().any(|s| {
        name == *s
            || (name.starts_with(&format!("{s}("))
                && name.strip_suffix(".bak").unwrap_or(name).ends_with(')'))
    })
}
fn dirs(p: &Path, errors: &mut Vec<String>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    match fs::read_dir(p) {
        Ok(entries) => {
            for e in entries {
                match e.and_then(|e| Ok((e.file_type()?, e.path()))) {
                    Ok((t, p)) => {
                        if t.is_dir() {
                            out.push(p)
                        }
                    }
                    Err(e) => errors.push(e.to_string()),
                }
            }
        }
        Err(e) => errors.push(format!("{} • {e}", p.display())),
    }
    out.sort_by_cached_key(|p| {
        std::cmp::Reverse(
            fs::metadata(p)
                .and_then(|m| m.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH),
        )
    });
    out
}
fn install(g: Game) -> Option<PathBuf> {
    let steam = PathBuf::from(r"C:\Program Files (x86)\Steam");
    let mut roots = vec![steam.clone()];
    if let Ok(s) = fs::read_to_string(steam.join("steamapps/libraryfolders.vdf")) {
        for l in s.lines() {
            let mut bits = l.split('"');
            if bits.nth(1) == Some("path")
                && let Some(v) = bits.nth(1)
            {
                roots.push(PathBuf::from(v.replace("\\\\", "\\")))
            }
        }
    }
    roots
        .into_iter()
        .map(|p| p.join("steamapps/common").join(g.name()))
        .find(|p| p.join("base.scs").is_file())
}
pub fn scan(c: &Config) -> Scan {
    let root = c.root();
    let g = c.last_game;
    let mut s = Scan {
        install: c.installs.get(&g).cloned().or_else(|| install(g)),
        ..Default::default()
    };
    s.running = running().unwrap_or_else(|e| {
        s.errors.push(e.to_string());
        true
    });
    if let Some(i) = &s.install
        && let Ok(entries) = fs::read_dir(i)
    {
        s.places = Box::new(crate::places::Places::installed(g, i));
        for entry in entries {
            match entry {
                Ok(e) => {
                    let n = leaf(&e.path());
                    if n.starts_with("dlc_") && n.ends_with(".scs") {
                        s.dlc.push(n)
                    }
                }
                Err(e) => s.errors.push(e.to_string()),
            }
        }
    }
    if let Ok(log) = fs::File::open(root.join("game.log.txt")) {
        let mut b = Vec::new();
        if let Err(e) = log.take(8 << 20).read_to_end(&mut b) {
            s.errors.push(e.to_string())
        }
        for l in String::from_utf8_lossy(&b).lines() {
            if let Some((_, v)) = l.split_once(" init ver.") {
                s.version = v.split_whitespace().next().unwrap_or_default().to_owned()
            }
            if l.contains("[mods] Active") || l.contains("[mod_package_manager] Mod ") {
                s.log_mods.push(l.to_owned())
            }
        }
    }
    for folder in dirs(&root, &mut s.errors)
        .into_iter()
        .filter(|p| group(&leaf(p)))
    {
        for path in dirs(&folder, &mut s.errors) {
            let mut slots = Vec::new();
            let save = path.join("save");
            if save.exists() {
                for p in dirs(&save, &mut s.errors) {
                    let file = p.join("game.sii");
                    let format = detect_format(&file).unwrap_or_else(|e| {
                        s.errors.push(format!("{} • {e}", file.display()));
                        Format::Unknown
                    });
                    let mut files = Vec::new();
                    match fs::read_dir(&p) {
                        Ok(entries) => {
                            for x in entries {
                                match x {
                                    Ok(f) => {
                                        let n = leaf(&f.path());
                                        if n.ends_with(".sii") {
                                            files.push(n)
                                        }
                                    }
                                    Err(e) => s.errors.push(e.to_string()),
                                }
                            }
                        }
                        Err(e) => s.errors.push(e.to_string()),
                    }
                    slots.push(Slot {
                        date: date(&file),
                        path: p,
                        format,
                        files,
                    });
                }
            }
            s.profiles.push(Profile {
                name: display(&path),
                date: date(&path),
                has_profile: path.join("profile.sii").is_file(),
                cloud: leaf(&folder).starts_with("steam_"),
                path,
                slots,
            });
        }
    }
    tracing::info!(game = g.short(), profiles = s.profiles.len(), "scan");
    s
}
