use super::*;
use std::{ffi::OsStr, io::Read, process::Stdio};

#[test]
fn failed_launch_restores_the_previous_file() -> Result<()> {
    let root = tempfile::tempdir()?;
    let path = root.path().join("studio.exe");
    fs::write(&path, b"original")?;
    let mut download = Download {
        bytes: b"new".to_vec(),
        hash: digest(b"new"),
        version: "0.0.0".into(),
    };
    assert!(download.install().is_err());
    assert!(replace(&path, &download, |_, _| anyhow::bail!("launch failed")).is_err());
    assert_eq!(fs::read(&path)?, b"original");
    download.hash = digest(b"different");
    assert!(replace(&path, &download, |_, _| Ok(())).is_err());
    assert_eq!(fs::read(&path)?, b"original");
    assert_eq!(fs::read_dir(root.path())?.count(), 1);
    assert!(!retire_previous(root.path(), "../studio.exe:123"));
    Ok(())
}

#[test]
fn replaces_active_image() -> Result<()> {
    const NAME: &str = "update-test-copy.exe";
    let me = std::env::current_exe()?;
    if me.file_name() == Some(OsStr::new(NAME)) {
        // Keep this isolated copy mapped until the parent finishes the swap.
        std::io::stdin().read_exact(&mut [0])?;
        return Ok(());
    }
    let root = tempfile::tempdir()?;
    let path = root.path().join(NAME);
    fs::copy(&me, &path)?;
    let settings = root.path().join("data");
    fs::create_dir(&settings)?;
    fs::write(settings.join("settings.json"), b"{}")?;
    let mut old = Command::new(&path)
        .args(["--exact", "update::install::tests::replaces_active_image"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()?;
    let mut input = old.stdin.take().context("stdin")?;
    let mut bytes = read(&me)?;
    assert!(is_windows_x64(&bytes));
    bytes.extend_from_slice(b"TEST");
    let update = Download {
        hash: digest(&bytes),
        bytes,
        version: "100.0.0".to_owned(),
    };
    let mut marker = String::new();
    replace(&path, &update, |target, receipt| {
        marker = receipt.to_owned();
        ensure!(old.try_wait()?.is_none(), "child must still be running");
        let status = Command::new(target)
            .arg("--list")
            .stdout(Stdio::null())
            .status()?;
        ensure!(status.success(), "replacement did not start");
        Ok(())
    })?;
    assert_eq!(read(&path)?, update.bytes);
    input.write_all(&[1])?;
    assert!(old.wait()?.success());
    assert!(retire_previous(root.path(), &marker));
    for _ in 0..50 {
        if fs::read_dir(root.path())?.count() == 2 {
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(fs::read_dir(root.path())?.count(), 2);
    assert_eq!(fs::read(settings.join("settings.json"))?, b"{}");
    Ok(())
}
