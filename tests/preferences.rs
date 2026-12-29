use std::fs;
use truck_save_studio::{
    backup::Store,
    config::Game,
    operation::{config_plan, transfer::preferences},
};
#[test]
fn cross_game_preferences() -> anyhow::Result<()> {
    let d = tempfile::tempdir()?;
    let target = d.path().join("ats");
    let profile = target.join("profiles/p");
    let source = d.path().join("ets2/config_local.cfg");
    fs::create_dir_all(source.parent().ok_or_else(|| anyhow::anyhow!("parent"))?)?;
    fs::create_dir_all(&profile)?;
    let file = profile.join("config_local.cfg");
    fs::write(&file, "uset s_master_volume \"0.5\"\r\nuset unknown \"0\"")?;
    fs::write(&source, "uset s_master_volume \"1\"\nuset unknown \"1\"")?;
    let plan = preferences(Game::Ats, &profile, &source)?;
    assert_eq!(
        plan.preview(),
        b"uset s_master_volume \"1\"\r\nuset unknown \"0\""
    );
    fs::write(&source, "uset s_master_volume \"42\"")?;
    assert!(preferences(Game::Ats, &profile, &source).is_err());
    let store = Store {
        root: target.clone(),
        base: d.path().join("backups"),
        game: Game::Ats,
    };
    assert!(plan.apply(&store).is_err());
    fs::write(
        target.join("config.cfg"),
        "uset g_console \"0\"\nuset g_developer \"0\"",
    )?;
    let p = config_plan(Game::Ats, &target, "g_console")?;
    let backup = p.apply(&store)?;
    assert_eq!(fs::read(target.join("config.cfg"))?, p.preview());
    store.restore_backup(&backup)?;
    assert_eq!(
        fs::read_to_string(target.join("config.cfg"))?,
        "uset g_console \"0\"\nuset g_developer \"0\""
    );
    Ok(())
}
#[test]
fn locale_keys() -> anyhow::Result<()> {
    let mut sets = vec![];
    for lang in ["ru", "en"] {
        let pairs: std::collections::BTreeMap<String, String> =
            serde_json::from_slice(&fs::read(format!("assets/languages/{lang}.json"))?)?;
        assert!(pairs.values().all(|v| !v.is_empty()));
        sets.push(pairs.into_keys().collect::<Vec<_>>())
    }
    assert_eq!(sets[0], sets[1]);
    Ok(())
}
