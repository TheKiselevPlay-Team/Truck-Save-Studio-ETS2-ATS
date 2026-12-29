use std::{fs, io::Write};
use truck_save_studio::world::Catalog;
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
