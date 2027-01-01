use super::*;
use truck_save_studio::{
    geography,
    operation::{
        Vehicle,
        plates::{self, Plate},
    },
};

impl Studio {
    pub(super) fn fleet_tabs(&mut self, ui: &mut Ui) {
        let t = self.tr();
        let prev = (self.i.service, self.i.tuning.tuning_only);
        ui.horizontal_wrapped(|ui| {
            for (only, key) in [(false, "pMode"), (true, "tuning")] {
                if ui
                    .selectable_label(
                        self.i.service.is_none() && self.i.tuning.tuning_only == only,
                        t(key),
                    )
                    .clicked()
                {
                    self.i.service = None;
                    self.i.tuning.tuning_only = only;
                }
            }
            ui.separator();
            for key in ["refuel", "repair", "license_plate", "odometer"] {
                if key == "refuel" && self.i.page == 2 {
                    continue;
                }
                ui.selectable_value(&mut self.i.service, Some(key), t(key));
            }
        });
        if prev != (self.i.service, self.i.tuning.tuning_only) {
            self.i.all = false;
            self.i.permanent = false;
            self.i.tuning.clear_sections();
        }
        ui.add_space(5.);
    }
    pub(super) fn service_page(&mut self, ui: &mut Ui) {
        let t = self.tr();
        card(ui, |ui| {
            ui.strong(t("serviceSelect"));
            let loc = self.choose_slot(ui, self.i.p, self.i.slot);
            self.choose_target(loc);
            if self.save.is_none() && loc.1.is_some() && primary(ui, t("serviceLoad")) {
                self.load_target(ui.ctx());
            }
            if self.scan.profiles.is_empty() {
                ui.weak(t("empty"));
            }
        });
        ui.add_space(8.);
        self.fleet(ui);
    }

    pub(super) fn service_controls(&mut self, ui: &mut Ui, s: &Save, v: &Vehicle) {
        let t = self.tr();
        let Some(key) = self.i.service else {
            ui.weak(t("serviceHint"));
            return;
        };
        ui.strong(t(key));
        let Some(u) = s.file.doc.find_unit(&v.id) else {
            return;
        };
        let group = matches!(key, "repair" | "refuel");
        if group {
            ui.checkbox(&mut self.i.all, t("whole"));
        }
        let ids = if group && self.i.all {
            s.vehicles
                .iter()
                .filter(|x| x.owned && x.trailer == v.trailer)
                .map(|x| x.id.clone())
                .collect::<Vec<_>>()
        } else {
            vec![v.id.clone()]
        };
        match key {
            "refuel" if !v.trailer => {
                ui.horizontal_wrapped(|ui| {
                    ui.add(Slider::new(&mut self.i.fuel, 0..=100).suffix(" %"));
                    if ui.button(t("fullTank")).clicked() {
                        self.i.fuel = 100;
                    }
                });
                if primary(
                    ui,
                    format!("{} · {} % × {}", t("fuel"), self.i.fuel, ids.len()),
                ) {
                    self.request(ui.ctx(), ids, Request::Fuel(self.i.fuel));
                }
            }
            "repair" => {
                ui.checkbox(&mut self.i.permanent, t("restoreWear"));
                ui.weak(t(if v.trailer {
                    "repairTrailer"
                } else {
                    "repairTruck"
                }));
                if primary(ui, format!("{} · {}", t("repairAction"), ids.len())) {
                    self.request(
                        ui.ctx(),
                        ids,
                        if self.i.permanent {
                            Request::RestoreWear
                        } else {
                            Request::Repair
                        },
                    );
                }
            }
            "odometer" => {
                if s.file.doc.find_field(u, "odometer").is_none() {
                    ui.weak(t("serviceMissing"));
                    return;
                }
                let ats = s.game == Game::Ats;
                ui.horizontal_wrapped(|ui| {
                    if ats {
                        ui.selectable_value(&mut self.i.miles, false, t("km"));
                        ui.selectable_value(&mut self.i.miles, true, t("mi"));
                    }
                    if ats && self.i.miles {
                        let mut mi = (f64::from(self.i.km) / 1.609344).round() as u32;
                        if ui
                            .add(
                                DragValue::new(&mut mi)
                                    .range(0..=62_137_118)
                                    .suffix(format!(" {}", t("mi"))),
                            )
                            .changed()
                        {
                            self.i.km = (f64::from(mi) * 1.609344).round() as u32;
                        }
                        ui.weak(format!("{} {}", self.i.km, t("km")));
                    } else {
                        ui.add(
                            DragValue::new(&mut self.i.km)
                                .range(0..=99_999_999)
                                .suffix(format!(" {}", t("km"))),
                        );
                    }
                });
                ui.weak(t("mileageHint"));
                if primary(ui, t("mileage")) {
                    self.request(ui.ctx(), ids, Request::Mileage(self.i.km));
                }
            }
            "license_plate" => {
                if s.file.doc.find_field(u, "license_plate").is_none() {
                    ui.weak(t("serviceMissing"));
                    return;
                }
                if plate_editor(
                    ui,
                    &t,
                    &mut self.i.plate,
                    s,
                    v.trailer,
                    self.c.language == "ru",
                ) {
                    self.request(ui.ctx(), ids, Request::Registration(self.i.plate.clone()));
                }
            }
            _ => (),
        }
    }
}

fn location(t: &Tr, game: Game, id: &str, ru: bool) -> String {
    let name = if game == Game::Ats {
        let label = t(&format!("state.{id}"));
        if label == "?" { id } else { label }
    } else {
        geography::country(id).map_or_else(|| locale::country(t, id), |n| n.label(ru))
    };
    match plates::style(game, id) {
        Some(style) => format!(
            "{} · {name}{}",
            style.code,
            if style.mod_only { " *" } else { "" }
        ),
        None => name.to_owned(),
    }
}

fn plate_editor(ui: &mut Ui, t: &Tr, p: &mut Plate, s: &Save, trailer: bool, ru: bool) -> bool {
    let game = s.game;
    let title = |id: &str| location(t, game, id, ru);
    let mut id = p.country.clone();
    ui.label(t(if game == Game::Ats {
        "lpState"
    } else {
        "country"
    }));
    ComboBox::from_id_salt("plate_country")
        .width(ui.available_width())
        .truncate()
        .selected_text(title(&id))
        .show_ui(ui, |ui| {
            for style in plates::catalog(game) {
                ui.selectable_value(&mut id, style.id.into(), title(style.id));
            }
            for country in s
                .vehicles
                .iter()
                .filter_map(|x| x.plate.rsplit_once('|').map(|(_, id)| id))
                .filter(|c| plates::style(game, c).is_none())
                .collect::<std::collections::BTreeSet<_>>()
            {
                ui.selectable_value(&mut id, country.to_owned(), title(country));
            }
        });
    if id != p.country {
        *p = Plate::with_country(game, &id);
    }
    if p.needs_mod(game) {
        ui.colored_label(ui.visuals().warn_fg_color, t("lpMod"));
    }
    let mask = p.mask(game, trailer);
    if !mask.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut p.custom, false, t("lpTemplate"));
            ui.selectable_value(&mut p.custom, true, t("lpCustom"));
        });
    }
    let mut hint = if p.custom { "ABC 123" } else { mask }.to_owned();
    let region = if !p.custom {
        match id.as_str() {
            "russia" => Some(("lpRegion", "77 / 777", 3)),
            "kazakhstan" => Some(("lpRegion", "01", 2)),
            "belarus" => Some(("lpRegion", "7", 1)),
            "france" => Some(("lpDepartment", "75", 2)),
            _ => None,
        }
    } else {
        None
    };
    if !p.custom {
        ui.weak(format!("{}   {mask}", t("lpMask")));
        if id == "russia" {
            ui.weak("А В Е К М Н О Р С Т У Х");
        }
    }
    ui.horizontal_wrapped(|ui| {
        ui.vertical(|ui| {
            ui.label(t("lpText"));
            if ui
                .add(
                    TextEdit::singleline(&mut p.text)
                        .id_salt("lp_text")
                        .desired_width(148.)
                        .char_limit(if p.custom { 12 } else { 16 })
                        .hint_text(&hint),
                )
                .changed()
            {
                p.text = plates::normalize(&p.text);
            }
        });
        if let Some((key, sample, n)) = region {
            ui.vertical(|ui| {
                ui.label(t(key));
                if ui
                    .add(
                        TextEdit::singleline(&mut p.region)
                            .id_salt("lp_region")
                            .desired_width(86.)
                            .char_limit(n)
                            .hint_text(sample),
                    )
                    .changed()
                {
                    p.region = plates::normalize(&p.region);
                }
            });
        }
    });
    if p.flag_allowed(game) {
        let name = |code: &str| {
            if code.is_empty() {
                t("lpNative").to_owned()
            } else {
                title(code)
            }
        };
        ComboBox::from_label(t("lpFlag"))
            .selected_text(name(&p.flag))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut p.flag, String::new(), name(""));
                for (code, _, _) in plates::FLAGS {
                    ui.selectable_value(&mut p.flag, code.to_string(), name(code));
                }
            });
    } else {
        ui.weak(t("lpNativeHint"));
    }
    let rendered = p.formatted(game, trailer);
    if !p.text.is_empty() {
        hint = rendered.as_ref().unwrap_or(&p.text).clone();
    }
    preview(ui, p, game, &hint, region.is_some());
    let known = s
        .vehicles
        .iter()
        .any(|x| x.plate.rsplit_once('|').is_some_and(|(_, c)| c == id));
    let result = p.encode(game, trailer, known);
    if let Err(e) = &result
        && !p.text.is_empty()
    {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            locale::feedback(t, &e.to_string()),
        );
    }
    ui.add_enabled_ui(result.is_ok(), |ui| primary(ui, t("lpSave")))
        .inner
}

fn preview(ui: &mut Ui, p: &Plate, game: Game, text: &str, region: bool) {
    ui.add_space(6.);
    let w = ui.available_width().min(344.);
    let (rect, _) = ui.allocate_exact_size(vec2(w, 55.), Sense::hover());
    let paint = ui.painter_at(rect);
    let ink = Color32::from_rgb(22, 27, 33);
    paint.rect(
        rect,
        6.,
        Color32::from_rgb(245, 246, 240),
        Stroke::new(2_f32, ink),
        StrokeKind::Inside,
    );
    let side = Rect::from_min_size(rect.min + vec2(3., 3.), vec2(41., 49.));
    paint.rect_filled(side, 3., Color32::from_rgb(27, 66, 127));
    if let Some((_, vertical, colors)) = plates::FLAGS.iter().find(|x| x.0 == p.flag) {
        for (i, color) in colors.iter().enumerate() {
            let size = if *vertical {
                vec2(30. / colors.len() as f32, 18.)
            } else {
                vec2(30., 18. / colors.len() as f32)
            };
            let off = if *vertical {
                vec2(size.x * i as f32, 0.)
            } else {
                vec2(0., size.y * i as f32)
            };
            paint.rect_filled(
                Rect::from_min_size(side.min + vec2(5., 5.) + off, size),
                0.,
                Color32::from_rgb((color >> 16) as u8, (color >> 8) as u8, *color as u8),
            );
        }
    }
    let code = plates::style(game, &p.country).map_or("—", |s| s.code);
    paint.text(
        side.center() + vec2(0., if p.flag.is_empty() { 0. } else { 10. }),
        Align2::CENTER_CENTER,
        code,
        FontId::proportional(15.),
        Color32::WHITE,
    );
    let mut body = rect.shrink(4.);
    body.min.x = side.right() + 3.;
    if region && !p.region.is_empty() {
        body.max.x -= 58.;
        paint.line_segment(
            [body.right_top(), body.right_bottom()],
            Stroke::new(1_f32, ink),
        );
        paint.text(
            body.right_center() + vec2(29., 0.),
            Align2::CENTER_CENTER,
            &p.region,
            FontId::monospace(21.),
            ink,
        );
    }
    let size = (body.width() / (text.chars().count().max(1) as f32 * 0.65)).clamp(12., 29.);
    paint.text(
        body.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::monospace(size),
        ink,
    );
    ui.add_space(6.);
}
