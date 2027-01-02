use super::*;
use truck_save_studio::operation::number;

pub(super) fn field(t: &Tr, key: &str) -> String {
    let (base, index) = key.split_once('[').map_or((key, None), |(name, i)| {
        (name, i.trim_end_matches(']').parse::<usize>().ok())
    });
    let bare = base.strip_suffix("_unfixable").unwrap_or(base);
    let title = match bare {
        "version" => t("profileVersion"),
        "wheels_wear" if index.is_none() => t("wheelCount"),
        _ if t(bare) != "?" => t(bare),
        _ if bare.contains("wear") => t("wear"),
        _ => key,
    };
    let mut result = title.to_owned();
    if let Some(i) = index {
        result.push_str(&format!(" №{}", i.saturating_add(1)))
    }
    if bare != base {
        result = format!("{} · {result}", t("unfixable"));
    }
    result
}
pub(super) fn value(t: &Tr, key: &str, v: &str) -> String {
    if key == "license_plate" {
        let text = truck_save_studio::operation::plates::display(v);
        if let Some((number, id)) = text.rsplit_once(" · ") {
            let state = t(&format!("state.{id}"));
            let region = if state == "?" { country(t, id) } else { state };
            return format!("{number} · {region}");
        }
        return text;
    }
    if key == "adr"
        && let Ok(mask) = v.parse::<u32>()
    {
        return format!("{} / 6", (mask & 63).count_ones());
    }
    if matches!(
        key,
        "long_dist" | "heavy" | "fragile" | "urgent" | "mechanical"
    ) && v.parse::<u32>().is_ok_and(|n| n <= 6)
    {
        return format!("{v} / 6");
    }
    if (key == "fuel_relative"
        || key.contains("wear") && (!key.starts_with("wheels_wear") || key.contains('[')))
        && let Ok(n) = number(v)
    {
        return format!("{:.1} %", n * 100.);
    }
    if key == "total_transported_weight"
        && let Ok(kg) = number(v)
    {
        return format!("{kg} {}", t("kg"));
    }
    if matches!(
        key,
        "odometer"
            | "integrity_odometer"
            | "trip_distance_km"
            | "cached_distance"
            | "cargo_mass"
            | "acc_distance_free"
            | "acc_distance_on_job"
            | "total_driven_distance_km"
    ) && let Ok(n) = number(v)
    {
        let digits = if v.starts_with('&') {
            format!("{n:.1}")
        } else {
            v.to_owned()
        };
        return format!(
            "{digits} {}",
            t(if key == "cargo_mass" { "kg" } else { "km" })
        );
    }
    v.trim_matches('"').to_owned()
}
pub(super) fn property(ui: &mut Ui, t: &Tr, key: &str, raw: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.weak(field(t, key)).on_hover_text(key);
        ui.label(value(t, key, raw)).on_hover_text(raw);
    });
}
pub(super) fn skipped(t: &Tr, s: &str) -> String {
    s.split(" • ")
        .map(|k| {
            if k == "*_wear_unfixable" {
                t("unfixable").into()
            } else {
                field(t, k)
            }
        })
        .collect::<Vec<_>>()
        .join(" • ")
}
pub(super) fn feedback(t: &Tr, s: &str) -> &'static str {
    let key = match s.split(": ").next().unwrap_or_default() {
        "schema" | "array" | "ownership" | "unit" | "player" | "field" | "skills" | "wear"
        | "config" | "uset" | "float" | "array length" | "array index" | "array count"
        | "SII • EOF" => "schema",
        "No changes" => "nochange",
        "Game running" => "offline",
        "mods" => "unsupportedParts",
        "Damaged backup" | "Backup mismatch" | "Backup verification" => "damaged",
        "Stale plan" | "Stale metadata" | "File changed" | "Source changed" => "changed",
        "Unknown format" => "unknownFormat",
        "plate" => "invalidPlate",
        "country" => "noCountry",
        "range" | "skill range" | "odometer" | "fuel" | "xp" | "money" | "volume" => "badValue",
        "Unsafe path" | "Reparse point" => "unsafe",
        "trailerLogMissing" | "garageLogMissing" | "garageRecent" | "updateInvalid"
        | "updateInstallError" | "updateRestoreError" | "roadInstall" | "roadFormat"
        | "roadMap" | "explorerFailed" | "editorFailed" | "noPlus" | "tBad" | "lpPattern"
        | "lpRegionError" | "lpRussian" | "lpRuTextError" | "lpFlagError" | "pFormat"
        | "pGarageError" | "pChain" | "tMismatch" | "tShared" | "tLayout" | "mapMismatch"
        | "decoderIntegrity" | "decoderFailed" | "extension" | "invalidText" | "decoderStart"
        | "copyExists" | "exportType" | "manyLines" => s.split(": ").next().unwrap_or_default(),
        other if other.contains("timeout / output limit") => "timeout",
        other if other.starts_with("SII_Decrypt.exe") => "decoderFailed",
        other if other.contains("SII • line") => "invalidText",
        other if other.contains("128 MiB") => "fileLimit",
        _ if s.contains("os error 32") => "lock",
        _ if s.contains("os error 2") || s.contains("os error 5") => "unsafe",
        _ => "failure",
    };
    t(key)
}
pub(super) fn country<'a>(t: &Tr, id: &'a str) -> &'a str {
    if id == "?" {
        return t("notfound");
    }
    let label = t(&format!(
        "country.{}",
        id.trim_matches('"').trim_start_matches("country.")
    ));
    if label == "?" { id } else { label }
}
