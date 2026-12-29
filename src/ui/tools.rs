use super::pages::combo;
use super::*;
use egui_extras::{Column, TableBuilder};
impl Studio {
    fn scan_mods(&mut self, ui: &mut Ui) {
        let t = self.tr();
        if ui.button(t("mapscan")).clicked() {
            let r = self.c.root();
            let i = self.scan.install.clone();
            self.start(ui.ctx(), "mapscan", move || {
                Ok(Reply::Mods(Arc::new(Catalog::scan(&r, i.as_deref()))))
            })
        }
    }
    pub(super) fn map(&mut self, ui: &mut Ui) {
        let t = self.tr();
        if let Some(save) = self.save.clone() {
            self.map_editor(ui, &save);
            ui.add_space(8.);
        }
        let w = self.world.clone();
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                badge(ui, &format!("{}   {}", t("cities"), w.cities.len()));
                badge(
                    ui,
                    &format!(
                        "{}   {}",
                        t("base"),
                        w.cities.values().map(Vec::len).sum::<usize>()
                    ),
                );
                self.scan_mods(ui);
            });
            ui.horizontal_wrapped(|ui| {
                ui.add(TextEdit::singleline(&mut self.i.search).hint_text(t("city")));
            });
            let q = self.i.search.to_lowercase();
            let rows = w
                .cities
                .iter()
                .filter(|(id, _)| id.contains(&q) || self.city_name(id).to_lowercase().contains(&q))
                .collect::<Vec<_>>();
            TableBuilder::new(ui)
                .striped(true)
                .max_scroll_height(250.)
                .column(Column::remainder().clip(true))
                .column(Column::remainder().clip(true))
                .column(Column::auto())
                .header(28., |mut row| {
                    for k in ["city", "country", "base"] {
                        row.col(|ui| {
                            ui.strong(t(k));
                        });
                    }
                })
                .body(|body| {
                    body.rows(28., rows.len(), |mut row| {
                        let (id, bases) = rows[row.index()];
                        row.col(|ui| {
                            let title = self.city_name(id);
                            if ui.selectable_label(self.i.city == *id, title).clicked() {
                                self.i.city = id.clone();
                                self.i.translation.clear()
                            }
                        });
                        row.col(|ui| {
                            ui.label(
                                self.definition(id)
                                    .map(|d| locale::country(&t, &d.2))
                                    .unwrap_or(t("notfound")),
                            );
                        });
                        row.col(|ui| {
                            ui.label(bases.len().to_string());
                        });
                    })
                });
            if let Some(bases) = w.cities.get(&self.i.city) {
                let id = self.i.city.clone();
                label(ui, "ID", &id);
                if let Some((src, name, _)) = self.definition(&id) {
                    label(ui, t("origin"), name);
                    label(ui, t("source"), src);
                }
                ui.horizontal_wrapped(|ui| {
                    ui.text_edit_singleline(&mut self.i.translation);
                    if ui.button(t("translate")).clicked() && !self.i.translation.trim().is_empty()
                    {
                        self.c
                            .translations
                            .insert(self.key(&id), self.i.translation.trim().into());
                    }
                });
                ui.label(bases.join("   "));
            }
        });
        card(ui, |ui| {
            ui.strong(t("progress"));
            for (k, v) in &w.progress {
                ui.collapsing(format!("{}    {}", field(&t, k), v.len()), |ui| {
                    ui.label(v.iter().take(200).cloned().collect::<Vec<_>>().join("   "));
                });
            }
            ui.collapsing(format!("{}   {}", t("garages"), w.garages.len()), |ui| {
                ScrollArea::vertical()
                    .id_salt("garages")
                    .max_height(225.)
                    .show_rows(ui, 24., w.garages.len(), |ui, range| {
                        for i in range {
                            if let Some((id, status)) = w.garages[i].split_once(" • status ") {
                                ui.label(format!("{id}   •   {} {status}", t("status")));
                            }
                        }
                    });
            });
            self.compare(ui);
        });
    }
    fn definition(&self, id: &str) -> Option<&(String, String, String)> {
        self.catalog
            .names
            .get(id)
            .filter(|a| a.len() == 1)
            .and_then(|a| a.first())
    }
    fn key(&self, id: &str) -> String {
        format!(
            "{}|{}|{id}",
            self.c.last_game.short(),
            self.definition(id).map(|a| a.0.as_str()).unwrap_or("save")
        )
    }
    pub(super) fn city_name(&self, id: &str) -> String {
        let original = self.definition(id).map(|v| v.1.as_str()).unwrap_or(id);
        if self.c.language == "ru" {
            let fallback = match (self.c.last_game, id) {
                (Game::Ets2, "berlin") => "Берлин",
                (Game::Ets2, "munchen") => "Мюнхен",
                (Game::Ets2, "paris") => "Париж",
                (Game::Ets2, "london") => "Лондон",
                (Game::Ats, "las_vegas") => "Лас-Вегас",
                (Game::Ats, "los_angeles") => "Лос-Анджелес",
                _ => original,
            };
            let name = self
                .c
                .translations
                .get(&self.key(id))
                .map(String::as_str)
                .unwrap_or(fallback);
            if name != original {
                return format!("{name}   /   {original}");
            }
        }
        original.into()
    }
    pub(super) fn jobs(&mut self, ui: &mut Ui) {
        let t = self.tr();
        let w = self.world.clone();
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.i.market, false, t("freightMarket"));
                ui.selectable_value(&mut self.i.market, true, t("cargoMarket"));
            });
            for origin in [true, false] {
                ui.push_id(origin, |ui| {
                    let (mut country, mut city, mut base) = if origin {
                        (
                            self.i.from_country.clone(),
                            self.i.from_city.clone(),
                            self.i.from.clone(),
                        )
                    } else {
                        (
                            self.i.to_country.clone(),
                            self.i.to_city.clone(),
                            self.i.to.clone(),
                        )
                    };
                    ui.strong(t(if origin { "source" } else { "target" }));
                    let countries = w
                        .cities
                        .keys()
                        .filter_map(|id| self.definition(id).map(|d| d.2.clone()))
                        .collect::<std::collections::BTreeSet<_>>();
                    let before = country.clone();
                    if !countries.is_empty() {
                        ComboBox::from_label(t("country"))
                            .selected_text(if country.is_empty() {
                                t("all")
                            } else {
                                locale::country(&t, &country)
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut country, String::new(), t("all"));
                                for id in countries {
                                    ui.selectable_value(
                                        &mut country,
                                        id.clone(),
                                        locale::country(&t, &id),
                                    )
                                    .on_hover_text(id);
                                }
                            });
                    }
                    if country != before {
                        city.clear();
                        base.clear()
                    }
                    let before = city.clone();
                    ComboBox::from_label(t("city"))
                        .width(210.)
                        .selected_text(if city.is_empty() {
                            "—".to_owned()
                        } else {
                            self.city_name(&city)
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut city, String::new(), "—");
                            for (id, sites) in &w.cities {
                                if !sites.is_empty()
                                    && (country.is_empty()
                                        || self.definition(id).is_some_and(|d| d.2 == country))
                                {
                                    ui.selectable_value(&mut city, id.clone(), self.city_name(id));
                                }
                            }
                        });
                    if city != before {
                        base.clear()
                    }
                    combo(
                        ui,
                        t("base"),
                        &mut base,
                        w.cities
                            .iter()
                            .filter(|(k, _)| {
                                (city.is_empty() || **k == city)
                                    && (country.is_empty()
                                        || self.definition(k).is_some_and(|d| d.2 == country))
                            })
                            .flat_map(|(_, v)| v.iter().cloned()),
                    );
                    if origin {
                        self.i.from_country = country;
                        self.i.from_city = city;
                        self.i.from = base;
                    } else {
                        self.i.to_country = country;
                        self.i.to_city = city;
                        self.i.to = base;
                    }
                });
            }
            combo(ui, t("cargo"), &mut self.i.cargo, w.cargo.iter().cloned());
            if self.i.market {
                let owned = self
                    .save
                    .iter()
                    .flat_map(|s| s.vehicles.iter())
                    .filter(|v| v.current && v.owned && v.trailer)
                    .map(|v| v.id.clone());
                combo(ui, t("trailer"), &mut self.i.trailer, owned);
                ui.label(t("trailerNeeded"));
            }
            let matches = w
                .offers
                .iter()
                .filter(|o| {
                    (self.i.from_city.is_empty()
                        || o.from
                            .rsplit_once('.')
                            .is_some_and(|(_, city)| city == self.i.from_city))
                        && (self.i.to_city.is_empty()
                            || o.to
                                .rsplit_once('.')
                                .is_some_and(|(_, city)| city == self.i.to_city))
                        && (self.i.from_country.is_empty()
                            || o.from
                                .rsplit_once('.')
                                .and_then(|(_, city)| self.definition(city))
                                .is_some_and(|d| d.2 == self.i.from_country))
                        && (self.i.to_country.is_empty()
                            || o.to
                                .rsplit_once('.')
                                .and_then(|(_, city)| self.definition(city))
                                .is_some_and(|d| d.2 == self.i.to_country))
                        && (self.i.from.is_empty() || o.from == self.i.from)
                        && (self.i.to.is_empty() || o.to == self.i.to)
                        && (self.i.cargo.is_empty() || o.cargo == self.i.cargo)
                })
                .collect::<Vec<_>>();
            if primary(ui, t("check")) {
                self.i.validated = true
            }
            if self.i.validated {
                let ok = !self.i.market
                    && !matches.is_empty()
                    && !self.i.from.is_empty()
                    && !self.i.to.is_empty()
                    && !self.i.cargo.is_empty()
                    && self.i.from != self.i.to;
                ui.label(t(if ok { "linked" } else { "invalid" }));
                ui.colored_label(ui.visuals().warn_fg_color, t("market"));
            }
            ui.weak(t("only"));
            if !self.i.market {
                label(ui, t("offers"), matches.len());
                ScrollArea::vertical().max_height(240.).show_rows(
                    ui,
                    28.,
                    matches.len(),
                    |ui, rows| {
                        for i in rows {
                            let o = matches[i];
                            if ui
                                .add(
                                    Button::new(format!("{} → {}  /  {}", o.from, o.to, o.cargo))
                                        .truncate(),
                                )
                                .on_hover_text(format!("{} • {}", o.id, o.trailer))
                                .clicked()
                            {
                                self.i.from = o.from.clone();
                                self.i.to = o.to.clone();
                                self.i.cargo = o.cargo.clone();
                                self.i.from_city =
                                    o.from.rsplit('.').next().unwrap_or_default().into();
                                self.i.to_city = o.to.rsplit('.').next().unwrap_or_default().into();
                            }
                        }
                    },
                );
            }
        });
    }
    pub(super) fn backups(&mut self, ui: &mut Ui) {
        let t = self.tr();
        let root = self.store().base;
        ui.label(root.display().to_string());
        if ui.button(t("openBackup")).clicked() {
            self.open(&root)
        }
        if self.backups.is_empty() {
            ui.weak(t("empty"));
        }
        for index in 0..self.backups.len() {
            let b = &self.backups[index];
            let m = &b.manifest;
            let mut open = None;
            card(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    badge(ui, m.game.short());
                    ui.strong(t(if m.operation == "restore" {
                        "copyName"
                    } else {
                        &m.operation
                    }));
                    ui.label(
                        chrono::DateTime::parse_from_rfc3339(&m.time)
                            .map(|d| d.format("%Y-%m-%d   %H:%M:%S").to_string())
                            .unwrap_or_else(|_| m.time.clone()),
                    );
                });
                ui.label(format!(
                    "{}   /   {}",
                    m.profile.display(),
                    m.slot.as_deref().unwrap_or("—")
                ));
                label(
                    ui,
                    t("files"),
                    format!(
                        "{}   •   {:.1} {}",
                        m.files.len(),
                        m.files.iter().map(|e| e.size as f64).sum::<f64>() / 1024.,
                        t("kib")
                    ),
                );
                ui.horizontal_wrapped(|ui| {
                    if ui.button(t("open")).clicked() {
                        open = Some(b.dir.clone())
                    }
                    if ui.button(t("restore")).clicked() {
                        self.pending = Some(Pending::Restore(Box::new(b.clone())))
                    }
                    if ui.button(t("trash")).clicked() {
                        self.pending = Some(Pending::Trash(Box::new(b.clone())))
                    }
                });
            });
            if let Some(p) = open {
                self.open(&p)
            }
        }
    }
    pub(super) fn diagnostics(&mut self, ui: &mut Ui) {
        let t = self.tr();
        card(ui, |ui| {
            label(ui, t("path"), self.c.root().display());
            if let Some(i) = &self.scan.install {
                label(ui, t("install"), i.display())
            }
            label(ui, t("version"), &self.scan.version);
            label(ui, t("profiles"), self.scan.profiles.len());
            label(
                ui,
                t("slots"),
                self.scan
                    .profiles
                    .iter()
                    .map(|p| p.slots.len())
                    .sum::<usize>(),
            );
            if let Some(p) = &self.c.decoder_path {
                label(ui, t("decoder"), p.display())
            } else {
                ui.weak(t("trust"));
            }
            for e in &self.scan.errors {
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    format!(
                        "{} • {}",
                        t("fileError"),
                        e.split(" • ").next().unwrap_or_default()
                    ),
                )
                .on_hover_text(e);
            }
            list(ui, "DLC", &self.scan.dlc);
            list(ui, "game.log.txt", &self.scan.log_mods);
            if let Some(s) = &self.save {
                ui.separator();
                label(
                    ui,
                    t("format"),
                    format!("{}   /   {}", s.file.format.label(), s.version),
                );
                label(ui, t("units"), s.file.doc.units.len());
                let files = s
                    .files
                    .iter()
                    .map(|row| {
                        row.split_whitespace()
                            .map(|token| match token {
                                "uset" => t("parameters"),
                                "config_lines" => t("controls"),
                                _ => token,
                            })
                            .collect::<Vec<_>>()
                            .join(" ")
                    })
                    .collect::<Vec<_>>();
                list(ui, t("files"), &files);
                ui.label(t(if s.supported() { "supported" } else { "schema" }));
                for e in &s.errors {
                    let (name, detail) = e.split_once(" • ").unwrap_or(("", e));
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        format!("{name}  {}", feedback(&t, detail)),
                    )
                    .on_hover_text(e);
                }
                list(ui, t("deps"), &s.dependencies);
                list(ui, t("order"), &s.active_mods);
                label(ui, t("invalid"), self.world.invalid);
                label(ui, t("offers"), self.world.offers.len());
            }
        });
        card(ui, |ui| {
            ui.strong(t("mods"));
            self.scan_mods(ui);
            ui.weak(t("unverified"));
            let c = &self.catalog;
            for (k, n) in &c.counts {
                label(ui, &field(&t, k), n)
            }
            list(ui, t("archives"), &c.sources);
            let deps = c
                .deps
                .iter()
                .map(|s| {
                    s.split(" • ")
                        .map(|v| {
                            if v.starts_with("dlc_dependencies") {
                                t("modDependency")
                            } else if v.starts_with("compatible_versions") {
                                t("compatibleVersions")
                            } else {
                                v
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(" • ")
                })
                .collect::<Vec<_>>();
            list(ui, t("deps"), &deps);
            list(ui, t("conflicts"), &c.conflicts);
            ui.collapsing(
                format!("{}   {}", t("warning"), c.diagnostics.len()),
                |ui| {
                    ScrollArea::vertical()
                        .id_salt("archiveWarnings")
                        .max_height(225.)
                        .show_rows(ui, 24., c.diagnostics.len(), |ui, range| {
                            for i in range {
                                let raw = &c.diagnostics[i];
                                ui.add(
                                    Label::new(format!(
                                        "{} • {}",
                                        raw.split(" • ").next().unwrap_or_default(),
                                        t("archiveError")
                                    ))
                                    .truncate(),
                                )
                                .on_hover_text(raw);
                            }
                        });
                },
            );
        });
    }
    pub(super) fn settings(&mut self, ui: &mut Ui) {
        let t = self.tr();
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong(t("language"));
                for (lang, name) in [("ru", "Русский"), ("en", "English")] {
                    if ui
                        .selectable_value(&mut self.c.language, lang.into(), name)
                        .changed()
                    {
                        ui.ctx().request_discard("language");
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.strong(t("theme"));
                for k in ["dark", "light"] {
                    ui.selectable_value(&mut self.c.theme, k.into(), t(k));
                }
                let mut compact = self.c.density == "compact";
                if ui.checkbox(&mut compact, t("compact")).changed() {
                    self.c.density = if compact { "compact" } else { "comfortable" }.into()
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut self.c.check_updates_on_start, t("updateAuto"));
                if ui.button(t("updates")).clicked() {
                    self.i.page = updates::PAGE;
                }
            });
        });
        card(ui, |ui| {
            ui.strong(t("decoder"));
            ui.label(t("trust"));
            if ui.button(t("chooseSii")).clicked() {
                self.choose_sii(ui.ctx());
            }
            if let Some(p) = &self.c.decoder_path {
                ui.label(p.display().to_string());
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("SII_Decrypt.exe …").clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("SII_Decrypt", &["exe"])
                        .pick_file()
                {
                    if !path
                        .file_name()
                        .is_some_and(|name| name.eq_ignore_ascii_case("SII_Decrypt.exe"))
                    {
                        self.error = "SII_Decrypt.exe".into();
                        return;
                    }
                    match backup::read(&path) {
                        Ok(b) => {
                            self.c.decoder_hash = Some(backup::digest(&b));
                            self.c.decoder_path = Some(path);
                            self.refresh(ui.ctx())
                        }
                        Err(e) => self.error = e.to_string(),
                    }
                }
                if ui.button(t("clear")).clicked() {
                    self.c.decoder_path = None;
                    self.c.decoder_hash = None;
                    self.refresh(ui.ctx())
                }
            });
            let g = self.c.last_game;
            for k in ["root", "install", "path"] {
                ui.separator();
                ui.strong(t(k));
                let p = match k {
                    "root" => self.store().base,
                    "path" => self.c.root(),
                    _ => self.scan.install.clone().unwrap_or_default(),
                };
                ui.label(p.display().to_string());
                ui.push_id(k, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(t("choose")).clicked()
                            && let Some(p) = rfd::FileDialog::new().pick_folder()
                        {
                            match k {
                                "root" => self.c.backup_root = Some(p),
                                "path" => {
                                    self.c.documents_paths.insert(g, p);
                                }
                                _ => {
                                    self.c.installs.insert(g, p);
                                }
                            }
                            self.refresh(ui.ctx())
                        }
                        if ui.button(t("clear")).clicked() {
                            match k {
                                "root" => self.c.backup_root = None,
                                "path" => {
                                    self.c.documents_paths.remove(&g);
                                }
                                _ => {
                                    self.c.installs.remove(&g);
                                }
                            }
                            self.refresh(ui.ctx())
                        }
                    });
                });
            }
        });
        card(ui, |ui| {
            ui.strong(t("config"));
            for key in ["g_console", "g_developer"] {
                if ui.button(t(key)).clicked() {
                    let game = self.c.last_game;
                    let root = self.c.root();
                    self.start(ui.ctx(), "preview", move || {
                        Ok(Reply::Plan(Arc::new(config_plan(game, &root, key)?)))
                    });
                }
            }
        });
    }
}
fn list(ui: &mut Ui, title: &str, values: &[String]) {
    ui.collapsing(format!("{title}   {}", values.len()), |ui| {
        ScrollArea::vertical()
            .id_salt(title)
            .max_height(225.)
            .show_rows(ui, 24., values.len(), |ui, range| {
                for i in range {
                    ui.add(Label::new(format!("{}    {}", i + 1, values[i])).truncate())
                        .on_hover_text(&values[i]);
                }
            });
    });
}
