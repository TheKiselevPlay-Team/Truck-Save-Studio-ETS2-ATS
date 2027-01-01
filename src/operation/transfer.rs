use super::{
    Arc, BTreeMap, ChangeItem, ChangePlan, Context, Game, Path, Result, digest, ensure, leaf, read,
};
const PREFS: &[&str] = &[
    "s_reverb_world",
    "s_reverb_cabin",
    "s_noise_aero",
    "s_noise_windows",
    "s_rumble_enabled",
    "s_reverse_enabled",
    "s_cb_radio_beep_enabled",
    "g_show_tutorial_hints",
    "g_mp_name_tags",
    "g_show_game_blockers",
    "g_show_game_elements",
];
const SOUND: &[&str] = &[
    "s_world_mute",
    "s_truck_engine_mute",
    "s_master_mute",
    "s_world_volume",
    "s_truck_engine_volume",
    "s_master_volume",
];
fn parse<'a>(s: &'a str, keys: &[&str]) -> Result<BTreeMap<&'a str, &'a str>> {
    let mut map = BTreeMap::new();
    for line in s.lines() {
        let mut parts = line.split_whitespace();
        if parts.next() != Some("uset") {
            continue;
        }
        let Some(key) = parts.next() else { continue };
        if !keys.contains(&key) {
            continue;
        }
        let raw = parts.next().context("uset")?;
        let v = raw
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .context("uset")?;
        ensure!(
            parts.next().is_none() && map.insert(key, v).is_none(),
            "uset"
        );
        if key.ends_with("_volume") {
            ensure!((0.0..=1.0).contains(&v.parse::<f32>()?), "volume");
        } else {
            ensure!(matches!(v, "0" | "1"), "uset");
        }
    }
    Ok(map)
}
pub fn preferences(game: Game, profile: &Path, source: &Path) -> Result<ChangePlan> {
    ensure!(
        profile
            .parent()
            .is_some_and(|p| matches!(leaf(p).as_str(), "profiles" | "steam_profiles")),
        "schema"
    );
    let name = leaf(source);
    let keys = match name.as_str() {
        "config.cfg" => PREFS,
        "config_local.cfg" => SOUND,
        _ => anyhow::bail!("config"),
    };
    let path = profile.join(&name);
    ensure!(source.canonicalize()? != path.canonicalize()?, "No changes");
    let input = read(source)?;
    let output = read(&path)?;
    let text = std::str::from_utf8(&output)?;
    let base = parse(text, keys)?;
    let values = parse(std::str::from_utf8(&input)?, keys)?;
    let mut changes = vec![];
    let mut skipped = vec![];
    let mut result = text.to_owned();
    let mut positions = vec![];
    for &key in keys {
        if let (Some(&v), Some(&old)) = (values.get(key), base.get(key)) {
            if v == old {
                continue;
            }
            let at = old.as_ptr() as usize - text.as_ptr() as usize;
            positions.push((at, old.len(), v));
            changes.push(ChangeItem {
                object_id: name.clone(),
                field: key.into(),
                old_value: old.into(),
                new_value: v.into(),
                reason: "clone".into(),
            });
        } else {
            skipped.push(key.to_owned());
        }
    }
    ensure!(!changes.is_empty(), "No changes");
    positions.sort_by_key(|a| std::cmp::Reverse(a.0));
    for (i, n, v) in positions {
        result.replace_range(i..i + n, v)
    }
    let verified = parse(&result, keys)?;
    ensure!(
        changes
            .iter()
            .all(|c| verified.get(c.field.as_str()).copied() == Some(c.new_value.as_str())),
        "uset"
    );
    Ok(ChangePlan {
        added_cities: vec![],
        map_source: None,
        tuning_source: None,
        road_archives: Vec::new(),
        operation_name: "clone".into(),
        changes,
        skipped,
        warnings: vec!["offline".into()],
        game,
        path,
        profile: profile.into(),
        hash: digest(&output),
        metadata: vec![(source.into(), digest(&input))],
        bytes: Arc::new(result.into_bytes()),
    })
}
