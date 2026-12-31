//! Offline display hints only. Never substitute a geographical name for a save ID.
use flate2::read::GzDecoder;
use std::{collections::HashMap, io::Read, sync::LazyLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Name {
    pub iso: &'static str,
    pub en: &'static str,
    pub ru: &'static str,
}

impl Name {
    pub fn label(self, ru: bool) -> &'static str {
        if ru { self.ru } else { self.en }
    }
}

fn parse(line: &'static str) -> Option<Name> {
    let (iso, names) = line.split_once('\t')?;
    let (en, ru) = names.split_once('\t')?;
    Some(Name { iso, en, ru })
}

pub static COUNTRIES: LazyLock<Vec<Name>> = LazyLock::new(|| {
    include_str!("../assets/geography/countries.tsv")
        .lines()
        .filter_map(parse)
        .collect()
});

static REGIONS: LazyLock<HashMap<String, Name>> = LazyLock::new(|| {
    let mut map = HashMap::new();
    for &country in COUNTRIES.iter() {
        for key in [country.iso, country.en, country.ru] {
            map.insert(normalize(key), country);
        }
    }
    map
});

pub fn country(region: &str) -> Option<Name> {
    let region = match region {
        "uk" | "nireland" => "gb",
        "guiana" => "gy",
        "netherlands" => "nl",
        "car" => "cf",
        "zaf" => "za",
        "westsahara" => "eh",
        "usa" => "us",
        "czech" => "cz",
        "bosnia" => "ba",
        "aland" => "ax",
        "can_islands" => "es",
        "equador" => "ec",
        "equatorial_g" => "gq",
        "faroe" => "fo",
        "indo_b" => "id",
        "iom" => "im",
        "macedonia" => "mk",
        "ncyprus" => "cy",
        "newfoundland" | "novascotia" | "nunavut" | "nwt" | "quebec" | "yukon" => "ca",
        "paraguai" => "py",
        "saudia" => "sa",
        "svalbard" => "sj",
        "uruguai" => "uy",
        "westbank" => "ps",
        _ => region,
    };
    REGIONS.get(&normalize(region)).copied()
}

static TEXT: LazyLock<String> = LazyLock::new(|| {
    let mut data = String::new();
    let bytes = include_bytes!("../assets/geography/cities.tsv.gz");
    GzDecoder::new(&bytes[..])
        .read_to_string(&mut data)
        .expect("bundled city index");
    data
});
static INDEX: LazyLock<Vec<&'static str>> = LazyLock::new(|| TEXT.lines().collect());

pub fn warm_up() {
    LazyLock::force(&INDEX);
}

fn normalize(value: &str) -> String {
    value
        .to_lowercase()
        .chars()
        .filter_map(|c| {
            Some(match c {
                'a'..='z' | '0'..='9' | 'а'..='я' => c,
                'ё' => 'е',
                'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
                'ç' | 'č' | 'ć' => 'c',
                'ď' | 'đ' => 'd',
                'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ě' | 'ę' | 'ė' => 'e',
                'ğ' => 'g',
                'ì' | 'í' | 'î' | 'ï' | 'ī' | 'ı' | 'į' => 'i',
                'ł' | 'ľ' => 'l',
                'ñ' | 'ń' | 'ň' => 'n',
                'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => 'o',
                'ř' => 'r',
                'š' | 'ş' | 'ș' | 'ś' => 's',
                'ţ' | 'ț' | 'ť' => 't',
                'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ų' | 'ű' => 'u',
                'ý' | 'ÿ' => 'y',
                'ž' | 'ź' | 'ż' => 'z',
                _ => return None,
            })
        })
        .collect()
}

fn find(key: &str, iso: Option<&str>) -> Option<Name> {
    if iso.is_none() && key.chars().count() < 5 {
        return None;
    }
    let prefix = format!("{key}\t");
    let start = INDEX.partition_point(|line| *line < prefix.as_str());
    let mut matches = INDEX[start..]
        .iter()
        .map_while(|line| line.strip_prefix(&prefix))
        .filter_map(parse)
        .filter(|name| iso.is_none_or(|cc| cc == name.iso));
    let mut result = matches.next()?;
    let mut conflict = false;
    for other in matches {
        if result.iso != other.iso {
            return None;
        }
        if result.ru.is_empty() {
            result.ru = other.ru;
        } else if !other.ru.is_empty() && result.ru != other.ru {
            conflict = true;
        }
    }
    if conflict {
        result.ru = "";
    }
    Some(result)
}

// Map-specific abbreviations are separate from the general index. In
// particular, "moscow" in ATS must not be assigned to Russia.
fn city_table(data: &'static str) -> HashMap<&'static str, Name> {
    let mut places = HashMap::new();
    for row in data.lines() {
        let (ids, data) = row.split_once('\t').expect("ETS2 alias");
        let place = parse(data).expect("ETS2 place");
        for id in ids.split_whitespace() {
            assert!(
                places.insert(id, place).is_none(),
                "duplicate ETS2 location: {id}"
            );
        }
    }
    places
}

// ID aliases cover missing definitions. Regional translations require a
// matching country so that a name alone cannot assign a mod to a region.
static ETS2: LazyLock<HashMap<&'static str, Name>> =
    LazyLock::new(|| city_table(include_str!("../assets/geography/ets2.tsv")));
static REGIONAL: LazyLock<HashMap<&'static str, Name>> =
    LazyLock::new(|| city_table(include_str!("../assets/geography/ets2-locales.tsv")));

pub fn ets2_name(id: &str, region: &str) -> Option<Name> {
    if id == "adelaide" && country(region).is_some_and(|c| c.iso == "ZA") {
        return Some(Name {
            iso: "ZA",
            en: "Adelaide",
            ru: "Аделаида",
        });
    }
    if region.is_empty() {
        return ETS2.get(id).copied();
    }
    let iso = country(region)?.iso;
    REGIONAL
        .get(id)
        .or_else(|| ETS2.get(id))
        .copied()
        .filter(|p| p.iso == iso)
}

pub fn lookup(id: &str, original: &str, region: &str) -> Option<Name> {
    let iso = if region.is_empty() {
        None
    } else {
        Some(country(region)?.iso)
    };
    let id = id
        .rsplit_once('_')
        .filter(|(_, suffix)| matches!(*suffix, "rm" | "pr" | "rtc" | "rfex"))
        .map_or(id, |(base, _)| base);
    let key = normalize(id);
    let alias = match key.as_str() {
        "kitakyusyu" => "kitakyushu",
        "astrahan" => "astrakhan",
        "arhangels" => "arkhangelsk",
        "ancara" => "ankara",
        _ => &key,
    };
    let by_name = find(&normalize(original), iso);
    if by_name.is_some_and(|name| !name.ru.is_empty()) {
        return by_name;
    }
    find(alias, iso.or_else(|| by_name.map(|n| n.iso))).or(by_name)
}

/// Romanize a Russian original only if no English label could be found.
pub fn romanize(original: &str) -> String {
    const LETTERS: [&str; 32] = [
        "a", "b", "v", "g", "d", "e", "zh", "z", "i", "y", "k", "l", "m", "n", "o", "p", "r", "s",
        "t", "u", "f", "kh", "ts", "ch", "sh", "shch", "", "y", "", "e", "yu", "ya",
    ];
    let mut out = String::new();
    for c in original.chars() {
        let s = match c {
            'ё' | 'Ё' => "yo",
            'А'..='Я' => LETTERS[c as usize - 'А' as usize],
            'а'..='я' => LETTERS[c as usize - 'а' as usize],
            _ => {
                out.push(c);
                continue;
            }
        };
        if c.is_uppercase() && !s.is_empty() {
            out.push_str(&s[..1].to_ascii_uppercase());
            out.push_str(&s[1..]);
        } else {
            out.push_str(s);
        }
    }
    out
}

/// Last resort for readable Latin names. Never treat this as an official spelling.
pub fn approximate(original: &str) -> Option<String> {
    if original.contains(['@', '_']) || !original.chars().any(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let mut out = String::new();
    for word in original.split_inclusive(|c: char| !c.is_alphabetic()) {
        let mut letters = normalize(word);
        for (from, to) in [
            ("shch", "щ"),
            ("sch", "ш"),
            ("sh", "ш"),
            ("zh", "ж"),
            ("kh", "х"),
            ("ch", "ч"),
            ("ts", "ц"),
            ("ph", "ф"),
            ("th", "т"),
            ("qu", "кв"),
            ("ck", "к"),
            ("ya", "я"),
            ("yu", "ю"),
            ("yo", "ё"),
            ("ay", "ай"),
            ("ey", "ей"),
            ("oy", "ой"),
            ("ai", "ай"),
            ("ei", "ей"),
            ("ii", "ий"),
            ("ce", "се"),
            ("ci", "си"),
        ] {
            letters = letters.replace(from, to);
        }
        const LETTERS: [&str; 26] = [
            "а", "б", "к", "д", "е", "ф", "г", "х", "и", "дж", "к", "л", "м", "н", "о", "п", "к",
            "р", "с", "т", "у", "в", "в", "кс", "ы", "з",
        ];
        for (i, c) in letters.chars().enumerate() {
            let mut bytes = [0; 4];
            let text = if c.is_ascii_lowercase() {
                LETTERS[(c as u8 - b'a') as usize]
            } else {
                c.encode_utf8(&mut bytes)
            };
            if i == 0 {
                let mut chars = text.chars();
                out.extend(chars.next()?.to_uppercase());
                out.push_str(chars.as_str());
            } else {
                out.push_str(text);
            }
        }
        if let Some(c) = word.chars().last()
            && !c.is_alphanumeric()
        {
            out.push(c);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mark_only_human_names_for_transliteration() {
        assert_eq!(romanize("Жёлтый Камень"), "Zhyoltyy Kamen");
        assert_eq!(approximate("Assis Brasil").as_deref(), Some("Ассис Брасил"));
        assert_eq!(approximate("Shakhty").as_deref(), Some("Шахты"));
        assert!(approximate("id_002").is_none());
    }

    #[test]
    fn curated_places_have_bilingual_labels_and_valid_regions() {
        for (id, name) in ETS2.iter().chain(REGIONAL.iter()) {
            assert!(!id.is_empty() && id.is_ascii(), "{id}");
            assert_eq!(country(name.iso).unwrap().iso, name.iso, "{id}");
            assert!(name.en.chars().any(|c| c.is_ascii_alphabetic()), "{id}");
            assert!(
                name.ru.chars().any(|c| matches!(c, 'А'..='я' | 'ё' | 'Ё')),
                "{id}"
            );
            assert!(
                !name.ru.contains('≈') && !name.ru.chars().any(|c| c.is_ascii_alphabetic()),
                "{id}"
            );
            assert_eq!(ets2_name(id, name.iso), Some(*name), "{id}");
        }
        for id in REGIONAL.keys() {
            assert_eq!(ets2_name(id, ""), None, "{id}");
        }
    }

    #[test]
    fn localized_names_do_not_cross_borders() {
        assert_eq!(ets2_name("georgetown", "guiana").unwrap().ru, "Джорджтаун");
        assert_eq!(ets2_name("georgetown", "usa"), None);
        assert_eq!(ets2_name("tumen", "china"), None);
        assert_eq!(ets2_name("tumen", "").unwrap().ru, "Тюмень");
        assert_eq!(ets2_name("tripoli", "lebanon"), None);
    }

    #[test]
    fn homonyms_need_country_context() {
        assert_eq!(ets2_name("moscow_pr", "").unwrap().ru, "Москва");
        assert_eq!(ets2_name("moscow", "us"), None);
        assert_eq!(lookup("adelaide", "", ""), None);
        assert_eq!(lookup("adelaide", "", "AU").unwrap().ru, "Аделаида");
        assert_eq!(lookup("adelaide", "", "japan"), None);
        assert_eq!(lookup("adelaide", "", "fiction"), None);
    }
    #[test]
    fn geographic_names_and_aliases() {
        let city = lookup("antalya", "", "").unwrap();
        assert_eq!((city.en, city.ru, city.iso), ("Antalya", "Анталия", "TR"));
        assert_eq!(country(city.iso).unwrap().ru, "Турция");
        assert_eq!(lookup("demo", "Jōetsu", "japan").unwrap().ru, "Дзёэцу");
        assert_eq!(lookup("kitakyusyu", "", "japan").unwrap().ru, "Китакюсю");
        assert_eq!(lookup("arhangels_pr", "", "").unwrap().ru, "Архангельск");
        assert!(lookup("fictional_001", "", "").is_none());
    }
}
