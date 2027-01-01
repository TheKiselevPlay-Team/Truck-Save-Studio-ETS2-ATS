use super::*;
use scroll_area::{ScrollAreaOutput, ScrollBarVisibility};

const BAR: f32 = 18.;
const GAP: f32 = 4.;

// Keep egui's wheel, touch scrolling and row virtualization. Reserve the rail
// outside the list so a click there can never select an item underneath.
pub(super) fn with_bars<R>(
    ui: &mut Ui,
    horizontal: bool,
    show: impl FnOnce(&mut Ui) -> ScrollAreaOutput<R>,
) -> ScrollAreaOutput<R> {
    let mut bounds = ui.available_rect_before_wrap();
    let gutter = vec2(BAR + GAP, if horizontal { BAR + GAP } else { 0. });
    bounds.max -= gutter;
    bounds.max = bounds.max.max(bounds.min);
    let mut child = ui.new_child(UiBuilder::new().max_rect(bounds));
    let mut out = show(&mut child);
    let mut used = child.min_rect();
    used.max += gutter;
    ui.advance_cursor_after_rect(used);

    let mut changed = false;
    for axis in if horizontal { 0..2 } else { 1..2 } {
        let viewport = out.inner_rect;
        let max = out.content_size[axis] - viewport.size()[axis];
        if max <= 0. || viewport.size()[axis] < 3. * BAR {
            continue;
        }
        let cross = 1 - axis;
        let mut rail = viewport;
        rail.max[cross] = used.max[cross].min(ui.clip_rect().max[cross]);
        rail.min[cross] = rail.max[cross] - BAR;
        let id = out.id.with(("rail", axis));
        let offset = &mut out.state.offset[axis];
        let old = *offset;
        *offset = scrollbar(ui, id, rail, axis, max, old);
        changed |= old != *offset;
    }
    if changed {
        out.state.store(ui.ctx(), out.id);
        ui.ctx().request_repaint();
    }
    out
}

fn scrollbar(ui: &Ui, id: Id, rail: Rect, axis: usize, max: f32, offset: f32) -> f32 {
    let length = rail.size()[axis];
    let track = length - 2. * BAR;
    let thumb = (track * length / (length + max)).max(BAR);
    let travel = track - thumb;
    let start = rail.min[axis] + BAR;
    let pos = start + travel * offset / max;
    let mut handle = rail;
    handle.min[axis] = pos;
    handle.max[axis] = pos + thumb;
    let mut next = offset;
    // The rail lives outside the native viewport. Consume wheel input here
    // before it can reach the surrounding page or another scroller.
    if ui.is_enabled() && ui.rect_contains_pointer(rail) {
        ui.input_mut(|i| {
            let delta = &mut i.smooth_scroll_delta[axis];
            if (offset - *delta).clamp(0., max) != offset {
                next -= *delta;
                *delta = 0.;
            }
        });
    }
    let mut unit = Vec2::ZERO;
    unit[axis] = 1.;
    let side = unit.rot90();
    ui.painter()
        .rect_filled(rail, 4, ui.visuals().extreme_bg_color);
    for sign in [-1., 1.] {
        let center = rail.center() + unit * (sign * (length - BAR) * 0.5);
        let rect = Rect::from_center_size(center, Vec2::splat(BAR));
        let r = ui.interact(rect, id.with(sign > 0.), Sense::click());
        if r.clicked() {
            next += sign * (ui.spacing().interact_size.y + ui.spacing().item_spacing.y);
        }
        let style = ui.style().interact(&r);
        if r.hovered() || r.is_pointer_button_down_on() {
            ui.painter().rect_filled(rect, 4, style.bg_fill);
        }
        let tip = unit * (sign * 3.5);
        ui.painter().add(Shape::convex_polygon(
            vec![
                center + tip,
                center - tip + side * 5.,
                center - tip - side * 5.,
            ],
            style.fg_stroke.color,
            Stroke::NONE,
        ));
    }
    let r = ui.interact(rail.shrink2(unit * BAR), id, Sense::click_and_drag());
    if let Some(pointer) = r.interact_pointer_pos() {
        if r.clicked() && !handle.contains(pointer) {
            next += if pointer[axis] < pos { -length } else { length };
        } else if r.dragged() && travel > 0. {
            // Preserve the grab point even when the pointer leaves the rail.
            if r.drag_started() {
                let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(pointer);
                let grab = (origin[axis] - pos).clamp(0., thumb);
                ui.data_mut(|data| data.insert_temp(id, grab));
            }
            let grab = ui
                .data(|data| data.get_temp::<f32>(id))
                .unwrap_or(thumb / 2.);
            next = (pointer[axis] - start - grab) * max / travel;
        }
    }
    let color = if r.hovered() || r.dragged() {
        accent(ui)
    } else {
        ui.visuals().weak_text_color()
    };
    ui.painter()
        .rect_filled(handle.shrink2(side.abs() * 2.), 4, color);
    next.clamp(0., max)
}

pub(super) trait List {
    fn show_list<R>(self, ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> ScrollAreaOutput<R>;
    fn show_list_rows<R>(
        self,
        ui: &mut Ui,
        height: f32,
        count: usize,
        body: impl FnOnce(&mut Ui, std::ops::Range<usize>) -> R,
    ) -> ScrollAreaOutput<R>;
}
impl List for ScrollArea {
    fn show_list<R>(self, ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> ScrollAreaOutput<R> {
        with_bars(ui, false, |ui| {
            self.scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
                .show(ui, body)
        })
    }
    fn show_list_rows<R>(
        self,
        ui: &mut Ui,
        height: f32,
        count: usize,
        body: impl FnOnce(&mut Ui, std::ops::Range<usize>) -> R,
    ) -> ScrollAreaOutput<R> {
        with_bars(ui, false, |ui| {
            self.scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
                .show_rows(ui, height, count, body)
        })
    }
}

pub(super) trait Dropdown {
    fn dropdown(self, ui: &mut Ui, body: impl FnOnce(&mut Ui));
}
impl Dropdown for ComboBox {
    fn dropdown(self, ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
        let height = ui.spacing().combo_height;
        self.close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show_ui(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt("choices")
                    .max_height(height)
                    .auto_shrink([false, true])
                    .show_list(ui, body);
            });
    }
}

pub(super) trait Choice {
    fn choice<T: PartialEq>(
        &mut self,
        current: &mut T,
        value: T,
        text: impl Into<WidgetText>,
    ) -> Response;
}
impl Choice for Ui {
    fn choice<T: PartialEq>(
        &mut self,
        current: &mut T,
        value: T,
        text: impl Into<WidgetText>,
    ) -> Response {
        let response = self.selectable_value(current, value, text);
        if response.clicked() {
            self.memory_mut(|m| m.close_popup());
        }
        response
    }
}

#[test]
fn dropdown_track_arrows_and_drag_keep_popup_open() {
    let ctx = Context::default();
    theme::apply(&ctx, true, false);
    let mut selected = None;
    let mut frame = |events| {
        ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(650., 600.))),
                events,
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    ComboBox::from_id_salt("long")
                        .width(250.)
                        .selected_text("List")
                        .dropdown(ui, |ui| {
                            for i in 0..100 {
                                ui.choice(&mut selected, Some(i), format!("item {i}"));
                            }
                        });
                });
            },
        )
    };
    let button = |pos, pressed| {
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                pressed,
                button: PointerButton::Primary,
                modifiers: Modifiers::NONE,
            },
        ]
    };
    let mut click = |pos| {
        frame(button(pos, true));
        frame(button(pos, false));
        frame(vec![])
    };
    click(pos2(40., 24.));
    click(pos2(500., 400.));
    assert!(!ctx.memory(|m| m.any_popup_open()));
    let out = click(pos2(40., 24.));
    let rail = out
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            Shape::Rect(r) if r.rect.width() == BAR && r.rect.height() > 100. => Some(r.rect),
            _ => None,
        })
        .expect("open list with scrollbar");
    let handle = |out: &FullOutput| {
        out.shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Rect(r) if r.rect.width() == BAR - 4. && rail.contains(r.rect.center()) => {
                    Some(r.rect)
                }
                _ => None,
            })
            .expect("popup still open with scrollbar")
    };
    let initial = handle(&out);
    let up = rail.center_top() + vec2(0., BAR / 2.);
    let down = rail.center_bottom() - vec2(0., BAR / 2.);
    let after = handle(&click(down));
    assert!(after.top() > initial.top());
    assert_eq!(handle(&click(up)), initial);
    let page = handle(&click(rail.center()));
    assert!(page.top() > after.top());
    assert_eq!(handle(&click(initial.center_top() + vec2(0., 2.))), initial);
    frame(button(initial.center(), true));
    frame(vec![Event::PointerMoved(rail.center())]);
    frame(button(rail.center(), false));
    let out = frame(vec![]);
    assert!(handle(&out).top() > page.top());
    let (row, pos) = out
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            Shape::Text(t) => {
                let n = t
                    .galley
                    .text()
                    .strip_prefix("item ")?
                    .parse::<usize>()
                    .ok()?;
                let p = t.visual_bounding_rect().center();
                (p.y > rail.top() + 10. && p.y < rail.bottom() - 10.).then_some((n, p))
            }
            _ => None,
        })
        .unwrap();
    frame(button(pos, true));
    frame(button(pos, false));
    assert_eq!(selected, Some(row));
    assert!(!ctx.memory(|m| m.any_popup_open()));
}

#[test]
fn viewer_arrows_move_only_the_chosen_axis() {
    let ctx = Context::default();
    theme::apply(&ctx, false, true);
    let frame = |events| {
        let mut offset = Vec2::ZERO;
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600., 400.))),
                events,
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    offset = with_bars(ui, true, |ui| {
                        ScrollArea::both()
                            .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
                            .show(ui, |ui| ui.set_min_size(vec2(1500., 1200.)))
                    })
                    .state
                    .offset;
                });
            },
        );
        offset
    };
    assert_eq!(frame(vec![]), Vec2::ZERO);
    let click = |pos| {
        for pressed in [true, false] {
            frame(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]);
        }
        frame(vec![])
    };
    let right = click(pos2(561., 383.));
    assert!(right.x > 0. && right.y == 0.);
    let left = click(pos2(17., 383.));
    assert_eq!(left, Vec2::ZERO);
    let down = click(pos2(583., 361.));
    assert!(down.x == 0. && down.y > 0.);
}
