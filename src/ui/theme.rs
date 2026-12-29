use eframe::egui::*;
pub const BLUE: Color32 = Color32::from_rgb(49, 99, 221);
pub const ROW: f32 = 38.;
pub fn accent(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::from_rgb(139, 178, 255)
    } else {
        Color32::from_rgb(31, 76, 170)
    }
}
pub fn apply(ctx: &Context, dark: bool, compact: bool) {
    let mut v = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    let color = Color32::from_rgb;
    v.panel_fill = if dark {
        color(24, 31, 44)
    } else {
        color(255, 255, 255)
    };
    v.extreme_bg_color = if dark {
        color(15, 21, 32)
    } else {
        color(239, 243, 249)
    };
    v.window_fill = v.panel_fill;
    v.widgets.noninteractive.fg_stroke.color = if dark {
        color(214, 224, 240)
    } else {
        color(43, 54, 70)
    };
    v.widgets.inactive.bg_fill = if dark {
        color(42, 54, 75)
    } else {
        color(225, 234, 249)
    };
    v.widgets.inactive.weak_bg_fill = v.widgets.inactive.bg_fill;
    v.widgets.noninteractive.bg_stroke.color = if dark {
        color(43, 55, 76)
    } else {
        color(217, 225, 239)
    };
    v.selection.bg_fill = if dark {
        color(42, 70, 121)
    } else {
        color(201, 219, 250)
    };
    v.selection.stroke.color = if dark {
        Color32::WHITE
    } else {
        color(15, 49, 108)
    };
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(8., if compact { 5. } else { 9. });
        s.spacing.button_padding = vec2(11., 7.);
        s.spacing.interact_size.y = if compact { 24. } else { 30. };
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(15.));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(14.));
        s.text_styles
            .insert(TextStyle::Heading, FontId::proportional(24.));
        s.text_styles
            .insert(TextStyle::Small, FontId::proportional(12.));
    });
}
pub fn card(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(ui.visuals().panel_fill)
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(10)
        .inner_margin(16)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width().max(0.));
            body(ui);
        });
}
pub fn primary(ui: &mut Ui, s: impl Into<String>) -> bool {
    ui.add(
        Button::new(RichText::new(s.into()).color(Color32::WHITE).strong())
            .fill(BLUE)
            .corner_radius(6),
    )
    .clicked()
}
pub fn badge(ui: &mut Ui, s: &str) {
    let c = accent(ui);
    Frame::new()
        .fill(c.gamma_multiply(0.13))
        .corner_radius(5)
        .inner_margin(Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.label(RichText::new(s).color(c).size(13.).strong());
        });
}
pub fn label(ui: &mut Ui, key: &str, v: impl ToString) {
    ui.horizontal_wrapped(|ui| {
        ui.weak(key);
        ui.label(v.to_string());
    });
}
pub fn logo(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(34., 34.), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 9, BLUE);
    for (a, b) in [
        ((7., 11.), (27., 11.)),
        ((15., 11.), (10., 25.)),
        ((23., 16.), (20., 25.)),
    ] {
        p.line_segment(
            [r.min + vec2(a.0, a.1), r.min + vec2(b.0, b.1)],
            Stroke::new(3.5_f32, Color32::WHITE),
        );
    }
}
#[path = "../../assets/icons/mark.rs"]
mod mark;
pub fn icon() -> IconData {
    IconData {
        rgba: mark::pixels(),
        width: 64,
        height: 64,
    }
}
pub fn symbol(ui: &Ui, i: usize, center: Pos2, c: Color32) {
    let p = ui.painter();
    let stroke = Stroke::new(1.55_f32, c);
    let at = |x: f32, y: f32| center + vec2(x, y);
    let line = |a, b, x, y| {
        p.line_segment([at(a, b), at(x, y)], stroke);
    };
    let rect = |a, b, x, y| {
        p.rect_stroke(
            Rect::from_two_pos(at(a, b), at(x, y)),
            1,
            stroke,
            StrokeKind::Middle,
        );
    };
    let circle = |x, y, r| {
        p.circle_stroke(at(x, y), r, stroke);
    };
    match i {
        super::updates::PAGE => {
            line(0., -8., 0., 3.);
            line(-5., -2., 0., 3.);
            line(5., -2., 0., 3.);
            line(-8., 4., -8., 8.);
            line(-8., 8., 8., 8.);
            line(8., 8., 8., 4.);
        }
        10 => {
            rect(-6., -8., 6., 8.);
            line(-3., -4., 3., -4.);
            line(-3., 0., 3., 0.);
            line(-3., 4., 0., 4.);
        }
        0 => {
            for x in [-7., 2.] {
                for y in [-7., 2.] {
                    rect(x, y, x + 5., y + 5.);
                }
            }
        }
        1 | 2 => {
            rect(-8., -5., 2., 3.);
            if i == 1 {
                line(2., -2., 6., -2.);
                line(6., -2., 8., 3.);
            }
            line(8., 3., 2., 3.);
            circle(-5., 5., 1.8);
            circle(if i == 1 { 5. } else { 0. }, 5., 1.8);
        }
        3 => {
            circle(0., -4., 3.);
            line(-7., 7., -6., 3.);
            line(-6., 3., 0., 1.);
            line(0., 1., 6., 3.);
            line(6., 3., 7., 7.);
        }
        4 => {
            for x in [-7., -2., 3.] {
                let d = if x == -2. { -2. } else { 2. };
                line(x, -6. - d / 2., x, 6. - d / 2.);
                line(x, -6. - d / 2., x + 5., -6. + d / 2.);
                line(x, 6. - d / 2., x + 5., 6. + d / 2.);
            }
            line(8., -5., 8., 7.);
        }
        5 => {
            line(-7., -3., 7., -3.);
            line(4., -6., 7., -3.);
            line(4., 0., 7., -3.);
            line(7., 3., -7., 3.);
            line(-4., 0., -7., 3.);
            line(-4., 6., -7., 3.);
        }
        6 => {
            rect(-7., -3., 7., 7.);
            rect(-8., -7., 8., -3.);
            line(-2., 1., 2., 1.);
        }
        7 => {
            line(-8., 0., -4., 0.);
            line(-4., 0., -2., -6.);
            line(-2., -6., 2., 6.);
            line(2., 6., 4., 0.);
            line(4., 0., 8., 0.);
        }
        8 => {
            for (x, y) in [(-3., -5.), (4., 0.), (-1., 5.)] {
                line(-7., y, x - 2., y);
                circle(x, y, 1.7);
                line(x + 2., y, 7., y);
            }
        }
        _ => {
            circle(0., 0., 7.);
            line(0., -1., 0., 4.);
            line(0., -4., 0., -3.);
        }
    }
}
