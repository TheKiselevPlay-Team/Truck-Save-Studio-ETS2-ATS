use std::{
    env, fs,
    io::{self, Error},
    path::PathBuf,
    process::Command,
};
#[path = "assets/icons/mark.rs"]
mod mark;
fn main() -> io::Result<()> {
    println!("cargo:rerun-if-changed=assets/icons/mark.rs");
    println!("cargo:rerun-if-changed=assets/icons/studio.rc");
    let out = PathBuf::from(env::var_os("OUT_DIR").ok_or_else(|| Error::other("OUT_DIR"))?);
    let mut ico = vec![0, 0, 1, 0, 1, 0, 64, 64, 0, 0, 1, 0, 32, 0];
    for n in [
        40 + 64 * 64 * 4 + 64 * 8,
        22,
        40,
        64,
        128,
        0x00200001,
        0,
        64 * 64 * 4,
        0,
        0,
        0,
        0_u32,
    ] {
        ico.extend(n.to_le_bytes());
    }
    for row in mark::pixels().as_chunks::<256>().0.iter().rev() {
        for pixel in row.as_chunks::<4>().0 {
            ico.extend([pixel[2], pixel[1], pixel[0], pixel[3]]);
        }
    }
    ico.extend([0; 512]);
    fs::write(out.join("studio.ico"), ico)?;
    let version = env::var("CARGO_PKG_VERSION").map_err(Error::other)?;
    let numeric = format!(
        "{},{},{},0",
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION_PATCH")
    );
    let resource = fs::read_to_string("assets/icons/studio.rc")?
        .replace("@NUMERIC_VERSION@", &numeric)
        .replace("@VERSION@", &version);
    fs::write(out.join("studio.rc"), resource)?;
    let kits = env::var_os("WindowsSdkDir")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10"));
    let mut tools = vec![];
    for kit in fs::read_dir(kits.join("bin"))? {
        let path = kit?.path().join("x64/rc.exe");
        if path.is_file() {
            tools.push(path)
        }
    }
    tools.sort();
    let rc = tools
        .last()
        .ok_or_else(|| Error::other("Windows SDK rc.exe"))?;
    let status = Command::new(rc)
        .current_dir(&out)
        .args(["/nologo", "/fo", "studio.res", "studio.rc"])
        .status()?;
    if !status.success() {
        return Err(Error::other("rc.exe"));
    }
    println!(
        "cargo:rustc-link-arg-bin=truck-save-studio={}",
        out.join("studio.res").display()
    );
    Ok(())
}
