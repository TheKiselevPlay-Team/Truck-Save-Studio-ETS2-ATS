use std::fs;
use truck_save_studio::{config::Game, operation::*, sii::*};

#[test]
fn mileage_counts_recent_trips_once_and_uses_the_correct_log() -> anyhow::Result<()> {
    let tmp = tempfile::tempdir()?;
    let profile = tmp.path().join("profiles/p");
    let slot = profile.join("save/1");
    fs::create_dir_all(&slot)?;
    fs::write(
        slot.join("info.sii"),
        "SiiNunit\n{\nsave_container : .i {\n version: 105\n info_version: 1\n dependencies: 0\n}\n}",
    )?;
    let data = include_str!("fixtures/sample_truck_game.sii")
        .replace(" assigned_truck:", " truck_profit_logs: 2\n truck_profit_logs[0]: .first\n truck_profit_logs[1]: .second\n assigned_truck:")
        .replace("bank : .b {", "profit_log : .second {
 stats_data: 2
 stats_data[0]: .one
 stats_data[1]: .two
 acc_distance_free: 30
 acc_distance_on_job: 60
}
profit_log : .first {
 stats_data: 0
 acc_distance_free: 11
 acc_distance_on_job: 22
}
profit_log_entry : .one {
 distance: 10
 revenue: 100
}
profit_log_entry : .two {
 distance: 20
 revenue: 300
}
bank : .b {");
    let load = |text: &str| {
        fs::write(slot.join("game.sii"), text)?;
        Save::load(Game::Ats, &profile, &slot)
    };
    let save = load(&data)?;
    let ids = [".c".into()];
    assert_eq!(save.garage_mileage(".c"), Some((120, 30)));
    for (km, free, jobs) in [(40000, 39910, 60), (95, 5, 60), (45, 0, 15), (30, 0, 0)] {
        let plan = save.plan(&ids, Request::Mileage(km))?;
        let expected = data
            .replace(
                "vehicle : .c {\n odometer: 123",
                &format!("vehicle : .c {{\n odometer: {km}"),
            )
            .replace(
                "acc_distance_free: 30",
                &format!("acc_distance_free: {free}"),
            )
            .replace(
                "acc_distance_on_job: 60",
                &format!("acc_distance_on_job: {jobs}"),
            );
        assert_eq!(std::str::from_utf8(plan.preview())?, expected);
    }
    assert!(save.plan(&ids, Request::Mileage(29)).is_err());
    assert_eq!(save.plan(&ids, Request::OdometerOnly(0))?.changes.len(), 1);
    for bad in [
        data.replace("truck_profit_logs: 2", "truck_profit_logs: 1"),
        data.replace("[0]: .first", "[0]: .second"),
        data.replace("[1]: .two", "[1]: .one"),
        data.replace("distance: 20", "distance: 4294967295"),
        data.replace("profit_log : .second", "vehicle : .second"),
    ] {
        let save = load(&bad)?;
        assert_eq!(save.garage_mileage(".c"), None);
        assert!(save.plan(&ids, Request::Mileage(888)).is_err());
        assert_eq!(
            save.plan(&ids, Request::OdometerOnly(888))?.changes.len(),
            1
        );
    }
    Ok(())
}

#[test]
fn edits() -> anyhow::Result<()> {
    let t = tempfile::tempdir()?;
    let p = t.path().join("profiles/p");
    let s = p.join("save/1");
    fs::create_dir_all(&s)?;
    fs::write(
        s.join("game.sii"),
        include_bytes!("fixtures/sample_truck_game.sii"),
    )?;
    fs::write(
        s.join("info.sii"),
        "SiiNunit\n{\nsave_container : .i {\n version: 105\n info_version: 1\n dependencies: 0\n}\n}",
    )?;
    fs::write(
        p.join("profile.sii"),
        include_bytes!("fixtures/sample_profile.sii"),
    )?;
    let mut save = Save::load(Game::Ats, &p, &s)?;
    let preview = |req| -> anyhow::Result<String> {
        Ok(String::from_utf8(
            save.plan(&[".a".into()], req)?.preview().to_vec(),
        )?)
    };
    let patched = preview(Request::Mileage(888))?;
    assert_eq!(patched.matches("odometer: 123").count(), 1);
    assert!(patched.contains("vehicle : .a {\n odometer: 888"));
    assert!(preview(Request::Money(400))?.contains("money_account: 400"));
    assert!(preview(Request::Experience(0))?.contains("experience_points: 0"));
    assert!(preview(Request::Skills)?.contains("adr: 191"));
    assert!(preview(Request::Fuel(100))?.contains("fuel_relative: 1"));
    assert!(preview(Request::Fuel(101)).is_err());
    let repair = preview(Request::Repair)?;
    assert!(repair.contains("wheels_wear: 1\n wheels_wear[0]: 0\n engine_wear_unfixable: 0.15"));
    assert_eq!(
        save.plan(&[".tr".into()], Request::Repair)?.changes.len(),
        1
    );
    assert!(preview(Request::Plate("TEST".into(), "germany".into()))?.contains("TEST|germany"));
    assert!(preview(Request::Plate("TEST".into(), "unknown".into())).is_err());
    let transferred = preview(Request::Transfer(save.vehicles[1].clone(), "engine".into()))?;
    assert_eq!(transferred.matches("/engine/b.sii").count(), 2);
    assert!(transferred.contains("accessories[0]: .motor"));
    save.version = "0".into();
    assert!(save.plan(&[], Request::Money(1)).is_err());
    assert_eq!(
        fs::read(s.join("game.sii"))?,
        include_bytes!("fixtures/sample_truck_game.sii")
    );
    parse_sii(include_str!("fixtures/sample_trailer_game.sii").into())?;
    Ok(())
}
