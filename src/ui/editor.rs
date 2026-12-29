use super::*;
use progress::{ADR, Progress, SKILLS, level_for, level_xp};

#[derive(Clone, Default)]
pub(super) struct Draft {
    pub(super) hash: String,
    edit: Option<Progress>,
    map: MapDraft,
}

#[derive(Clone, Default)]
struct MapDraft {
    cities: bool,
    roads: bool,
    donor: Option<PathBuf>,
}
impl MapDraft {
    fn changed(&self) -> bool {
        self.cities || self.roads || self.donor.is_some()
    }
}

impl Studio {
    fn draft(&self, s: &Save) -> Draft {
        self.drafts
            .get(&s.file.path)
            .filter(|d| d.hash == s.file.hash)
            .cloned()
            .unwrap_or_else(|| Draft {
                hash: s.file.hash.clone(),
                ..Default::default()
            })
    }
    fn put_draft(&mut self, path: &Path, draft: Draft) {
        if draft.edit.is_some() || draft.map.changed() {
            self.drafts.insert(path.to_owned(), draft);
        } else {
            self.drafts.remove(path);
        }
    }
    // Carry only the other page's pending changes across our own verified write.
    pub(super) fn finish_draft(&mut self, map_saved: bool, hash: String) {
        if let Some(s) = self.save.take() {
            let mut draft = self.draft(&s);
            if map_saved {
                draft.map = MapDraft::default();
            } else {
                draft.edit = None;
            }
            draft.hash = hash;
            self.put_draft(&s.file.path, draft);
        }
    }
    pub(super) fn select_slot(&mut self, p: Option<usize>, slot: Option<usize>) {
        if (p, slot) == (self.i.p, self.i.slot) {
            return;
        }
        self.i.p = p;
        self.i.slot = slot;
        self.i.validated = false;
        self.i.compare_index = 0;
        self.i.compare.clear();
        self.save = None;
        self.world = Arc::default();
        self.reader.clear_preview();
        self.error.clear();
        self.notice.clear();
    }
    pub(super) fn load_slot(&mut self, ctx: &Context, page: usize) {
        let Some(p) = self.i.p.and_then(|n| self.scan.profiles.get(n)) else {
            return;
        };
        let Some(slot) = self.i.slot.and_then(|n| p.slots.get(n)) else {
            return;
        };
        let profile = p.path.clone();
        let path = slot.path.clone();
        let c = self.c.clone();
        self.i = Inputs {
            p: self.i.p,
            slot: self.i.slot,
            page: self.i.page,
            archives: self.i.archives,
            ..Default::default()
        };
        self.save = None;
        self.world = Arc::default();
        self.start(ctx, "load", move || {
            let s = Save::load(c.last_game, &profile, &path, pages::decoder(&c)?)?;
            let w = World::from_save(&s);
            Ok(Reply::Loaded(Arc::new(s), Arc::new(w), page))
        })
    }
    pub(super) fn slot_picker(&mut self, ui: &mut Ui) {
        let viewer = self.i.page == 10;
        let map = self.i.page == 4;
        let t = self.tr();
        let (mut profile, mut slot) = (self.i.p, self.i.slot);
        card(ui, |ui| {
            let width = (ui.available_width() / 2. - 16.).clamp(175., 330.);
            let title = |p: &detector::Profile| {
                if p.cloud {
                    format!("{} · Steam Cloud", p.name)
                } else {
                    p.name.clone()
                }
            };
            let desc = |s: &detector::Slot| format!("{}   ·   {}", leaf(&s.path), s.date);
            ui.horizontal_wrapped(|ui| {
                ComboBox::from_id_salt("profilePicker")
                    .width(width)
                    .truncate()
                    .selected_text(
                        profile
                            .and_then(|n| self.scan.profiles.get(n))
                            .map(title)
                            .unwrap_or_else(|| t("pickProfile").into()),
                    )
                    .show_ui(ui, |ui| {
                        for (n, p) in self.scan.profiles.iter().enumerate() {
                            if p.path.parent().is_some_and(|d| leaf(d).ends_with(".bak")) {
                                continue;
                            }
                            if ui
                                .selectable_value(&mut profile, Some(n), title(p))
                                .on_hover_text(p.path.display().to_string())
                                .changed()
                            {
                                slot = None;
                            }
                        }
                    });
                let p = profile.and_then(|n| self.scan.profiles.get(n));
                let slots = p.map_or(&[][..], |p| p.slots.as_slice());
                ui.add_enabled_ui(!slots.is_empty(), |ui| {
                    ComboBox::from_id_salt("savePicker")
                        .width(width)
                        .truncate()
                        .selected_text(slot.and_then(|n| slots.get(n)).map(desc).unwrap_or_else(
                            || {
                                t(if p.is_some() && slots.is_empty() {
                                    "empty"
                                } else {
                                    "pickSlot"
                                })
                                .into()
                            },
                        ))
                        .show_ui(ui, |ui| {
                            for (n, s) in slots.iter().enumerate() {
                                ui.selectable_value(&mut slot, Some(n), desc(s))
                                    .on_hover_text(s.path.display().to_string());
                            }
                        });
                });
            });
            self.select_slot(profile, slot);
            let path = profile
                .and_then(|n| self.scan.profiles.get(n))
                .and_then(|p| slot.and_then(|n| p.slots.get(n)))
                .map(|s| s.path.clone());
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(path.is_some(), |ui| {
                    if viewer
                        && self.reader.input.is_none()
                        && primary(ui, t("decryptShow"))
                        && let Some(dir) = &path
                    {
                        self.decrypt_and_reveal(ui.ctx(), dir.join("game.sii"));
                    }
                    if viewer
                        && ui.button(t("decrypt")).clicked()
                        && let Some(dir) = &path
                    {
                        self.preview_file(ui.ctx(), dir.join("game.sii"));
                    }
                    let open = if viewer {
                        ui.button(t("editProfile")).clicked()
                    } else {
                        primary(ui, t(if map { "editMap" } else { "editProfile" }))
                    };
                    if open {
                        self.load_slot(ui.ctx(), if map { 4 } else { 3 });
                    }
                });
                if self.scan.profiles.is_empty() {
                    ui.weak(t("empty"));
                }
                if ui.button(t("home")).clicked() {
                    self.i.page = 0;
                }
            });
        });
        ui.add_space(8.);
    }
    fn plan_progress(&mut self, ctx: &Context, edit: Progress) {
        let Some(s) = self.save.clone() else { return };
        self.start(ctx, "preview", move || {
            Ok(Reply::Plan(Arc::new(s.profile_plan(&edit)?)))
        });
    }
    fn plan_map(&mut self, ctx: &Context, map: MapDraft) {
        let Some(s) = self.save.clone() else { return };
        let c = self.c.clone();
        let install = self.scan.install.clone();
        self.start(ctx, "preview", move || {
            let changes = if map.roads {
                let Some(dir) = install else {
                    anyhow::bail!("roadInstall")
                };
                s.installed_map_changes(map.cities, &dir)?
            } else if let Some(dir) = map.donor {
                let Some(profile) = dir.parent().and_then(Path::parent) else {
                    anyhow::bail!("mapMismatch")
                };
                let source = Save::load(s.game, profile, &dir, pages::decoder(&c)?)?;
                s.map_changes(map.cities, Some(&source))?
            } else {
                s.map_changes(map.cities, None)?
            };
            Ok(match changes {
                Some(plan) => Reply::Plan(Arc::new(plan)),
                None => Reply::MapUnchanged,
            })
        })
    }
    pub(super) fn clear_map_draft(&mut self) {
        if let Some(s) = self.save.clone() {
            let mut draft = self.draft(&s);
            draft.map = MapDraft::default();
            self.put_draft(&s.file.path, draft);
        }
    }
    pub(super) fn progress_editor(&mut self, ui: &mut Ui, s: &Save) {
        let t = self.tr();
        let original = self.i.original;
        let path = &s.file.path;
        let mut draft = self.draft(s);
        let edit = draft.edit.get_or_insert(original);
        let supported = s.supported();
        ui.horizontal_wrapped(|ui| {
            badge(ui, s.game.short());
            if let Some(p) = self.i.p.and_then(|n| self.scan.profiles.get(n)) {
                ui.strong(&p.name);
            }
            if let Some(dir) = path.parent() {
                ui.label(leaf(dir))
                    .on_hover_text(path.display().to_string());
            }
            if ui.button(t("changeSlot")).clicked() {
                self.i.page = 10;
            }
            if ui
                .add_enabled(supported, Button::new(t("boost")))
                .on_hover_text(t("boostHint"))
                .clicked()
            {
                edit.boost(s.game);
            }
            if supported && *edit != original && primary(ui, t("saveProfile")) {
                self.plan_progress(ui.ctx(), *edit);
            }
        });
        if !supported {
            ui.colored_label(ui.visuals().warn_fg_color, t("schema"));
        }
        ui.add_enabled_ui(supported, |ui| {
            card(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if let Some(m) = &mut edit.money {
                        ui.label(t("money_account")).on_hover_text("money_account");
                        ui.add(
                            DragValue::new(m)
                                .speed(1000)
                                .range(0..=999_999_999_999_i64)
                                .clamp_existing_to_range(false),
                        );
                        ui.separator();
                    }
                    if let Some(x) = &mut edit.xp {
                        ui.label(t("experience_points"))
                            .on_hover_text("experience_points");
                        ui.add(
                            DragValue::new(x)
                                .speed(100)
                                .range(0..=100_000_000)
                                .clamp_existing_to_range(false),
                        );
                        ui.separator();
                        let mut level = level_for(s.game, *x);
                        ui.label(t("standardLevel")).on_hover_text(t("levelHint"));
                        if ui
                            .add(
                                DragValue::new(&mut level)
                                    .range(0..=level_for(s.game, 100_000_000))
                                    .clamp_existing_to_range(false),
                            )
                            .changed()
                        {
                            *x = level_xp(s.game, level);
                        }
                        if ui.button(t("level100")).clicked() {
                            *x = level_xp(s.game, 100);
                        }
                    }
                });
            });
            ui.add_space(8.);
            card(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(t("skillGroup"));
                    if ui.button(t("maxSkills")).clicked() {
                        edit.max_skills();
                    }
                });
                ui.separator();
                let skills = |ui: &mut Ui, edit: &mut Progress| {
                    Grid::new("skillsGrid")
                        .spacing(vec2(12., 6.))
                        .show(ui, |ui| {
                            for (k, n) in SKILLS.iter().zip(&mut edit.skills) {
                                ui.label(t(k)).on_hover_text(*k);
                                if let Some(n) = n {
                                    ui.add(Slider::new(n, 0..=6).integer());
                                } else {
                                    ui.weak("—");
                                }
                                ui.end_row();
                            }
                        });
                };
                let adr = |ui: &mut Ui, edit: &mut Progress| {
                    ui.strong(t("adr")).on_hover_text("adr");
                    if let Some(mask) = &mut edit.adr {
                        for (i, key) in ADR.iter().enumerate() {
                            let mut yes = (*mask & (1 << i)) != 0;
                            if ui.checkbox(&mut yes, t(key)).changed() {
                                *mask ^= 1 << i;
                            }
                        }
                    } else {
                        ui.weak("—");
                    }
                };
                if ui.available_width() > 770. {
                    ui.columns(2, |cols| {
                        skills(&mut cols[0], edit);
                        adr(&mut cols[1], edit);
                    });
                } else {
                    skills(ui, edit);
                    ui.separator();
                    adr(ui, edit);
                }
            });
            ui.add_space(8.);
            let dirty = *edit != original;
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(dirty, |ui| {
                    if primary(ui, t("saveProfile")) {
                        self.plan_progress(ui.ctx(), *edit);
                    }
                    if ui.button(t("discardProfile")).clicked() {
                        *edit = original;
                    }
                });
                if dirty {
                    ui.colored_label(ui.visuals().warn_fg_color, t("unsaved"));
                } else {
                    ui.weak(t("saveHint"));
                }
            });
        });
        if *edit == original {
            draft.edit = None;
        }
        self.put_draft(path, draft);
    }
    pub(super) fn map_editor(&mut self, ui: &mut Ui, s: &Save) {
        let t = self.tr();
        let path = &s.file.path;
        let mut draft = self.draft(s);
        let map = &mut draft.map;
        let missing = self.world.cities_to_open.unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            badge(ui, s.game.short());
            if let Some(p) = self.i.p.and_then(|i| self.scan.profiles.get(i)) {
                ui.strong(&p.name);
            }
            if let Some(slot) = path.parent() {
                ui.label(leaf(slot))
                    .on_hover_text(path.display().to_string());
            }
            if ui.button(t("changeSlot")).clicked() {
                self.select_slot(self.i.p, None);
            }
        });
        let supported = s.supported();
        if !supported {
            ui.colored_label(ui.visuals().warn_fg_color, t("schema"));
        }
        ui.add_enabled_ui(supported, |ui| {
            card(ui, |ui| {
                let w = &self.world;
                let visited = w.progress.get("visited_cities");
                ui.horizontal_wrapped(|ui| {
                    ui.strong(t("mapEdit"));
                    ui.add_enabled(
                        missing > 0,
                        Checkbox::new(
                            &mut map.cities,
                            if w.cities_to_open.is_some() {
                                t("openCities")
                            } else {
                                t("citiesUnavailable")
                            },
                        ),
                    )
                    .on_hover_text(t("cityHint"));
                    if missing > 0 {
                        badge(ui, &format!("+{missing}"));
                    }
                    if let Some(v) = visited {
                        ui.weak(format!("{}  {}", t("visited_cities"), v.len()));
                    }
                });
                let unavailable = if !s.uses_standard_map() {
                    Some("roadMap")
                } else if self.scan.install.is_none() {
                    Some("roadInstall")
                } else {
                    None
                };
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            unavailable.is_none() || map.roads,
                            Checkbox::new(&mut map.roads, t("openRoads")),
                        )
                        .changed()
                        && map.roads
                    {
                        map.donor = None;
                    }
                    ui.weak(t(unavailable.unwrap_or("installedRoadHint")));
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(t("roadsFrom"));
                    let mut options = Vec::new();
                    for p in &self.scan.profiles {
                        if p.path.parent().is_some_and(|d| leaf(d).ends_with(".bak")) {
                            continue;
                        }
                        for slot in &p.slots {
                            if Some(slot.path.as_path()) != path.parent() {
                                options.push((
                                    &slot.path,
                                    format!(
                                        "{}{} / {} · {}",
                                        p.name,
                                        if p.cloud { " · Steam Cloud" } else { "" },
                                        leaf(&slot.path),
                                        slot.date
                                    ),
                                ));
                            }
                        }
                    }
                    ComboBox::from_id_salt("roadSource")
                        .width(310.)
                        .truncate()
                        .selected_text(
                            options
                                .iter()
                                .find(|(p, _)| Some(*p) == map.donor.as_ref())
                                .map_or(t("keepRoads"), |(_, title)| title.as_str()),
                        )
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut map.donor, None, t("keepRoads"));
                            for (p, title) in options {
                                ui.selectable_value(&mut map.donor, Some(p.clone()), title)
                                    .on_hover_text(p.display().to_string());
                            }
                        });
                    if map.donor.is_some() {
                        map.roads = false;
                    }
                });
                if self.notice == "nochange" {
                    if map.changed() {
                        self.notice.clear();
                    } else {
                        ui.label(t("noRoads"));
                    }
                }
                if map.donor.is_some() {
                    ui.weak(t("roadHint"));
                } else if map.roads && !s.active_mods.is_empty() {
                    ui.weak(t("modRoadHint"));
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(map.changed(), |ui| {
                    if primary(ui, t("saveMap")) {
                        self.plan_map(ui.ctx(), map.clone());
                    }
                    if ui.button(t("discardProfile")).clicked() {
                        *map = MapDraft::default();
                    }
                });
                if map.changed() {
                    ui.colored_label(ui.visuals().warn_fg_color, t("unsaved"));
                } else {
                    ui.weak(t("saveHint"));
                }
            });
        });
        self.put_draft(path, draft);
    }
}
