//! Replace selected accessory groups on an existing owned vehicle.
//! Never import a donor's vehicle, driver, job, trailer definition or garage.
use super::*;
pub mod purchase;
use std::{
    collections::{BTreeSet, HashMap},
    fmt::Write,
    ops::Range,
};

pub const OP: &str = "tuning";
pub const SECTIONS: &[&str] = &[
    "engine",
    "transmission",
    "tCabin",
    "tChassis",
    "tBody",
    "tInterior",
    "tCabItems",
    "tPaint",
    "tTyres",
    "tWheels",
    "tLights",
    "tTrim",
    "tExterior",
    "tPlates",
];
const BAD: &str = "tBad";
const LAYOUT: &str = "tLayout";

struct Part<'a> {
    unit: &'a Unit,
    group: &'static str,
    path: &'a str,
}
fn classify<'a>(d: &'a Document, a: &'a Unit, v: &Vehicle) -> Result<Part<'a>> {
    let path = plain(d.find_field(a, "data_path").context(BAD)?);
    ensure!(
        path.len() <= 1024
            && path.ends_with(".sii")
            && !path.contains("..")
            && !path.contains(['\\', '"', ':']),
        BAD
    );
    let pieces: Vec<_> = path
        .strip_prefix("/def/vehicle/")
        .context(BAD)?
        .split('/')
        .collect();
    let group = match pieces.as_slice() {
        [root, model, slot, tail @ ..]
            if matches!(*root, "truck" | "trailer_owned" | "trailer") =>
        {
            ensure!(
                (*root != "truck") == v.trailer && model.eq_ignore_ascii_case(&v.model),
                "tMismatch"
            );
            match *slot {
                "data.sii" => "",
                "engine" if !v.trailer => "engine",
                "transmission" if !v.trailer => "transmission",
                "cabin" if !v.trailer => "tCabin",
                "chassis" => "tChassis",
                "body" if v.trailer => "tBody",
                "interior" if !v.trailer => "tInterior",
                "paint_job" => "tPaint",
                "head_light" | "headlight" => "tLights",
                "nameplate" => "tTrim",
                slot if slot.contains("badge") => "tTrim",
                "accessory" => addon(tail.first().copied().context(BAD)?, &a.kind),
                _ => "",
            }
        }
        _ if a.kind == "vehicle_wheel_accessory" => {
            if pieces
                .iter()
                .any(|s| s.ends_with("_tire") || s.ends_with("_tyre") || *s == "tire")
            {
                "tTyres"
            } else {
                "tWheels"
            }
        }
        _ if a.kind == "vehicle_paint_job_accessory" => "tPaint",
        _ => "",
    };
    Ok(Part {
        unit: a,
        group,
        path,
    })
}
fn addon(slot: &str, kind: &str) -> &'static str {
    if kind == "vehicle_drv_plate_accessory" && slot.contains("plate") {
        return "tPlates";
    }
    if slot.starts_with("toy")
        || slot.starts_with("int_")
        || matches!(
            slot,
            "steering_w"
                | "curtain"
                | "curtains"
                | "seat"
                | "codrv_seat"
                | "carpet"
                | "set_cuphold"
                | "seats"
                | "floor_mat"
                | "dashboard"
                | "table"
                | "gps"
                | "pillow"
                | "bed"
                | "dashbrd"
                | "shelf"
                | "interior"
        )
    {
        "tCabItems"
    } else if slot.contains("light")
        || slot.contains("lamp")
        || slot.contains("flare")
        || matches!(slot, "beacon" | "markers" | "led" | "strobe")
    {
        "tLights"
    } else if slot.contains("badge") || slot.contains("logo") {
        "tTrim"
    } else {
        "tExterior"
    }
}
fn parts<'a>(d: &'a Document, v: &Vehicle) -> Result<Vec<Part<'a>>> {
    let u = d.find_unit(&v.id).context(BAD)?;
    ensure!(u.kind == if v.trailer { "trailer" } else { "vehicle" }, BAD);
    let ids = d.array(u, "accessories").context(BAD)?;
    ensure!(ids.len() <= 2048 && !v.model.is_empty(), BAD);
    let mut seen = HashSet::new();
    ids.into_iter()
        .map(|id| {
            ensure!(seen.insert(id), BAD);
            classify(d, d.find_unit(id).context(BAD)?, v)
        })
        .collect()
}
pub fn sections(save: &Save, v: &Vehicle) -> Result<BTreeMap<&'static str, usize>> {
    let mut out = BTreeMap::new();
    for p in parts(&save.file.doc, v)? {
        if !p.group.is_empty() {
            *out.entry(p.group).or_default() += 1;
        }
    }
    Ok(out)
}
fn owned<'a>(s: &'a Save, id: &str) -> Result<&'a Vehicle> {
    let v = s
        .vehicles
        .iter()
        .find(|v| v.id == id && v.owned)
        .context("ownership")?;
    let d = &s.file.doc;
    let player = d.one("player").context("player")?;
    ensure!(
        d.array(player, if v.trailer { "trailers" } else { "trucks" })?
            .iter()
            .filter(|&&x| x == id)
            .count()
            == 1,
        "ownership"
    );
    Ok(v)
}
fn validate(d: &Document, p: &Part<'_>) -> Result<()> {
    let a = p.unit;
    ensure!(
        matches!(
            a.kind.as_str(),
            "vehicle_accessory"
                | "vehicle_addon_accessory"
                | "vehicle_wheel_accessory"
                | "vehicle_paint_job_accessory"
                | "vehicle_drv_plate_accessory"
        ),
        BAD
    );
    ensure!(a.span.len() <= 256 * 1024, BAD);
    for (_, value) in d.values(a) {
        ensure!(
            !value.starts_with("_nameless.") && d.find_unit(value).is_none(),
            BAD
        );
    }
    if d.find_field(a, "slot_name").is_some() || d.find_field(a, "slot_hookup").is_some() {
        ensure!(
            d.array(a, "slot_name").context(BAD)?.len()
                == d.array(a, "slot_hookup").context(BAD)?.len(),
            BAD
        );
    }
    Ok(())
}
fn layout<'a>(d: &'a Document, u: &'a Unit) -> Result<Vec<&'a str>> {
    let id = d.find_field(u, "trailer_definition").context(LAYOUT)?;
    if let Some(def) = d.find_unit(id) {
        ensure!(
            def.kind == "trailer_def" && d.find_field(def, "source_name").is_some(),
            LAYOUT
        );
        return Ok(
            ["source_name", "body_type", "chain_type", "axles", "length"]
                .map(|k| d.find_field(def, k).unwrap_or(""))
                .to_vec(),
        );
    }
    ensure!(!id.starts_with("_nameless.") && id != "null", LAYOUT);
    Ok(vec![id])
}
fn wheel_layout<'a>(d: &'a Document, p: &'a [Part<'a>], group: &str) -> Vec<(&'a str, &'a str)> {
    let mut result = p
        .iter()
        .filter(|p| p.group == group && !p.path.split('/').any(|s| s.ends_with("_cover")))
        .map(|p| {
            let side = p.path.rsplit('/').nth(1).unwrap_or_default();
            (side, d.find_field(p.unit, "offset").unwrap_or("0"))
        })
        .collect::<Vec<_>>();
    result.sort_unstable();
    result
}
fn details(d: &Document, p: &Part<'_>) -> String {
    let mut s = p.path.to_string();
    for (key, val) in d.values(p.unit) {
        if !matches!(key, "refund" | "data_path") {
            let _ = write!(s, "  {key}={val}");
        }
    }
    s
}
fn group_summary(d: &Document, parts: &[Part<'_>], group: &str) -> String {
    parts
        .iter()
        .filter(|p| p.group == group)
        .map(|p| details(d, p))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn plan(
    target: &Save,
    id: &str,
    source: &Save,
    from: &str,
    selected: &BTreeSet<String>,
) -> Result<ChangePlan> {
    ensure!(
        source.game == target.game && source.version == target.version && source.supported(),
        "tMismatch"
    );
    ensure!(
        target.file.path != source.file.path || id != from,
        "tMismatch"
    );
    let mut plan = target.begin(OP)?;
    let v = owned(target, id)?;
    let src = owned(source, from)?;
    ensure!(
        v.trailer == src.trailer && !v.model.is_empty() && v.model == src.model,
        "tMismatch"
    );
    let d = &target.file.doc;
    let sd = &source.file.doc;
    let u = d.find_unit(id).context(BAD)?;
    let su = sd.find_unit(from).context(BAD)?;
    let old = parts(d, v)?;
    let new = parts(sd, src)?;
    ensure!(
        !selected.is_empty()
            && selected
                .iter()
                .all(|k| SECTIONS.contains(&k.as_str()) && new.iter().any(|p| p.group == k)),
        BAD
    );
    let mut changed = BTreeSet::new();
    for &key in SECTIONS {
        if !selected.contains(key) {
            continue;
        }
        let before = group_summary(d, &old, key);
        let after = group_summary(sd, &new, key);
        if before == after {
            continue;
        }
        if matches!(key, "tChassis" | "tTyres" | "tWheels") {
            ensure!(
                d.find_field(u, "wheels_wear") == sd.find_field(su, "wheels_wear"),
                LAYOUT
            );
            ensure!(
                wheel_layout(d, &old, "tTyres") == wheel_layout(sd, &new, "tTyres"),
                LAYOUT
            );
            if key == "tWheels" {
                ensure!(
                    wheel_layout(d, &old, key) == wheel_layout(sd, &new, key),
                    LAYOUT
                );
            }
        }
        if v.trailer && matches!(key, "tChassis" | "tBody") {
            ensure!(
                layout(d, u)? == layout(sd, su)?
                    && [
                        d.find_field(u, "slave_trailer"),
                        sd.find_field(su, "slave_trailer")
                    ]
                    .iter()
                    .all(|s| matches!(s, None | Some("null"))),
                LAYOUT
            );
        }
        plan.change(u, key, &before, &after);
        changed.insert(key);
    }
    ensure!(!changed.is_empty(), "No changes");
    track_source(&mut plan, target, source, from)?;
    plan.bytes = Arc::new(rebuild(d, u, &old, sd, &new, &changed)?);
    Ok(plan)
}

fn track_source(plan: &mut ChangePlan, target: &Save, source: &Save, from: &str) -> Result<()> {
    ensure!(
        source.file.path != target.file.path || source.file.hash == target.file.hash,
        "Source changed"
    );
    plan.tuning_source = Some((source.file.path.clone(), from.to_owned()));
    plan.warnings.push("tCheck".into());
    if source.active_mods != target.active_mods || source.dependencies != target.dependencies {
        plan.warnings.push("tMods".into());
    }
    if source.file.path != target.file.path {
        plan.metadata.extend(
            std::iter::once(&source.file)
                .chain(source.info.iter())
                .chain(source.user.iter())
                .map(|f| (f.path.clone(), f.hash.clone())),
        );
    }
    Ok(())
}

fn full_line(raw: &str, span: Range<usize>) -> Range<usize> {
    let start = raw[..span.start].rfind('\n').map_or(0, |i| i + 1);
    let end = raw[span.end..]
        .find('\n')
        .map_or(raw.len(), |i| span.end + i + 1);
    if raw[start..span.start].trim().is_empty() && raw[span.end..end].trim().is_empty() {
        start..end
    } else {
        span
    }
}

fn rebuild(
    d: &Document,
    u: &Unit,
    old: &[Part<'_>],
    sd: &Document,
    new: &[Part<'_>],
    changed: &BTreeSet<&str>,
) -> Result<Vec<u8>> {
    let raw = std::str::from_utf8(d.serialize_sii())?;
    let nl = if raw.contains("\r\n") { "\r\n" } else { "\n" };
    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    let mut blocks = String::new();
    let mut group_ids: HashMap<&str, Vec<String>> = HashMap::new();
    let refs = d.references();
    for p in old.iter().filter(|p| changed.contains(p.group)) {
        validate(d, p)?;
        let links = refs.get(p.unit.id.as_str()).context(BAD)?;
        ensure!(
            links.len() == 1 && links[0].0 == u.id && links[0].1.starts_with("accessories["),
            "tShared"
        );
        edits.push((full_line(raw, p.unit.span.clone()), String::new()));
    }
    let mut inserted = Vec::new();
    for p in new.iter().filter(|p| changed.contains(p.group)) {
        validate(sd, p)?;
        let id = loop {
            let n = uuid::Uuid::new_v4().as_u128();
            let key = format!(
                "_nameless.{:04x}.{:04x}.{:04x}",
                n as u16,
                (n >> 16) as u16,
                (n >> 32) as u16
            );
            if d.find_unit(&key).is_none()
                && !refs.contains_key(key.as_str())
                && !inserted.contains(&key)
            {
                break key;
            }
        };
        write!(blocks, "{nl}{} : {id} {{{nl}", p.unit.kind)?;
        for (key, value) in sd.values(p.unit) {
            write!(blocks, " {key}: {value}{nl}")?;
        }
        blocks.push('}');
        ensure!(blocks.len() <= 8 << 20, BAD);
        group_ids.entry(p.group).or_default().push(id.clone());
        inserted.push(id);
    }
    drop(refs);
    let mut ids = Vec::new();
    for p in old {
        if !changed.contains(p.group) {
            ids.push(p.unit.id.clone());
        } else if let Some(group) = group_ids.remove(p.group) {
            ids.extend(group);
        }
    }
    for &key in SECTIONS {
        if let Some(group) = group_ids.remove(key) {
            ids.extend(group);
        }
    }
    ensure!(ids.len() <= 2048, BAD);
    for f in &u.fields {
        let k = &raw[f.key.clone()];
        if k == "accessories" {
            let mut array = ids.len().to_string();
            for (i, id) in ids.iter().enumerate() {
                write!(array, "{nl} accessories[{i}]: {id}")?;
            }
            edits.push((f.value.clone(), array));
        } else if k.starts_with("accessories[") {
            edits.push((full_line(raw, f.key.start..f.value.end), String::new()));
        }
    }
    let pos = raw[u.span.end..].find('\n').map_or(u.span.end, |n| {
        u.span.end + raw[u.span.end..u.span.end + n].trim_end_matches('\r').len()
    });
    edits.push((pos..pos, blocks));
    edits.sort_by_key(|(span, _)| span.start);
    let mut out = String::new();
    let mut cursor = 0;
    for (span, value) in edits {
        ensure!(span.start >= cursor, BAD);
        out.push_str(&raw[cursor..span.start]);
        out.push_str(&value);
        cursor = span.end;
    }
    out.push_str(&raw[cursor..]);
    ensure!(out.len() <= 128 << 20, "128 MiB");
    let verified = parse_sii(out)?;
    let check = verified.find_unit(&u.id).context(BAD)?;
    ensure!(verified.array(check, "accessories")? == ids, BAD);
    for (id, p) in inserted
        .iter()
        .zip(new.iter().filter(|p| changed.contains(p.group)))
    {
        let a = verified.find_unit(id).context(BAD)?;
        ensure!(
            a.kind == p.unit.kind && verified.values(a).eq(sd.values(p.unit)),
            BAD
        );
    }
    Ok(verified.into_bytes())
}
