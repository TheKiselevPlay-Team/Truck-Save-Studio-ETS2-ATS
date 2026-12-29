use anyhow::Result;
use std::{fs, os::windows::fs::OpenOptionsExt};
use truck_save_studio::{
    backup::*,
    config::Game,
    operation::{Request, Save},
    sii::decrypt_file,
    world::World,
};
#[test]
fn locked_and_tampered() -> Result<()> {
    let d = tempfile::tempdir()?;
    let store = Store {
        root: d.path().join("root"),
        base: d.path().join("b"),
        game: Game::Ets2,
    };
    let p = store.root.join("profiles/AB");
    let s = p.join("save/2");
    fs::create_dir_all(&s)?;
    let file = s.join("game.sii");
    fs::write(&file, b"before")?;
    let handle = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&file)?;
    assert!(
        store
            .replace(&p, &file, "test", digest(b"before"), b"after", vec![])
            .is_err()
    );
    drop(handle);
    assert_eq!(read(&file)?, b"before");
    let b = store.profile_backup(&p)?;
    let mut m = b.manifest.clone();
    m.files[0].path = "../escape.sii".into();
    fs::write(b.dir.join("manifest.json"), serde_json::to_vec(&m)?)?;
    let (list, errors) = store.list_backups()?;
    assert!(list.is_empty());
    assert!(!errors.is_empty());
    assert!(store.restore_backup(&b).is_err());
    assert_eq!(read(&file)?, b"before");
    Ok(())
}
#[test]
fn slot_and_game_binding() -> Result<()> {
    let t = tempfile::tempdir()?;
    let store = Store {
        root: t.path().join("game"),
        base: t.path().join("backup"),
        game: Game::Ats,
    };
    let p = store.root.join("profiles/test");
    let s = p.join("save/slot");
    fs::create_dir_all(&s)?;
    let f = s.join("game.sii");
    let initial = include_bytes!("fixtures/sample_truck_game.sii");
    fs::write(&f, initial)?;
    let info = s.join("info.sii");
    fs::write(
        &info,
        "SiiNunit\n{\nsave_container : .i {\n version: 102\n info_version: 1\n dependencies: 0\n}\n}",
    )?;
    assert!(!Save::load(Game::Ats, &p, &s, None)?.supported());
    let save = Save::load(Game::Ets2, &p, &s, None)?;
    let plan = save.plan(&[], Request::Money(250))?;
    assert!(plan.apply(&store).is_err());
    let ets = Store {
        game: Game::Ets2,
        ..store
    };
    fs::write(&info, b"broken")?;
    assert!(plan.apply(&ets).is_err());
    assert_eq!(read(&f)?, initial);
    assert!(
        Save::load(Game::Ets2, &p, &s, None)?
            .plan(&[], Request::Money(250))
            .is_err()
    );
    fs::write(&f, b"ScsC")?;
    assert!(decrypt_file(&f, None).is_err());
    assert_eq!(read(&f)?, b"ScsC");
    Ok(())
}
#[test]
fn world_ids_and_routes() -> Result<()> {
    let t = tempfile::tempdir()?;
    let p = t.path().join("profiles/p");
    let s = p.join("save/1");
    fs::create_dir_all(&s)?;
    fs::write(
        s.join("game.sii"),
        r#"SiiNunit
{
economy : .e {
 visited_cities: 1
 visited_cities[0]: alpha
}
company : company.volatile.acme.alpha {
 job_offer: 2
 job_offer[0]: .good
 job_offer[1]: .missing
}
company : company.volatile.acme.beta {
 job_offer: 0
}
job_offer_data : .good {
 target: "acme.beta"
 cargo: cargo.demo
}
}"#,
    )?;
    let save = Save::load(Game::Ats, &p, &s, None)?;
    let w = World::from_save(&save);
    assert_eq!(w.cities.len(), 2);
    assert_eq!(w.offers.len(), 1);
    assert_eq!(w.invalid, 1);
    assert_eq!(w.offers[0].from, "acme.alpha");
    assert_eq!(w.offers[0].to, "acme.beta");
    assert!(w.compare(&w)[0].contains("A ∪ B 1"));
    Ok(())
}
