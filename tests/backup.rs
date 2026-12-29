use truck_save_studio::{backup::*, config::Game};
#[test]
fn transactional() -> anyhow::Result<()> {
    let tmp = tempfile::tempdir()?;
    let store = Store {
        base: tmp.path().join("backups"),
        root: tmp.path().join("game"),
        game: Game::Ats,
    };
    let p = store.root.join("profiles/test");
    let s = p.join("save/1");
    std::fs::create_dir_all(&s)?;
    let f = s.join("game.sii");
    std::fs::write(&f, b"before")?;
    assert!(
        store
            .replace(&p, &f, "test", digest(b"bad"), b"after", vec![])
            .is_err()
    );
    let b = store.replace(&p, &f, "test", digest(b"before"), b"after", vec![])?;
    assert_eq!(read(&f)?, b"after");
    let undo = store.restore_backup(&b)?;
    assert_eq!(read(&f)?, b"before");
    assert_eq!(store.list_backups()?.0.len(), 2);
    std::fs::write(undo.dir.join("profiles/test/save/1/game.sii"), b"bad")?;
    assert!(store.restore_backup(&undo).is_err());
    assert_eq!(read(&f)?, b"before");
    store.delete_backup(&b)?;
    assert_eq!(store.list_backups()?.0.len(), 1);
    Ok(())
}
