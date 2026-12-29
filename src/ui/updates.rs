use super::*;
use truck_save_studio::update::{self, Download, Release};

pub(super) const PAGE: usize = 11;
enum Event {
    Checked(Release),
    Progress(u64),
    Ready(Download),
}

#[derive(Default)]
pub(super) struct Updates {
    worker: Option<mpsc::Receiver<Result<Event>>>,
    latest: Option<Release>,
    downloaded: Option<Download>,
    received: Option<u64>,
    error: Option<&'static str>,
    restarted: bool,
}

impl Updates {
    pub(super) fn available(&self) -> Option<&Release> {
        self.latest.as_ref().filter(|release| release.newer())
    }
    fn start(&mut self, ctx: &Context, download: Option<Release>) {
        if self.worker.is_some() {
            return;
        }
        self.received = download.as_ref().map(|_| 0);
        self.error = None;
        let (tx, rx) = mpsc::channel();
        self.worker = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = if let Some(release) = download {
                release
                    .download(|n| tx.send(Ok(Event::Progress(n))).is_ok())
                    .map(Event::Ready)
            } else {
                update::latest().map(Event::Checked)
            };
            if tx.send(result).is_ok() {
                ctx.request_repaint();
            }
        });
    }
    pub(super) fn poll(&mut self, ctx: &Context) {
        let Some(rx) = self.worker.as_ref() else {
            return;
        };
        loop {
            match rx.try_recv() {
                Ok(Ok(Event::Progress(n))) => {
                    self.received = Some(n);
                    continue;
                }
                Ok(Ok(Event::Checked(release))) => {
                    self.latest = Some(release);
                }
                Ok(Ok(Event::Ready(package))) => {
                    self.downloaded = Some(package);
                }
                Ok(Err(e)) => {
                    self.error = Some(match e.to_string().as_str() {
                        "updateInvalid" => "updateInvalid",
                        "updateLimit" => "updateLimit",
                        _ => "updateOffline",
                    })
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(120));
                    return;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.error = Some("updateOffline"),
            }
            self.worker = None;
            self.received = None;
            break;
        }
    }
    fn cancel(&mut self) {
        self.worker = None;
        self.received = None;
        self.downloaded = None;
        self.error = None;
    }
}

impl Studio {
    // Explicit startup hook keeps the audit and synthetic UI tests offline.
    pub fn start_updates(&mut self, ctx: &Context) {
        if update::finish_restart(&self.root) {
            self.updates.restarted = true;
            self.i.page = PAGE;
        } else if self.c.check_updates_on_start {
            self.updates.start(ctx, None);
        }
    }
    fn install_download(&mut self, ctx: &Context) {
        if !self.drafts.is_empty()
            || self.rx.is_some()
            || self.pending.is_some()
            || self.show_report
        {
            return;
        }
        if self.c.save(&self.root.join("data/settings.json")).is_err() {
            self.updates.error = Some("updateInstallError");
            return;
        }
        if let Some(download) = self.updates.downloaded.take() {
            self.start(ctx, "updateInstalling", move || {
                download.install()?;
                Ok(Reply::Restart)
            });
        }
    }

    pub(super) fn update_page(&mut self, ui: &mut Ui) {
        let t = self.tr();
        let english = self.c.language == "en";
        let available = self.updates.available().cloned();
        let mut install = false;
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                logo(ui);
                ui.strong("Truck Save Studio");
                badge(
                    ui,
                    &format!("{}  {}", t("installedVersion"), update::VERSION),
                );
                if let Some(ref release) = available {
                    ui.colored_label(
                        accent(ui),
                        format!("{}  {}", t("updateAvailable"), release.version()),
                    );
                }
            });
            ui.add_space(8.);
            if self.updates.restarted {
                ui.label(t("updateSuccess"));
            }
            if let Some(key) = self.updates.error {
                ui.colored_label(ui.visuals().error_fg_color, t(key));
            }
            if self.updates.worker.is_some() {
                if let (Some(bytes), Some(release)) = (self.updates.received, &available) {
                    let ratio = bytes as f32 / release.size() as f32;
                    ui.add(ProgressBar::new(ratio).show_percentage().animate(true));
                    ui.label(format!(
                        "{}   {:.1} / {:.1} {}",
                        t("updateDownloading"),
                        bytes as f64 / 1048576.,
                        release.size() as f64 / 1048576.,
                        t("updateMb")
                    ));
                } else {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(t("updateChecking"));
                    });
                }
                if ui.button(t("cancel")).clicked() {
                    self.updates.cancel();
                }
            } else if self.updates.downloaded.is_some() {
                ui.label(t("updateVerified"));
                if !self.drafts.is_empty() {
                    ui.colored_label(ui.visuals().warn_fg_color, t("updateUnsaved"));
                }
                ui.horizontal_wrapped(|ui| {
                    ui.add_enabled_ui(
                        self.drafts.is_empty()
                            && self.rx.is_none()
                            && self.pending.is_none()
                            && !self.show_report,
                        |ui| {
                            install = primary(ui, t("updateInstall"));
                        },
                    );
                    if ui.button(t("updateDiscard")).clicked() {
                        self.updates.cancel();
                    }
                });
            } else {
                if self.updates.latest.is_some()
                    && available.is_none()
                    && self.updates.error.is_none()
                {
                    ui.label(t("upToDate"));
                }
                ui.horizontal_wrapped(|ui| {
                    if let Some(ref release) = available
                        && primary(
                            ui,
                            format!(
                                "{}  ·  {:.1} {}",
                                t("updateDownload"),
                                release.size() as f64 / 1048576.,
                                t("updateMb")
                            ),
                        )
                    {
                        self.updates.start(ui.ctx(), available.clone());
                    }
                    let check = if available.is_none() {
                        primary(ui, t("updateCheck"))
                    } else {
                        ui.button(t("updateCheck")).clicked()
                    };
                    if check {
                        self.updates.start(ui.ctx(), None);
                    }
                });
            }
            ui.add_space(6.);
            ui.checkbox(&mut self.c.check_updates_on_start, t("updateAuto"));
            ui.weak(t("updatePrivacy"));
        });
        if install {
            self.install_download(ui.ctx());
        }
        if let Some(release) = available {
            notes_card(ui, &t, release.version(), release.changes(english));
        }
        notes_card(
            ui,
            &t,
            update::VERSION,
            update::changes(update::CHANGELOG, english),
        );
    }
}

fn notes_card(ui: &mut Ui, t: &Tr, version: &str, notes: Vec<String>) {
    ui.add_space(10.);
    card(ui, |ui| {
        ui.strong(format!("{}  ·  {version}", t("updateChanges")));
        ui.add_space(4.);
        if notes.is_empty() {
            ui.weak(t("updateNoNotes"));
        }
        for note in notes {
            ui.horizontal_top(|ui| {
                ui.colored_label(accent(ui), "•");
                ui.add(Label::new(note).wrap());
            });
            ui.add_space(3.);
        }
    });
}
