use super::*;
use serde_json::{Value, json};

fn metadata() -> Value {
    let file = |name: &str| {
        json!({
            "name":name, "state":"uploaded", "size":3, "digest":format!("sha256:{}",digest(b"exe")),
            "browser_download_url":format!("https://github.com/{REPO}/releases/download/v100.0.0/{name}")
        })
    };
    json!({"tag_name":"v100.0.0","draft":false,"prerelease":false,"body":"### Что нового\n- Новая версия\n### What's new\n- New release",
        "assets":[file(ZIP),file(SUMS)]})
}
#[test]
fn stable_versions_are_compared_numerically() -> Result<()> {
    assert!(version_number("0.10.0")? > version_number("0.9.99")?);
    for bad in [
        "0.1",
        "1.1.2.3",
        "1.2.0-beta",
        "01.01.01",
        "1.+2.3",
        "1.0.0/other",
    ] {
        assert!(version_number(bad).is_err());
    }
    let mut release = Release::parse(&serde_json::to_vec(&metadata())?)?;
    assert!(release.newer());
    release.version = VERSION.into();
    assert!(!release.newer());
    release.version = "0.0.1".into();
    assert!(!release.newer());
    Ok(())
}
#[test]
fn only_project_assets_and_https_release_redirects() -> Result<()> {
    for (key, value) in [
        ("draft", json!(true)),
        ("prerelease", json!(true)),
        ("tag_name", json!("v1.1.3")),
    ] {
        let mut m = metadata();
        m[key] = value;
        assert!(Release::parse(&serde_json::to_vec(&m)?).is_err());
    }
    for (key, value) in [
        ("digest", json!("sha256:short")),
        ("size", json!(MAX_EXE + 1)),
        ("state", json!("missing")),
        (
            "browser_download_url",
            json!("https://github.com/untrusted/truck-save-studio.zip"),
        ),
    ] {
        let mut m = metadata();
        m["assets"][0][key] = value;
        assert!(Release::parse(&serde_json::to_vec(&m)?).is_err());
    }
    let mut m = metadata();
    m["assets"][1] = m["assets"][0].clone();
    assert!(Release::parse(&serde_json::to_vec(&m)?).is_err());
    assert!(cdn_url("https://release-assets.githubusercontent.com/a?x=1").is_ok());
    for bad in [
        "http://release-assets.githubusercontent.com/a",
        "https://user@objects.githubusercontent.com/a",
        "https://objects.githubusercontent.com:8000",
        "https://objects.githubusercontent.com.example.org",
        "file:///temp",
    ] {
        assert!(cdn_url(bad).is_err());
    }
    Ok(())
}
#[test]
fn validates_size_manifest_bytes_and_cancellation() -> Result<()> {
    let release = Release::parse(&serde_json::to_vec(&metadata())?)?;
    let good = format!("{}  {EXE}\r\n", digest(b"exe"));
    assert_eq!(executable_hash(good.as_bytes())?, digest(b"exe"));
    assert!(executable_hash(format!("{}  {ZIP}", digest(b"bad")).as_bytes()).is_err());
    assert!(executable_hash(format!("short  {EXE}").as_bytes()).is_err());
    assert!(executable_hash(format!("{good}{good}").as_bytes()).is_err());
    assert_eq!(release.archive.receive(&b"exe"[..], |_| true)?, b"exe");
    assert!(release.archive.receive(&b"exe"[..], |_| false).is_err());
    for bad in ["", "ex", "bad", "exe."] {
        assert!(release.archive.receive(bad.as_bytes(), |_| true).is_err());
    }
    assert!(!is_windows_x64(b"not an exe"));
    Ok(())
}
#[test]
fn updates_read_only_the_verified_root_executable() -> Result<()> {
    use std::io::{Cursor, Write};
    let package = |path: &str, bytes: &[u8]| -> Result<Vec<u8>> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("docs/guide.md", options)?;
        zip.write_all(b"test")?;
        zip.start_file(path, options)?;
        zip.write_all(bytes)?;
        Ok(zip.finish()?.into_inner())
    };
    let mut image = vec![0u8; 128];
    image[..2].copy_from_slice(b"MZ");
    image[60] = 64;
    image[64..70].copy_from_slice(b"PE\0\0\x64\x86");
    image[88..90].copy_from_slice(b"\x0b\x02");
    let hash = digest(&image);
    let zip = package(EXE, &image)?;
    assert_eq!(unpack_program(&zip, &hash)?, image);
    assert!(unpack_program(&zip, &digest(b"other")).is_err());
    assert!(unpack_program(&image, &hash).is_err());
    assert!(unpack_program(&package(EXE, b"bad")?, &digest(b"bad")).is_err());
    for key in [
        "other.exe",
        "../truck-save-studio.exe",
        "bin/truck-save-studio.exe",
    ] {
        assert!(unpack_program(&package(key, &image)?, &hash).is_err());
    }
    Ok(())
}
#[test]
fn current_notes_are_localized_and_stop_at_next_version() -> Result<()> {
    let ru = changes(CHANGELOG, false);
    let en = changes(CHANGELOG, true);
    assert!(!ru.is_empty() && ru != en && ru.len() == en.len());
    let first = CHANGELOG.split("\n## ").nth(1).context("version")?;
    assert_eq!(first.split_whitespace().next(), Some(VERSION));
    assert_eq!(changes(first, false), ru);
    assert_eq!(changes(first, true), en);
    let release = Release::parse(&serde_json::to_vec(&metadata())?)?;
    assert_eq!(release.changes(false), ["Новая версия"]);
    assert_eq!(release.changes(true), ["New release"]);
    Ok(())
}
