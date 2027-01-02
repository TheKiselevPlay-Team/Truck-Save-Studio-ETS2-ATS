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
                let title = service_title(&t, key, self.i.page == 2);
                if ui
                    .selectable_value(&mut self.i.service, Some(key), title)
                    .clicked()
                    && key == "license_plate"
                {
                    self.i.reveal_plate = true;
                }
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
        ui.strong(service_title(&t, key, v.trailer));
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
                let stats = self.i.trailer_stats.unwrap_or_default();
                if v.trailer && stats == TrailerStats::default() {
                    ui.weak(t("trailerLogMissing"));
                    return;
                }
                if !v.trailer && s.file.doc.find_field(u, "odometer").is_none() {
                    ui.weak(t("serviceMissing"));
                    return;
                }
                if v.trailer {
                    ui.label(t("total_driven_distance_km"));
                }
                if v.trailer && stats.job_km.is_none() {
                    ui.weak(t("serviceMissing"));
                } else {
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
                }
                if v.trailer {
                    if let Some(changes) = trailer_fields(ui, &t, &mut self.i, stats) {
                        self.request(ui.ctx(), ids, Request::TrailerStats(changes));
                    }
                    return;
                }
                ui.weak(t("mileageHint"));
                if let Some((total, recent)) = self.i.garage_km {
                    label(ui, t("garageKm"), format!("{total} {}", t("km")));
                    ui.checkbox(&mut self.i.sync_mileage, t("garageSync"));
                    if self.i.sync_mileage && self.i.km < recent {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            format!("{} {recent} {}", t("garageRecent"), t("km")),
                        );
                        return;
                    }
                } else {
                    ui.weak(t("garageLogMissing"));
                }
                if primary(ui, t("mileage")) {
                    let request = if self.i.sync_mileage {
                        Request::Mileage(self.i.km)
                    } else {
                        Request::OdometerOnly(self.i.km)
                    };
                    self.request(ui.ctx(), ids, request);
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
                    v,
                    self.c.language == "ru",
                    std::mem::take(&mut self.i.reveal_plate),
                ) {
                    self.request(ui.ctx(), ids, Request::Registration(self.i.plate.clone()));
                }
            }
            _ => (),
        }
    }
}

fn service_title(t: &Tr, key: &str, trailer: bool) -> &'static str {
    t(if trailer && key == "odometer" {
        "trailerStats"
    } else {
        key
    })
}

pub(super) fn parse_weight(text: &str) -> Option<f32> {
    let text = text.trim().replace(',', ".");
    if !text.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return None;
    }
    let kg = text.parse::<f32>().ok()?;
    // Do not silently round a pasted value to a different decimal reading.
    (kg.is_finite() && kg.to_string().parse::<f64>().ok()? == text.parse::<f64>().ok()?)
        .then_some(kg)
}

fn trailer_fields(
    ui: &mut Ui,
    t: &Tr,
    input: &mut Inputs,
    old: TrailerStats,
) -> Option<TrailerStats> {
    let mut changes = TrailerStats::default();
    if old.job_km.is_some_and(|km| km != input.km) {
        changes.job_km = Some(input.km);
    }
    let mut valid = true;
    ui.label(t("total_transported_cargoes"));
    if let Some(before) = old.cargoes {
        ui.add(
            TextEdit::singleline(&mut input.cargoes)
                .id_salt("delivered_count")
                .desired_width(156.),
        );
        match input.cargoes.trim().parse::<u32>() {
            Ok(n) if n != before => changes.cargoes = Some(n),
            Ok(_) => (),
            Err(_) => {
                ui.colored_label(ui.visuals().warn_fg_color, t("trailerCountError"));
                valid = false;
            }
        }
    } else {
        ui.weak(t("serviceMissing"));
    }
    ui.label(t("total_transported_weight"));
    if let Some(before) = old.weight_kg {
        ui.horizontal(|ui| {
            ui.add(
                TextEdit::singleline(&mut input.delivered_kg)
                    .id_salt("delivered_weight")
                    .desired_width(156.),
            );
            ui.label(t("kg"));
        });
        match parse_weight(&input.delivered_kg) {
            Some(kg) if kg != before => changes.weight_kg = Some(kg),
            Some(_) => (),
            None => {
                ui.colored_label(ui.visuals().warn_fg_color, t("trailerWeightError"));
                valid = false;
            }
        }
    } else {
        ui.weak(t("serviceMissing"));
    }
    ui.weak(t("trailerJobHint"));
    ui.add_enabled_ui(valid && changes != TrailerStats::default(), |ui| {
        primary(ui, t("saveTrailerStats"))
    })
    .inner
    .then_some(changes)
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

fn plate_editor(
    ui: &mut Ui,
    t: &Tr,
    p: &mut Plate,
    s: &Save,
    vehicle: &Vehicle,
    ru: bool,
    reveal: bool,
) -> bool {
    let game = s.game;
    let trailer = vehicle.trailer;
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
        .dropdown(ui, |ui| {
            for style in plates::catalog(game) {
                ui.choice(&mut id, style.id.into(), title(style.id));
            }
            for country in s
                .vehicles
                .iter()
                .filter_map(|x| x.plate.rsplit_once('|').map(|(_, id)| id))
                .filter(|c| plates::style(game, c).is_none())
                .collect::<std::collections::BTreeSet<_>>()
            {
                ui.choice(&mut id, country.to_owned(), title(country));
            }
        });
    let country_changed = id != p.country;
    if country_changed {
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
    if game == Game::Ets2 && id == "russia" {
        russian_plate(ui, t, p, trailer, reveal || country_changed);
        if plates::needs_letter_fix(&vehicle.plate) {
            ui.label(t("lpRuRepair"));
        }
    } else {
        standard_plate(ui, t, p, game, trailer, title);
    }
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

fn standard_plate(
    ui: &mut Ui,
    t: &Tr,
    p: &mut Plate,
    game: Game,
    trailer: bool,
    title: impl Fn(&str) -> String,
) {
    let mask = p.mask(game, trailer);
    let mut hint = if p.custom { "ABC 123" } else { mask }.to_owned();
    let region = if !p.custom {
        match p.country.as_str() {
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
            .dropdown(ui, |ui| {
                ui.choice(&mut p.flag, String::new(), name(""));
                for (code, _, _) in plates::FLAGS {
                    ui.choice(&mut p.flag, code.to_string(), name(code));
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
}

const INK: Color32 = Color32::from_rgb(22, 27, 33);

fn plate_input(ui: &mut Ui, area: Rect, value: &mut String, hint: &str, region: bool) -> Response {
    if region {
        ui.painter()
            .rect_filled(area.expand(2.), 4., Color32::from_rgb(225, 236, 253));
    }
    let size = if region {
        25.
    } else {
        let chars = value.chars().count().max(hint.chars().count());
        (area.width() / (chars as f32 * 0.65)).clamp(13., 36.)
    };
    let response = ui.put(
        area,
        TextEdit::singleline(value)
            .id_salt(if region { "lp_region" } else { "lp_text" })
            // Keep one extra digit so a long paste fails validation instead
            // of silently saving the first three digits as a different code.
            .char_limit(if region { 4 } else { 16 })
            .font(FontId::monospace(size))
            .text_color(INK)
            .frame(false)
            .margin(0)
            .horizontal_align(Align::Center)
            .vertical_align(Align::Center)
            .hint_text(RichText::new(hint).color(Color32::from_rgb(104, 117, 134))),
    );
    if response.changed() {
        *value = value.to_uppercase();
    }
    let stroke = if response.has_focus() {
        Stroke::new(2_f32, BLUE)
    } else if response.hovered() || region {
        Stroke::new(1_f32, BLUE)
    } else {
        Stroke::new(1_f32, Color32::from_rgb(186, 197, 210))
    };
    ui.painter()
        .rect_stroke(area.expand(2.), 4., stroke, StrokeKind::Inside);
    response
}

fn russian_plate(ui: &mut Ui, t: &Tr, p: &mut Plate, trailer: bool, reveal: bool) {
    let hint = if p.custom {
        "РУС 123"
    } else if trailer {
        "АВ1234"
    } else {
        "А123ВС"
    };
    ui.weak(format!("{} ({hint})", t("lpRuType")));
    let width = ui.available_width().min(362.);
    let (frame, _) = ui.allocate_exact_size(vec2(width, 100.), Sense::hover());
    // Reveal both inputs together on selection, without fighting manual scrolling.
    if reveal && !ui.clip_rect().contains_rect(frame) {
        ui.scroll_to_rect(frame, None);
    }
    let plate = frame.with_min_y(frame.top() + 23.);
    let divider = plate.right() - 88.;
    let main = plate.with_max_x(divider);
    let side = plate.with_min_x(divider);
    let paint = ui.painter_at(frame);
    for (part, key) in [(main, "lpText"), (side, "lpRegion")] {
        paint.text(
            pos2(part.center().x, frame.top()),
            Align2::CENTER_TOP,
            t(key),
            FontId::proportional(14.),
            ui.visuals().text_color(),
        );
    }
    paint.rect(
        plate,
        7.,
        Color32::from_rgb(248, 249, 246),
        Stroke::new(2_f32, INK),
        StrokeKind::Inside,
    );
    paint.line_segment(
        [side.left_top(), side.left_bottom()],
        Stroke::new(1.5_f32, INK),
    );
    let flag = Rect::from_center_size(side.center_top() + vec2(0., 18.), vec2(36., 21.));
    draw_flag(&paint, "russia", flag);
    paint.rect_stroke(flag, 0., Stroke::new(1_f32, INK), StrokeKind::Outside);
    ui.scope(|ui| {
        ui.visuals_mut().selection.bg_fill = Color32::from_rgb(177, 209, 255);
        ui.visuals_mut().selection.stroke.color = BLUE;
        let number = plate_input(ui, main.shrink2(vec2(10., 13.)), &mut p.text, hint, false);
        if number.changed() && !p.custom {
            if p.text
                .chars()
                .any(|c| plates::RU_ALPHABET.contains(c) && !plates::RU_SERIES.contains(c))
            {
                // Keep the same field and cursor when typing beyond the stock alphabet.
                p.custom = true;
            } else {
                p.text = plates::russian_letters(&p.text);
            }
        }
        let field = side.shrink(9.).with_min_y(flag.bottom() + 7.);
        plate_input(
            ui,
            field,
            &mut p.region,
            if p.custom { "—" } else { "77" },
            true,
        );
    });
    if p.custom {
        let missing = plates::missing_russian_glyphs(&p.text);
        if !missing.is_empty() {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                format!("{} «{missing}»", t("lpRuMissing")),
            );
        }
        ui.weak(t("lpRuFont"));
    }
    ui.weak(t(if p.custom {
        "lpRuOptional"
    } else {
        "lpRuRegion"
    }));
    ui.weak(t("lpFlagHint"));
}

fn draw_flag(paint: &Painter, id: &str, rect: Rect) {
    if let Some((_, vertical, colors)) = plates::FLAGS.iter().find(|x| x.0 == id) {
        let axis = usize::from(!vertical);
        let step = rect.size()[axis] / colors.len() as f32;
        for (i, color) in colors.iter().enumerate() {
            let mut stripe = rect;
            stripe.min[axis] += step * i as f32;
            stripe.max[axis] = stripe.min[axis] + step;
            paint.rect_filled(
                stripe,
                0.,
                Color32::from_rgb((color >> 16) as u8, (color >> 8) as u8, *color as u8),
            );
        }
    }
}

fn preview(ui: &mut Ui, p: &Plate, game: Game, text: &str, region: bool) {
    ui.add_space(6.);
    let w = ui.available_width().min(344.);
    let (rect, _) = ui.allocate_exact_size(vec2(w, 55.), Sense::hover());
    let paint = ui.painter_at(rect);
    let ink = INK;
    paint.rect(
        rect,
        6.,
        Color32::from_rgb(245, 246, 240),
        Stroke::new(2_f32, ink),
        StrokeKind::Inside,
    );
    let side = Rect::from_min_size(rect.min + vec2(3., 3.), vec2(41., 49.));
    paint.rect_filled(side, 3., Color32::from_rgb(27, 66, 127));
    draw_flag(
        &paint,
        &p.flag,
        Rect::from_min_size(side.min + vec2(5., 5.), vec2(30., 18.)),
    );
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
