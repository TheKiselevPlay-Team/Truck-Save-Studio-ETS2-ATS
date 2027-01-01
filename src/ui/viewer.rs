use super::external::Editor;
use super::*;
use truck_save_studio::{
    detector::Format,
    operation::text,
    sii::{export_copy, read_text},
};

#[derive(Default)]
pub(super) struct Reader {
    pub input: Option<PathBuf>,
    pub output: Option<PathBuf>,
    queue: Option<PathBuf>,
    preview: Option<Preview>,
    pub(super) after: Editor,
    prompt: bool,
    converted: Option<Backup>,
    line: usize,
    jump: bool,
}
pub(super) struct Preview {
    hash: String,
    text: Arc<String>,
    starts: Vec<usize>,
    format: Format,
}
impl Preview {
    fn load(path: &Path) -> Result<Self> {
        let file = read_text(path)?;
        let mut starts = vec![0];
        for (offset, _) in file.text.match_indices('\n') {
            if offset + 1 < file.text.len() {
                ensure!(starts.len() < 4_000_000, "manyLines");
                starts.push(offset + 1);
            }
        }
        tracing::info!(lines=starts.len(),format=?file.format,"SII preview");
        Ok(Self {
            hash: file.hash,
            text: Arc::new(file.text),
            starts,
            format: file.format,
        })
    }
    fn row(&self, i: usize) -> &str {
        self.text[self.starts[i]..self.starts.get(i + 1).copied().unwrap_or(self.text.len())]
            .trim_end_matches(['\r', '\n'])
    }
}
#[cfg(test)]
#[test]
fn explorer_path_and_rows() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("игра с пробелами.sii");
    std::fs::write(&path, "SiiNunit\r\n{\r\n# Тест\r\n}\r\n")?;
    let mut c = Config::default();
    c.documents_paths.insert(Game::Ets2, tmp.path().to_owned());
    let ctx = Context::default();
    c.installs
        .entry(Game::Ets2)
        .or_insert_with(|| tmp.path().join("install"));
    let mut app = Studio::new(c, tmp.path().into(), &ctx);
    app.open_on_start(Some(path.clone()));
    for _attempt in 0..500 {
        app.poll(&ctx);
        app.handle_files(&ctx);
        if app.rx.is_none() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(PAGES[app.i.page], "viewer");
    assert_eq!(app.reader.input, Some(path));
    let preview = app
        .reader
        .preview
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("preview missing"))?;
    assert_eq!(preview.starts.len(), 4);
    assert_eq!(preview.row(2), "# Тест");
    Ok(())
}
impl Reader {
    fn can_convert(&self) -> bool {
        self.input.as_deref().is_some_and(text::is_game_file)
            && self
                .preview
                .as_ref()
                .is_some_and(|p| p.format != Format::Text)
    }
    pub fn clear_preview(&mut self) {
        *self = Self {
            queue: self.queue.take(),
            ..Default::default()
        };
    }
    pub fn show(&mut self, preview: Preview) -> bool {
        self.preview = Some(preview);
        self.line = 1;
        self.jump = true;
        self.prompt || self.after != Editor::None
    }
    #[cfg(test)]
    pub fn mock_decoded(&mut self, path: PathBuf, source: &[u8], decoded: &str) {
        self.input = Some(path);
        self.show(Preview {
            format: Format::detect(source),
            hash: backup::digest(source),
            text: Arc::new(decoded.to_owned()),
            starts: vec![0],
        });
    }
}
impl Studio {
    pub(super) fn offer_conversion(&mut self, ctx: &Context) {
        let (Some(path), Some(preview)) = (self.reader.input.clone(), &self.reader.preview) else {
            return;
        };
        if preview.format == Format::Text {
            let target = std::mem::take(&mut self.reader.after);
            self.open_editor(ctx, target);
            return;
        }
        if !text::is_game_file(&path) {
            return;
        }
        let store = self.store();
        let (format, hash, contents) = (preview.format, preview.hash.clone(), preview.text.clone());
        self.start(ctx, "preview", move || {
            Ok(Reply::Plan(Arc::new(text::plan(
                &store, &path, format, &hash, &contents,
            )?)))
        });
    }
    pub(super) fn converted(&mut self, ctx: &Context, backup: Backup, hash: String) {
        self.i.page = 10;
        self.notice = "originalSaved".into();
        if backup.manifest.root == self.c.root() {
            self.backups.insert(0, backup.clone());
        }
        self.reader.converted = Some(backup);
        let (Some(path), Some(preview)) = (&self.reader.input, &mut self.reader.preview) else {
            return;
        };
        if let Some(draft) = self.drafts.get_mut(path)
            && draft.hash == preview.hash
        {
            draft.hash = hash.clone();
        }
        if self.save.as_ref().is_some_and(|s| s.file.path == *path) {
            self.save = None;
            self.world = Arc::default();
        }
        preview.format = Format::Text;
        preview.hash = hash;
        if let Some(slot) = self
            .i
            .p
            .and_then(|i| self.scan.profiles.get_mut(i))
            .and_then(|p| self.i.slot.and_then(|n| p.slots.get_mut(n)))
            && slot.path.join("game.sii") == *path
        {
            slot.format = Format::Text;
        }
        let editor = std::mem::take(&mut self.reader.after);
        self.open_editor(ctx, editor);
    }
    fn open_editor(&mut self, ctx: &Context, editor: Editor) {
        let (Some(path), Some(preview)) = (self.reader.input.clone(), &self.reader.preview) else {
            return;
        };
        if preview.format != Format::Text || editor == Editor::None {
            return;
        }
        let hash = preview.hash.clone();
        self.start(
            ctx,
            if editor == Editor::Explorer {
                "showFile"
            } else {
                "openEditor"
            },
            move || {
                editor.launch(&path, &hash)?;
                Ok(Reply::EditorOpened)
            },
        )
    }
    pub fn open_on_start(&mut self, path: Option<PathBuf>) {
        if path.is_some() {
            self.i.page = 10;
            self.reader.queue = path;
        }
    }
    pub(super) fn handle_files(&mut self, ctx: &Context) {
        if self.rx.is_some() || self.pending.is_some() || self.show_report {
            return;
        }
        if let Some(path) = self
            .reader
            .queue
            .take()
            .or_else(|| ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone())))
        {
            self.preview_file(ctx, path);
            self.reader.prompt = true;
        }
    }
    pub(super) fn preview_file(&mut self, ctx: &Context, path: PathBuf) {
        if self.rx.is_some() {
            return;
        }
        self.i.page = 10;
        // Paths dropped or selected while the other game is active must use
        // their own game root and backup list, just like Explorer launches.
        let mut other = self.c.clone();
        other.last_game = if self.c.last_game == Game::Ats {
            Game::Ets2
        } else {
            Game::Ats
        };
        if !other.root().as_os_str().is_empty()
            && path.starts_with(other.root())
            && !path.starts_with(self.c.root())
        {
            self.c.last_game = other.last_game;
            self.reader.queue = Some(path);
            self.refresh(ctx);
            return;
        }
        if let Some((p, slot)) = self.scan.profiles.iter().enumerate().find_map(|(i, p)| {
            p.slots
                .iter()
                .position(|s| s.path.join("game.sii") == path)
                .map(|n| (i, n))
        }) {
            self.select_slot(Some(p), Some(slot));
        } else {
            self.select_slot(None, None);
        }
        self.reader = Reader {
            input: Some(path.clone()),
            ..Default::default()
        };
        self.start(ctx, "decoding", move || {
            Ok(Reply::Text(Preview::load(&path)?))
        });
    }
    pub(super) fn decrypt_and_reveal(&mut self, ctx: &Context, path: PathBuf) {
        if self.rx.is_some() {
            return;
        }
        self.preview_file(ctx, path);
        self.reader.after = Editor::Explorer;
    }
    pub(super) fn choose_sii(&mut self, ctx: &Context) {
        let t = self.tr();
        if let Some(path) = rfd::FileDialog::new()
            .set_title(t("chooseSii"))
            .add_filter("SII", &["sii"])
            .pick_file()
        {
            self.preview_file(ctx, path);
            self.reader.prompt = true;
        }
    }
    pub(super) fn viewer(&mut self, ui: &mut Ui) {
        let t = self.tr();
        let mut save = None;
        let mut editor = Editor::None;
        let mut open_backup = None;
        card(ui, |ui| {
            let slot = self.slot_fields(ui);
            ui.horizontal_wrapped(|ui| {
                // A standalone game.sii can be converted without a selected profile.
                let ready = self.reader.can_convert();
                if ready || self.reader.input.is_none() {
                    ui.add_enabled_ui(ready || slot.is_some(), |ui| {
                        if primary(ui, t("decryptShow")) {
                            if ready {
                                self.reader.after = Editor::Explorer;
                                self.offer_conversion(ui.ctx());
                            } else if let Some(dir) = &slot {
                                self.decrypt_and_reveal(ui.ctx(), dir.join("game.sii"));
                            }
                        }
                    });
                    if ready && ui.button(t("gameText")).clicked() {
                        self.reader.after = Editor::None;
                        self.offer_conversion(ui.ctx());
                    }
                }
                if ui
                    .add_enabled(slot.is_some(), Button::new(t("decrypt")))
                    .clicked()
                    && let Some(dir) = &slot
                {
                    self.preview_file(ui.ctx(), dir.join("game.sii"));
                }
                if ui
                    .add_enabled(slot.is_some(), Button::new(t("editProfile")))
                    .clicked()
                {
                    self.load_slot(ui.ctx(), 3);
                }
                if self.scan.profiles.is_empty() {
                    ui.weak(t("empty"));
                }
                if ui.button(t("home")).clicked() {
                    self.i.page = 0;
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button(t("chooseSii")).clicked() {
                    self.choose_sii(ui.ctx())
                }
                if let Some(preview) = &self.reader.preview {
                    if ui.button(t("exportSii")).clicked() {
                        let stem = self
                            .reader
                            .input
                            .as_deref()
                            .and_then(Path::file_stem)
                            .unwrap_or_default()
                            .to_string_lossy();
                        if let Some(path) = rfd::FileDialog::new()
                            .set_title(t("exportSii"))
                            .set_directory(&self.root)
                            .set_file_name(format!("{stem}.decoded.sii"))
                            .add_filter("SII", &["sii"])
                            .add_filter("TXT", &["txt"])
                            .save_file()
                        {
                            save = Some((path, preview.text.clone()));
                        }
                    }
                    if ui.button(t("close")).clicked() {
                        self.reader = Reader::default();
                        self.error.clear();
                        self.notice.clear();
                    }
                }
                if ui.button(t("settings")).clicked() {
                    self.i.page = 8;
                }
            });
            if self.reader.can_convert() {
                ui.weak(t("replaceNotice"));
            }
        });
        ui.add_space(8.);
        card(ui, |ui| {
            if let Some(p) = &self.reader.input {
                label(ui, t("source"), p.display());
            }
            if let Some(p) = self.reader.output.clone() {
                label(ui, t("copySaved"), p.display());
                if ui.button(t("open")).clicked()
                    && let Some(parent) = p.parent()
                {
                    self.open(parent)
                }
            }
            if let Some(preview) = &self.reader.preview {
                ui.horizontal_wrapped(|ui| {
                    badge(
                        ui,
                        t(if preview.format == Format::Text {
                            "alreadyText"
                        } else {
                            "decoded"
                        }),
                    );
                    ui.label(format!(
                        "{}   •   {} {}",
                        preview.format.label(),
                        preview.starts.len(),
                        t("rows")
                    ));
                    if preview.format != Format::Text {
                        ui.weak(t("sourceSafe"));
                    }
                });
                if preview.format == Format::Text {
                    if let Some(backup) = &self.reader.converted {
                        ui.colored_label(accent(ui), t("originalSaved"));
                        let dir = backup.dir.clone();
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .button(t("openBackup"))
                                .on_hover_text(dir.display().to_string())
                                .clicked()
                            {
                                open_backup = Some(dir);
                            }
                            if ui.button(t("undoText")).clicked()
                                && let Some(path) = self.reader.input.clone()
                            {
                                self.pending = Some(Pending::UndoText(
                                    Box::new(backup.clone()),
                                    path,
                                    preview.hash.clone(),
                                ));
                            }
                        });
                    }
                    ui.horizontal_wrapped(|ui| {
                        if primary(ui, t("showFile")) {
                            editor = Editor::Explorer;
                        }
                        ui.strong(t("openIn"));
                        if ui.button(t("notepad")).clicked() {
                            editor = Editor::Notepad;
                        }
                        if ui.button("Notepad++").clicked() {
                            editor = Editor::Plus;
                        }
                        if ui.button(t("otherEditor")).clicked() {
                            editor = Editor::Other;
                        }
                    });
                }
                if !self.error.is_empty() {
                    ui.colored_label(ui.visuals().error_fg_color, feedback(&t, &self.error))
                        .on_hover_text(&self.error);
                }
            } else {
                if !self.error.is_empty() {
                    ui.colored_label(ui.visuals().error_fg_color, feedback(&t, &self.error))
                        .on_hover_text(&self.error);
                }
                if let Some(p) = self.reader.input.clone()
                    && self.rx.is_none()
                    && ui.button(t("retry")).clicked()
                {
                    self.preview_file(ui.ctx(), p);
                }
                ui.label(t("dropSii"));
                ui.weak(t("explorerHint"));
                ui.weak(t("decoderBuiltIn"));
            }
        });
        if let Some(dir) = open_backup {
            self.open(&dir);
        }
        if editor != Editor::None {
            self.open_editor(ui.ctx(), editor);
        }
        if let Some((path, text)) = save {
            self.reader.output = None;
            self.start(ui.ctx(), "savingCopy", move || {
                export_copy(&path, &text)?;
                Ok(Reply::Written(path))
            });
        }
        if let Some(preview) = &self.reader.preview {
            let total = preview.starts.len();
            ui.horizontal_wrapped(|ui| {
                ui.label(t("line"));
                ui.add(DragValue::new(&mut self.reader.line).range(1..=total));
                if ui.button(t("go")).clicked() {
                    self.reader.jump = true
                }
                ui.weak(t("readonly"));
            });
            // Bounded pages keep scrolling precise even for very large saves.
            let start = (self.reader.line - 1) / 5000 * 5000;
            let mut area = ScrollArea::both()
                .id_salt(("sii-text", start))
                .max_height((ui.ctx().screen_rect().height() - 395.).max(175.))
                .auto_shrink([false, false]);
            let h = ui.text_style_height(&TextStyle::Monospace);
            if self.reader.jump {
                area = area.vertical_scroll_offset(
                    (self.reader.line - start - 1) as f32 * (h + ui.spacing().item_spacing.y),
                );
                self.reader.jump = false;
            }
            scroll::with_bars(ui, true, |ui| {
                area.scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show_rows(ui, h, (total - start).min(5000), |ui, rows| {
                        for n in rows {
                            let i = n + start;
                            let line = preview.row(i);
                            let sample = line.get(..line.floor_char_boundary(4096)).unwrap_or(line);
                            let mut content = RichText::new(format!(
                                "{:>7}   {}{}",
                                i + 1,
                                sample,
                                if line.len() > sample.len() { "…" } else { "" }
                            ))
                            .monospace();
                            if i + 1 == self.reader.line {
                                content = content.color(accent(ui))
                            }
                            ui.add(Label::new(content).extend());
                        }
                    })
            });
            if total > 5000 {
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(start > 0, Button::new(t("previous")))
                        .clicked()
                    {
                        self.reader.line = start.saturating_sub(5000) + 1;
                        self.reader.jump = true
                    }
                    ui.label(format!(
                        "{}–{} / {}",
                        start + 1,
                        (start + 5000).min(total),
                        total
                    ));
                    if ui
                        .add_enabled(start + 5000 < total, Button::new(t("next")))
                        .clicked()
                    {
                        self.reader.line = start + 5001;
                        self.reader.jump = true
                    }
                });
            }
        }
    }
}
