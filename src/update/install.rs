use super::{Download, VERSION, is_windows_x64, version_number};
use crate::backup::{digest, read};
use anyhow::{Context, Result, ensure};
use std::{
    fs, io::Write, os::windows::fs::OpenOptionsExt, path::Path, process::Command, thread,
    time::Duration,
};
use uuid::Uuid;

const RECEIPT: &str = "TRUCK_SAVE_STUDIO_RESTART";

impl Download {
    pub fn install(&self) -> Result<()> {
        ensure!(
            version_number(&self.version)? > version_number(VERSION)?
                && is_windows_x64(&self.bytes)
                && digest(&self.bytes) == self.hash,
            "updateInvalid"
        );
        let path = std::env::current_exe().context("updateInstallError")?;
        replace(&path, self, |target, receipt| {
            let mut child = Command::new(target).env(RECEIPT, receipt).spawn()?;
            // Catch a loader failure before telling the old window to close.
            for _ in 0..10 {
                thread::sleep(Duration::from_millis(80));
                if let Some(status) = child.try_wait()? {
                    ensure!(status.success(), "updateInstallError");
                    break;
                }
            }
            Ok(())
        })
    }
}

// Windows permits renaming a running image, but deletion must wait for exit.
// The only executable launched is the verified file at our original path.
fn replace(
    path: &Path,
    update: &Download,
    launch: impl FnOnce(&Path, &str) -> Result<()>,
) -> Result<()> {
    let parent = path.parent().context("updateInstallError")?;
    let mut stage = tempfile::Builder::new()
        .prefix(".stage-update-")
        .tempfile_in(parent)
        .context("updateInstallError")?;
    stage
        .write_all(&update.bytes)
        .context("updateInstallError")?;
    stage.as_file().sync_all().context("updateInstallError")?;
    let stage = stage.into_temp_path();
    ensure!(digest(&read(&stage)?) == update.hash, "updateInvalid");
    let id = Uuid::new_v4();
    let old = parent.join(format!(".tss-{id}.old"));
    let old_hash = digest(&read(path).context("updateInstallError")?);
    ensure!(!old.try_exists()?, "updateInstallError");
    fs::rename(path, &old).context("updateInstallError")?;
    let result = (|| -> Result<()> {
        stage.persist_noclobber(path)?;
        // Deny concurrent writes and renames from the final check through launch.
        let _guard = fs::OpenOptions::new().read(true).share_mode(1).open(path)?;
        ensure!(digest(&read(path)?) == update.hash, "updateInvalid");
        launch(path, &format!("{id}:{old_hash}"))
    })();
    if let Err(error) = result {
        if path.try_exists()? && digest(&read(path)?) != update.hash {
            anyhow::bail!("updateRestoreError");
        }
        fs::rename(&old, path).context("updateRestoreError")?;
        return Err(error.context("updateInstallError"));
    }
    Ok(())
}

/// Called by the replacement only after the native window has initialized.
/// Never interpret command line or environment values as paths.
pub fn finish_restart(root: &Path) -> bool {
    let Ok(receipt) = std::env::var(RECEIPT) else {
        return false;
    };
    retire_previous(root, &receipt)
}
fn retire_previous(root: &Path, receipt: &str) -> bool {
    let Some((id, hash)) = receipt.split_once(':') else {
        return false;
    };
    let Ok(id) = Uuid::parse_str(id) else {
        return false;
    };
    let old = root.join(format!(".tss-{id}.old"));
    let Ok(previous) = read(&old) else {
        return false;
    };
    if !is_windows_x64(&previous) || digest(&previous) != hash {
        return false;
    }
    thread::spawn(move || {
        for _ in 0..80 {
            if fs::remove_file(&old).is_ok() || !old.exists() {
                return;
            }
            thread::sleep(Duration::from_millis(150));
        }
        tracing::warn!("old release still in use");
    });
    true
}

#[cfg(test)]
mod tests;
