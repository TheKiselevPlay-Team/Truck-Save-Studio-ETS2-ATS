use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{self, Error},
    path::{Path, PathBuf},
    process::Command,
};
#[path = "assets/icons/mark.rs"]
mod mark;

// Unmodified SII_Decrypt 1.5.3 x64 (MPL-2.0). Only the build needs network access.
const DECODER_URL: &str = concat!(
    "https://raw.githubusercontent.com/TheLazyTomcat/SII_Decrypt/",
    "683e1d8addc96947967148a29a07e0859736a926/Program_Console/Lazarus/Release/win_x64/SII_Decrypt.exe"
);
const DECODER_SHA256: &str = "3ad9389b328ac47bd2d069068a94abdb816adae26a777c33b627554882fea45f";

fn bundle_decoder(out: &Path) -> io::Result<()> {
    let cache = Path::new("target/decoder/SII_Decrypt.exe");
    let bytes = if cache.try_exists()? {
        fs::read(cache)?
    } else {
        let curl =
            PathBuf::from(env::var_os("SystemRoot").ok_or_else(|| Error::other("SystemRoot"))?)
                .join("System32/curl.exe");
        let download = Command::new(curl)
            .args([
                "-q",
                "--fail",
                "--silent",
                "--show-error",
                "--retry",
                "2",
                "--max-time",
                "60",
                "--max-filesize",
                "1048576",
                DECODER_URL,
            ])
            .output()?;
        if !download.status.success() {
            return Err(Error::other(format!(
                "SII_Decrypt download failed: {}",
                String::from_utf8_lossy(&download.stderr)
            )));
        }
        download.stdout
    };
    if format!("{:x}", Sha256::digest(&bytes)) != DECODER_SHA256 {
        return Err(Error::other(
            "SHA-256 mismatch for target/decoder/SII_Decrypt.exe",
        ));
    }
    if !cache.try_exists()? {
        fs::create_dir_all("target/decoder")?;
        fs::write(cache, &bytes)?;
    }
    fs::write(out.join("SII_Decrypt.exe"), bytes)?;
    println!("cargo:rerun-if-changed={}", cache.display());
    println!("cargo:rustc-env=SII_DECODER_SHA256={DECODER_SHA256}");
    Ok(())
}

fn main() -> io::Result<()> {
    println!("cargo:rerun-if-changed=assets/icons/mark.rs");
    println!("cargo:rerun-if-changed=assets/icons/studio.rc");
    let out = PathBuf::from(env::var_os("OUT_DIR").ok_or_else(|| Error::other("OUT_DIR"))?);
    bundle_decoder(&out)?;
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
