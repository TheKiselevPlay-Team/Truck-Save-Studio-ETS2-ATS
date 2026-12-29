use std::fs;
use truck_save_studio::sii::{export_copy, read_text};
#[test]
fn standalone_copy_does_not_overwrite() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("профиль 7 (test) & backup.SII");
    let content = "\u{feff}SiiNunit\r\n{\r\n# строка\r\nfuture : .x {\r\n value: 1\r\n}\r\n}\r\n";
    fs::write(&path, content)?;
    let loaded = read_text(&path, None)?;
    assert_eq!(loaded.text, content);
    assert!(export_copy(&path, "overwrite").is_err());
    assert!(export_copy(&dir.path().join("test.exe"), content).is_err());
    let copy = dir.path().join("game.decoded.sii");
    export_copy(&copy, &loaded.text)?;
    assert!(export_copy(&copy, "overwritten").is_err());
    assert_eq!(fs::read(&copy)?, fs::read(&path)?);
    assert_eq!(fs::read_to_string(&path)?, content);
    Ok(())
}
#[test]
fn decoder_required_only_for_binary() -> anyhow::Result<()> {
    let d = tempfile::tempdir()?;
    let src = d.path().join("game.sii");
    for bad in ["ScsC", "BSII", "3nK\u{1}", "SiiNunit\n{\n", "garbage"] {
        fs::write(&src, bad)?;
        assert!(read_text(&src, None).is_err());
        assert_eq!(fs::read_to_string(&src)?, bad);
    }
    Ok(())
}
