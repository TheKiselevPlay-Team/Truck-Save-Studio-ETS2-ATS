use anyhow::Result;
use std::{fs, path::Path};
use truck_save_studio::{
    backup::{Store, digest},
    config::Game,
    detector::{Format, detect_format},
    operation::text,
    sii::read_text,
};
const INPUT: &[u8] = b"ScsC\x00mock input";
const TEXT: &str = include_str!("fixtures/sample_truck_game.sii");

fn store(root: &Path) -> Store {
    Store {
        game: Game::Ets2,
        root: root.join("game"),
        base: root.join("backups"),
    }
}
#[test]
fn same_path_readable_without_decoder_and_restorable() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let store = store(temp.path());
    fs::create_dir_all(&store.root)?;
    for name in [
        "game/profiles/test/save/1",
        "game/steam_profiles/abcd/save/autosave",
        "папка 1 & (копия)",
    ] {
        let dir = temp.path().join(name);
        fs::create_dir_all(&dir)?;
        let file = dir.join("game.sii");
        fs::write(&file, INPUT)?;
        let content = format!("\u{feff}{TEXT}\r\n# Тест UTF-8\r\n");
        let plan = text::plan(&store, &file, Format::ScsC, &digest(INPUT), &content)?;
        assert_eq!(plan.path, file);
        assert_eq!(plan.preview(), content.as_bytes());
        assert_eq!(plan.changes.len(), 1);
        assert_eq!(fs::read(&file)?, INPUT);
        assert_eq!(
            plan.warnings.contains(&"cloud".to_owned()),
            name.contains("steam_profiles")
        );
        let b = plan.apply(&store)?;
        assert_eq!(fs::read_to_string(&file)?, content);
        assert_eq!(detect_format(&file)?, Format::Text);
        assert_eq!(read_text(&file, None)?.text, content);
        assert_eq!(fs::read(b.dir.join(&b.manifest.files[0].path))?, INPUT);
        assert!(
            text::plan(
                &store,
                &file,
                Format::Text,
                &digest(content.as_bytes()),
                &content
            )
            .is_err()
        );
        assert!(plan.apply(&store).is_err());
        assert!(
            store
                .undo_game_text(&b, &file, &digest(b"externally changed"))
                .is_err()
        );
        assert_eq!(fs::read_to_string(&file)?, content);
        let target = store.for_game_file(&file)?;
        let (backups, errors) = target.list_backups()?;
        assert!(errors.is_empty() && backups.contains(&b));
        target.restore_backup(&b)?;
        assert_eq!(fs::read(&file)?, INPUT);
    }
    Ok(())
}
#[test]
fn changed_inputs_unknown_schema_and_archives_are_preserved() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let store = store(tmp.path());
    for rel in [
        "game/profiles/a/save/1/info.sii",
        "game/profiles(1.2).bak/a/save/1/game.sii",
        "backups/tss-test/game.sii",
        "profile.sii",
    ] {
        let path = tmp.path().join(rel);
        fs::create_dir_all(path.parent().ok_or_else(|| anyhow::anyhow!("folder"))?)?;
        fs::write(&path, INPUT)?;
        assert!(text::plan(&store, &path, Format::ScsC, &digest(INPUT), TEXT).is_err());
        assert_eq!(fs::read(path)?, INPUT);
    }
    let path = tmp.path().join("game.sii");
    fs::write(&path, INPUT)?;
    for invalid in [
        "SiiNunit\n{\n",
        "SiiNunit\n{\nexample : .id {\n}\n}\n",
        "unknown",
    ] {
        assert!(text::plan(&store, &path, Format::ScsC, &digest(INPUT), invalid).is_err());
    }
    assert!(text::plan(&store, &path, Format::Bsii, &digest(INPUT), TEXT).is_err());
    assert!(text::plan(&store, &path, Format::ScsC, &digest(b"old"), TEXT).is_err());
    let plan = text::plan(&store, &path, Format::ScsC, &digest(INPUT), TEXT)?;
    fs::write(&path, b"game saved again")?;
    assert!(plan.apply(&store).is_err());
    assert_eq!(fs::read(&path)?, b"game saved again");
    Ok(())
}
