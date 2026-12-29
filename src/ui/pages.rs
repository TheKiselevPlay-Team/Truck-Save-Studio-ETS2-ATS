use super::*;
use truck_save_studio::operation::Vehicle;
pub(super) fn decoder(c: &Config) -> Result<Option<&Path>> {
    if let Some(p) = c.decoder_path.as_ref() {
        ensure!(
            c.decoder_hash.as_ref() == Some(&backup::digest(&backup::read(p)?)),
            "pin"
        );
    }
    Ok(c.decoder_path.as_deref())
}
impl Studio {
    fn profiles(&mut self, ui: &mut Ui) {
        let t = self.tr();
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong(t("profiles"));
                badge(
                    ui,
                    &self
                        .scan
                        .profiles
                        .iter()
                        .filter(|p| {
                            self.i.archives
                                || !p.path.parent().is_some_and(|v| leaf(v).ends_with(".bak"))
                        })
                        .count()
                        .to_string(),
                );
            });
            ui.checkbox(&mut self.i.archives, t("showArchive"));
            ui.separator();
            ScrollArea::vertical()
                .id_salt("profiles")
                .max_height((ui.ctx().screen_rect().height() - 500.).clamp(145., 340.))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if self.scan.profiles.is_empty() {
                        ui.weak(t("empty"));
                    }
                    for (n, p) in self.scan.profiles.iter().enumerate() {
                        let archive = p.path.parent().is_some_and(|v| leaf(v).ends_with(".bak"));
                        if archive && !self.i.archives {
                            continue;
                        }
                        let detail = format!(
                            "{}   •   {}  {}   {}",
                            p.date,
                            t("slots"),
                            p.slots.len(),
                            if archive {
                                t("archive")
                            } else if p.cloud {
                                "Steam Cloud"
                            } else {
                                ""
                            }
                        );
                        if entry(ui, &p.name, &detail, self.i.p == Some(n), &p.path) {
                            self.i.p = Some(n);
                            self.reader.clear_preview();
                            self.i.slot = None;
                            self.save = None;
                            self.world = Arc::default();
                            self.i.compare.clear();
                        }
                    }
                });
            if let Some(p) = self.i.p.and_then(|i| self.scan.profiles.get(i)) {
                let path = p.path.clone();
                label(
                    ui,
                    "profile.sii",
                    if p.has_profile { t("yes") } else { t("no") },
                );
                ui.horizontal_wrapped(|ui| {
                    if ui.button(t("open")).clicked() {
                        self.open(&path)
                    }
                    if ui.button(t("backup")).clicked() {
                        self.pending = Some(Pending::Profile(path))
                    }
                });
            }
        });
    }
    fn slots(&mut self, ui: &mut Ui) {
        let t = self.tr();
        card(ui, |ui| {
            let Some(p) = self.i.p.and_then(|i| self.scan.profiles.get(i)) else {
                ui.strong(t("slots"));
                let h = (ui.ctx().screen_rect().height() - 500.).clamp(145., 340.) / 2.;
                ui.add_space(h);
                ui.vertical_centered(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(36., 36.), Sense::hover());
                    symbol(ui, 6, r.center(), accent(ui));
                    ui.label(t("selectP"));
                });
                ui.add_space(h);
                return;
            };
            ui.horizontal(|ui| {
                ui.strong(t("slots"));
                badge(ui, &p.slots.len().to_string());
            });
            ui.weak(t("chooseSave"));
            ui.separator();
            ScrollArea::vertical()
                .id_salt(("slots", self.i.p))
                .max_height((ui.ctx().screen_rect().height() - 500.).clamp(145., 340.))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if p.slots.is_empty() {
                        ui.weak(t("empty"));
                    }
                    for (n, s) in p.slots.iter().enumerate() {
                        if entry(
                            ui,
                            &leaf(&s.path),
                            &format!(
                                "{}   •   {}   •   {} {}",
                                s.date,
                                s.format.label(),
                                s.files.len(),
                                t("files")
                            ),
                            self.i.slot == Some(n),
                            &s.path,
                        ) {
                            self.i.slot = Some(n);
                            self.reader.clear_preview();
                            self.i.validated = false;
                            self.i.compare_index = 0;
                            self.save = None;
                            self.world = Arc::default();
                            self.i.compare.clear();
                        }
                    }
                });
            if let Some(s) = self.i.slot.and_then(|i| p.slots.get(i)) {
                ui.label(s.files.join("   "));
                let slot = s.path.clone();
                ui.horizontal_wrapped(|ui| {
                    if primary(ui, t("read")) {
                        self.load_slot(ui.ctx(), 1);
                    }
                    if ui.button(t("editProfile")).clicked() {
                        self.load_slot(ui.ctx(), 3);
                    }
                    if ui.button(t("decrypt")).clicked() {
                        self.preview_file(ui.ctx(), slot.join("game.sii"));
                    }
                    if ui.button(t("decryptShow")).clicked() {
                        self.decrypt_and_reveal(ui.ctx(), slot.join("game.sii"));
                    }
                    if ui.button(t("open")).clicked() {
                        self.open(&slot)
                    }
                });
            }
        });
    }
    pub(super) fn selection(&mut self, ui: &mut Ui) {
        let t = self.tr();
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                badge(ui, self.c.last_game.short());
                ui.strong(self.c.last_game.name());
                if !self.scan.version.is_empty() {
                    ui.weak(&self.scan.version);
                }
                if primary(ui, t("chooseSii")) {
                    self.choose_sii(ui.ctx())
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button(t("choose")).clicked()
                    && let Some(p) = rfd::FileDialog::new().pick_folder()
                {
                    let folder = p.join(self.c.last_game.name());
                    self.c
                        .documents_paths
                        .insert(self.c.last_game, if folder.is_dir() { folder } else { p });
                    self.refresh(ui.ctx());
                }
                ui.label(self.c.root().display().to_string());
            });
        });
        ui.add_space(5.);
        if ui.available_width() > 750. {
            ui.columns(2, |u| {
                self.profiles(&mut u[0]);
                self.slots(&mut u[1]);
            });
        } else {
            self.profiles(ui);
            self.slots(ui);
        }
        if !self.scan.errors.is_empty()
            && ui
                .button(format!("!   {}    {}", t("diag"), self.scan.errors.len()))
                .clicked()
        {
            self.i.page = 7
        }
    }
    pub(super) fn fleet(&mut self, ui: &mut Ui) {
        let Some(s) = self.save.clone() else { return };
        let t = self.tr();
        let trailer = self.i.page == 2;
        ui.horizontal_wrapped(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.i.search)
                    .desired_width(235.)
                    .hint_text(t("search")),
            );
            for (i, key) in ["all", "owned", "current"].iter().enumerate() {
                ui.selectable_value(&mut self.i.filter, i, t(key));
            }
            ui.checkbox(&mut self.i.reverse, t("reverse"));
        });
        let q = self.i.search.to_lowercase();
        let mut vehicles = s
            .vehicles
            .iter()
            .filter(|v| {
                v.trailer == trailer
                    && (self.i.filter == 0
                        || self.i.filter == 1 && v.owned
                        || self.i.filter == 2 && v.current)
                    && format!("{} {} {}", v.model, v.id, v.plate)
                        .to_lowercase()
                        .contains(&q)
            })
            .collect::<Vec<_>>();
        if self.i.reverse {
            vehicles.reverse()
        }
        if !vehicles.iter().any(|v| v.id == self.i.selected) {
            self.i.selected = String::new();
            if let Some(v) = vehicles.first() {
                self.select_vehicle(&s, v)
            }
        }
        if vehicles.is_empty() {
            ui.weak(t("empty"));
            return;
        }
        if !s.supported() {
            ui.colored_label(ui.visuals().warn_fg_color, t("schema"));
        }
        if ui.available_width() > 880. {
            ui.columns(2, |u| {
                self.list(&mut u[0], &s, &vehicles);
                self.details(&mut u[1], &s);
            });
        } else {
            self.list(ui, &s, &vehicles);
            self.details(ui, &s);
        }
    }
    fn select_vehicle(&mut self, s: &Save, v: &Vehicle) {
        self.i.selected = v.id.clone();
        self.i.source = 0;
        self.i.all = false;
        let d = &s.file.doc;
        self.i.km = d
            .find_unit(&v.id)
            .and_then(|u| d.find_field(u, "odometer"))
            .and_then(|x| x.parse().ok())
            .unwrap_or(0);
        let (a, b) = v.plate.rsplit_once('|').unwrap_or_default();
        self.i.plate = a.into();
        self.i.country = b.into();
    }
    fn list(&mut self, ui: &mut Ui, s: &Save, vs: &[&Vehicle]) {
        let t = self.tr();
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong(t("model"));
                badge(ui, &vs.len().to_string());
            });
            ScrollArea::vertical()
                .max_height(if ui.ctx().screen_rect().width() < 1150. {
                    200.
                } else {
                    520.
                })
                .show_rows(ui, 56., vs.len(), |ui, rows| {
                    for i in rows {
                        let v = vs[i];
                        let title = format!(
                            "{}  {}",
                            if v.model.is_empty() { &v.id } else { &v.model },
                            v.plate
                        );
                        let desc = format!(
                            "{}   {}   {}",
                            if v.owned { t("owned") } else { t("other") },
                            if v.current { t("current") } else { "" },
                            v.garage
                        );
                        if entry(ui, &title, &desc, self.i.selected == v.id, Path::new(&v.id)) {
                            self.select_vehicle(s, v)
                        }
                    }
                });
        });
    }
    fn details(&mut self, ui: &mut Ui, s: &Save) {
        let t = self.tr();
        let Some(v) = s.vehicles.iter().find(|v| v.id == self.i.selected) else {
            return;
        };
        let d = &s.file.doc;
        let Some(u) = d.find_unit(&v.id) else { return };
        card(ui, |ui| {
            ui.strong(&v.id);
            for (k, x) in d.values(u) {
                if matches!(
                    k,
                    "odometer"
                        | "integrity_odometer"
                        | "fuel_relative"
                        | "cargo_mass"
                        | "trailer_definition"
                        | "license_plate"
                        | "trip_distance_km"
                ) {
                    property(ui, &t, k, x);
                }
            }
            ui.collapsing(t("details"), |ui| {
                for (k, x) in d.values(u) {
                    if k.contains("wear") {
                        property(ui, &t, k, x)
                    }
                }
                for (k, (_, x)) in &v.parts {
                    label(ui, t(k), x)
                }
            });
            if !v.owned || !s.supported() {
                ui.weak(t("only"));
                return;
            }
            ui.separator();
            ui.strong(t("edit"));
            ui.checkbox(&mut self.i.all, t("whole"));
            let ids = if self.i.all {
                s.vehicles
                    .iter()
                    .filter(|other| other.owned && other.trailer == v.trailer)
                    .map(|x| x.id.clone())
                    .collect()
            } else {
                vec![v.id.clone()]
            };
            if ui
                .button(format!("{}   ·   {}", t("repair"), ids.len()))
                .clicked()
            {
                self.request(ui.ctx(), ids.clone(), Request::Repair)
            }
            if !v.trailer {
                ui.horizontal_wrapped(|ui| {
                    ui.add(Slider::new(&mut self.i.fuel, 0..=100).suffix(" %"));
                    if primary(ui, t("fuel")) {
                        self.request(ui.ctx(), ids.clone(), Request::Fuel(self.i.fuel))
                    }
                });
            }
            if self.i.all {
                return;
            }
            if !v.trailer {
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        DragValue::new(&mut self.i.km)
                            .range(0..=99_999_999)
                            .suffix(format!(" {}", t("km"))),
                    );
                    if ui.button(t("mileage")).clicked() {
                        self.request(ui.ctx(), ids.clone(), Request::Mileage(self.i.km))
                    }
                });
            }
            if !v.plate.is_empty() {
                ui.collapsing(t("plate"), |ui| {
                    ui.add(TextEdit::singleline(&mut self.i.plate).char_limit(12));
                    ui.weak("A–Z   0–9   -");
                    let countries = s
                        .vehicles
                        .iter()
                        .filter_map(|v| v.plate.rsplit_once('|').map(|(_, c)| c.to_owned()))
                        .collect::<std::collections::BTreeSet<_>>();
                    ComboBox::from_label(t("country"))
                        .selected_text(locale::country(&t, &self.i.country))
                        .show_ui(ui, |ui| {
                            for id in countries {
                                ui.selectable_value(
                                    &mut self.i.country,
                                    id.clone(),
                                    locale::country(&t, &id),
                                )
                                .on_hover_text(id);
                            }
                        });
                    if ui.button(t("preview")).clicked() {
                        self.request(
                            ui.ctx(),
                            ids.clone(),
                            Request::Plate(self.i.plate.clone(), self.i.country.clone()),
                        )
                    }
                });
            }
            if !v.trailer && !v.parts.is_empty() {
                ui.collapsing(t("transfer"), |ui| {
                    ui.weak(t("transfernote"));
                    let options = s
                        .vehicles
                        .iter()
                        .filter(|x| x.owned && !x.trailer && x.id != v.id && x.model == v.model)
                        .collect::<Vec<_>>();
                    if options.is_empty() {
                        ui.weak(t("empty"));
                        return;
                    }
                    ComboBox::from_label(t("source"))
                        .selected_text(
                            options
                                .get(self.i.source)
                                .map(|x| x.id.as_str())
                                .unwrap_or("—"),
                        )
                        .show_ui(ui, |ui| {
                            for (i, x) in options.iter().enumerate() {
                                ui.selectable_value(&mut self.i.source, i, &x.id);
                            }
                        });
                    if let Some(src) = options.get(self.i.source) {
                        for (k, (_, path)) in &src.parts {
                            ui.label(path);
                            if v.parts.contains_key(k) && ui.button(t(k)).clicked() {
                                self.request(
                                    ui.ctx(),
                                    ids.clone(),
                                    Request::Transfer((*src).clone(), k.into()),
                                )
                            }
                        }
                    }
                });
            }
        });
    }
    pub(super) fn profile(&mut self, ui: &mut Ui) {
        let t = self.tr();
        let Some(s) = self.save.clone() else { return };
        self.progress_editor(ui, &s);
        ui.collapsing(t("profileDetails"), |ui| {
            label(ui, t("profile"), s.profile.display());
            label(ui, t("save"), s.file.path.display());
            label(ui, t("saveVersion"), &s.version);
            ui.collapsing(t("clone"), |ui| {
                ui.label(t("cloneHint"));
                if ui.button(t("source")).clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("config", &["cfg"])
                        .pick_file()
                {
                    let g = s.game;
                    let profile = s.profile.clone();
                    self.start(ui.ctx(), "preview", move || {
                        Ok(Reply::Plan(Arc::new(
                            truck_save_studio::operation::transfer::preferences(
                                g, &profile, &path,
                            )?,
                        )))
                    })
                }
            });

            if let Some(p) = &s.user {
                for unit in &p.doc.units {
                    for (k, v) in p.doc.values(unit) {
                        if matches!(
                            k,
                            "cached_experience"
                                | "cached_distance"
                                | "map_path"
                                | "version"
                                | "active_mods"
                        ) {
                            property(ui, &t, k, v)
                        }
                    }
                }
            }
        });
    }
    pub(super) fn compare(&mut self, ui: &mut Ui) {
        let t = self.tr();
        if let Some(p) = self.i.p.and_then(|p| self.scan.profiles.get(p)) {
            let slots = &p.slots;
            ComboBox::from_id_salt("compare")
                .selected_text(
                    slots
                        .get(self.i.compare_index)
                        .map(|x| leaf(&x.path))
                        .unwrap_or_default(),
                )
                .show_ui(ui, |ui| {
                    for (i, v) in slots.iter().enumerate() {
                        ui.selectable_value(&mut self.i.compare_index, i, leaf(&v.path));
                    }
                });
            if ui.button(t("compare")).clicked()
                && let Some(slot) = slots.get(self.i.compare_index)
            {
                let c = self.c.clone();
                let a = self.world.clone();
                let path = p.path.clone();
                let dir = slot.path.clone();
                self.start(ui.ctx(), "load", move || {
                    let b = Save::load(c.last_game, &path, &dir, decoder(&c)?)?;
                    Ok(Reply::Comparison(a.compare(&World::from_save(&b))))
                })
            }
            for row in &self.i.compare {
                if let Some((key, rest)) = row.split_once("   ") {
                    label(ui, &field(&t, key), rest)
                } else {
                    ui.label(row);
                }
            }
        }
    }
}
fn entry(ui: &mut Ui, title: &str, desc: &str, selected: bool, path: &Path) -> bool {
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 56.), Sense::click());
    let c = if selected {
        ui.visuals().selection.bg_fill
    } else if response.hovered() || response.has_focus() {
        ui.visuals().widgets.hovered.weak_bg_fill
    } else {
        ui.visuals().extreme_bg_color
    };
    let p = ui.painter_at(r);
    p.rect_filled(r, 7, c);
    if selected {
        p.rect_filled(Rect::from_min_size(r.min, vec2(4., 56.)), 2, accent(ui));
    }
    p.text(
        r.min + vec2(12., 8.),
        Align2::LEFT_TOP,
        title,
        FontId::proportional(15.),
        ui.visuals().text_color(),
    );
    p.text(
        r.min + vec2(12., 31.),
        Align2::LEFT_TOP,
        desc,
        FontId::proportional(12.),
        accent(ui),
    );
    response
        .on_hover_text(format!("{title}\n{desc}\n{}", path.display()))
        .clicked()
}
pub(super) fn combo(
    ui: &mut Ui,
    title: &str,
    current: &mut String,
    items: impl Iterator<Item = String>,
) {
    ComboBox::from_label(title)
        .width(200.)
        .selected_text(if current.is_empty() {
            "—"
        } else {
            current.as_str()
        })
        .show_ui(ui, |ui| {
            ui.selectable_value(current, String::new(), "—");
            for s in items {
                ui.selectable_value(current, s.clone(), s);
            }
        });
}
