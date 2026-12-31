use crate::{
    detector::leaf,
    operation::Save,
    places::{City, Places},
    sii::{Document, parse_sii},
};
use anyhow::{Context, Result, ensure};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::Read,
    path::Path,
};
#[derive(Default)]
pub struct World {
    pub cities_to_open: Option<usize>,
    pub cities: BTreeMap<String, Vec<String>>,
    pub offers: Vec<Offer>,
    pub cargo: BTreeSet<String>,
    pub progress: BTreeMap<String, BTreeSet<String>>,
    pub invalid: usize,
    pub garages: Vec<String>,
    pub trailer_defs: BTreeSet<String>,
}
pub struct Offer {
    pub from: String,
    pub to: String,
    pub cargo: String,
    pub trailer: String,
    pub id: String,
}
impl World {
    pub fn from_save(s: &Save) -> Self {
        let d = &s.file.doc;
        let mut w = Self {
            cities_to_open: s.cities_to_open().ok(),
            ..Default::default()
        };
        if let Some(e) = d.one("economy") {
            for key in [
                "visited_cities",
                "unlocked_dealers",
                "discovered_roads",
                "discovered_items",
            ] {
                if let Ok(a) = d.array(e, key) {
                    w.progress
                        .insert(key.into(), a.into_iter().map(str::to_owned).collect());
                }
            }
        }
        for id in w.progress.get("visited_cities").into_iter().flatten() {
            w.cities.entry(id.to_owned()).or_default();
        }
        for g in d.typed("garage") {
            w.garages.push(format!(
                "{} • status {}",
                g.id,
                d.find_field(g, "status").unwrap_or("?")
            ))
        }
        for t in d.typed("trailer") {
            if let Some(v) = d.find_field(t, "trailer_definition") {
                w.trailer_defs.insert(v.into());
            }
        }
        for u in d.typed("company") {
            if let Some(base) = u.id.strip_prefix("company.volatile.")
                && let Some((_, city)) = base.rsplit_once('.')
            {
                w.cities.entry(city.into()).or_default().push(base.into());
            } else {
                w.invalid += 1;
            }
        }
        for u in d.typed("company") {
            let Some(base) = u.id.strip_prefix("company.volatile.") else {
                continue;
            };
            let Ok(jobs) = d.array(u, "job_offer") else {
                w.invalid += 1;
                continue;
            };
            for id in jobs {
                let Some(job) = d.find_unit(id).filter(|j| j.kind == "job_offer_data") else {
                    w.invalid += 1;
                    continue;
                };
                let target = d
                    .find_field(job, "target")
                    .unwrap_or_default()
                    .trim_matches('"');
                let cargo = d.find_field(job, "cargo").unwrap_or_default();
                if !cargo.starts_with("cargo.")
                    || d.find_unit(&format!("company.volatile.{target}"))
                        .is_none_or(|v| v.kind != "company")
                {
                    w.invalid += 1;
                    continue;
                }
                w.cargo.insert(cargo.into());
                w.offers.push(Offer {
                    from: base.into(),
                    to: target.into(),
                    cargo: cargo.into(),
                    trailer: d
                        .find_field(job, "trailer_definition")
                        .unwrap_or("?")
                        .into(),
                    id: id.into(),
                });
            }
        }
        w
    }
    pub fn compare(&self, b: &Self) -> Vec<String> {
        self.progress
            .iter()
            .filter_map(|(key, a)| {
                b.progress.get(key).map(|other| {
                    format!(
                        "{key}   A {}   B {}   A ∪ B {}   A − B {}   B − A {}",
                        a.len(),
                        other.len(),
                        a.union(other).count(),
                        a.difference(other).count(),
                        other.difference(a).count()
                    )
                })
            })
            .collect()
    }
}
#[derive(Default)]
pub struct Catalog {
    pub sources: Vec<String>,
    pub diagnostics: Vec<String>,
    pub defs: BTreeMap<String, Vec<String>>,
    pub names: BTreeMap<String, Vec<City>>,
    pub locales: BTreeMap<String, Places>,
    pub conflicts: Vec<String>,
    pub counts: BTreeMap<String, usize>,
    pub deps: Vec<String>,
    bytes: u64,
}
fn category(path: &str) -> Option<&'static str> {
    [
        "city",
        "country",
        "company",
        "cargo",
        "vehicle/trailer",
        "vehicle/truck",
        "vehicle/addon_hookups",
        "vehicle/",
        "world",
        "map",
    ]
    .into_iter()
    .find(|k| path.starts_with(&format!("def/{k}")) || (*k == "map" && path.starts_with("map/")))
}
impl Catalog {
    pub fn scan(root: &Path, install: Option<&Path>) -> Self {
        let mut c = Self::default();
        for dir in [Some(root.join("mod")), install.map(Path::to_owned)]
            .into_iter()
            .flatten()
        {
            if !dir.exists() {
                continue;
            }
            for item in walkdir::WalkDir::new(&dir)
                .max_depth(2)
                .into_iter()
                .take(2000)
            {
                let e = match item {
                    Ok(e) => e,
                    Err(e) => {
                        c.diagnostics.push(e.to_string());
                        continue;
                    }
                };
                if e.file_type().is_file()
                    && e.path().extension().is_some_and(|s| {
                        s.eq_ignore_ascii_case("scs") || s.eq_ignore_ascii_case("zip")
                    })
                {
                    if c.sources.len() >= 512 {
                        c.diagnostics.push("512 • limit".into());
                        break;
                    }
                    let n = leaf(e.path());
                    c.sources.push(n.clone());
                    if let Err(err) = c.archive(e.path(), &n) {
                        c.diagnostics.push(format!("{n} • {err:#}"));
                    }
                }
            }
        }
        for (id, sources) in &c.defs {
            if sources.len() > 1 {
                c.conflicts.push(format!("{id} • {}", sources.join(" / ")))
            }
        }
        c
    }
    fn archive(&mut self, p: &Path, name: &str) -> Result<()> {
        let mut f = File::open(p)?;
        ensure!(f.metadata()?.len() <= 4 << 30, "4 GiB");
        let mut magic = [0; 4];
        f.read_exact(&mut magic)?;
        ensure!(&magic[..2] == b"PK", "HashFS / ?");
        let mut zip = zip::ZipArchive::new(f)?;
        let mut places = Places::default();
        ensure!(zip.len() <= 100_000, "100000");
        for i in 0..zip.len() {
            let e = zip.by_index_raw(i)?;
            ensure!(
                e.enclosed_name().is_some()
                    && !e.is_symlink()
                    && !e.name().contains(['\\', ':'])
                    && !e.name().split('/').any(|x| x == "..")
                    && e.name().len() < 512
                    && e.name().split('/').count() <= 20,
                "ZIP • path"
            )
        }
        for i in 0..zip.len() {
            let path = zip.name_for_index(i).context("ZIP")?.to_lowercase();
            let relative = path.strip_prefix("base/").unwrap_or(&path);
            let locale = match relative.split('/').collect::<Vec<_>>().as_slice() {
                ["locale", lang @ ("ru_ru" | "en_us" | "en_gb"), file]
                    if file.ends_with(".sii") || file.ends_with(".sui") =>
                {
                    Some(*lang == "ru_ru")
                }
                _ => None,
            };
            if let Some(k) = category(relative) {
                *self.counts.entry(k.into()).or_default() += 1;
                if !relative.ends_with(".sii") && !relative.ends_with(".sui") {
                    continue;
                }
                ensure!(self.defs.len() < 150000, "150000");
                self.defs
                    .entry(relative.into())
                    .or_default()
                    .push(name.into());
                if !matches!(k, "city" | "country" | "company" | "cargo") {
                    continue;
                }
            } else if relative != "manifest.sii" && locale.is_none() {
                continue;
            }
            let file = zip.by_index(i)?;
            if locale.is_some() && file.size() > 1 << 20 {
                continue;
            }
            ensure!(
                file.size() <= 1 << 20 && self.bytes < 64 << 20,
                "SII • limit"
            );
            let mut buf = String::new();
            file.take((1 << 20) + 1).read_to_string(&mut buf)?;
            self.bytes += buf.len() as u64;
            ensure!(buf.len() <= 1 << 20, "1 MiB");
            if let Some(russian) = locale {
                places.translations(russian, &buf);
                continue;
            }
            if relative.starts_with("def/city") || relative.starts_with("def/country") {
                places.definitions(name, &buf);
                continue;
            }
            let parsed = if relative.ends_with(".sui") {
                parse_sii(format!("SiiNunit\n{{\n{buf}\n}}"))
            } else {
                parse_sii(buf)
            };
            match parsed {
                Ok(d) => self.add(name, &d),
                Err(e) => {
                    if self.diagnostics.len() < 1000 {
                        self.diagnostics.push(format!("{name} • {path} • {e}"))
                    }
                }
            }
        }
        if !places.cities.is_empty() {
            places.keep_labels();
            for (id, city) in std::mem::take(&mut places.cities) {
                self.names.entry(id).or_default().push(city);
            }
            self.locales.insert(name.into(), places);
        }
        Ok(())
    }
    fn add(&mut self, source: &str, d: &Document) {
        for u in &d.units {
            if u.kind == "mod_package" {
                for (k, v) in d.values(u) {
                    if k.starts_with("dlc_dependencies") || k.starts_with("compatible_versions") {
                        self.deps.push(format!("{source} • {k} • {v}"))
                    }
                }
            }
        }
    }
}
