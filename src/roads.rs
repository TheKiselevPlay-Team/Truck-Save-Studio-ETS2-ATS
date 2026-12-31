//! Discovery IDs from the user's installed, unmodified game sectors.
//! The archive index is used only for lookups. No game content is extracted to disk.
pub(crate) mod archive;
mod sector;

use crate::config::Game;
use anyhow::{Context, Result, ensure};
use archive::Archive;
use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

// (single-region guard, save dependency ID, archive suffix). Save IDs and
// filenames often differ. Do not turn a dependency string into a filesystem path.
type Region = (u8, &'static str, &'static str);
const EUROPE: &[Region] = &[
    (1, "eut2_east", "east"),
    (2, "eut2_north", "north"),
    (3, "eut2_fr", "fr"),
    (4, "eut2_it", "it"),
    (6, "eut2_balt", "balt"),
    (9, "eut2_balkane", "balkan_e"),
    (11, "eut2_iberia", "iberia"),
    (16, "eut2_balkanw", "balkan_w"),
    (20, "eut2_greece", "greece"),
    (23, "eut2_nordic", "polar"),
    (26, "eut2_iceland", "iceland"),
];
const USA: &[Region] = &[
    (1, "ats_nevada", "nevada"),
    (2, "ats_arizona", "arizona"),
    (3, "ats_nwmexico", "nm"),
    (4, "ats_oregon", "or"),
    (5, "ats_wa", "wa"),
    (7, "ats_utah", "ut"),
    (9, "ats_idaho", "id"),
    (13, "ats_colorado", "co"),
    (16, "ats_wyoming", "wy"),
    (20, "ats_texas", "tx"),
    (22, "ats_montana", "mt"),
    (25, "ats_oklahoma", "ok"),
    (29, "ats_kansas", "ks"),
    (32, "ats_nebraska", "ne"),
    (36, "ats_arkansas", "ar"),
    (39, "ats_missouri", "mo"),
    (44, "ats_iowa", "ia"),
    (47, "ats_louisian", "la"),
    (50, "ats_illinois", "il"),
    (53, "ats_southdak", "sd"),
];

pub(crate) fn map_archives(game: Game) -> impl Iterator<Item = String> {
    let regions = match game {
        Game::Ets2 => EUROPE,
        Game::Ats => USA,
    };
    regions
        .iter()
        .map(|(_, _, suffix)| format!("dlc_{suffix}.scs"))
}

// Border sectors can require two DLCs, even when stored in base_map.scs.
// Unknown guards stay disabled.
type Border = (usize, usize, usize);
const EU_BORDERS: &[Border] = &[
    (5, 4, 3),
    (7, 6, 1),
    (8, 6, 2),
    (10, 9, 1),
    (12, 11, 3),
    (17, 16, 1),
    (18, 16, 6),
    (21, 20, 1),
    (22, 20, 16),
    (24, 23, 6),
    (25, 23, 2),
    (27, 26, 23),
];
const US_BORDERS: &[Border] = &[
    (6, 5, 4),
    (8, 7, 3),
    (10, 9, 4),
    (11, 9, 7),
    (12, 9, 5),
    (14, 13, 3),
    (15, 13, 7),
    (17, 16, 13),
    (18, 16, 9),
    (19, 16, 7),
    (21, 20, 3),
    (23, 22, 9),
    (24, 22, 16),
    (26, 25, 13),
    (27, 25, 3),
    (28, 25, 20),
    (30, 29, 13),
    (31, 29, 25),
    (33, 32, 13),
    (34, 32, 29),
    (35, 32, 16),
    (37, 36, 25),
    (38, 36, 20),
    (40, 39, 36),
    (41, 39, 29),
    (42, 39, 32),
    (43, 39, 25),
    (45, 44, 39),
    (46, 44, 32),
    (48, 47, 36),
    (49, 47, 20),
    (51, 50, 44),
    (52, 50, 39),
    (54, 53, 44),
    (55, 53, 22),
    (56, 53, 32),
    (57, 53, 16),
];

#[derive(Clone, PartialEq)]
pub(crate) struct Stamp {
    path: PathBuf,
    size: u64,
    modified: SystemTime,
}
impl Stamp {
    fn read(path: &Path) -> Result<Self> {
        let meta = fs::metadata(path)?;
        ensure!(meta.is_file(), "roadInstall");
        Ok(Self {
            path: path.to_owned(),
            size: meta.len(),
            modified: meta.modified()?,
        })
    }
    pub(crate) fn check(&self) -> Result<()> {
        ensure!(
            Self::read(&self.path).is_ok_and(|current| current == *self),
            "Stale metadata"
        );
        Ok(())
    }
}
pub(crate) struct Catalog {
    pub ids: Vec<u64>,
    pub sources: Vec<Stamp>,
}

pub(crate) fn map_name(game: Game) -> &'static str {
    match game {
        Game::Ets2 => "europe",
        Game::Ats => "usa",
    }
}

fn sector_name(name: &str) -> bool {
    let Some(coords) = name
        .strip_prefix("sec")
        .and_then(|s| s.strip_suffix(".base"))
    else {
        return false;
    };
    coords.len() == 10
        && coords
            .as_bytes()
            .as_chunks::<5>()
            .0
            .iter()
            .all(|v| matches!(v[0], b'+' | b'-') && v[1..].iter().all(u8::is_ascii_digit))
}

impl Catalog {
    pub(crate) fn read(game: Game, install: &Path, dependencies: &[String]) -> Result<Self> {
        let (regions, borders) = match game {
            Game::Ets2 => (EUROPE, EU_BORDERS),
            Game::Ats => (USA, US_BORDERS),
        };
        let has = |id: &str| {
            dependencies.iter().any(|d| {
                let mut parts = d.trim_matches('"').split('|');
                matches!(parts.next(), Some("dlc" | "rdlc")) && parts.next() == Some(id)
            })
        };
        let mut enabled = [false; 256];
        enabled[0] = true;
        let mut paths = vec![install.join("base_map.scs")];
        for &(guard, id, suffix) in regions {
            if has(id) {
                enabled[guard as usize] = true;
                paths.push(install.join(format!("dlc_{suffix}.scs")));
            }
        }
        if game == Game::Ets2 {
            enabled[15] = has("eut2_krone") && install.join("dlc_krone.scs").is_file();
            enabled[19] = has("eut2_ffb") && install.join("dlc_feldbinder.scs").is_file();
        }
        for &(guard, a, b) in borders {
            enabled[guard] = enabled[a] && enabled[b];
        }
        let folder = format!("map/{}", map_name(game));
        let mut result = Self {
            ids: Vec::new(),
            sources: Vec::new(),
        };
        for path in paths {
            let stamp = Stamp::read(&path).context("roadInstall")?;
            result
                .add_archive(&path, &folder, &enabled)
                .context("roadFormat")?;
            stamp.check()?;
            result.sources.push(stamp);
        }
        ensure!(!result.ids.is_empty(), "roadFormat");
        result.ids.sort_unstable();
        result.ids.dedup();
        Ok(result)
    }

    fn add_archive(&mut self, path: &Path, folder: &str, enabled: &[bool; 256]) -> Result<()> {
        let mut archive = Archive::open(path)?;
        let mut sectors = 0;
        for name in archive.list(folder)? {
            if !name.ends_with(".base") {
                continue;
            }
            ensure!(sector_name(&name) && sectors < 10_000, "roadFormat");
            let data = archive
                .get(&format!("{folder}/{name}"), false)?
                .context("roadFormat")?;
            for r in sector::parse(&data)? {
                if !r.hidden && enabled[r.guard as usize] {
                    ensure!(self.ids.len() < 3_000_000, "roadFormat");
                    self.ids.push(r.id);
                }
            }
            sectors += 1;
        }
        ensure!(sectors > 0, "roadFormat");
        Ok(())
    }
}
