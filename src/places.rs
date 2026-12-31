//! Read display names locally. Save data always uses the original unit IDs.
use crate::{
    config::Game,
    roads::{archive::Archive, map_archives},
};
use std::{
    collections::{BTreeMap, HashMap},
    fs::{self, File},
    io::Read,
    os::windows::fs::FileExt,
    path::Path,
};

pub struct City {
    pub source: String,
    pub original: String,
    pub country: String,
    pub key: String,
}

struct Region {
    original: String,
    key: String,
    us_state: bool,
}

#[derive(Default)]
pub struct Places {
    pub cities: BTreeMap<String, City>,
    regions: HashMap<String, Region>,
    ru: HashMap<String, String>,
    en: HashMap<String, String>,
}

fn value(s: &str) -> &str {
    let s = s.trim();
    if let Some(quoted) = s.strip_prefix('"') {
        quoted.split('"').next().unwrap_or_default()
    } else {
        s.split_whitespace()
            .next()
            .unwrap_or_default()
            .trim_end_matches('{')
    }
}

fn localized_key<'a>(s: &'a str, fallback: &'a str) -> &'a str {
    let key = s.trim_matches('@');
    if key.is_empty() { fallback } else { key }
}

impl Places {
    pub fn active(root: &Path, mods: &[String]) -> Self {
        let mut places = Self::default();
        if mods.is_empty() {
            return places;
        }
        // Never use a path from a save. Match identifiers against regular files only.
        let files = fs::read_dir(root.join("mod"))
            .into_iter()
            .flatten()
            .take(4096)
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .map(|e| e.path())
            .filter(|p| {
                p.extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("scs") || s.eq_ignore_ascii_case("zip"))
            })
            .filter_map(|p| Some((p.file_stem()?.to_str()?.to_lowercase(), p)))
            .collect::<HashMap<_, _>>();
        let mut budget = 64usize << 20;
        for id in mods.iter().take(512) {
            let Some((key, _)) = id.trim_matches('"').split_once('|') else {
                continue;
            };
            let Some(path) = files.get(&key.to_lowercase()) else {
                continue;
            };
            let Some(source) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if budget == 0 {
                break;
            }
            if let Ok(mut archive) = Archive::open(path) {
                for dir in [
                    "def/city",
                    "def/country",
                    "locale/ru_ru",
                    "locale/en_gb",
                    "locale/en_us",
                ] {
                    let Ok(entries) = archive.list(dir) else {
                        continue;
                    };
                    for file in entries.iter().take(4096) {
                        let name = format!("{dir}/{file}");
                        if is_place_file(&name)
                            && let Ok(Some(data)) =
                                archive.get_limited(&name, false, budget.min(1 << 20))
                        {
                            budget -= data.len();
                            places.read_entry(source, &name, &data);
                        }
                    }
                }
            } else if let Ok(file) = File::open(path)
                && file.metadata().is_ok_and(|m| m.len() <= 4 << 30)
                && is_zip(&file)
                && let Ok(mut zip) = zip::ZipArchive::new(file)
                && zip.len() <= 100_000
            {
                for i in 0..zip.len() {
                    if budget == 0 {
                        break;
                    }
                    let Some(path) = zip.name_for_index(i) else {
                        continue;
                    };
                    let name = path
                        .strip_prefix("base/")
                        .unwrap_or(path)
                        .to_ascii_lowercase();
                    if !is_place_file(&name) {
                        continue;
                    }
                    let Ok(entry) = zip.by_index(i) else { continue };
                    let limit = budget.min(1 << 20);
                    if entry.is_symlink()
                        || entry.enclosed_name().is_none()
                        || entry.size() > limit as u64
                    {
                        continue;
                    }
                    let mut data = Vec::new();
                    let ok = entry.take(limit as u64 + 1).read_to_end(&mut data).is_ok();
                    budget = budget.saturating_sub(data.len());
                    if ok && data.len() <= limit {
                        places.read_entry(source, &name, &data);
                    }
                }
            }
        }
        places.keep_labels();
        places
    }

    fn read_entry(&mut self, source: &str, path: &str, data: &[u8]) {
        let Ok(text) = std::str::from_utf8(data) else {
            return;
        };
        if path.starts_with("def/") {
            self.definitions(source, text);
        } else {
            self.translations(path.starts_with("locale/ru_ru/"), text);
        }
    }
    pub fn installed(game: Game, root: &Path) -> Self {
        let mut places = Self::default();
        for name in std::iter::once("def.scs".to_owned()).chain(map_archives(game)) {
            let Ok(mut archive) = Archive::open(&root.join(&name)) else {
                continue;
            };
            for dir in ["def/country", "def/city"] {
                let Ok(files) = archive.list(dir) else {
                    continue;
                };
                for file in files.iter().take(4096) {
                    if file.contains(['/', '\\']) || !file.ends_with(".sui") {
                        continue;
                    }
                    if let Ok(Some(bytes)) =
                        archive.get_limited(&format!("{dir}/{file}"), false, 128 << 10)
                        && let Ok(text) = std::str::from_utf8(&bytes)
                    {
                        places.definitions(&name, text);
                    }
                }
            }
        }
        if let Ok(mut archive) = Archive::open(&root.join("locale.scs")) {
            for lang in ["en_gb", "en_us", "ru_ru"] {
                for file in ["localization.sui", "local.override.sii"] {
                    if let Ok(Some(bytes)) =
                        archive.get_limited(&format!("locale/{lang}/{file}"), false, 8 << 20)
                        && let Ok(text) = std::str::from_utf8(&bytes)
                    {
                        places.translations(lang == "ru_ru", text);
                    }
                }
            }
        }
        places.keep_labels();
        places
    }
    pub(crate) fn keep_labels(&mut self) {
        let keys: std::collections::HashSet<_> = self
            .cities
            .values()
            .map(|c| &c.key)
            .chain(self.cities.keys())
            .chain(self.regions.values().map(|r| &r.key))
            .collect();
        self.ru.retain(|k, _| keys.contains(k));
        self.en.retain(|k, _| keys.contains(k));
    }

    // A city/country .sui often puts its opening brace on the next line.
    // Only read the named fields. Never follow includes or write extracted files.
    pub(crate) fn definitions(&mut self, source: &str, text: &str) {
        for block in text.split('}') {
            let mut fields = HashMap::new();
            for line in block.lines() {
                if let Some((field, raw)) = line.trim_start_matches('\u{feff}').split_once(':') {
                    fields.insert(field.trim(), value(raw));
                }
            }
            let get = |k: &str| fields.get(k).copied().unwrap_or_default();
            if let Some(id) = get("city_data").strip_prefix("city.") {
                let name = get("city_name");
                self.cities.insert(
                    id.to_ascii_lowercase(),
                    City {
                        source: source.into(),
                        original: if name.is_empty() { id } else { name }.into(),
                        key: localized_key(get("city_name_localized"), id).into(),
                        country: get("country")
                            .trim_start_matches("country.data.")
                            .trim_start_matches("country.")
                            .to_ascii_lowercase(),
                    },
                );
            } else if let Some(id) = get("country_data").strip_prefix("country.data.") {
                self.regions.insert(
                    id.to_ascii_lowercase(),
                    Region {
                        original: get("name").into(),
                        key: localized_key(get("name_localized"), id).into(),
                        us_state: get("iso_country_code")
                            .to_ascii_lowercase()
                            .starts_with("us"),
                    },
                );
            }
        }
    }

    pub(crate) fn translations(&mut self, russian: bool, text: &str) {
        let dict = if russian { &mut self.ru } else { &mut self.en };
        let mut keys = HashMap::new();
        let mut next = [0usize; 2];
        for line in text.lines() {
            let Some((field, raw)) = line.trim_start_matches('\u{feff}').split_once(':') else {
                continue;
            };
            let Some((field, index)) = field
                .trim()
                .strip_suffix(']')
                .and_then(|s| s.split_once('['))
            else {
                continue;
            };
            let counter = match field {
                "key" => &mut next[0],
                "val" => &mut next[1],
                _ => continue,
            };
            let index = if index.is_empty() {
                *counter
            } else if let Ok(i) = index.parse::<usize>() {
                i
            } else {
                continue;
            };
            *counter = index.saturating_add(1);
            if field == "key" {
                keys.insert(index, value(raw));
            } else {
                let name = value(raw);
                if let Some(key) = keys.remove(&index)
                    && !key.is_empty()
                    && key.len() <= 128
                    && !name.is_empty()
                    && name.len() <= 256
                    && !name.contains("@@")
                {
                    dict.insert(key.to_owned(), name.to_owned());
                }
            }
        }
    }

    pub fn label(&self, key: &str, russian: bool) -> Option<&str> {
        let dict = if russian { &self.ru } else { &self.en };
        dict.get(key).map(String::as_str)
    }
    pub fn region(&self, id: &str, russian: bool) -> Option<(&str, bool)> {
        let entry = self.regions.get(id)?;
        Some((
            self.label(&entry.key, russian).unwrap_or(&entry.original),
            entry.us_state,
        ))
    }
}

fn is_place_file(path: &str) -> bool {
    if path.len() > 512
        || path.contains(['\\', ':'])
        || !(path.ends_with(".sui") || path.ends_with(".sii"))
    {
        return false;
    }
    // Several map packs group cities by country, e.g. def/city/egypt/...
    let mut parts = path.split('/');
    matches!(
        (parts.next(), parts.next()),
        (Some("def"), Some("city" | "country"))
            | (Some("locale"), Some("ru_ru" | "en_us" | "en_gb"))
    ) && parts
        .enumerate()
        .all(|(i, part)| i < 6 && !part.is_empty() && !part.starts_with('.'))
}

fn is_zip(file: &File) -> bool {
    let mut magic = [0; 4];
    matches!(file.seek_read(&mut magic, 0), Ok(4)) && magic == *b"PK\x03\x04"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indexed_and_grouped_locales_and_country_reference() {
        let mut p = Places::default();
        p.definitions(
            "demo",
            "city_data: city.demo{\ncountry: country.data.japan\n}",
        );
        assert_eq!(p.cities["demo"].country, "japan");
        p.translations(true, "key[1]: b\nkey[0]: a\nval[0]: Альфа\nval[1]: Бета");
        p.translations(false, "key[]: a\nkey[]: b\nval[]: Alpha\nval[]: Beta");
        assert_eq!(p.label("a", true), Some("Альфа"));
        assert_eq!(p.label("b", false), Some("Beta"));
    }
}
