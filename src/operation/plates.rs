//! Editable plate masks. Only this module emits SCS layout commands.
use super::*;
use std::fmt::Write;
pub struct Style {
    pub id: &'static str,
    pub code: &'static str,
    truck: &'static str,
    trailer: &'static str,
    pub mod_only: bool,
}

const fn template(
    id: &'static str,
    code: &'static str,
    truck: &'static str,
    trailer: &'static str,
    mod_only: bool,
) -> Style {
    Style {
        id,
        code,
        truck,
        trailer,
        mod_only,
    }
}
// Input masks for the editor, not an exhaustive list of legal registration series.
// A means a Latin letter and 0 means a digit. Region numbers are handled separately.
const RU_TRUCK: &str = "A000AA";
const RU_TRAILER: &str = "AA0000";
pub const EUROPE: &[Style] = &[
    template("russia", "RU", RU_TRUCK, RU_TRAILER, false),
    template("kazakhstan", "KZ", "000AAA", "00 AAA", true),
    template("belarus", "BY", "AA 0000", "A 0000 A", true),
    template("germany", "DE", "AA AA 0000", "AA AA 0000", false),
    template("france", "FR", "AA-000-AA", "AA-000-AA", false),
    template("poland", "PL", "AA 00000", "AA 00000", false),
    template("italy", "IT", "AA 000AA", "AA 000AA", false),
    template("uk", "GB", "AA00 AAA", "AA00 AAA", false),
    template("netherlands", "NL", "AA-000-A", "AA-00-AA", false),
    template("spain", "ES", "0000 AAA", "A 0000 AAA", false),
    template("austria", "AT", "AA 00 AAA", "AA 00 AAA", false),
    template("czech", "CZ", "0A0 0000", "0A0 0000", false),
    template("sweden", "SE", "AAA 000", "AAA 000", false),
    template("finland", "FI", "AAA-000", "AAA-000", false),
    template("norway", "NO", "AA 00000", "AA 0000", false),
    template("switzerland", "CH", "AA 000000", "AA 000000", false),
    template("denmark", "DK", "AA 00 000", "AA 00 00", false),
    template("belgium", "BE", "0 AAA-000", "A AAA-000", false),
    template("albania", "AL", "AA 000 AA", "AA 000 AA", false),
    template("bosnia", "BA", "A00-A-000", "A00-A-000", false),
    template("bulgaria", "BG", "AA 0000 AA", "AA 0000 AA", false),
    template("croatia", "HR", "AA 0000-AA", "AA 0000-AA", false),
    template("estonia", "EE", "000 AAA", "000 AAA", false),
    template("greece", "GR", "AAA 0000", "A 00000", false),
    template("hungary", "HU", "AAA-000", "AAA-000", false),
    template("iceland", "IS", "AA 000", "AA 000", false),
    template("kosovo", "XK", "00 000-AA", "00 000-AA", false),
    template("latvia", "LV", "AA-0000", "A-0000", false),
    template("lithuania", "LT", "AAA 000", "AA 000", false),
    template("luxembourg", "LU", "AA 0000", "AA 0000", false),
    template("macedonia", "MK", "AA 0000 AA", "AA 0000 AA", false),
    template("montenegro", "ME", "AA AA000", "AA 000AA", false),
    template("portugal", "PT", "AA-00-AA", "A-00000", false),
    template("romania", "RO", "AA 00 AAA", "AA 00 AAA", false),
    template("serbia", "RS", "AA 000-AA", "AA-000 AA", false),
    template("slovakia", "SK", "AA 000AA", "AA 000AA", false),
    template("slovenia", "SI", "AA 000-AA", "AA 000-AA", false),
    template("turkey", "TR", "00 AA 000", "00 AA 000", false),
    template("ukraine", "UA", "AA 0000 AA", "AA 0000 AA", true),
    template("ireland", "IE", "000-A-0000", "000-A-0000", true),
    template("moldova", "MD", "AAA 000", "AAA 000", true),
];
pub const USA: &[Style] = &[
    template("arizona", "AZ", "AA00000", "AA-00000", false),
    template("arkansas", "AR", "00 000", "000000", false),
    template("california", "CA", "AA00000", "0AA0000", false),
    template("colorado", "CO", "AAA000", "AAA-000", false),
    template("idaho", "ID", "AA 0000", "0000AA", false),
    template("illinois", "IL", "A0000000", "000 000", false),
    template("iowa", "IA", "AA0000", "AA 0000", false),
    template("kansas", "KS", "000000", "000000", false),
    template("louisiana", "LA", "A000000", "A000000", false),
    template("missouri", "MO", "00A A0A", "00A 0AA", false),
    template("montana", "MT", "AA00000", "AA00000", false),
    template("nebraska", "NE", "00-A000", "00000", false),
    template("nevada", "NV", "00000 A", "00000", false),
    template("new_mexico", "NM", "A-0000", "0000 A", false),
    template("oklahoma", "OK", "AA000", "00-AAAA", false),
    template("oregon", "OR", "AA00000", "00000", false),
    template("south_dakota", "SD", "00000", "00000A", false),
    template("texas", "TX", "A00-0000", "000A-000", false),
    template("utah", "UT", "AA00000", "000000A", false),
    template("washington", "WA", "00000AA", "00000AA", false),
    template("wyoming", "WY", "A-00000", "A 00000", false),
    template("alabama", "AL", "AA00000", "AA00000", true),
    template("alaska", "AK", "AAA000", "AAA000", true),
    template("connecticut", "CT", "AA-00000", "AA-00000", true),
    template("delaware", "DE", "A000000", "A000000", true),
    template("florida", "FL", "AAA A00", "AAA A00", true),
    template("georgia", "GA", "AAA0000", "AAA0000", true),
    template("hawaii", "HI", "AAA 000", "AAA 000", true),
    template("indiana", "IN", "0000000", "0000000", true),
    template("kentucky", "KY", "AAA000", "AAA000", true),
    template("maine", "ME", "0000 AA", "0000 AA", true),
    template("maryland", "MD", "0AA0000", "0AA0000", true),
    template("massachusetts", "MA", "0AAA00", "0AAA00", true),
    template("michigan", "MI", "AAA 0000", "AAA 0000", true),
    template("minnesota", "MN", "AAA-000", "AAA-000", true),
    template("mississippi", "MS", "AAA 000", "AAA 000", true),
    template("new_hampshire", "NH", "000 0000", "000 0000", true),
    template("new_jersey", "NJ", "A00-AAA", "A00-AAA", true),
    template("new_york", "NY", "AAA-0000", "AAA-0000", true),
    template("north_carolina", "NC", "AAA-0000", "AAA-0000", true),
    template("north_dakota", "ND", "000 AAA", "000 AAA", true),
    template("ohio", "OH", "AAA 0000", "AAA 0000", true),
    template("pennsylvania", "PA", "AAA-0000", "AAA-0000", true),
    template("rhode_island", "RI", "AA-000", "AA-000", true),
    template("south_carolina", "SC", "AAA 000", "AAA 000", true),
    template("tennessee", "TN", "AAA-0000", "AAA-0000", true),
    template("vermont", "VT", "AAA 000", "AAA 000", true),
    template("virginia", "VA", "AAA-0000", "AAA-0000", true),
    template("west_virginia", "WV", "0AA 000", "0AA 000", true),
    template("wisconsin", "WI", "AAA-0000", "AAA-0000", true),
];
pub fn catalog(game: Game) -> &'static [Style] {
    if game == Game::Ats { USA } else { EUROPE }
}
pub fn style(game: Game, id: &str) -> Option<&'static Style> {
    catalog(game).iter().find(|s| s.id == id)
}

// RGB stripes in display order. SCS material colours use ABGR.
pub const FLAGS: &[(&str, bool, &[u32])] = &[
    ("russia", false, &[0xffffff, 0x0039a6, 0xd52b1e]),
    ("germany", false, &[0x000000, 0xdd0000, 0xffce00]),
    ("france", true, &[0x002395, 0xffffff, 0xed2939]),
    ("italy", true, &[0x009246, 0xffffff, 0xce2b37]),
    ("netherlands", false, &[0xae1c28, 0xffffff, 0x21468b]),
    ("poland", false, &[0xffffff, 0xdc143c]),
    ("ukraine", false, &[0x0057b7, 0xffd700]),
    ("belgium", true, &[0x000000, 0xfdda24, 0xef3340]),
    ("austria", false, &[0xed2939, 0xffffff, 0xed2939]),
    ("hungary", false, &[0xce2939, 0xffffff, 0x477050]),
    ("romania", true, &[0x002b7f, 0xfcd116, 0xce1126]),
    ("bulgaria", false, &[0xffffff, 0x00966e, 0xd62612]),
    ("estonia", false, &[0x0072ce, 0x000000, 0xffffff]),
    ("lithuania", false, &[0xfdb913, 0x006a44, 0xc1272d]),
    ("ireland", true, &[0x169b62, 0xffffff, 0xff883e]),
];
fn flag_markup(id: &str) -> Option<String> {
    let (_, vertical, colors) = FLAGS.iter().find(|f| f.0 == id)?;
    let mut s = String::new();
    let h = if *vertical { 12 } else { 12 / colors.len() };
    let w = if *vertical { 18 / colors.len() } else { 18 };
    for (i, c) in colors.iter().enumerate() {
        if i > 0 && !vertical {
            write!(s, "<offset hshift=-18 vshift={h}>").ok()?;
        }
        write!(
            s,
            "<img src=/material/ui/white.mat color=FF{:06X} width={w} height={h}>",
            c.swap_bytes() >> 8
        )
        .ok()?;
    }
    write!(s, "<offset hshift=4 vshift={}>", h as i32 - 12).ok()?;
    Some(s)
}

pub const RU_SERIES: &str = "АВЕКМНОРСТУХ";
pub const RU_ALPHABET: &str = "АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯ";
const LATIN_SERIES: &str = "ABEKMHOPCTYX";

// The stock Russian layout uses Latin glyphs that look like Russian letters.
pub fn normalize(s: &str) -> String {
    s.to_uppercase()
        .chars()
        .map(|c| {
            if c == 'І' {
                return 'I';
            }
            if c.is_ascii() {
                return c;
            }
            RU_SERIES
                .chars()
                .zip(LATIN_SERIES.chars())
                .find_map(|(ru, lat)| (c == ru).then_some(lat))
                .unwrap_or(c)
        })
        .collect()
}

pub fn russian_letters(s: &str) -> String {
    s.to_uppercase()
        .chars()
        .map(|c| {
            LATIN_SERIES
                .chars()
                .zip(RU_SERIES.chars())
                .find_map(|(lat, ru)| (c == lat).then_some(ru))
                .unwrap_or(c)
        })
        .collect()
}

// Read Cyrillic both as UTF-8 and as SII byte escapes. Never expand
// escaped punctuation into quotes, layout tags or control characters.
fn decode_letters(raw: &str) -> std::borrow::Cow<'_, str> {
    if !raw.contains("\\x") {
        return raw.into();
    }
    let mut rest = raw;
    let mut result = String::with_capacity(raw.len());
    while let Some((before, tail)) = rest.split_once("\\x") {
        result.push_str(before);
        if let Some(pair) = tail.get(..6)
            && pair.is_ascii()
            && &pair[2..4] == "\\x"
            && let (Ok(a), Ok(b)) = (
                u8::from_str_radix(&pair[..2], 16),
                u8::from_str_radix(&pair[4..], 16),
            )
            && let Ok(c) = std::str::from_utf8(&[a, b])
            && c.chars().count() == 1
            && RU_ALPHABET.contains(&c.to_uppercase())
        {
            result.push_str(c);
            rest = &tail[6..];
        } else {
            result.push_str("\\x");
            rest = tail;
        }
    }
    result.push_str(rest);
    result.into()
}

fn plain_text(raw: &str) -> String {
    let mut tag = false;
    raw.chars()
        .filter(|c| match c {
            '<' => {
                tag = true;
                false
            }
            '>' => {
                tag = false;
                false
            }
            _ => !tag,
        })
        .collect()
}
fn strip_flag(raw: &str) -> (&str, &str) {
    if raw.starts_with("<img src=/material/ui/white.mat") {
        for (code, _, _) in FLAGS {
            if let Some(rest) = flag_markup(code).and_then(|s| raw.strip_prefix(&s)) {
                return (code, rest);
            }
        }
    }
    ("", raw)
}
fn readable(s: &str) -> String {
    plain_text(&s.replace(
        "<offset hshift=4 vshift=-5><img src=/material/ui/lp/germany/",
        " <img src=/material/ui/lp/germany/",
    ))
}
fn russian_region(s: &str) -> bool {
    (2..=3).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
}

// Keep Latin words intact if the number contains letters outside the Russian series.
pub fn russian_caption(text: &str) -> String {
    if text
        .chars()
        .any(|c| c.is_ascii_alphabetic() && !LATIN_SERIES.contains(c))
    {
        text.to_owned()
    } else {
        russian_letters(text)
    }
}

// Additional glyphs in the stock ETS2 russia.font are D, space and digits.
pub fn missing_russian_glyphs(text: &str) -> String {
    let mut missing = String::new();
    for c in normalize(text).chars() {
        if !c.is_ascii_digit()
            && !LATIN_SERIES.contains(c)
            && !matches!(c, ' ' | 'D')
            && !missing.contains(c)
        {
            missing.push(c);
        }
    }
    missing
}

pub fn needs_letter_fix(value: &str) -> bool {
    value
        .trim_matches('"')
        .strip_suffix("|russia")
        .is_some_and(|s| {
            decode_letters(&plain_text(s))
                .to_uppercase()
                .chars()
                .any(|c| RU_SERIES.contains(c))
        })
}

fn russian_columns(raw: &str) -> Option<(String, String)> {
    let (number, region) = raw.split_once("<ret>")?;
    let code = readable(region).trim().to_owned();
    russian_region(&code).then(|| (readable(number).trim().to_uppercase(), code))
}

pub fn display(value: &str) -> String {
    let raw = value.trim_matches('"');
    let Some((s, id)) = raw.rsplit_once('|') else {
        return plain_text(raw);
    };
    let (flag, s) = strip_flag(s);
    let mut text = readable(&s.replace("<ret>", " ")).trim().to_owned();
    if id == "russia" {
        text = russian_caption(&decode_letters(&text));
    }
    if id == "france"
        && let Some((_, tail)) = s.split_once("/lp/france/")
        && let Some((dept, _)) = tail.split_once(".mat")
        && dept.len() == 2
    {
        text = format!(
            "{} {}",
            text.trim_end_matches('.'),
            dept.to_ascii_uppercase()
        );
    }
    if let Some(style) = style(Game::Ets2, flag) {
        text = format!("[{}] {text}", style.code);
    }
    format!("{text} · {id}")
}

#[derive(Clone, Default, Debug)]
pub struct Plate {
    pub country: String,
    pub text: String,
    pub region: String,
    pub flag: String,
    pub custom: bool,
}

impl Plate {
    pub fn free(id: &str, text: &str) -> Self {
        Self {
            country: id.into(),
            text: text.into(),
            custom: true,
            ..Self::default()
        }
    }
    pub fn mask(&self, game: Game, trailer: bool) -> &'static str {
        style(game, &self.country).map_or("", |s| if trailer { s.trailer } else { s.truck })
    }
    pub fn needs_mod(&self, game: Game) -> bool {
        style(game, &self.country).is_none_or(|s| s.mod_only)
    }
    pub fn flag_allowed(&self, game: Game) -> bool {
        game == Game::Ets2
            && !matches!(
                self.country.as_str(),
                "russia" | "kazakhstan" | "belarus" | "france" | "germany" | "switzerland"
            )
    }
    pub fn with_country(game: Game, id: &str) -> Self {
        Self {
            country: id.into(),
            custom: style(game, id).is_none(),
            ..Self::default()
        }
    }
    pub fn read(game: Game, trailer: bool, value: &str) -> Self {
        let Some((mut raw, id)) = value.rsplit_once('|') else {
            return Self::with_country(game, catalog(game)[0].id);
        };
        let mut p = Self::with_country(game, id);
        if p.flag_allowed(game) {
            let (flag, rest) = strip_flag(raw);
            p.flag = flag.into();
            raw = rest;
        }
        let russian = game == Game::Ets2 && id == "russia";
        let decoded = if russian {
            decode_letters(raw)
        } else {
            raw.into()
        };
        let raw = decoded.as_ref();
        // The region column is unambiguous even on custom plates. Preserve
        // separators in the main text when only the region is edited.
        if russian && let Some((number, region)) = russian_columns(raw) {
            p.text = number;
            p.region = region;
            p.custom = p.formatted(game, trailer).ok().as_ref() != Some(&p.text);
            return p;
        }
        let plain = readable(raw);
        if russian {
            // A custom plate without a region has no <ret> column. Its trailing
            // digits belong to the text even when it resembles a standard plate.
            p.text = plain.trim().to_uppercase();
            p.custom = true;
            return p;
        }
        let mut text = normalize(plain.trim());
        let len = match id {
            "belarus" => 6,
            "kazakhstan" => {
                if trailer {
                    5
                } else {
                    6
                }
            }
            _ => 0,
        };
        if len > 0 && text.is_ascii() {
            let mut flat: String = text.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
            if flat.len() > len {
                p.region = flat.split_off(len);
                text = flat;
            }
        } else if id == "france"
            && let Some((_, tail)) = raw.split_once("/lp/france/")
            && let Some((dept, _)) = tail.split_once(".mat")
        {
            p.region = dept.to_uppercase();
            text = text.trim_end_matches('.').into();
        }
        p.text = text;
        if !p.custom {
            if let Ok(t) = p.formatted(game, trailer) {
                p.text = t;
            } else {
                p.custom = true;
                p.region.clear();
                p.text = normalize(plain_text(raw).trim());
            }
        }
        p
    }

    pub fn formatted(&self, game: Game, trailer: bool) -> Result<String> {
        let russian = game == Game::Ets2 && self.country == "russia";
        if russian && self.custom {
            let text = self.text.trim().to_uppercase();
            let allowed = |c: char| c.is_ascii_alphanumeric() || RU_ALPHABET.contains(c);
            ensure!(
                text.chars().count() <= 12
                    && text.chars().any(allowed)
                    && text.chars().all(|c| allowed(c) || matches!(c, ' ' | '-')),
                "lpRuTextError"
            );
            ensure!(
                self.region.is_empty() || russian_region(&self.region),
                "lpRegionError"
            );
            return Ok(normalize(&text));
        }
        let text = normalize(self.text.trim());
        if russian {
            ensure!(text.is_ascii(), "lpRussian");
        }
        ensure!(
            text.len() <= 16
                && text.bytes().any(|c| c.is_ascii_alphanumeric())
                && text
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b" -".contains(&b)),
            "plate"
        );
        if self.custom {
            ensure!(text.len() <= 12, "plate");
            return Ok(text);
        }
        if self.country == "germany" {
            let fields = text
                .split([' ', '-'])
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>();
            if let [prefix, letters, numbers] = fields.as_slice() {
                ensure!(
                    prefix.len() <= 3
                        && letters.len() <= 2
                        && numbers.len() <= 4
                        && prefix
                            .bytes()
                            .chain(letters.bytes())
                            .all(|b| b.is_ascii_uppercase())
                        && numbers.bytes().all(|b| b.is_ascii_digit()),
                    "lpPattern"
                );
                return Ok(fields.join(" "));
            }
        }
        let mask = self.mask(game, trailer);
        let compact: String = text.chars().filter(char::is_ascii_alphanumeric).collect();
        let mut chars = compact.chars();
        let mut out = String::new();
        for m in mask.chars() {
            if m == ' ' || m == '-' {
                out.push(m);
                continue;
            }
            let c = chars.next().context("lpPattern")?;
            ensure!(
                if m == '0' {
                    c.is_ascii_digit()
                } else {
                    c.is_ascii_uppercase()
                },
                "lpPattern"
            );
            if self.country == "russia" && m == 'A' {
                ensure!(LATIN_SERIES.contains(c), "lpRussian");
            }
            out.push(c);
        }
        ensure!(chars.next().is_none(), "lpPattern");
        let reg = self.region.as_str();
        let digits = reg.bytes().all(|b| b.is_ascii_digit());
        let valid = match self.country.as_str() {
            "russia" => russian_region(reg),
            "kazakhstan" => digits && reg.len() == 2,
            "belarus" => digits && reg.len() == 1,
            "france" => {
                reg.is_empty()
                    || matches!(reg, "2A" | "2B")
                    || reg.len() == 2
                        && reg
                            .parse::<u8>()
                            .is_ok_and(|n| (1..=95).contains(&n) && n != 20)
                        && digits
            }
            _ => reg.is_empty(),
        };
        ensure!(valid, "lpRegionError");
        Ok(out)
    }

    pub fn encode(&self, game: Game, trailer: bool, seen: bool) -> Result<String> {
        let id = self.country.as_str();
        ensure!(
            !id.is_empty()
                && id.len() <= 32
                && id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b == b'_' || b.is_ascii_digit())
                && (style(game, id).is_some() || seen),
            "country"
        );
        let text = self.formatted(game, trailer)?;
        let reg = &self.region;
        let mut body = if game == Game::Ets2 && id == "russia" && !reg.is_empty() {
            format!(
                "<font xscale=0.8 yscale=0.8><align right=96>{text}</align>\
                 <ret><align left=104><sup>{reg}</sup></align></font>"
            )
        } else if self.custom {
            text
        } else {
            match id {
                "belarus" => format!("{text}-{reg}"),
                "kazakhstan" => {
                    format!("<align right=114>{text}</align><ret><align left=105>{reg}</align>")
                }
                "germany" => text.replacen(
                    ' ',
                    "<offset hshift=4 vshift=-5><img src=/material/ui/lp/germany/b.mat \
                     color=FFFFFFFF><offset hshift=4 vshift=5>",
                    1,
                ),
                "france" if !reg.is_empty() => format!(
                    "{text}.<offset hshift=5 vshift=-5><img src=/material/ui/lp/france/{}.mat \
                     color=FFFFFFFF width=16 height=34>",
                    reg.to_ascii_lowercase()
                ),
                _ => text,
            }
        };
        if !self.flag.is_empty() {
            ensure!(self.flag_allowed(game) && body.len() <= 9, "lpFlagError");
            body.insert_str(0, &flag_markup(&self.flag).context("lpFlagError")?);
        }
        Ok(format!("\"{body}|{id}\""))
    }
}
