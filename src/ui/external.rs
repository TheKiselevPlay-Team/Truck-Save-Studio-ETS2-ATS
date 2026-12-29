use super::*;
use anyhow::Context as _;
use std::{env, os::windows::ffi::OsStrExt, process::Command, ptr};
use truck_save_studio::detector::Format;
use windows_sys::Win32::{
    System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
    UI::Shell::{
        ILCreateFromPathW, ILFree, OAIF_EXEC, OAIF_HIDE_REGISTRATION, OPENASINFO,
        SHOpenFolderAndSelectItems, SHOpenWithDialog,
    },
};

#[derive(Clone, Copy, PartialEq, Default)]
pub(super) enum Editor {
    #[default]
    None,
    Explorer,
    Notepad,
    Plus,
    Other,
}

fn plus_path() -> Option<PathBuf> {
    ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"]
        .into_iter()
        .filter_map(env::var_os)
        .map(|root| PathBuf::from(root).join(r"Notepad++\notepad++.exe"))
        .find(|p| p.is_absolute() && p.is_file())
}

impl Editor {
    pub fn choose(&mut self, ui: &mut Ui, t: &Tr) {
        ui.horizontal_wrapped(|ui| {
            ui.strong(t("afterConvert"));
            ui.selectable_value(self, Self::None, t("saveOnly"));
            ui.selectable_value(self, Self::Explorer, t("explorer"));
            ui.selectable_value(self, Self::Notepad, t("notepad"));
            ui.selectable_value(self, Self::Plus, "Notepad++");
            ui.selectable_value(self, Self::Other, t("otherEditor"));
        });
    }
    pub fn launch(self, path: &Path, expected: &str) -> Result<()> {
        ensure!(
            path.is_absolute()
                && path
                    .extension()
                    .is_some_and(|n| n.eq_ignore_ascii_case("sii")),
            "Unsafe path"
        );
        let bytes = backup::read(path)?;
        ensure!(
            Format::detect(&bytes) == Format::Text && backup::digest(&bytes) == expected,
            "Source changed"
        );
        drop(bytes);
        let exe = match self {
            Self::None => return Ok(()),
            Self::Other => return shell(path, false).context("editorFailed"),
            Self::Explorer => return shell(path, true).context("explorerFailed"),
            Self::Notepad => PathBuf::from(env::var_os("SystemRoot").context("editorFailed")?)
                .join(r"System32\notepad.exe"),
            Self::Plus => plus_path().context("noPlus")?,
        };
        ensure!(exe.is_absolute() && exe.is_file(), "editorFailed");
        Command::new(&exe)
            .arg(path)
            .current_dir(exe.parent().context("editorFailed")?)
            .spawn()
            .context("editorFailed")?;
        Ok(())
    }
}

// Called on a fresh worker thread, without changing file associations.
fn shell(path: &Path, reveal: bool) -> Result<()> {
    let file: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let info = OPENASINFO {
        pcszFile: file.as_ptr(),
        pcszClass: ptr::null(),
        oaifInFlags: OAIF_EXEC | OAIF_HIDE_REGISTRATION,
    };
    // SAFETY: 'file' is NUL terminated and lives through both shell calls.
    // With cidl=0 the full PIDL selects a single file in its parent folder.
    // Each allocated PIDL and successful COM initialization is released here.
    let status = unsafe {
        let result = CoInitializeEx(ptr::null(), COINIT_APARTMENTTHREADED as u32);
        ensure!(result >= 0, "COM {result:#x}");
        let status = if reveal {
            let item = ILCreateFromPathW(file.as_ptr());
            if item.is_null() {
                CoUninitialize();
                anyhow::bail!("PIDL");
            }
            let hr = SHOpenFolderAndSelectItems(item, 0, ptr::null(), 0);
            ILFree(item);
            hr
        } else {
            SHOpenWithDialog(ptr::null_mut(), &info)
        };
        CoUninitialize();
        status
    };
    // HRESULT_FROM_WIN32(ERROR_CANCELLED)
    ensure!(
        status >= 0 || (!reveal && status as u32 == 0x800704c7),
        "Shell {status:#x}"
    );
    Ok(())
}
