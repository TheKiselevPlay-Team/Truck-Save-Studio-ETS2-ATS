#![windows_subsystem = "windows"]
mod audit;
mod ui;
use truck_save_studio::config::Config;
fn launch() -> anyhow::Result<()> {
    let root = std::env::current_exe()?
        .parent()
        .ok_or_else(|| anyhow::anyhow!("path"))?
        .to_owned();
    let data = root.join("data");
    std::fs::create_dir_all(&data)?;
    let file = data.join("settings.json");
    let mut c = Config::load(&file)?;
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--audit")) {
        if let Some(p) = &c.decoder_path {
            anyhow::ensure!(
                c.decoder_hash.as_ref()
                    == Some(&truck_save_studio::backup::digest(
                        &truck_save_studio::backup::read(p)?
                    )),
                "SII_Decrypt.exe"
            );
        }
        return audit::audit(&data, c.decoder_path.as_deref());
    }
    let mut args = std::env::args_os().skip(1);
    let input = match args.next() {
        Some(arg) if arg == "--open-sii" => args.next(),
        arg => arg,
    }
    .map(std::path::absolute)
    .transpose()?;
    if let Some(path) = &input {
        use truck_save_studio::config::Game;
        let mut other = c.clone();
        other.last_game = if c.last_game == Game::Ats {
            Game::Ets2
        } else {
            Game::Ats
        };
        if !other.root().as_os_str().is_empty() && path.starts_with(other.root()) {
            c.last_game = other.last_game;
        }
    }
    if !file.exists() {
        c.save(&file)?;
    }
    let log = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(data.join("studio.log"))?;
    tracing_subscriber::fmt()
        .with_ansi(false)
        .with_max_level(tracing::Level::INFO)
        .with_writer(std::sync::Mutex::new(log))
        .init();
    tracing::info!("start");
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_drag_and_drop(true)
            .with_inner_size(c.window_size)
            .with_min_inner_size([650., 470.])
            .with_icon(ui::theme::icon()),
        ..Default::default()
    };
    eframe::run_native(
        concat!("Truck Save Studio ", env!("CARGO_PKG_VERSION")),
        options,
        Box::new(move |cc| {
            let mut studio = ui::Studio::new(c, root, &cc.egui_ctx);
            studio.start_updates(&cc.egui_ctx);
            studio.open_on_start(input);
            Ok(Box::new(studio))
        }),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}
fn main() {
    if let Err(e) = launch() {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("Truck Save Studio")
            .set_description(format!("{e:#}"))
            .show();
        std::process::exit(1)
    }
}
