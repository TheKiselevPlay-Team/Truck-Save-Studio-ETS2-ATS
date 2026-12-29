use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
};
#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Game {
    #[default]
    Ets2,
    Ats,
}
impl Game {
    pub fn name(self) -> &'static str {
        match self {
            Self::Ets2 => "Euro Truck Simulator 2",
            Self::Ats => "American Truck Simulator",
        }
    }
    pub fn short(self) -> &'static str {
        if self == Self::Ats { "ATS" } else { "ETS2" }
    }
}
#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    pub theme: String,
    pub color_theme: String,
    pub language: String,
    pub last_game: Game,
    pub documents_paths: BTreeMap<Game, PathBuf>,
    pub installs: BTreeMap<Game, PathBuf>,
    pub decoder_hash: Option<String>,
    pub decoder_path: Option<PathBuf>,
    pub backup_root: Option<PathBuf>,
    pub sidebar_collapsed: bool,
    pub check_updates_on_start: bool,
    pub density: String,
    pub window_size: [f32; 2],
    pub translations: BTreeMap<String, String>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            color_theme: "slate_blue".into(),
            language: "ru".into(),
            last_game: Game::Ets2,
            documents_paths: Default::default(),
            installs: Default::default(),
            decoder_path: None,
            decoder_hash: None,
            backup_root: None,
            sidebar_collapsed: false,
            check_updates_on_start: true,
            density: "comfortable".into(),
            window_size: [1220., 660.],
            translations: Default::default(),
        }
    }
}
impl Config {
    pub fn root(&self) -> PathBuf {
        self.documents_paths
            .get(&self.last_game)
            .cloned()
            .unwrap_or_else(|| {
                directories::UserDirs::new()
                    .and_then(|d| d.document_dir().map(|p| p.join(self.last_game.name())))
                    .unwrap_or_default()
            })
    }
    pub fn load(file: &Path) -> Result<Self> {
        if file.try_exists()? {
            Ok(serde_json::from_slice(&fs::read(file)?)?)
        } else {
            Ok(Self::default())
        }
    }
    pub fn save(&self, file: &Path) -> Result<()> {
        let dir = file.parent().context("settings path")?;
        fs::create_dir_all(dir)?;
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        tmp.write_all(&serde_json::to_vec_pretty(self)?)?;
        tmp.as_file().sync_all()?;
        tmp.persist(file)?;
        Ok(())
    }
}
