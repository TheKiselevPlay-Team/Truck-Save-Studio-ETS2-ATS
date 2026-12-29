use std::fs;
use truck_save_studio::{config::Game, operation::*, sii::*};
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
    let mut save = Save::load(Game::Ats, &p, &s, None)?;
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
