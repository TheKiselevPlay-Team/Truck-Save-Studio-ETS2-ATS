use std::{fs, io::Write};
use truck_save_studio::places::Places;
use truck_save_studio::world::Catalog;

#[test]
fn active_city_and_region_names_follow_language_and_profile() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    fs::create_dir(dir.path().join("mod"))?;
    let mut zip = zip::ZipWriter::new(fs::File::create(dir.path().join("mod/Test.scs"))?);
    for (path, data) in [
        (
            "base/def/city/region/sub/demo2.sui",
            "city_data: city.demo2{\n city_name: South\n country: country.data.texas\n}",
        ),
        ("def/city/../demo3.sui", "city_data: city.demo3 {\n}"),
        (
            "def/city/demo.sui",
            "city_data : city.Demo\n{\n city_name: \"Sample\"\n city_name_localized: \"@@town@@\"\n country: Texas\n}",
        ),
        (
            "def/country/texas.sui",
            "country_data: country.data.texas {\n name: \"Texas\"\n iso_country_code: usTX\n name_localized: \"@@state@@\"\n}",
        ),
        (
            "locale/en_us/local.override.sii",
            "key[]: \"town\"\nval[]: \"New Town\"\nkey[]: \"state\"\nval[]: \"Texas\"",
        ),
        (
            "locale/ru_ru/localization.sui",
            "key[]: \"town\"\nval[]: \"Новый город\"\nkey[]: \"state\"\nval[]: \"Техас\"",
        ),
    ] {
        zip.start_file(path, zip::write::SimpleFileOptions::default())?;
        zip.write_all(data.as_bytes())?;
    }
    zip.finish()?;
    let places = Places::active(dir.path(), &[r#""test|Example""#.into()]);
    let city = &places.cities["demo"];
    assert_eq!(places.cities["demo2"].country, "texas");
    assert!(!places.cities.contains_key("demo3"));
    assert_eq!(places.label(&city.key, true), Some("Новый город"));
    assert_eq!(places.label(&city.key, false), Some("New Town"));
    assert_eq!(places.region(&city.country, true), Some(("Техас", true)));
    assert_eq!(places.region(&city.country, false), Some(("Texas", true)));
    assert!(
        Places::active(dir.path(), &["other|Example".into()])
            .cities
            .is_empty()
    );
    assert!(
        Places::active(dir.path(), &["../test|Example".into()])
            .cities
            .is_empty()
    );
    Ok(())
}
#[test]
fn zip_isolation() -> anyhow::Result<()> {
    let t = tempfile::tempdir()?;
    let dir = t.path().join("mod");
    fs::create_dir(&dir)?;
    for (n, key) in [
        ("a.scs", "def/city/demo.sii"),
        ("b.zip", "def/city/demo.sii"),
        ("unsafe.zip", "../outside"),
    ] {
        let mut z = zip::ZipWriter::new(fs::File::create(dir.join(n))?);
        z.start_file(key, zip::write::SimpleFileOptions::default())?;
        z.write_all(b"SiiNunit\n{\ncity_data : city.demo {\n country: example\n}\n}")?;
        z.finish()?;
    }
    fs::write(dir.join("bad.scs"), "SCS#")?;
    let c = Catalog::scan(t.path(), None);
    assert_eq!(c.names["demo"].len(), 2);
    assert_eq!(c.conflicts.len(), 1);
    assert_eq!(c.diagnostics.len(), 2);
    assert!(!t.path().join("outside").exists());
    Ok(())
}
