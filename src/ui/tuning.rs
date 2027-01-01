use super::*;
use parts::purchase;
use std::collections::BTreeSet;
use truck_save_studio::operation::{Vehicle, tuning as parts};

type Location = (Option<usize>, Option<usize>);

#[derive(Default)]
pub(super) struct Picker {
    pub(super) tuning_only: bool,
    spaces: Option<Vec<purchase::Space>>,
    garage: String,
    garage_query: String,
    recipient_query: String,
    location: Location,
    donor: Option<Arc<Save>>,
    from: String,
    source_query: String,
    target_query: String,
    selected: BTreeSet<String>,
}
impl Picker {
    pub(super) fn loaded(&mut self, source: Arc<Save>) {
        self.reset_vehicles();
        self.donor = Some(source);
    }
    pub(super) fn sync_recipient(&mut self, target: &Arc<Save>) {
        if self
            .donor
            .as_ref()
            .is_some_and(|d| d.file.path == target.file.path)
        {
            if self
                .donor
                .as_ref()
                .is_some_and(|d| d.file.hash != target.file.hash)
            {
                self.reset_vehicles();
            }
            self.donor = Some(target.clone());
        }
    }
    pub(super) fn reset_vehicles(&mut self) {
        self.from.clear();
        self.source_query.clear();
        self.reset_target();
        self.reset_garage();
    }
    fn reset_garage(&mut self) {
        self.spaces = None;
        self.garage.clear();
        self.garage_query.clear();
    }
    pub(super) fn reset_target(&mut self) {
        self.target_query.clear();
        self.selected.clear();
    }
    pub(super) fn clear_sections(&mut self) {
        self.selected.clear();
    }
}

fn search_field(ui: &mut Ui, t: &Tr, query: &mut String, hint: &str) -> bool {
    ui.horizontal(|ui| {
        let width = (ui.available_width() - ui.spacing().item_spacing.x - 46.).max(64.);
        let changed = ui
            .add(
                TextEdit::singleline(query)
                    .id_salt(hint)
                    .desired_width(width)
                    .hint_text(t(hint)),
            )
            .changed();
        if ui
            .add_enabled(!query.is_empty(), Button::new("×"))
            .on_hover_text(t("clear"))
            .clicked()
        {
            query.clear();
        }
        changed
    })
    .inner
}

fn matches_list<T>(ui: &mut Ui, t: &Tr, matches: &[(T, String)], reset: bool) -> Option<usize> {
    if matches.is_empty() {
        ui.weak(t("searchEmpty"));
        return None;
    }
    let mut selected = None;
    let mut list = ScrollArea::vertical().id_salt("matches");
    if reset {
        list = list.vertical_scroll_offset(0.);
    }
    list.max_height(155.)
        .auto_shrink([false, true])
        .show_list_rows(ui, 32., matches.len(), |ui, rows| {
            for i in rows {
                let text = &matches[i].1;
                if ui
                    .add_sized([ui.available_width(), 32.], Button::new(text).truncate())
                    .on_hover_text(text)
                    .clicked()
                {
                    selected = Some(i);
                }
            }
        });
    selected
}

fn vehicle_list(
    ui: &mut Ui,
    t: &Tr,
    vehicles: &[&Vehicle],
    query: &mut String,
    selected: &str,
) -> Option<String> {
    let mut choice = None;
    ui.add(
        TextEdit::singleline(query)
            .desired_width(ui.available_width())
            .hint_text(t("search")),
    );
    let q = query.trim().to_lowercase();
    let filtered = vehicles
        .iter()
        .filter(|v| {
            q.is_empty()
                || format!("{} {} {} {}", v.model, v.plate, v.garage, v.id)
                    .to_lowercase()
                    .contains(&q)
        })
        .collect::<Vec<_>>();
    if filtered.is_empty() {
        ui.weak(t("empty"));
    } else {
        ScrollArea::vertical()
            .max_height(144.)
            .auto_shrink([false, true])
            .show_list_rows(ui, 44., filtered.len(), |ui, rows| {
                for i in rows {
                    let v = filtered[i];
                    let text = [
                        v.model.as_str(),
                        truck_save_studio::operation::plates::display(&v.plate).as_str(),
                        v.garage.as_str(),
                        if v.current { t("current") } else { "" },
                        v.id.as_str(),
                    ]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · ");
                    let response = ui.add_sized(
                        [ui.available_width(), 44.],
                        Button::new(text.as_str())
                            .selected(v.id == selected)
                            .truncate(),
                    );
                    if response.on_hover_text(text).clicked() {
                        choice = Some(v.id.clone());
                    }
                }
            });
    }
    choice
}

impl Studio {
    pub(super) fn fleet_page(&mut self, ui: &mut Ui) {
        let t = self.tr();
        self.fleet_tabs(ui);
        if self.i.service.is_some() {
            self.service_page(ui);
            return;
        }
        ui.weak(t(if self.i.tuning.tuning_only {
            "tHelp"
        } else {
            "pHelp"
        }));
        if ui.available_width() >= 780. {
            ui.columns(2, |cols| {
                self.source_card(&mut cols[0]);
                self.target_card(&mut cols[1]);
            });
        } else {
            self.source_card(ui);
            ui.add_space(6.);
            self.target_card(ui);
        }
        ui.add_space(8.);
        if !self.i.tuning.recipient_query.trim().is_empty()
            || (!self.i.tuning.tuning_only && !self.i.tuning.garage_query.trim().is_empty())
        {
            return;
        }
        if let Some(source) = self.i.tuning.donor.clone() {
            if let Some(target) = self.save.clone() {
                if self.i.tuning.tuning_only {
                    self.tuning_panel(ui, target, source);
                } else {
                    self.purchase_panel(ui, target, source);
                }
            }
        } else if self.save.is_some() {
            self.fleet(ui);
        }
    }

    fn source_card(&mut self, ui: &mut Ui) {
        let t = self.tr();
        ui.push_id("source", |ui| {
            card(ui, |ui| {
                ui.heading(t("tDonor"));
                let prev = self.i.tuning.location;
                let loc = self.choose_slot(ui, prev.0, prev.1);
                if loc != prev {
                    self.i.tuning.location = loc;
                    self.i.tuning.donor = None;
                    self.i.tuning.reset_vehicles();
                }
                let Some(p) = loc.0.and_then(|i| self.scan.profiles.get(i)) else {
                    return;
                };
                let Some(slot) = loc.1.and_then(|i| p.slots.get(i)) else {
                    return;
                };
                let Some(source) = self.i.tuning.donor.clone() else {
                    if primary(ui, t("tLoad")) {
                        if let Some(s) = &self.save
                            && slot.path.join("game.sii") == s.file.path
                        {
                            self.i.tuning.loaded(s.clone());
                        } else {
                            let profile = p.path.clone();
                            let path = slot.path.clone();
                            let game = self.c.last_game;
                            self.start(ui.ctx(), "load", move || {
                                Ok(Reply::Donor(Arc::new(Save::load(game, &profile, &path)?)))
                            });
                        }
                    }
                    return;
                };
                if ui.button(t("tClose")).clicked() {
                    self.i.tuning = Picker {
                        tuning_only: self.i.tuning.tuning_only,
                        ..Default::default()
                    };
                    return;
                }
                if !source.supported() {
                    ui.weak(t(if self.i.tuning.tuning_only {
                        "tMismatch"
                    } else {
                        "pFormat"
                    }));
                    return;
                }
                let vehicles = source
                    .vehicles
                    .iter()
                    .filter(|x| x.owned && x.trailer == (self.i.page == 2) && !x.model.is_empty())
                    .collect::<Vec<_>>();
                let picker = &mut self.i.tuning;
                if let Some(id) =
                    vehicle_list(ui, &t, &vehicles, &mut picker.source_query, &picker.from)
                    && id != picker.from
                {
                    picker.from = id;
                    picker.reset_target();
                }
            })
        });
    }

    pub(super) fn choose_target(&mut self, loc: Location) {
        if loc != (self.i.p, self.i.slot) {
            let mut picker = std::mem::take(&mut self.i.tuning);
            picker.reset_target();
            picker.reset_garage();
            self.select_slot(loc.0, loc.1);
            self.i.selected.clear();
            self.i.tuning = picker;
        }
    }
    pub(super) fn load_target(&mut self, ctx: &Context) {
        let picker = std::mem::take(&mut self.i.tuning);
        let service = self.i.service;
        let miles = self.i.miles;
        self.load_slot(ctx, self.i.page);
        self.i.service = service;
        self.i.miles = miles;
        self.i.tuning = picker;
    }
    fn target_card(&mut self, ui: &mut Ui) {
        let t = self.tr();
        ui.push_id("target", |ui| {
            card(ui, |ui| {
                ui.heading(t("tTarget"));
                let query = &mut self.i.tuning.recipient_query;
                let changed = search_field(ui, &t, query, "recipientSearch");
                let q = query.trim().to_lowercase();
                if !q.is_empty() {
                    let mut matches = Vec::new();
                    for (pi, profile) in self.scan.profiles.iter().enumerate() {
                        if profile
                            .path
                            .parent()
                            .is_some_and(|d| leaf(d).ends_with(".bak"))
                        {
                            continue;
                        }
                        let cloud = if profile.cloud { " · Steam Cloud" } else { "" };
                        for (si, slot) in profile.slots.iter().enumerate() {
                            let title = format!(
                                "{}{cloud} / {} · {}",
                                profile.name,
                                leaf(&slot.path),
                                slot.date
                            );
                            let key = title.to_lowercase();
                            if q.split_whitespace().all(|word| key.contains(word)) {
                                matches.push(((Some(pi), Some(si)), title));
                            }
                        }
                    }
                    if let Some(i) = matches_list(ui, &t, &matches, changed) {
                        query.clear();
                        self.choose_target(matches[i].0);
                    }
                    return;
                }
                let loc = self.choose_slot(ui, self.i.p, self.i.slot);
                self.choose_target(loc);
                let Some(target) = self.save.clone() else {
                    if loc.1.is_some() && primary(ui, t("tLoadTarget")) {
                        self.load_target(ui.ctx());
                    }
                    return;
                };
                if !target.supported() {
                    ui.weak(t("schema"));
                    return;
                }
                let Some(source) = self.i.tuning.donor.clone() else {
                    ui.weak(t("tReady"));
                    return;
                };
                if target.version != source.version {
                    ui.weak(t(if self.i.tuning.tuning_only {
                        "tMismatch"
                    } else {
                        "pFormat"
                    }));
                    return;
                }
                if !self.i.tuning.tuning_only {
                    self.garage_picker(ui, &target);
                    return;
                }
                let picker = &mut self.i.tuning;
                let from = source.vehicles.iter().find(|v| v.id == picker.from);
                let vehicles = target
                    .vehicles
                    .iter()
                    .filter(|v| {
                        v.owned
                            && v.trailer == (self.i.page == 2)
                            && !v.model.is_empty()
                            && from.is_none_or(|x| {
                                x.model == v.model
                                    && (source.file.path != target.file.path || v.id != x.id)
                            })
                    })
                    .collect::<Vec<_>>();
                ui.weak(t("tTargetHint"));
                if vehicles.is_empty()
                    && let Some(x) = from
                {
                    ui.weak(format!("{}  {}", t("tNoMatch"), x.model));
                    return;
                }
                if let Some(id) = vehicle_list(
                    ui,
                    &t,
                    &vehicles,
                    &mut picker.target_query,
                    &self.i.selected,
                ) && id != self.i.selected
                    && let Some(v) = vehicles.iter().find(|v| v.id == id)
                {
                    self.select_vehicle(&target, v);
                }
            })
        });
    }

    pub(super) fn garage_name(&self, id: &str) -> String {
        let Some(city) = id.strip_prefix("garage.") else {
            return id.to_owned();
        };
        format!("{} · {}", self.city_name(city), city)
    }

    fn garage_picker(&mut self, ui: &mut Ui, target: &Save) {
        let t = self.tr();
        let trailer = self.i.page == 2;
        let mut garage = self.i.tuning.garage.clone();
        let spaces = self
            .i
            .tuning
            .spaces
            .take()
            .unwrap_or_else(|| purchase::garages(target, trailer));
        if spaces.is_empty() {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                t(if trailer { "pNoGarage" } else { "pNoSpace" }),
            );
        } else {
            ui.strong(format!("{} · {}", t("pGarage"), spaces.len()));
            let mut query = std::mem::take(&mut self.i.tuning.garage_query);
            let changed = search_field(ui, &t, &mut query, "pCity");
            let title = |s: &purchase::Space| {
                let city = self.garage_name(&s.garage);
                if trailer {
                    city
                } else {
                    format!("{city} · {} {}", t("pSlot"), s.index + 1)
                }
            };
            let q = query.trim().to_lowercase();
            if q.is_empty() {
                ComboBox::from_id_salt("garage")
                    .width(ui.available_width())
                    .truncate()
                    .selected_text(
                        spaces
                            .iter()
                            .find(|x| x.garage == garage)
                            .map(title)
                            .unwrap_or_else(|| t("pChoose").into()),
                    )
                    .dropdown(ui, |ui| {
                        for s in &spaces {
                            ui.choice(&mut garage, s.garage.clone(), title(s));
                        }
                    });
            } else {
                let matches = spaces
                    .iter()
                    .map(|s| (&s.garage, title(s)))
                    .filter(|(_, label)| label.to_lowercase().contains(&q))
                    .collect::<Vec<_>>();
                if let Some(i) = matches_list(ui, &t, &matches, changed) {
                    garage = matches[i].0.clone();
                    query.clear();
                }
            }
            self.i.tuning.garage_query = query;
            self.i.tuning.garage = garage;
        }
        self.i.tuning.spaces = Some(spaces);
    }
    fn purchase_panel(&mut self, ui: &mut Ui, target: Arc<Save>, source: Arc<Save>) {
        let t = self.tr();
        if !target.supported() || !source.supported() || source.version != target.version {
            return;
        }
        let Some(src) = source
            .vehicles
            .iter()
            .find(|x| x.owned && x.id == self.i.tuning.from && x.trailer == (self.i.page == 2))
        else {
            ui.weak(t("tPickSource"));
            return;
        };
        let garage = self.i.tuning.garage.clone();
        if garage.is_empty() {
            return;
        }
        ui.strong(format!(
            "{}   →   {} · {}",
            self.tuning_label(&source.file.path, &src.id),
            self.tuning_label(&target.file.path, ""),
            self.garage_name(&garage)
        ));
        ui.weak(t("pDetails"));
        if primary(ui, t("pPreview")) {
            let from = src.id.clone();
            self.start(ui.ctx(), "preview", move || {
                Ok(Reply::Plan(Arc::new(purchase::plan(
                    &target, &source, &from, &garage,
                )?)))
            });
        }
    }
    pub(super) fn tuning_label(&self, path: &Path, vehicle: &str) -> String {
        let Some(profile) = self
            .scan
            .profiles
            .iter()
            .find(|p| p.slots.iter().any(|s| path.parent() == Some(&s.path)))
        else {
            return format!("{} · {vehicle}", path.display());
        };
        let slot = path.parent().map(leaf).unwrap_or_default();
        let name = format!(
            "{}{} / {slot}",
            profile.name,
            if profile.cloud { " · Steam Cloud" } else { "" }
        );
        if vehicle.is_empty() {
            return name;
        }
        let v = self
            .save
            .iter()
            .chain(self.i.tuning.donor.iter())
            .find(|s| s.file.path == path)
            .and_then(|s| s.vehicles.iter().find(|v| v.id == vehicle));
        let model = v
            .map(|v| {
                format!(
                    "{} {}",
                    v.model,
                    truck_save_studio::operation::plates::display(&v.plate)
                )
            })
            .unwrap_or_default();
        format!("{name} · {model} · {vehicle}")
    }

    fn tuning_panel(&mut self, ui: &mut Ui, target: Arc<Save>, source: Arc<Save>) {
        let t = self.tr();
        if !source.supported() || !target.supported() || source.version != target.version {
            return;
        }
        let trailer = self.i.page == 2;
        let Some(src) = source
            .vehicles
            .iter()
            .find(|x| x.id == self.i.tuning.from && x.owned && x.trailer == trailer)
        else {
            ui.weak(t("tPickSource"));
            return;
        };
        let Some(v) = target.vehicles.iter().find(|x| {
            x.id == self.i.selected
                && x.owned
                && x.trailer == trailer
                && x.model == src.model
                && (source.file.path != target.file.path || x.id != src.id)
        }) else {
            ui.weak(t("tPickTarget"));
            return;
        };
        ui.strong(format!(
            "{}   →   {}",
            self.tuning_label(&source.file.path, &src.id),
            self.tuning_label(&target.file.path, &v.id)
        ));
        let picker = &mut self.i.tuning;
        let (dest, available) = match (parts::sections(&target, v), parts::sections(&source, src)) {
            (Ok(a), Ok(b)) => (a, b),
            (Err(e), _) | (_, Err(e)) => {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    locale::feedback(&t, &e.to_string()),
                );
                return;
            }
        };
        if available.is_empty() {
            ui.weak(t("tEmpty"));
            return;
        }
        ui.add_space(6.);
        ui.strong(t("tCounts"));
        let mut all = picker.selected.len() == available.len();
        if ui.checkbox(&mut all, t("tAll")).changed() {
            picker.selected.clear();
            if all {
                picker
                    .selected
                    .extend(available.keys().map(|s| s.to_string()));
            }
        }
        for &key in parts::SECTIONS {
            let Some(n) = available.get(key) else {
                continue;
            };
            let mut checked = picker.selected.contains(key);
            let count = dest.get(key).copied().unwrap_or_default();
            if ui
                .checkbox(&mut checked, format!("{}   {count} → {n}", t(key)))
                .changed()
            {
                if checked {
                    picker.selected.insert(key.to_owned());
                } else {
                    picker.selected.remove(key);
                }
            }
        }
        ui.weak(t("tReplace"));
        if ui
            .add_enabled_ui(!picker.selected.is_empty(), |ui| primary(ui, t("tPreview")))
            .inner
        {
            let selected = picker.selected.clone();
            let id = v.id.clone();
            let from = src.id.clone();
            self.start(ui.ctx(), "preview", move || {
                Ok(Reply::Plan(Arc::new(parts::plan(
                    &target, &id, &source, &from, &selected,
                )?)))
            });
        }
    }
}
