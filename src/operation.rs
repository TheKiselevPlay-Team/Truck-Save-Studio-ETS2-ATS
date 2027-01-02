use crate::{
    backup::{Backup, Store, digest, read},
    config::Game,
    detector::{Format, leaf},
    sii::*,
};
use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;
use std::sync::Arc;
use std::{
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
};
#[derive(Clone, Serialize, Debug)]
pub struct ChangeItem {
    pub object_id: String,
    pub field: String,
    pub old_value: String,
    pub new_value: String,
    pub reason: String,
}
#[derive(Clone, Serialize)]
pub struct ChangePlan {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub added_cities: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map_source: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tuning_source: Option<(PathBuf, String)>,
    pub operation_name: String,
    pub changes: Vec<ChangeItem>,
    pub skipped: Vec<String>,
    pub warnings: Vec<String>,
    pub game: Game,
    pub path: PathBuf,
    pub profile: PathBuf,
    hash: String,
    metadata: Vec<(PathBuf, String)>,
    #[serde(skip)]
    road_archives: Vec<crate::roads::Stamp>,
    #[serde(skip)]
    bytes: Arc<Vec<u8>>,
}
impl ChangePlan {
    pub fn apply(&self, store: &Store) -> Result<Backup> {
        let scope;
        let store = if self.operation_name == text::OPERATION {
            scope = store.for_game_file(&self.path)?;
            &scope
        } else {
            store
        };
        ensure!(
            self.game == store.game && self.path.starts_with(&store.root),
            "Game mismatch"
        );
        for (p, h) in &self.metadata {
            ensure!(digest(&read(p)?) == *h, "Stale metadata")
        }
        for archive in &self.road_archives {
            archive.check()?;
        }
        ensure!(!self.changes.is_empty(), "No changes");
        let b = store.replace(
            &self.profile,
            &self.path,
            &self.operation_name,
            self.hash.clone(),
            &self.bytes,
            self.warnings.clone(),
        )?;
        for item in &self.changes {
            tracing::info!(field = item.field, "edit")
        }
        Ok(b)
    }
    pub fn preview(&self) -> &[u8] {
        &self.bytes
    }
    fn change(&mut self, u: &Unit, field: &str, old: &str, new: &str) {
        if old != new {
            self.changes.push(ChangeItem {
                object_id: u.id.clone(),
                field: field.into(),
                old_value: old.into(),
                new_value: new.into(),
                reason: self.operation_name.clone(),
            })
        }
    }
}
pub struct Save {
    pub game: Game,
    pub profile: PathBuf,
    pub file: Decoded,
    pub info: Option<Decoded>,
    pub user: Option<Decoded>,
    pub errors: Vec<String>,
    pub files: Vec<String>,
    pub vehicles: Vec<Vehicle>,
    pub version: String,
    pub active_mods: Vec<String>,
    pub dependencies: Vec<String>,
}
#[derive(Clone, Default, Debug)]
pub struct Vehicle {
    pub id: String,
    pub trailer: bool,
    pub owned: bool,
    pub current: bool,
    pub garage: String,
    pub model: String,
    pub parts: BTreeMap<String, (String, String)>,
    pub plate: String,
}
#[derive(Clone, Debug)]
pub enum Request {
    Money(i64),
    Experience(u32),
    Skills,
    Repair,
    RestoreWear,
    Fuel(u8),
    Mileage(u32),
    TrailerStats(TrailerStats),
    OdometerOnly(u32),
    Plate(String, String),
    Registration(plates::Plate),
    Transfer(Vehicle, String),
}
pub fn number(v: &str) -> Result<f32> {
    let f = if let Some(s) = v.strip_prefix('&') {
        ensure!(s.len() == 8, "float");
        f32::from_bits(u32::from_str_radix(s, 16)?)
    } else {
        v.parse()?
    };
    ensure!(f.is_finite(), "float");
    Ok(f)
}
fn relative(s: &str) -> Result<f32> {
    let f = number(s)?;
    ensure!((0.0..=1.0).contains(&f), "range");
    Ok(f)
}
fn plain(s: &str) -> &str {
    s.trim_matches('"')
}
fn fleet(d: &Document) -> Vec<Vehicle> {
    let mut result = Vec::new();
    let mut garages = BTreeMap::new();
    for u in d.typed("garage") {
        for (k, v) in d.values(u) {
            if k.starts_with("vehicles[") || k.starts_with("trailers[") {
                garages.insert(v, u.id.clone());
            }
        }
    }
    let Some(p) = d.one("player") else {
        return result;
    };
    for (kind, list, assigned) in [
        ("vehicle", "trucks", "assigned_truck"),
        ("trailer", "trailers", "assigned_trailer"),
    ] {
        let owned = d
            .array(p, list)
            .unwrap_or_default()
            .into_iter()
            .collect::<HashSet<_>>();
        let current = d
            .find_field(p, assigned)
            .filter(|id| *id != "null")
            .or_else(|| {
                d.find_field(p, "assigned_vehicles")
                    .and_then(|id| d.find_unit(id))
                    .filter(|a| a.kind == "player_vehicles")
                    .and_then(|a| d.find_field(a, kind))
            });
        for u in d.typed(kind) {
            let mut v = Vehicle {
                id: u.id.clone(),
                trailer: kind == "trailer",
                owned: owned.contains(u.id.as_str()),
                current: current == Some(u.id.as_str()),
                garage: garages.get(u.id.as_str()).cloned().unwrap_or_default(),
                plate: plain(d.find_field(u, "license_plate").unwrap_or_default()).into(),
                ..Default::default()
            };
            if let Ok(ids) = d.array(u, "accessories") {
                for id in ids {
                    if let Some(a) = d.find_unit(id)
                        && let Some(path) = d.find_field(a, "data_path")
                    {
                        let bits = plain(path).split('/').collect::<Vec<_>>();
                        if bits.len() >= 6 && bits[1] == "def" && bits[2] == "vehicle" {
                            if v.model.is_empty()
                                && matches!(bits[3], "truck" | "trailer_owned" | "trailer")
                            {
                                v.model = bits[4].into()
                            }
                            if bits.len() >= 7
                                && a.kind == "vehicle_accessory"
                                && matches!(bits[5], "engine" | "transmission")
                            {
                                v.parts.insert(bits[5].into(), (id.into(), path.into()));
                            }
                        }
                    }
                }
            }
            result.push(v)
        }
    }
    result.sort_by_key(|v| (!v.current, !v.owned));
    result
}
impl Save {
    pub fn load(game: Game, profile: &Path, slot: &Path) -> Result<Self> {
        ensure!(
            slot.parent() == Some(&profile.join("save")),
            "Slot mismatch"
        );
        let file = decrypt_file(&slot.join("game.sii"))?;
        let mut errors = Vec::new();
        let mut optional = |path: PathBuf| match decrypt_file(&path) {
            Ok(v) => Some(v),
            Err(e) => {
                errors.push(format!("{} • {e:#}", leaf(&path)));
                None
            }
        };
        let info = optional(slot.join("info.sii"));
        let user = optional(profile.join("profile.sii"));
        let mut version = String::new();
        let mut dependencies = Vec::new();
        if let Some(d) = info.as_ref().map(|i| &i.doc)
            && let Some(u) = d.one("save_container")
            && d.find_field(u, "info_version") == Some("1")
        {
            version = d.find_field(u, "version").unwrap_or_default().to_owned();
            match d.array(u, "dependencies") {
                Ok(a) => dependencies = a.into_iter().map(str::to_owned).collect(),
                Err(_) => {
                    version.clear();
                    errors.push("info.sii • dependencies".into());
                }
            }
        }
        let mut active_mods = Vec::new();
        if let Some(d) = user.as_ref().map(|i| &i.doc) {
            for u in &d.units {
                if let Ok(a) = d.array(u, "active_mods") {
                    active_mods.extend(a.into_iter().map(str::to_owned))
                }
            }
        }
        let mut files = vec![];
        for name in ["config.cfg", "config_local.cfg", "controls.sii"] {
            let path = profile.join(name);
            if path.is_file() {
                match read(&path) {
                    Ok(bytes) => {
                        let detail = if name == "controls.sii" {
                            let fmt = Format::detect(&bytes);
                            if fmt == Format::Text {
                                match String::from_utf8(bytes)
                                    .map_err(anyhow::Error::from)
                                    .and_then(parse_sii)
                                {
                                    Ok(d) => format!(
                                        "SiiNunit • {} • config_lines {}",
                                        d.units.len(),
                                        d.one("input_config")
                                            .and_then(|u| d.find_field(u, "config_lines"))
                                            .unwrap_or("?")
                                    ),
                                    Err(e) => {
                                        errors.push(format!("{name} • {e}"));
                                        String::from("?")
                                    }
                                }
                            } else {
                                fmt.label().into()
                            }
                        } else {
                            format!(
                                "uset • {}",
                                bytes
                                    .split(|&b| b == b'\n')
                                    .filter(|l| l.trim_ascii().starts_with(b"uset "))
                                    .count()
                            )
                        };
                        files.push(format!("{name} • {detail}"));
                    }
                    Err(e) => errors.push(format!("{name} • {e}")),
                }
            }
        }
        let vehicles = fleet(&file.doc);
        tracing::info!(
            game = game.short(),
            version,
            vehicles = vehicles.len(),
            "profile / save"
        );
        Ok(Self {
            game,
            profile: profile.into(),
            file,
            info,
            user,
            errors,
            files,
            vehicles,
            version,
            active_mods,
            dependencies,
        })
    }
    pub fn supported(&self) -> bool {
        matches!(
            (self.game, self.version.as_str()),
            (_, "105") | (Game::Ets2, "102") | (Game::Ats, "93")
        ) && self
            .profile
            .parent()
            .is_some_and(|p| matches!(leaf(p).as_str(), "profiles" | "steam_profiles"))
            && has_game_links(&self.file.doc)
    }
    fn begin(&self, name: &str) -> Result<ChangePlan> {
        ensure!(self.supported(), "schema");
        let mut plan = ChangePlan {
            added_cities: vec![],
            map_source: None,
            tuning_source: None,
            road_archives: Vec::new(),
            operation_name: name.into(),
            changes: Vec::new(),
            skipped: Vec::new(),
            warnings: vec!["offline".into()],
            game: self.game,
            path: self.file.path.clone(),
            profile: self.profile.clone(),
            hash: self.file.hash.clone(),
            metadata: self
                .info
                .iter()
                .chain(self.user.iter())
                .map(|i| (i.path.clone(), i.hash.clone()))
                .collect(),
            bytes: Arc::default(),
        };
        if self.file.format != Format::Text {
            plan.warnings.push("plain".into())
        }
        if self
            .profile
            .parent()
            .is_some_and(|p| leaf(p) == "steam_profiles")
        {
            plan.warnings.push("cloud".into())
        }
        Ok(plan)
    }
    pub fn plan(&self, ids: &[String], request: Request) -> Result<ChangePlan> {
        use progress::Progress;
        let name = match &request {
            Request::Money(m) => {
                return self.progress_plan(
                    &Progress {
                        money: Some(*m),
                        ..Default::default()
                    },
                    "money",
                );
            }
            Request::Experience(x) => {
                return self.progress_plan(
                    &Progress {
                        xp: Some(*x),
                        ..Default::default()
                    },
                    "xp",
                );
            }
            Request::Skills => {
                return self.progress_plan(
                    &Progress {
                        skills: [Some(6); 5],
                        adr: Some(63),
                        ..Default::default()
                    },
                    "skills",
                );
            }
            Request::Repair | Request::RestoreWear => "repair",
            Request::Fuel(_) => "fuel",
            Request::Mileage(_) | Request::OdometerOnly(_) => "mileage",
            Request::TrailerStats(_) => "trailerStats",
            Request::Plate(..) | Request::Registration(_) => "plate",
            Request::Transfer(_, part) => part,
        };
        let mut plan = self.begin(name)?;
        let d = &self.file.doc;
        ensure!(
            !ids.is_empty()
                && (ids.len() == 1
                    || matches!(
                        request,
                        Request::Fuel(_) | Request::Repair | Request::RestoreWear
                    )),
            "selection"
        );
        for id in ids {
            let v = self
                .vehicles
                .iter()
                .find(|v| &v.id == id && v.owned)
                .context("ownership")?;
            let u = d.find_unit(id).context("unit")?;
            let player = d.one("player").context("player")?;
            let owned = d.array(player, if v.trailer { "trailers" } else { "trucks" })?;
            let mut unique = HashSet::new();
            ensure!(
                owned.iter().all(|id| unique.insert(id)
                    && d.find_unit(id).is_some_and(|item| item.kind == u.kind)),
                "schema"
            );
            match &request {
                Request::Repair | Request::RestoreWear => {
                    let names = if v.trailer {
                        &["trailer_body_wear", "chassis_wear"][..]
                    } else {
                        &[
                            "engine_wear",
                            "transmission_wear",
                            "cabin_wear",
                            "chassis_wear",
                        ][..]
                    };
                    for k in names {
                        let old = d.find_field(u, k).context("wear")?;
                        if relative(old)? > 0. {
                            plan.change(u, k, old, "0")
                        }
                    }
                    for (i, old) in d.array(u, "wheels_wear")?.iter().enumerate() {
                        if relative(old)? > 0. {
                            plan.change(u, &format!("wheels_wear[{i}]"), old, "0")
                        }
                    }
                    if matches!(request, Request::RestoreWear) {
                        for k in names {
                            let key = format!("{k}_unfixable");
                            if let Some(old) = d.find_field(u, &key)
                                && relative(old)? > 0.
                            {
                                plan.change(u, &key, old, "0");
                            }
                        }
                        if d.find_field(u, "wheels_wear_unfixable").is_some() {
                            let wheels = d.array(u, "wheels_wear_unfixable")?;
                            ensure!(wheels.len() == d.array(u, "wheels_wear")?.len(), "wear");
                            for (i, old) in wheels.iter().enumerate() {
                                if relative(old)? > 0. {
                                    plan.change(
                                        u,
                                        &format!("wheels_wear_unfixable[{i}]"),
                                        old,
                                        "0",
                                    );
                                }
                            }
                        }
                    } else {
                        plan.skipped.push(format!("{id} • *_wear_unfixable"));
                    }
                }
                Request::Fuel(n) => {
                    ensure!(!v.trailer && *n <= 100, "fuel");
                    let old = d.find_field(u, "fuel_relative").context("fuel_relative")?;
                    let level = f32::from(*n) / 100.;
                    if relative(old)? != level {
                        plan.change(u, "fuel_relative", old, &level.to_string())
                    }
                }
                Request::TrailerStats(_) | Request::Mileage(_) if v.trailer => {
                    let stats = match &request {
                        Request::TrailerStats(stats) => *stats,
                        Request::Mileage(n) => TrailerStats {
                            job_km: Some(*n),
                            ..Default::default()
                        },
                        _ => unreachable!(),
                    };
                    let log =
                        mileage::trailer_log(d, player, &owned, id).context("trailerLogMissing")?;
                    stats.edit(d, log, &mut plan)?;
                }
                Request::Mileage(n) | Request::OdometerOnly(n) => {
                    ensure!(!v.trailer, "selection");
                    ensure!(*n < 100_000_000, "odometer");
                    let old = d.find_field(u, "odometer").context("odometer")?;
                    old.parse::<u32>()?;
                    plan.change(u, "odometer", old, &n.to_string());
                    if matches!(request, Request::Mileage(_)) {
                        if d.find_field(player, "truck_profit_logs").is_some() {
                            mileage::TruckLog::read(d, player, &owned, id)
                                .context("garageLogMissing")?
                                .sync(&mut plan, *n)?;
                        } else {
                            plan.warnings.push("garageLogMissing".into());
                        }
                    }
                    plan.skipped
                        .push("integrity_odometer • trip_distance_km • odometer_float_part".into())
                }
                Request::Plate(..) | Request::Registration(_) => {
                    let old = d.find_field(u, "license_plate").context("license_plate")?;
                    ensure!(old.starts_with('"') && old.ends_with('"'), "plate");
                    let spec = match &request {
                        Request::Plate(text, country) => plates::Plate::free(country, text),
                        Request::Registration(p) => p.clone(),
                        _ => unreachable!(),
                    };
                    let known = self.vehicles.iter().any(|v| {
                        v.plate
                            .rsplit_once('|')
                            .is_some_and(|(_, c)| c == spec.country)
                    });
                    let new = spec.encode(self.game, v.trailer, known)?;
                    if self.game == Game::Ets2 && spec.country == "russia" {
                        if !plates::missing_russian_glyphs(&spec.text).is_empty() && spec.custom {
                            plan.warnings.push("lpRuModFont".into());
                        }
                        if plates::needs_letter_fix(old)
                            && plates::display(old) == plates::display(&new)
                        {
                            plan.warnings.push("lpRuEncoding".into());
                        }
                    }
                    if spec.needs_mod(self.game) {
                        plan.warnings.push("lpMod".into());
                    }
                    if !spec.flag.is_empty() {
                        plan.warnings.push("lpFlagHint".into());
                    }
                    plan.change(u, "license_plate", old, &new)
                }
                Request::Transfer(source, part) => {
                    ensure!(
                        self.active_mods.is_empty()
                            && self
                                .user
                                .as_ref()
                                .is_some_and(|u| u.doc.units.iter().any(|p| u
                                    .doc
                                    .array(p, "active_mods")
                                    .is_ok_and(|v| v.is_empty())))
                            && self.user.is_some()
                            && self
                                .dependencies
                                .iter()
                                .all(|entry| !entry.to_lowercase().contains("mod|")),
                        "mods"
                    );
                    let source = self
                        .vehicles
                        .iter()
                        .find(|x| x.id == source.id)
                        .context("source")?;
                    ensure!(
                        source.id != v.id
                            && v.owned
                            && !v.trailer
                            && source.owned
                            && !v.model.is_empty()
                            && v.model == source.model
                            && matches!(part.as_str(), "engine" | "transmission"),
                        "model"
                    );
                    let (src, new) = source.parts.get(part).context("source")?;
                    let (target, old) = v.parts.get(part).context("target")?;
                    let refs = d.references();
                    for (owner, accessory) in [(&source.id, src), (&v.id, target)] {
                        ensure!(
                            refs.get(accessory.as_str()).is_some_and(|r| r.len() == 1
                                && r[0].0 == owner
                                && r[0].1.starts_with("accessories[")),
                            "shared reference"
                        )
                    }
                    ensure!(
                        d.find_unit(src).and_then(|a| d.find_field(a, "data_path")) == Some(new)
                            && plain(new)
                                .starts_with(&format!("/def/vehicle/truck/{}/{part}/", v.model))
                            && plain(old)
                                .starts_with(&format!("/def/vehicle/truck/{}/{part}/", v.model))
                            && !new.contains("..")
                            && new.ends_with(".sii\""),
                        "data_path"
                    );
                    plan.change(
                        d.find_unit(target).context("target")?,
                        "data_path",
                        old,
                        new,
                    );
                    plan.skipped.push(format!("{src} → {target} • ID"))
                }
                _ => bail!("schema"),
            }
        }
        self.finish(plan, &[])
    }
    fn finish(
        &self,
        mut plan: ChangePlan,
        arrays: &[(&Unit, &str, Vec<&str>)],
    ) -> Result<ChangePlan> {
        let d = &self.file.doc;
        ensure!(!plan.changes.is_empty(), "No changes");
        if !self.active_mods.is_empty() {
            plan.warnings.push("unverified".into())
        }
        let edits = plan
            .changes
            .iter()
            .map(|c| {
                (
                    c.object_id.as_str(),
                    c.field.as_str(),
                    c.old_value.as_str(),
                    c.new_value.as_str(),
                )
            })
            .collect::<Vec<_>>();
        plan.bytes = Arc::new(d.edit(&edits, arrays)?);
        Ok(plan)
    }
}
pub fn config_plan(game: Game, root: &Path, key: &str) -> Result<ChangePlan> {
    ensure!(matches!(key, "g_console" | "g_developer"), "config");
    let path = root.join("config.cfg");
    let bytes = read(&path)?;
    let text = std::str::from_utf8(&bytes)?;
    let mut candidates = text
        .lines()
        .filter(|l| l.split_whitespace().nth(1) == Some(key));
    let line = candidates.next().context("uset")?;
    ensure!(
        candidates.next().is_none() && line.trim() == format!("uset {key} \"0\""),
        "uset"
    );
    let pos = line.as_ptr() as usize - text.as_ptr() as usize + line.rfind('0').context("0")?;
    let hash = digest(&bytes);
    let mut new = bytes;
    new[pos] = b'1';
    Ok(ChangePlan {
        added_cities: vec![],
        map_source: None,
        tuning_source: None,
        road_archives: Vec::new(),
        operation_name: key.into(),
        changes: vec![ChangeItem {
            object_id: "config.cfg".into(),
            field: key.into(),
            old_value: "0".into(),
            new_value: "1".into(),
            reason: key.into(),
        }],
        skipped: vec![],
        warnings: vec!["offline".into()],
        game,
        path,
        profile: root.into(),
        hash,
        metadata: vec![],
        bytes: Arc::new(new),
    })
}
mod mileage;
pub use mileage::TrailerStats;
pub mod plates;
pub mod progress;
pub mod text;
pub mod transfer;
pub mod tuning;

fn has_game_links(d: &Document) -> bool {
    d.one("economy").is_some_and(|e| {
        ["bank", "player"].iter().all(|k| {
            d.one(k)
                .is_some_and(|u| d.find_field(e, k) == Some(u.id.as_str()))
        })
    })
}
