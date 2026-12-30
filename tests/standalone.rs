use std::fs;
use truck_save_studio::{
    backup::digest,
    config::Config,
    detector::Format,
    sii::{decrypt_file, export_copy, read_text},
};
#[test]
fn standalone_copy_does_not_overwrite() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("профиль 7 (test) & backup.SII");
    let content = "\u{feff}SiiNunit\r\n{\r\n# строка\r\nfuture : .x {\r\n value: 1\r\n}\r\n}\r\n";
    fs::write(&path, content)?;
    let loaded = read_text(&path)?;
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
fn malformed_files_leave_original_untouched() -> anyhow::Result<()> {
    let d = tempfile::tempdir()?;
    let src = d.path().join("game.sii");
    for bad in ["ScsC", "BSII", "3nK\u{1}", "SiiNunit\n{\n", "garbage"] {
        fs::write(&src, bad)?;
        assert!(read_text(&src).is_err());
        assert_eq!(fs::read_to_string(&src)?, bad);
    }
    Ok(())
}

#[test]
fn bundled_decoder_reads_binary_without_setup() -> anyhow::Result<()> {
    // Plain BSII v3. One anonymous unit named "test" with one string field.
    let input = b"BSII\x03\0\0\0\
        \0\0\0\0\x01\x01\0\0\0\x04\0\0\0test\
        \x01\0\0\0\x04\0\0\0name\0\0\0\0\
        \x01\0\0\0\xff\x01\0\0\0\0\0\0\0\x06\0\0\0studio\
        \0\0\0\0\0";
    let d = tempfile::tempdir()?;
    let folder = d.path().join("Профиль №1 & тест");
    fs::create_dir(&folder)?;
    let path = folder.join("game.sii");
    fs::write(&path, input)?;
    let loaded = decrypt_file(&path)?;
    assert_eq!(loaded.format, Format::Bsii);
    assert_eq!(loaded.hash, digest(input));
    let unit = loaded
        .doc
        .one("test")
        .ok_or_else(|| anyhow::anyhow!("missing unit"))?;
    assert_eq!(loaded.doc.find_field(unit, "name"), Some("studio"));
    assert_eq!(fs::read(&path)?, input);
    assert_eq!(fs::read_dir(folder)?.count(), 1);
    Ok(())
}

#[test]
fn legacy_decoder_settings_are_ignored() -> anyhow::Result<()> {
    let d = tempfile::tempdir()?;
    let settings = d.path().join("settings.json");
    fs::write(
        &settings,
        r#"{"decoder_path":"missing.exe","decoder_hash":"old","language":"en","check_updates_on_start":false}"#,
    )?;
    let config = Config::load(&settings)?;
    assert_eq!(config.language, "en");
    assert!(!config.check_updates_on_start);
    config.save(&settings)?;
    assert!(!fs::read_to_string(settings)?.contains("decoder_"));
    Ok(())
}
