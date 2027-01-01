use super::*;
use std::collections::BTreeSet;
use truck_save_studio::operation::{Vehicle, tuning as parts};

#[derive(Default)]
pub(super) struct Picker {
    pub(super) location: Option<(Option<usize>, Option<usize>)>,
    donor: Option<Arc<Save>>,
    from: String,
    selected: BTreeSet<String>,
}
impl Picker {
    pub(super) fn loaded(&mut self, source: Arc<Save>) {
        self.from.clear();
        self.selected.clear();
        self.donor = Some(source);
    }
}

impl Studio {
    pub(super) fn tuning_panel(&mut self, ui: &mut Ui, s: &Save, v: &Vehicle) {
        let t = self.tr();
        ui.heading(t("tuning"));
        ui.weak(t("tHelp"));
        ui.strong(t("tDonor"));
        let prev = self.i.tuning.location.unwrap_or((self.i.p, self.i.slot));
        let loc = ui
            .push_id("donor", |ui| self.choose_slot(ui, prev.0, prev.1))
            .inner;
        if self.i.tuning.location != Some(loc) {
            self.i.tuning = Picker {
                location: Some(loc),
                ..Default::default()
            };
        }
        let Some(p) = loc.0.and_then(|i| self.scan.profiles.get(i)) else {
            return;
        };
        let Some(slot) = loc.1.and_then(|i| p.slots.get(i)) else {
            return;
        };
        let Some(target) = self.save.clone() else {
            return;
        };
        if self.i.tuning.donor.is_none() {
            if slot.path.join("game.sii") == s.file.path {
                self.i.tuning.loaded(target.clone());
            } else {
                if ui.button(t("tLoad")).clicked() {
                    let profile = p.path.clone();
                    let path = slot.path.clone();
                    let game = s.game;
                    self.start(ui.ctx(), "load", move || {
                        Ok(Reply::Donor(Arc::new(Save::load(game, &profile, &path)?)))
                    });
                }
                return;
            }
        }
        let picker = &mut self.i.tuning;
        let Some(source) = picker.donor.clone() else {
            return;
        };
        if !source.supported() || source.version != s.version {
            ui.colored_label(ui.visuals().warn_fg_color, t("tMismatch"));
            return;
        }
        let vehicles = source
            .vehicles
            .iter()
            .filter(|x| {
                x.owned
                    && x.trailer == v.trailer
                    && !x.model.is_empty()
                    && x.model == v.model
                    && (source.file.path != s.file.path || x.id != v.id)
            })
            .collect::<Vec<_>>();
        let Some(first) = vehicles.first() else {
            ui.weak(format!("{}  {}", t("tNoMatch"), v.model));
            return;
        };
        let title = |x: &Vehicle| {
            format!(
                "{}  {}  {}  {}  {}",
                x.model,
                x.plate,
                x.garage,
                if x.current { t("current") } else { "" },
                x.id
            )
        };
        let current = vehicles
            .iter()
            .copied()
            .find(|x| x.id == picker.from)
            .unwrap_or(first);
        let mut from = current.id.clone();
        ComboBox::from_id_salt("donorVehicle")
            .width(ui.available_width())
            .truncate()
            .selected_text(title(current))
            .show_ui(ui, |ui| {
                for x in &vehicles {
                    ui.selectable_value(&mut from, x.id.clone(), title(x));
                }
            });
        if picker.from != from {
            picker.selected.clear();
            picker.from = from.clone();
        }
        let Some(src) = vehicles.into_iter().find(|x| x.id == from) else {
            return;
        };
        let (dest, available) = match (parts::sections(s, v), parts::sections(&source, src)) {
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
            .add_enabled(!picker.selected.is_empty(), Button::new(t("tPreview")))
            .clicked()
        {
            let selected = picker.selected.clone();
            let id = v.id.clone();
            self.start(ui.ctx(), "preview", move || {
                Ok(Reply::Plan(Arc::new(parts::plan(
                    &target, &id, &source, &from, &selected,
                )?)))
            });
        }
    }
}
