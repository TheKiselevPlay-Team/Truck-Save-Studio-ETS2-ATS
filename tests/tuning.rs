use anyhow::Result;
use std::{collections::BTreeSet, fs, path::Path};
use truck_save_studio::operation::tuning::purchase;
use truck_save_studio::{
    backup::Store,
    config::Game,
    operation::{
        Save,
        tuning::{plan, sections},
    },
    sii::parse_sii,
};

fn store(root: &Path, game: Game) -> Store {
    Store {
        game,
        root: root.join("game"),
        base: root.join("backups"),
    }
}
fn save(store: &Store, name: &str, text: &str) -> Result<Save> {
    let profile = store.root.join("profiles").join(name);
    let slot = profile.join("save/1");
    fs::create_dir_all(&slot)?;
    fs::write(
        slot.join("info.sii"),
        "SiiNunit\n{\nsave_container : .i {\n version: 105\n info_version: 1\n dependencies: 0\n}\n}",
    )?;
    fs::write(slot.join("game.sii"), text)?;
    Save::load(store.game, &profile, &slot)
}
fn pick(keys: &[&str]) -> BTreeSet<String> {
    keys.iter().map(|s| s.to_string()).collect()
}

const TRUCK: &str = r#"SiiNunit
{
economy : .e {
 bank: .b
 player: .p
}
bank : .b {
 money_account: 100
}
player : .p {
 trucks: 1
 trucks[0]: .a
 trailers: 1
 trailers[0]: .tr
 assigned_truck: .a
}
vehicle : .a {
 odometer: 111 # keep
 license_plate: "ABC|test"
 accessories: 3
 accessories[0]: .engine
 accessories[1]: .paint
 accessories[2]: .bumper
} // truck
vehicle_accessory : .engine {
 data_path: "/def/vehicle/truck/demo/engine/a.sii"
}
vehicle_paint_job_accessory : .paint {
 data_path: "/def/vehicle/truck/demo/paint_job/base.sii"
 base_color: (1, 0, 0)
}
vehicle_addon_accessory : .bumper {
 data_path: "/def/vehicle/truck/demo/accessory/f_bumper/one.sii"
 slot_name: 1
 slot_name[0]: left
 slot_hookup: 1
 slot_hookup[0]: "lamp.one"
}
trailer : .tr {
 trailer_definition: .definition
 slave_trailer: null
 wheels_wear: 1
 wheels_wear[0]: 0.25
 cargo_mass: 222
 accessories: 3
 accessories[0]: .tyre
 accessories[1]: .body
 accessories[2]: .disc
}
trailer_def : .definition {
 source_name: "trailer_def.demo.single"
 axles: 1
}
vehicle_wheel_accessory : .tyre {
 data_path: "/def/vehicle/trailer_wheel/r_tire/one.sii"
 offset: 0
}
vehicle_accessory : .body {
 data_path: "/def/vehicle/trailer_owned/demo/body/one.sii"
}
vehicle_wheel_accessory : .disc {
 data_path: "/def/vehicle/trailer_wheel/r_disc/one.sii"
 offset: 0
}
}
"#;
fn donor() -> String {
    TRUCK.replace("111","999").replace("ABC","DEF").replace("222","777").replace("one.sii","two.sii").replace("lamp.one","lamp.two").replace("(1, 0, 0)","(0, 0, 1)").replace("/engine/a.","/engine/b.")
        .replacen("accessories: 3","accessories: 4",1)
        .replace("} // truck"," accessories[3]: .extra\n} // truck\nvehicle_addon_accessory : .extra {\n data_path: \"/def/vehicle/truck/demo/accessory/mirror/two.sii\"\n}")
}
#[test]
fn selective_transfer_preserves_identity_and_unchecked_parts_and_restores() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let store = store(tmp.path(), Game::Ets2);
    let original = TRUCK.replace('\n', "\r\n");
    let target = save(&store, "AA", &original)?;
    let source = save(&store, "BB", &donor())?;
    let p = plan(
        &target,
        ".a",
        &source,
        ".a",
        &pick(&["tPaint", "tExterior"]),
    )?;
    assert_eq!(p.changes.len(), 2);
    let text = std::str::from_utf8(p.preview())?;
    assert!(
        text.contains("111 # keep") && text.contains("ABC|test") && text.contains("} // truck\r\n")
    );
    assert!(!text.contains("\r\r\n"));
    assert!(
        text.contains("base_color: (0, 0, 1)")
            && text.contains("lamp.two")
            && text.contains("/engine/a.sii")
    );
    let doc = parse_sii(text.into())?;
    let ids = doc.array(doc.find_unit(".a").unwrap(), "accessories")?;
    assert_eq!(ids.len(), 4);
    assert_eq!(ids[0], ".engine");
    assert!(
        ids[1..]
            .iter()
            .all(|id| id.starts_with("_nameless.") && doc.find_unit(id).is_some())
    );
    assert!(doc.find_unit(".paint").is_none() && doc.find_unit(".bumper").is_none());
    let b = p.apply(&store)?;
    assert_eq!(fs::read(&target.file.path)?, p.preview());
    assert_eq!(fs::read_to_string(&source.file.path)?, donor());
    store.restore_backup(&b)?;
    assert_eq!(fs::read_to_string(&target.file.path)?, original);
    Ok(())
}
#[test]
fn full_truck_group_replacement_removes_excess_parts_and_detects_noop() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let store = store(tmp.path(), Game::Ats);
    let target = save(&store, "AA", &donor())?;
    let source = save(&store, "BB", TRUCK)?;
    let keys = sections(&source, &source.vehicles[0])?
        .keys()
        .map(|s| s.to_string())
        .collect();
    let p = plan(&target, ".a", &source, ".a", &keys)?;
    let text = std::str::from_utf8(p.preview())?;
    assert!(!text.contains(".extra") && text.contains("/engine/a.sii"));
    let result = save(&store, "CC", text)?;
    assert_eq!(
        plan(&result, ".a", &source, ".a", &keys)
            .err()
            .unwrap()
            .to_string(),
        "No changes"
    );
    Ok(())
}
#[test]
fn trailer_axles_body_and_cargo() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let store = store(tmp.path(), Game::Ats);
    let target = save(&store, "AA", TRUCK)?;
    let source = save(&store, "BB", &donor())?;
    let p = plan(&target, ".tr", &source, ".tr", &pick(&["tTyres", "tBody"]))?;
    let text = std::str::from_utf8(p.preview())?;
    assert!(
        text.contains("r_tire/two.sii")
            && text.contains("r_disc/one.sii")
            && text.contains("body/two.sii")
    );
    assert!(
        text.contains("cargo_mass: 222")
            && text.contains("trailer_definition: .definition")
            && text.contains("wheels_wear[0]: 0.25")
    );
    for (before, after, key) in [
        ("offset: 0", "offset: 2", "tTyres"),
        ("axles: 1", "axles: 2", "tBody"),
        ("slave_trailer: null", "slave_trailer: .tail", "tBody"),
    ] {
        let incompatible = save(&store, "CC", &donor().replace(before, after))?;
        assert_eq!(
            plan(&target, ".tr", &incompatible, ".tr", &pick(&[key]))
                .err()
                .unwrap()
                .to_string(),
            "tLayout"
        );
    }
    Ok(())
}
#[test]
fn invalid_links_wrong_ownership_and_stale_source_block_writes() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let store = store(tmp.path(), Game::Ets2);
    let source = save(&store, "BB", &donor())?;
    for (before, after) in [
        ("trucks[0]: .a", "trucks[0]: .other"),
        ("truck/demo", "truck/other"),
        ("odometer: 111", "shared: .paint"),
        ("base_color: (1, 0, 0)", "ref: _nameless.01"),
        ("slot_name: 1", "slot_name: 0"),
    ] {
        let target = save(&store, "AA", &TRUCK.replace(before, after))?;
        assert!(
            plan(
                &target,
                ".a",
                &source,
                ".a",
                &pick(&["tPaint", "tExterior"])
            )
            .is_err(),
            "{before}"
        );
    }
    let target = save(&store, "AA", TRUCK)?;
    let keys = pick(&["engine"]);
    assert!(plan(&target, ".a", &source, ".tr", &keys).is_err());
    let p = plan(&target, ".a", &source, ".a", &keys)?;
    fs::write(&source.file.path, TRUCK)?;
    assert_eq!(p.apply(&store).err().unwrap().to_string(), "Stale metadata");
    assert_eq!(fs::read_to_string(target.file.path)?, TRUCK);
    Ok(())
}
#[test]
fn same_slot_transfer_keeps_the_donor() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let store = store(tmp.path(), Game::Ats);
    let s = save(&store, "AA", include_str!("fixtures/sample_truck_game.sii"))?;
    let keys = pick(&["engine"]);
    assert!(plan(&s, ".a", &s, ".a", &keys).is_err());
    let p = plan(&s, ".a", &s, ".c", &keys)?;
    let text = std::str::from_utf8(p.preview())?;
    assert_eq!(text.matches("/engine/b.sii").count(), 2);
    assert!(text.contains("accessories[0]: .other"));
    Ok(())
}

const EMPTY: &str = include_str!("fixtures/empty_garage.sii");

#[test]
fn purchase_registers_truck_with_log_in_empty_garage_without_spending() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let store = store(tmp.path(), Game::Ets2);
    let target = save(
        &store,
        "AA",
        &EMPTY.replace("\r\n", "\n").replace('\n', "\r\n"),
    )?;
    let source = save(
        &store,
        "BB",
        &donor().replace(
            "odometer: 999",
            "odometer: 999\n wheels_wear: 1\n wheels_wear[0]: 0.7\n engine_wear: 0.2",
        ),
    )?;
    let spaces = purchase::garages(&target, false);
    assert_eq!(spaces.len(), 1);
    assert_eq!(spaces[0].index, 1);
    let p = purchase::plan(&target, &source, ".a", "garage.berlin")?;
    let new = &p.changes[0].object_id;
    let b = p.apply(&store)?;
    let reloaded = Save::load(
        store.game,
        &target.profile,
        target.file.path.parent().unwrap(),
    )?;
    let d = &reloaded.file.doc;
    let player = d.one("player").unwrap();
    assert_eq!(d.array(player, "trucks")?, [new]);
    assert_eq!(
        d.array(player, "truck_profit_logs")?,
        [&d.one("profit_log").unwrap().id]
    );
    assert_eq!(
        d.array(d.find_unit("garage.berlin").unwrap(), "vehicles")?,
        ["null", new, "null"]
    );
    assert_eq!(d.find_field(player, "assigned_truck"), Some("null"));
    assert_eq!(
        d.find_field(d.one("bank").unwrap(), "money_account"),
        Some("123456")
    );
    let v = d.find_unit(new).unwrap();
    for key in ["odometer", "engine_wear", "wheels_wear[0]"] {
        assert_eq!(d.find_field(v, key), Some("0"));
    }
    assert_eq!(d.array(v, "accessories")?.len(), 4);
    assert!(std::str::from_utf8(p.preview())?.contains("lamp.two"));
    assert_eq!(purchase::garages(&reloaded, false)[0].index, 2);
    assert!(reloaded.vehicles[0].owned && !reloaded.vehicles[0].current);
    assert_eq!(
        fs::read(&source.file.path)?,
        source.file.doc.serialize_sii()
    );
    store.restore_backup(&b)?;
    assert_eq!(
        fs::read(target.file.path)?,
        EMPTY.replace("\r\n", "\n").replace('\n', "\r\n").as_bytes()
    );
    Ok(())
}

#[test]
fn trailer_purchase_keeps_full_truck_bays_and_removes_cargo() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let store = store(tmp.path(), Game::Ats);
    let target = save(
        &store,
        "AA",
        &EMPTY
            .replace("drivers[1]: null", "drivers[1]: .driver")
            .replace("drivers[2]: null", "drivers[2]: .driver"),
    )?;
    let source=save(&store,"BB",&TRUCK.replace("accessories[2]: .disc","accessories[2]: .disc\n accessories[3]: .cargo").replace("cargo_mass: 222\n accessories: 3","cargo_mass: 222\n accessories: 4").replace("trailer_def : .definition", "vehicle_cargo_accessory : .cargo {\n data_path: \"/def/vehicle/cargo/item.sii\"\n}\ntrailer_def : .definition"))?;
    assert!(purchase::garages(&target, false).is_empty());
    assert!(purchase::plan(&target, &source, ".a", "garage.berlin").is_err());
    let p = purchase::plan(&target, &source, ".tr", "garage.berlin")?;
    let d = parse_sii(std::str::from_utf8(p.preview())?.into())?;
    let u = d.one("trailer").unwrap();
    let player = d.one("player").unwrap();
    assert_eq!(
        d.array(d.find_unit("garage.berlin").unwrap(), "trailers")?,
        [&u.id]
    );
    assert_eq!(d.array(player, "trailers")?, [&u.id]);
    assert_eq!(
        d.array(player, "trailer_defs")?,
        [&d.one("trailer_def").unwrap().id]
    );
    assert_eq!(
        d.find_field(u, "trailer_definition"),
        Some(d.one("trailer_def").unwrap().id.as_str())
    );
    assert_eq!(
        d.array(player, "trailer_utilization_logs")?,
        [&d.one("trailer_utilization_log").unwrap().id]
    );
    assert_eq!(d.find_field(u, "cargo_mass"), Some("0"));
    assert_eq!(d.array(u, "accessories")?.len(), 3);
    assert!(d.typed("vehicle_cargo_accessory").next().is_none());
    assert_eq!(
        d.find_field(d.one("bank").unwrap(), "money_account"),
        Some("123456")
    );
    Ok(())
}

#[test]
fn purchase_rejects_unowned_garage_invalid_logs_and_changed_source() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let store = store(tmp.path(), Game::Ats);
    let target = save(&store, "AA", EMPTY)?;
    let source = save(&store, "BB", TRUCK)?;
    assert!(purchase::plan(&target, &source, ".a", "garage.locked").is_err());
    let bad = save(
        &store,
        "CC",
        &EMPTY.replace(
            "truck_profit_logs: 0",
            "truck_profit_logs: 1\n truck_profit_logs[0]: null",
        ),
    )?;
    assert!(purchase::plan(&bad, &source, ".a", "garage.berlin").is_err());
    let plan = purchase::plan(&target, &source, ".a", "garage.berlin")?;
    fs::write(&source.file.path, donor())?;
    assert!(plan.apply(&store).is_err());
    assert_eq!(fs::read_to_string(&target.file.path)?, EMPTY);
    Ok(())
}
