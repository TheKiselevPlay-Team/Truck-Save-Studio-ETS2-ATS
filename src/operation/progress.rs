use super::*;
use std::collections::BTreeSet;

pub const SKILLS: [&str; 5] = ["long_dist", "heavy", "fragile", "urgent", "mechanical"];
pub const ADR: [&str; 6] = ["adr1", "adr2", "adr3", "adr4", "adr6", "adr8"];

// economy.data.xp_levels in the two installed base games. Mods can override it.
fn steps(game: Game) -> &'static [u32; 30] {
    match game {
        Game::Ets2 => &[
            200, 500, 700, 900, 1000, 1100, 1300, 1600, 1700, 2100, 2300, 2600, 2700, 2900, 3000,
            3100, 3400, 3700, 4000, 4300, 4600, 4700, 4900, 5200, 5700, 5900, 6000, 6200, 6600,
            6800,
        ],
        Game::Ats => &[
            200, 500, 700, 900, 1100, 1300, 1500, 1700, 1900, 2100, 2300, 2500, 2700, 2900, 3100,
            3300, 3500, 3700, 4000, 4300, 4600, 4900, 5200, 5500, 5800, 6100, 6400, 6700, 7000,
            7300,
        ],
    }
}
pub fn level_xp(game: Game, level: u32) -> u32 {
    let a = steps(game);
    a.iter()
        .take(level as usize)
        .sum::<u32>()
        .saturating_add(level.saturating_sub(30).saturating_mul(a[29]))
}
pub fn level_for(game: Game, mut xp: u32) -> u32 {
    let a = steps(game);
    for (i, step) in a.iter().enumerate() {
        if xp < *step {
            return i as u32;
        }
        xp -= step;
    }
    30 + xp / a[29]
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Progress {
    pub money: Option<i64>,
    pub xp: Option<u32>,
    pub skills: [Option<u32>; 5],
    pub adr: Option<u32>,
}
impl Progress {
    pub fn read(s: &Save) -> Self {
        let d = &s.file.doc;
        let stat = |key: &str| {
            d.one("economy")
                .and_then(|e| d.find_field(e, key))?
                .parse::<u32>()
                .ok()
        };
        Self {
            money: d
                .one("bank")
                .and_then(|u| d.find_field(u, "money_account"))
                .and_then(|n| n.parse().ok()),
            xp: stat("experience_points"),
            skills: SKILLS.map(|k| stat(k).filter(|n| *n <= 6)),
            adr: stat("adr").map(|n| n & 63),
        }
    }
    pub fn max_skills(&mut self) {
        for n in self.skills.iter_mut().flatten() {
            *n = 6;
        }
        if self.adr.is_some() {
            self.adr = Some(63);
        }
    }
    pub fn boost(&mut self, game: Game) {
        self.money = self.money.map(|m| m.max(70_000_000));
        self.xp = self.xp.map(|x| x.max(level_xp(game, 100)));
        self.max_skills();
    }
}
fn identifier(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
}
fn companies(s: &Save) -> Result<BTreeSet<&str>> {
    let d = &s.file.doc;
    let mut result = BTreeSet::new();
    for id in d.array(d.one("economy").context("schema")?, "companies")? {
        let (base, city) = id
            .strip_prefix("company.volatile.")
            .and_then(|i| i.split_once('.'))
            .context("schema")?;
        ensure!(
            identifier(base)
                && identifier(city)
                && d.find_unit(id).is_some_and(|u| u.kind == "company")
                && result.insert(id),
            "schema"
        );
    }
    ensure!(!result.is_empty(), "schema");
    Ok(result)
}
fn missing_cities(s: &Save) -> Result<Vec<&str>> {
    let d = &s.file.doc;
    let e = d.one("economy").context("schema")?;
    let visited = d.array(e, "visited_cities")?;
    let counts = d.array(e, "visited_cities_count")?;
    ensure!(
        visited.len() == counts.len() && counts.iter().all(|n| n.parse::<u32>().is_ok()),
        "schema"
    );
    let mut known = HashSet::new();
    ensure!(
        visited.iter().all(|c| identifier(c) && known.insert(*c)),
        "schema"
    );
    Ok(companies(s)?
        .into_iter()
        .filter_map(|id| id.rsplit_once('.').map(|(_, city)| city))
        .filter(|city| known.insert(*city))
        .collect())
}
fn map(s: &Save) -> Result<&str> {
    let d = &s.user.as_ref().context("mapMismatch")?.doc;
    let p = d.one("user_profile").context("mapMismatch")?;
    d.array(p, "active_mods").context("mapMismatch")?;
    d.find_field(p, "map_path")
        .filter(|v| plain(v).ends_with(".mbd"))
        .context("mapMismatch")
}
fn compatible(a: &Save, b: &Save) -> Result<()> {
    ensure!(
        a.game == b.game
            && b.supported()
            && a.version == b.version
            && a.file.path != b.file.path
            && a.dependencies == b.dependencies
            && a.active_mods == b.active_mods
            && map(a)? == map(b)?
            && companies(a)? == companies(b)?,
        "mapMismatch"
    );
    Ok(())
}
fn discovery_id(v: &str) -> Result<u64> {
    let n = v.parse::<u64>().context("schema")?;
    ensure!(n != 0 && v.bytes().all(|c| c.is_ascii_digit()), "schema");
    Ok(n)
}
fn new_ids<'a>(a: &'a Save, b: &'a Save, k: &str) -> Result<Vec<&'a str>> {
    let mut known = HashSet::new();
    let mut extra = vec![];
    for (s, donor) in [(a, false), (b, true)] {
        let d = &s.file.doc;
        for v in d.array(d.one("economy").context("schema")?, k)? {
            let n = discovery_id(v)?;
            if known.insert(n) && donor {
                extra.push(v)
            }
        }
    }
    Ok(extra)
}

enum Roads<'a> {
    Keep,
    Transfer(&'a Save),
    Installed(&'a Path),
}
impl Save {
    pub fn cities_to_open(&self) -> Result<usize> {
        Ok(missing_cities(self)?.len())
    }
    pub fn profile_plan(&self, edit: &Progress) -> Result<ChangePlan> {
        self.progress_plan(edit, "profileEdit")
    }
    pub(super) fn progress_plan(&self, edit: &Progress, name: &str) -> Result<ChangePlan> {
        let mut plan = self.begin(name)?;
        let d = &self.file.doc;
        let e = d.one("economy").context("schema")?;
        let old = Progress::read(self);
        if let Some(m) = edit.money
            && old.money != Some(m)
        {
            ensure!((0..=999_999_999_999).contains(&m), "money");
            let b = d.one("bank").context("schema")?;
            old.money.context("schema")?;
            plan.change(
                b,
                "money_account",
                d.find_field(b, "money_account").context("schema")?,
                &m.to_string(),
            );
        }
        if let Some(x) = edit.xp
            && old.xp != Some(x)
        {
            ensure!(x <= 100_000_000, "xp");
            old.xp.context("schema")?;
            plan.change(
                e,
                "experience_points",
                d.find_field(e, "experience_points").context("schema")?,
                &x.to_string(),
            );
        }
        for (i, k) in SKILLS.iter().enumerate() {
            if let Some(n) = edit.skills[i]
                && old.skills[i] != Some(n)
            {
                ensure!(n <= 6 && old.skills[i].is_some(), "skill range");
                plan.change(e, k, d.find_field(e, k).context("skills")?, &n.to_string());
            }
        }
        if let Some(mask) = edit.adr
            && old.adr != Some(mask)
        {
            ensure!(mask <= 63, "skill range");
            let raw = d.find_field(e, "adr").context("skills")?;
            plan.change(
                e,
                "adr",
                raw,
                &((raw.parse::<u32>()? & !63) | mask).to_string(),
            );
        }
        self.finish(plan, &[])
    }
    pub fn map_plan(&self, open_cities: bool, roads: Option<&Save>) -> Result<ChangePlan> {
        self.map_changes(open_cities, roads)?.context("No changes")
    }
    /// None means the request is valid but there is nothing to write.
    pub fn map_changes(
        &self,
        open_cities: bool,
        roads: Option<&Save>,
    ) -> Result<Option<ChangePlan>> {
        self.build_map(open_cities, roads.map_or(Roads::Keep, Roads::Transfer))
    }
    pub fn uses_standard_map(&self) -> bool {
        map(self).is_ok_and(|raw| {
            plain(raw).trim_start_matches('/')
                == format!("map/{}.mbd", crate::roads::map_name(self.game))
        })
    }
    pub fn installed_map_changes(
        &self,
        open_cities: bool,
        install: &Path,
    ) -> Result<Option<ChangePlan>> {
        self.build_map(open_cities, Roads::Installed(install))
    }
    fn build_map(&self, open_cities: bool, roads: Roads<'_>) -> Result<Option<ChangePlan>> {
        let mut plan = self.begin("mapEdit")?;
        let d = &self.file.doc;
        let e = d.one("economy").context("schema")?;
        let mut arrays = Vec::new();
        if open_cities {
            let cities = missing_cities(self)?;
            if !cities.is_empty() {
                plan.added_cities = cities.iter().map(|id| (*id).to_owned()).collect();
                arrays.push((e, "visited_cities_count", vec!["1"; cities.len()]));
                arrays.push((e, "visited_cities", cities));
            }
        }
        let additions: Vec<String>;
        if let Roads::Installed(install) = roads {
            ensure!(self.uses_standard_map(), "roadMap");
            // The modern games put both road segments and junctions in
            // discovered_items. Never mirror them into the legacy road list.
            let existing = d
                .array(e, "discovered_items")?
                .into_iter()
                .map(discovery_id)
                .collect::<Result<HashSet<_>>>()?;
            let catalog = crate::roads::Catalog::read(self.game, install, &self.dependencies)?;
            additions = catalog
                .ids
                .into_iter()
                .filter(|id| !existing.contains(id))
                .map(|id| id.to_string())
                .collect();
            if additions.is_empty() {
                plan.skipped.push("installedUnchanged".into());
            } else {
                arrays.push((
                    e,
                    "discovered_items",
                    additions.iter().map(String::as_str).collect(),
                ));
                plan.road_archives = catalog.sources;
                plan.warnings.push("installedRoadHint".into());
                if !self.active_mods.is_empty()
                    || self
                        .dependencies
                        .iter()
                        .any(|v| plain(v).starts_with("mod|"))
                {
                    plan.warnings.push("modRoadHint".into());
                }
            }
        } else if let Roads::Transfer(source) = roads {
            compatible(self, source)?;
            let before_roads = arrays.len();
            for k in ["discovered_roads", "discovered_items"] {
                let ids = new_ids(self, source, k)?;
                if !ids.is_empty() {
                    arrays.push((e, k, ids));
                }
            }
            if arrays.len() == before_roads {
                plan.skipped.push("roadsUnchanged".into());
            } else {
                plan.map_source = Some(source.file.path.clone());
                plan.metadata.extend(
                    std::iter::once(&source.file)
                        .chain(source.user.iter())
                        .chain(source.info.iter())
                        .map(|f| (f.path.clone(), f.hash.clone())),
                );
                plan.warnings.push("roadHint".into());
            }
        }
        if arrays.is_empty() {
            return Ok(None);
        }
        for (_, key, values) in &arrays {
            let raw = d.find_field(e, key).context("schema")?;
            plan.change(
                e,
                key,
                raw,
                &(raw.parse::<usize>()? + values.len()).to_string(),
            );
        }
        self.finish(plan, &arrays).map(Some)
    }
}
