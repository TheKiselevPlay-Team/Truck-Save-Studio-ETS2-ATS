use anyhow::{Context, Result};
use std::fs;
#[path = "support/roads.rs"]
mod roads;
use truck_save_studio::{
    backup::Store,
    config::Game,
    operation::{Save, progress::*},
};

fn fixture(store: &Store, name: &str, ids: &[u64], visits: usize) -> Result<Save> {
    let profile = store.root.join("profiles").join(name);
    let slot = profile.join("save/1");
    fs::create_dir_all(&slot)?;
    fs::write(
        profile.join("profile.sii"),
        "SiiNunit\n{\nuser_profile : .profile {\n map_path: \"/map/test.mbd\"\n active_mods: 1\n active_mods[0]: \"map\"\n}\n}",
    )?;
    fs::write(
        slot.join("info.sii"),
        "SiiNunit\n{\nsave_container : .i {\n version: 105\n info_version: 1\n dependencies: 0\n}\n}",
    )?;
    let items = ids
        .iter()
        .enumerate()
        .map(|(n, id)| format!(" discovered_items[{n}]: {id}\r\r\n"))
        .collect::<String>();
    let game = format!(
        "SiiNunit\n{{\neconomy : .e {{\n bank: .b\n player: .p\n experience_points: 500\n long_dist: 0\n heavy: 2\n fragile: 1\n urgent: 2\n mechanical: 3\n adr: 129\n companies: 3\n companies[0]: company.volatile.base.test\n companies[1]: company.volatile.base.new_city\n companies[2]: company.volatile.other.new_city\n visited_cities: 1 # untouched\n visited_cities[0]: test // keep\r\r\n visited_cities_count: {visits}\n visited_cities_count[0]: 9\n discovered_roads: 0\n discovered_items: {}\r\r\n{items} extra: 55\n}}\nplayer : .p {{\n}}\nbank : .b {{\n money_account: 400\n}}\ncompany : company.volatile.base.test {{\n}}\ncompany : company.volatile.base.new_city {{\n}}\ncompany : company.volatile.other.new_city {{\n}}\ndriver : .employee {{\n experience_points: 500\n}}\n}}\n",
        ids.len()
    );
    fs::write(slot.join("game.sii"), game)?;
    Save::load(store.game, &profile, &slot, None)
}
#[test]
fn installed_roads_preserve_cities_progress_and_donor_transfer() -> Result<()> {
    for (game, map, region, archive) in [
        (Game::Ets2, "europe", "eut2_east", "dlc_east.scs"),
        (Game::Ats, "usa", "ats_nevada", "dlc_nevada.scs"),
    ] {
        let tmp = tempfile::tempdir()?;
        let store = Store {
            game,
            root: tmp.path().join("game"),
            base: tmp.path().join("backups"),
        };
        let target = fixture(&store, "AA", &[10, 99], 1)?;
        let install = tmp.path();
        let base = install.join("base_map.scs");
        roads::write_map(
            &base,
            map,
            &[
                (3, 10, 0, false),
                (3, 20, 0, false),
                (4, 30, 0, false),
                (3, 40, 1, false),
                (4, 41, 1, false),
                (4, 45, 254, false),
                (3, 50, 0, true),
                (4, 60, 0, true),
            ],
        )?;
        assert!(target.installed_map_changes(false, install).is_err());
        let profile = &target.profile;
        let slot = target.file.path.parent().context("slot")?;
        fs::write(
            profile.join("profile.sii"),
            format!(
                "SiiNunit\n{{\nuser_profile : .profile {{\n map_path: \"/map/{map}.mbd\"\n active_mods: 0\n}}\n}}"
            ),
        )?;
        let load = || Save::load(game, profile, slot, None);
        let s = load()?;
        let before = fs::read(&s.file.path)?;
        let plan = s
            .installed_map_changes(false, install)?
            .context("preview")?;
        assert_eq!(plan.changes.len(), 1);
        assert_eq!(plan.changes[0].field, "discovered_items");
        assert_eq!(plan.changes[0].new_value, "4");
        assert!(plan.added_cities.is_empty() && plan.map_source.is_none());
        assert_eq!(fs::read(&s.file.path)?, before);
        let backup = plan.apply(&store)?;
        let after = load()?;
        let d = &after.file.doc;
        assert_eq!(
            d.array(d.one("economy").context("economy")?, "discovered_items")?,
            ["10", "99", "20", "30"]
        );
        assert_eq!(after.cities_to_open()?, 1);
        assert_eq!(Progress::read(&s), Progress::read(&after));
        assert!(after.installed_map_changes(false, install)?.is_none());
        let cities = after
            .installed_map_changes(true, install)?
            .context("cities only")?;
        assert_eq!(cities.skipped, ["installedUnchanged"]);
        assert_eq!(cities.added_cities, ["new_city"]);
        store.restore_backup(&backup)?;
        assert_eq!(fs::read(&s.file.path)?, before);
        fs::write(
            slot.join("info.sii"),
            format!(
                "SiiNunit\n{{\nsave_container : .i {{\n version: 105\n info_version: 1\n dependencies: 1\n dependencies[0]: \"dlc|{region}|test\"\n}}\n}}"
            ),
        )?;
        let s = load()?;
        assert!(s.installed_map_changes(false, install).is_err());
        let dlc = install.join(archive);
        roads::write_map(&dlc, map, &[(3, 20, 0, false), (3, 70, 0, false)])?;
        let plan = s
            .installed_map_changes(true, install)?
            .context("DLC plan")?;
        let text = std::str::from_utf8(plan.preview())?;
        assert!(text.contains("discovered_items: 7") && text.contains("discovered_items[6]: 70"));
        assert_eq!(plan.added_cities, ["new_city"]);
        fs::write(&dlc, b"SCS#")?;
        assert!(plan.apply(&store).is_err());
        assert!(s.installed_map_changes(true, install).is_err());
        roads::write_map(&dlc, map, &[(99, 80, 0, false)])?;
        assert!(s.installed_map_changes(false, install).is_err());
        assert_eq!(fs::read(&s.file.path)?, before);
    }
    Ok(())
}
#[test]
fn standard_levels() {
    for (game, cap) in [(Game::Ets2, 575700), (Game::Ats, 614700)] {
        assert_eq!(level_xp(game, 100), cap);
        for n in 1..=500 {
            let xp = level_xp(game, n);
            assert_eq!(level_for(game, xp), n);
            assert_eq!(level_for(game, xp - 1), n - 1);
        }
        let mut edit = Progress {
            xp: Some(cap + 200),
            money: Some(80_000_000),
            ..Default::default()
        };
        edit.boost(game);
        assert_eq!(edit.money, Some(80_000_000));
        assert_eq!(edit.xp, Some(cap + 200));
    }
}
#[test]
fn profile_and_map_save_and_restore_independently() -> Result<()> {
    for game in [Game::Ets2, Game::Ats] {
        let tmp = tempfile::tempdir()?;
        let store = Store {
            game,
            root: tmp.path().join("game"),
            base: tmp.path().join("backups"),
        };
        let a = fixture(&store, "AA", &[10], 1)?;
        let b = fixture(&store, "BB", &[10, 11, 11, 12], 1)?;
        let before = fs::read(&a.file.path)?;
        assert_eq!(a.cities_to_open()?, 1);
        let mut edit = Progress::read(&a);
        edit.boost(game);
        assert_eq!(edit.money, Some(70_000_000));
        assert_eq!(edit.skills, [Some(6); 5]);
        edit.skills[3] = Some(3);
        edit.adr = Some(34);
        let profile_plan = a.profile_plan(&edit)?;
        assert_eq!(profile_plan.operation_name, "profileEdit");
        assert!(profile_plan.added_cities.is_empty() && profile_plan.map_source.is_none());
        let text = std::str::from_utf8(profile_plan.preview())?;
        assert!(text.contains("visited_cities: 1 # untouched"));
        assert!(text.contains("discovered_items: 1\r\r\n"));
        assert!(text.contains("adr: 162\n"));
        assert_eq!(text.matches("experience_points: 500\n").count(), 1);
        assert_eq!(before, fs::read(&a.file.path)?);
        let profile_backup = profile_plan.apply(&store)?;
        let profile = Save::load(
            game,
            &a.profile,
            a.file.path.parent().context("slot")?,
            None,
        )?;
        assert_eq!(Progress::read(&profile), edit);
        assert_eq!(profile.cities_to_open()?, 1);
        let plan = profile.map_plan(true, Some(&b))?;
        assert_eq!(plan.operation_name, "mapEdit");
        assert_eq!(plan.added_cities, ["new_city"]);
        assert!(plan.changes.iter().all(|c| matches!(
            c.field.as_str(),
            "visited_cities" | "visited_cities_count" | "discovered_items" | "discovered_roads"
        )));
        assert_eq!(fs::read(&a.file.path)?, profile_plan.preview());
        let text = std::str::from_utf8(plan.preview())?;
        assert!(text.contains("visited_cities: 2 # untouched"));
        assert!(text.contains("test // keep\r\r\n visited_cities[1]: new_city\r\r\n"));
        assert!(text.contains("visited_cities_count[0]: 9\n visited_cities_count[1]: 1\n"));
        assert!(text.contains("adr: 162\n"));
        assert_eq!(text.matches("experience_points: 500\n").count(), 1);
        assert!(text.contains("discovered_items[2]: 12\r\r\n extra: 55"));
        let backup = plan.apply(&store)?;
        assert_eq!(backup.manifest.files.len(), 1);
        assert_eq!(fs::read(&a.file.path)?, plan.preview());
        let after = Save::load(
            game,
            &a.profile,
            a.file.path.parent().context("slot")?,
            None,
        )?;
        assert_eq!(Progress::read(&after), edit);
        assert_eq!(after.cities_to_open()?, 0);
        assert!(after.profile_plan(&edit).is_err());
        assert!(after.map_plan(true, Some(&b)).is_err());
        assert_eq!(fs::read(&b.file.path)?, b.file.doc.serialize_sii());
        store.restore_backup(&backup)?;
        assert_eq!(fs::read(&a.file.path)?, profile_plan.preview());
        store.restore_backup(&profile_backup)?;
        assert_eq!(fs::read(&a.file.path)?, before);
    }
    Ok(())
}
#[test]
fn no_new_roads_still_allows_city_unlocks() -> Result<()> {
    for game in [Game::Ats, Game::Ets2] {
        let tmp = tempfile::tempdir()?;
        let store = Store {
            game,
            root: tmp.path().join("game"),
            base: tmp.path().join("backups"),
        };
        let a = fixture(&store, "AA", &[10, 11], 1)?;
        let b = fixture(&store, "BB", &[11, 10], 1)?;
        let subset = fixture(&store, "CC", &[10], 1)?;
        let empty = fixture(&store, "DD", &[], 1)?;
        let city_only = a.map_plan(true, None)?;
        for source in [&b, &subset, &empty] {
            assert!(a.map_changes(false, Some(source))?.is_none());
            let plan = a.map_plan(true, Some(source))?;
            assert_eq!(plan.preview(), city_only.preview());
            assert_eq!(plan.added_cities, ["new_city"]);
            assert_eq!(plan.skipped, ["roadsUnchanged"]);
            assert!(plan.map_source.is_none());
            assert!(!plan.warnings.iter().any(|v| v == "roadHint"));
        }
        assert!(!store.base.exists());
        assert_eq!(fs::read(&a.file.path)?, a.file.doc.serialize_sii());
        let plan = a.map_plan(true, Some(&b))?;
        // Nothing from this source was included in the city-only plan.
        fs::write(&b.file.path, b"source changed")?;
        let backup = plan.apply(&store)?;
        assert_eq!(fs::read(&a.file.path)?, city_only.preview());
        let after = Save::load(
            game,
            &a.profile,
            a.file.path.parent().context("slot")?,
            None,
        )?;
        assert!(after.map_changes(true, Some(&subset))?.is_none());
        store.restore_backup(&backup)?;
        assert_eq!(fs::read(&a.file.path)?, a.file.doc.serialize_sii());
    }
    Ok(())
}
#[test]
fn unsafe_progress_is_rejected() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let store = Store {
        game: Game::Ets2,
        root: tmp.path().join("game"),
        base: tmp.path().join("backups"),
    };
    let a = fixture(&store, "AA", &[], 2)?;
    let mut b = fixture(&store, "BB", &[1], 1)?;
    let mut edit = Progress::read(&a);
    assert!(a.map_plan(true, None).is_err());
    edit.skills[0] = Some(7);
    assert!(a.profile_plan(&edit).is_err());
    edit.skills[0] = Some(5);
    assert!(a.profile_plan(&edit).is_ok());
    let plan = a.map_plan(false, Some(&b))?;
    assert!(
        std::str::from_utf8(plan.preview())?
            .contains("discovered_items: 1\r\r\n discovered_items[0]: 1\r\r\n")
    );
    b.dependencies.push("another".into());
    assert!(a.map_plan(false, Some(&b)).is_err());
    assert!(a.map_changes(false, Some(&b)).is_err());
    b.dependencies.clear();
    b.active_mods.clear();
    assert!(a.map_plan(false, Some(&b)).is_err());
    fs::write(&b.file.path, b"external edit")?;
    assert!(plan.apply(&store).is_err());
    assert_eq!(fs::read(&a.file.path)?, a.file.doc.serialize_sii());
    Ok(())
}
