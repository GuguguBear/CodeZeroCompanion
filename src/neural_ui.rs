use super::*;
use std::f32::consts::TAU;

fn n_white() -> Color32 { theme_ink() }
fn n_accent() -> Color32 { theme_accent() }
fn n_signal() -> Color32 { theme_hazard() }
fn n_amber() -> Color32 { theme_amber() }
fn n_bg() -> Color32 { theme_bg() }
fn n_panel() -> Color32 { theme_panel() }
fn n_panel_2() -> Color32 { theme_panel_2() }
fn n_line() -> Color32 { theme_line() }
fn n_faint() -> Color32 { theme_faint() }

fn n_hash(mut value: u32) -> f32 {
    value ^= value >> 16;
    value = value.wrapping_mul(0x7feb352d);
    value ^= value >> 15;
    value = value.wrapping_mul(0x846ca68b);
    value ^= value >> 16;
    (value as f32) / (u32::MAX as f32)
}

fn n_blink(time: f32) -> f32 {
    let cycle = 6.7;
    let local = ((time + 2.1) % cycle) / cycle;
    let distance = (local - 0.988).abs() / 0.018;
    let raw = (1.0 - distance).clamp(0.0, 1.0);
    raw * raw * (3.0 - 2.0 * raw)
}

fn n_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

fn n_phase_color(phase: Phase) -> Color32 {
    match phase {
        Phase::Downed | Phase::Dead => n_signal(),
        Phase::Suppressed => n_amber(),
        Phase::Safe => n_accent(),
        _ => n_accent(),
    }
}

fn n_card(ui: &mut egui::Ui, title: &str, sub: &str, tone: Color32, add: impl FnOnce(&mut egui::Ui)) {
    let frame = egui::Frame::none()
        .fill(n_panel())
        .stroke(Stroke::new(1.0, n_alpha(tone, 40)))
        .inner_margin(egui::Margin::symmetric(11, 9));
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width().max(80.0));
        let glass = ui.max_rect();
        let glow = ui.painter();
        if let Some(texture) = super::cinematic_panel_texture() {
            glow.image(
                texture.id(),
                glass,
                Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::from_rgba_unmultiplied(255, 255, 255, 64),
            );
        }
        glow.rect_filled(
            Rect::from_min_max(glass.min, egui::pos2(glass.right(), glass.top() + glass.height() * 0.20)),
            0.0,
            n_alpha(tone, 5),
        );
        glow.line_segment([glass.left_top() + egui::vec2(1.0, 1.0), egui::pos2(glass.right() - 1.0, glass.top() + 1.0)], Stroke::new(1.0, n_alpha(tone, 28)));
        glow.line_segment([glass.left_top() + egui::vec2(1.0, 1.0), egui::pos2(glass.left() + 1.0, glass.bottom() - 1.0)], Stroke::new(1.0, n_alpha(tone, 20)));
        let tick = 7.0;
        for (corner, dx, dy) in [
            (glass.left_top(), 1.0, 1.0),
            (glass.right_top(), -1.0, 1.0),
            (glass.left_bottom(), 1.0, -1.0),
            (glass.right_bottom(), -1.0, -1.0),
        ] {
            let p = egui::pos2(corner.x + if dx > 0.0 { 1.0 } else { -1.0 }, corner.y + if dy > 0.0 { 1.0 } else { -1.0 });
            glow.line_segment([p, egui::pos2(p.x + dx * tick, p.y)], Stroke::new(1.0, n_alpha(tone, 42)));
            glow.line_segment([p, egui::pos2(p.x, p.y + dy * tick)], Stroke::new(1.0, n_alpha(tone, 42)));
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).font(cz_mono(12.0)).color(tone).strong());
            ui.add_space(3.0);
            ui.label(RichText::new(sub).font(cz_mono(12.0)).color(n_faint()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new("●").font(cz_mono(12.0)).color(n_alpha(tone, 170)));
            });
        });
        let y = ui.cursor().top() + 2.0;
        ui.painter().line_segment(
            [egui::pos2(ui.max_rect().left(), y), egui::pos2(ui.max_rect().right(), y)],
            Stroke::new(1.0, n_alpha(tone, 36)),
        );
        ui.add_space(7.0);
        add(ui);
    });
    ui.add_space(8.0);
}

fn n_kv(ui: &mut egui::Ui, label: &str, value: &str, tone: Color32) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).font(cz_mono(12.0)).color(n_faint()));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(value).font(cz_mono(12.0)).color(tone));
        });
    });
    ui.add_space(2.0);
}

fn n_uec_sparkline(ui: &mut egui::Ui, points: &[f64], tone: Color32) {
    let width = ui.available_width().max(80.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 38.0), Sense::hover());
    let painter = ui.painter().with_clip_rect(rect);
    for i in 1..3 {
        let y = rect.top() + rect.height() * i as f32 / 3.0;
        painter.line_segment([egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)], Stroke::new(0.6, n_alpha(n_faint(), 24)));
    }
    if points.len() < 2 {
        painter.text(rect.center(), Align2::CENTER_CENTER, "NO SERIES", cz_mono(10.0), n_faint());
        return;
    }
    let min = points.iter().copied().fold(f64::INFINITY, f64::min);
    let max = points.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = (max - min).max(0.01);
    let mut line = Vec::with_capacity(points.len());
    for (index, value) in points.iter().enumerate() {
        let x = rect.left() + rect.width() * index as f32 / (points.len() - 1) as f32;
        let y = rect.bottom() - 3.0 - ((*value - min) / span) as f32 * (rect.height() - 6.0);
        line.push(egui::pos2(x, y));
    }
    painter.add(egui::Shape::line(line.clone(), Stroke::new(1.25, n_alpha(tone, 210))));
    if let Some(last) = line.last() {
        painter.circle_filled(*last, 2.2, tone);
    }
}

fn n_chip(ui: &mut egui::Ui, label: &str, value: &str, tone: Color32) {
    egui::Frame::none()
        .fill(n_alpha(tone, 14))
        .stroke(Stroke::new(1.0, n_alpha(tone, 48)))
        .inner_margin(egui::Margin::symmetric(6, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(label).font(cz_mono(12.0)).color(n_faint()));
            ui.label(RichText::new(value).font(cz_mono(12.0)).color(tone).strong());
        });
}

fn n_operator_avatar(ui: &mut egui::Ui, texture: Option<&TextureHandle>, callsign: &str, tone: Color32, active: bool) {
    let size = 48.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 2.0, Color32::from_rgba_unmultiplied(5, 14, 16, 245));
    if let Some(texture) = texture {
        painter.image(texture.id(), rect.shrink(2.0), Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
    } else {
        let initial = callsign.chars().find(|value| !value.is_whitespace()).unwrap_or('?').to_string().to_uppercase();
        painter.text(rect.center(), Align2::CENTER_CENTER, initial, cz_display(19.0), n_alpha(tone, 210));
        for y in (0..5).rev() {
            painter.line_segment([egui::pos2(rect.left() + 5.0, rect.top() + 11.0 + y as f32 * 6.0), egui::pos2(rect.right() - 5.0, rect.top() + 11.0 + y as f32 * 6.0)], Stroke::new(0.5, n_alpha(tone, 18)));
        }
    }
    painter.rect_stroke(rect, 2.0, Stroke::new(1.0_f32, n_alpha(tone, 90)), egui::StrokeKind::Inside);
    painter.circle_filled(egui::pos2(rect.right() - 5.0, rect.bottom() - 5.0), 2.2, if active { n_amber() } else { n_faint() });
    painter.circle_stroke(egui::pos2(rect.right() - 5.0, rect.bottom() - 5.0), 4.0, Stroke::new(0.6, n_alpha(if active { n_amber() } else { n_faint() }, 80)));
}

fn n_metric_tile(ui: &mut egui::Ui, width: f32, label: &str, value: &str, tone: Color32, active: bool, value_size: f32) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 43.0), Sense::hover());
    let hovered = response.hovered();
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 0.0, n_alpha(tone, if hovered { 16 } else { 9 }));
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0_f32, n_alpha(tone, if active { 78 } else { 38 })), egui::StrokeKind::Inside);
    painter.rect_filled(Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height())), 0.0, n_alpha(tone, if active { 210 } else { 75 }));
    painter.text(egui::pos2(rect.left() + 8.0, rect.top() + 12.0), Align2::LEFT_CENTER, label, cz_mono(10.5), n_faint());
    painter.text(egui::pos2(rect.left() + 8.0, rect.top() + 29.0), Align2::LEFT_CENTER, value, cz_mono(value_size), if active { tone } else { n_white() });
    painter.circle_filled(egui::pos2(rect.right() - 8.0, rect.top() + 10.0), 1.8, n_alpha(tone, if active { 220 } else { 75 }));
}

fn n_duty_button(ui: &mut egui::Ui, on_call: bool, busy: bool) -> egui::Response {
    let tone = if on_call { n_amber() } else { n_accent() };
    let time = ui.input(|input| input.time) as f32;
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 42.0),
        if busy { Sense::hover() } else { Sense::click() },
    );
    let hovered = response.hovered() && !busy;
    let pressed = response.is_pointer_button_down_on() && !busy;
    let fill_alpha = if busy { 7 } else if pressed { 42 } else if hovered { 30 } else { 18 };
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, n_alpha(tone, fill_alpha));
    painter.rect_stroke(rect, 0.0, Stroke::new(1.2_f32, n_alpha(tone, if busy { 48 } else if hovered { 150 } else { 105 })), egui::StrokeKind::Inside);
    painter.rect_filled(Rect::from_min_size(rect.min, egui::vec2(3.0, rect.height())), 0.0, n_alpha(tone, if busy { 70 } else { 225 }));
    let cy = rect.center().y;
    let pulse = if on_call { 0.5 + 0.5 * (time * 3.2).sin() } else { 0.0 };
    painter.circle_filled(egui::pos2(rect.left() + 15.0, cy), 3.0 + pulse * 1.2, n_alpha(tone, if busy { 90 } else { 230 }));
    if on_call && !busy {
        painter.circle_stroke(egui::pos2(rect.left() + 15.0, cy), 7.0 + pulse * 3.0, Stroke::new(0.7, n_alpha(tone, (80.0 * (1.0 - pulse * 0.4)) as u8)));
    }
    let label = if busy {
        "正在同步值班状态  /  SYNCING"
    } else if on_call {
        "结束本轮值班  /  OFF DUTY"
    } else {
        "进入值班序列  /  GO ON CALL"
    };
    painter.text(egui::pos2(rect.left() + 29.0, cy), Align2::LEFT_CENTER, label, cz_mono(12.0), if busy { n_faint() } else { tone });
    response
}

fn n_button(ui: &mut egui::Ui, label: &str, tone: Color32, enabled: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 31.0), if enabled { Sense::click() } else { Sense::hover() });
    let hovered = response.hovered() && enabled;
    let fill = if hovered { n_alpha(tone, 25) } else { n_alpha(tone, 9) };
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, fill);
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, n_alpha(tone, if enabled { 80 } else { 28 })), egui::StrokeKind::Inside);
    painter.rect_filled(Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height())), 0.0, if enabled { tone } else { n_alpha(tone, 50) });
    painter.text(rect.center(), Align2::CENTER_CENTER, label, cz_mono(12.0), if enabled { tone } else { n_faint() });
    response
}

fn n_action_tile(ui: &mut egui::Ui, width: f32, tag: &str, title: &str, sub: &str, tone: Color32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 46.0), Sense::click());
    let hovered = response.hovered();
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, if hovered { n_alpha(tone, 24) } else { n_alpha(tone, 8) });
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, n_alpha(tone, if hovered { 100 } else { 42 })), egui::StrokeKind::Inside);
    painter.rect_filled(Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height())), 0.0, tone);
    painter.text(egui::pos2(rect.left() + 9.0, rect.top() + 15.0), Align2::LEFT_CENTER, format!("{} {}", tag, title), cz_mono(12.0), tone);
    painter.text(egui::pos2(rect.left() + 9.0, rect.top() + 31.0), Align2::LEFT_CENTER, sub, cz_mono(12.0), n_faint());
    response
}


fn n_veil(painter: &egui::Painter, rect: Rect) {
    // Darken the live core behind HUD copy so data stays readable.
    for i in 0..18 {
        let alpha = (104.0 - i as f32 * 5.2).max(0.0) as u8;
        let y = rect.top() + i as f32 * 5.0;
        painter.rect_filled(Rect::from_min_max(egui::pos2(rect.left(), y), egui::pos2(rect.right(), y + 5.0)), 0.0, Color32::from_rgba_unmultiplied(3, 8, 10, alpha));
    }
    for i in 0..26 {
        let alpha = (124.0 - i as f32 * 3.6).max(0.0) as u8;
        let y = rect.bottom() - i as f32 * 6.0;
        painter.rect_filled(Rect::from_min_max(egui::pos2(rect.left(), y - 6.0), egui::pos2(rect.right(), y)), 0.0, Color32::from_rgba_unmultiplied(3, 8, 10, alpha));
    }
}

fn n_small_button(ui: &mut egui::Ui, label: &str, tone: Color32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(62.0, 22.0), Sense::click());
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, n_alpha(tone, if response.hovered() { 28 } else { 10 }));
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0_f32, n_alpha(tone, 70)), egui::StrokeKind::Inside);
    painter.text(rect.center(), Align2::CENTER_CENTER, label, cz_mono(12.0), tone);
    response
}

fn n_rule(ui: &mut egui::Ui, tone: Color32) {
    let y = ui.cursor().top() + 1.0;
    ui.painter().line_segment(
        [egui::pos2(ui.max_rect().left(), y), egui::pos2(ui.max_rect().right(), y)],
        Stroke::new(1.0, n_alpha(tone, 40)),
    );
    ui.add_space(7.0);
}

fn n_seconds_stamp(value: &str) -> String {
    DateTime::parse_from_rfc3339(value)
        .map(|date| date.with_timezone(&Local).format("%H:%M:%S").to_string())
        .unwrap_or_else(|_| value.chars().rev().take(5).collect::<String>().chars().rev().collect())
}

fn n_str(value: &serde_json::Value, key: &str) -> String {
    value.get(key).and_then(|item| item.as_str()).unwrap_or("").to_owned()
}

fn n_num(value: &serde_json::Value, key: &str) -> f64 {
    value.get(key).and_then(|item| item.as_f64()).unwrap_or(0.0)
}

pub fn paint_neural_space(ctx: &egui::Context, cinematic: Option<&TextureHandle>) {
    let painter = ctx.layer_painter(egui::LayerId::background());
    let rect = ctx.screen_rect();
    let time = ctx.input(|input| input.time) as f32;
    painter.rect_filled(rect, 0.0, n_bg());
    let left = rect.left();
    let top = rect.top();
    let width = rect.width().max(1.0);
    let height = rect.height().max(1.0);

    if let Some(texture) = cinematic {
        let theme = active_theme();
        let alpha = if theme == ThemeKind::Minimal { 196 } else { 224 };
        let pointer = ctx.input(|input| input.pointer.hover_pos()).unwrap_or(rect.center());
        let drift_x = (time * 0.022).sin() * 5.0 + (pointer.x - rect.center().x) / width * 12.0;
        let drift_y = (time * 0.017).cos() * 3.5 + (pointer.y - rect.center().y) / height * 7.0;
        let zoom = 1.065 + (time * 0.035).sin() * 0.006;
        let image_rect = egui::Rect::from_center_size(rect.center() + egui::vec2(drift_x, drift_y), rect.size() * zoom);
        painter.image(
            texture.id(),
            image_rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
        );
        painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(1, 4, 6, if theme == ThemeKind::Minimal { 96 } else { 66 }));
        painter.rect_filled(
            egui::Rect::from_min_max(rect.min, egui::pos2(rect.right(), rect.top() + height * 0.20)),
            0.0,
            Color32::from_rgba_unmultiplied(0, 2, 4, 118),
        );
        painter.rect_filled(
            egui::Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - height * 0.24), rect.max),
            0.0,
            Color32::from_rgba_unmultiplied(0, 2, 4, 158),
        );
        painter.rect_filled(rect, 0.0, n_alpha(n_accent(), 6));
    }

    // Deep-space falloff, built from layered translucent ellipses.
    if cinematic.is_none() {
    for layer in 0..22 {
        let f = layer as f32 / 21.0;
        let radius = width * (0.18 + f * 0.62);
        let alpha = (12.0 * (1.0 - f).powf(1.7)).max(0.0) as u8;
        painter.circle_filled(egui::pos2(left + width * 0.58, top + height * 0.42), radius, Color32::from_rgba_unmultiplied(12, 50, 54, alpha));
    }
    }

    paint_theme_atmosphere(&painter, rect, time);

    // Quiet engineering grid, tuned by the active visual system.
    let grid_alpha = match active_theme() {
        ThemeKind::Blueprint => if cinematic.is_some() { 6 } else { 18 },
        ThemeKind::Minimal => 3,
        ThemeKind::Phosphor => 3,
        _ => if cinematic.is_some() { 4 } else { 8 },
    };
    let grid = n_alpha(n_accent(), grid_alpha);
    let step = 56.0;
    let mut x = left - (time * 2.0) % step;
    while x < left + width {
        painter.line_segment([egui::pos2(x, top), egui::pos2(x, top + height)], Stroke::new(1.0, grid));
        x += step;
    }
    let mut y = top;
    while y < top + height {
        painter.line_segment([egui::pos2(left, y), egui::pos2(left + width, y)], Stroke::new(1.0, grid));
        y += step;
    }

    // Sparse stars, deterministic and slow. The Blender backdrop already
    // carries its own star field, so only add a few drifting telemetry dots.
    if cinematic.is_none() {
    for i in 0..84 {
        let sx = left + n_hash(i * 31 + 7) * width;
        let sy = top + n_hash(i * 61 + 13) * height;
        let twinkle = 0.35 + 0.65 * ((time * (0.18 + n_hash(i * 17 + 3) * 0.3) + n_hash(i + 2) * TAU).sin() * 0.5 + 0.5);
        let color = if i % 17 == 0 { n_alpha(n_signal(), (twinkle * 55.0) as u8) } else if i % 7 == 0 { n_alpha(n_accent(), (twinkle * 70.0) as u8) } else { n_alpha(n_white(), (twinkle * 38.0) as u8) };
        painter.circle_filled(egui::pos2(sx, sy), 0.7 + n_hash(i * 5 + 19) * 1.1, color);
    }
    }

    // Instrument horizon.
    let horizon = top + height * 0.79;
    painter.line_segment([egui::pos2(left, horizon), egui::pos2(left + width, horizon)], Stroke::new(1.0, n_alpha(n_accent(), 14)));
    for i in 0..42 {
        let f = i as f32 / 41.0;
        let xx = left + width * f;
        let tick = if i % 6 == 0 { 8.0 } else { 3.0 };
        painter.line_segment([egui::pos2(xx, horizon - tick), egui::pos2(xx, horizon)], Stroke::new(1.0, n_alpha(n_accent(), 18)));
    }

    // A very slow acquisition line.
    let scan_y = top + ((time * 18.0) % (height + 180.0)) - 80.0;
    for i in 0..3 {
        let alpha = [16u8, 7, 3][i];
        painter.line_segment([egui::pos2(left, scan_y + i as f32), egui::pos2(left + width, scan_y + i as f32)], Stroke::new(1.0, n_alpha(n_accent(), alpha)));
    }
}

fn soft_orb(painter: &egui::Painter, center: egui::Pos2, radius: f32, color: Color32, alpha: u8) {
    for layer in 0..5 {
        let f = layer as f32 / 4.0;
        painter.circle_filled(center, radius * (1.0 - f * 0.55), n_alpha(color, ((alpha as f32) * (0.18 + f * 0.18)) as u8));
    }
}

fn paint_theme_atmosphere(painter: &egui::Painter, rect: Rect, time: f32) {
    let theme = active_theme();
    let left = rect.left();
    let top = rect.top();
    let width = rect.width().max(1.0);
    let height = rect.height().max(1.0);
    match theme {
        ThemeKind::Minimal => {
            // A single precise crosshair line; nothing else belongs in the minimal shell.
            let x = left + width * 0.5;
            let y = top + height * 0.5;
            painter.line_segment([egui::pos2(x - 80.0, y), egui::pos2(x + 80.0, y)], Stroke::new(1.0, n_alpha(n_accent(), 8)));
            painter.line_segment([egui::pos2(x, y - 80.0), egui::pos2(x, y + 80.0)], Stroke::new(1.0, n_alpha(n_accent(), 8)));
        }
        ThemeKind::AcidGreen => {
            for i in 0..18 {
                let x = left + n_hash(i as u32 * 19 + 3) * width;
                let y = top + (n_hash(i as u32 * 31 + 7) * height + time * (1.0 + n_hash(i as u32 + 8) * 1.4)) % height;
                soft_orb(painter, egui::pos2(x, y), 2.0 + n_hash(i as u32 + 4) * 6.0, n_accent(), 16);
            }
        }
        ThemeKind::AcidOrange | ThemeKind::Amber => {
            let warm = if theme == ThemeKind::Amber { n_amber() } else { n_signal() };
            for i in 0..48 {
                let x = left + n_hash(i as u32 * 37 + 5) * width;
                let speed = 5.0 + n_hash(i as u32 + 11) * 13.0;
                let y = top + height - ((n_hash(i as u32 * 13 + 9) * height + time * speed) % height);
                let size = 0.8 + n_hash(i as u32 + 3) * 2.2;
                soft_orb(painter, egui::pos2(x, y), size * 5.0, warm, 24);
                painter.circle_filled(egui::pos2(x, y), size, n_alpha(n_white(), 130));
            }
            let glow_y = top + height * 0.83;
            for layer in 0..4 {
                painter.line_segment([egui::pos2(left, glow_y + layer as f32), egui::pos2(left + width, glow_y + layer as f32)], Stroke::new(1.0, n_alpha(warm, 8 - layer as u8 * 2)));
            }
        }
        ThemeKind::Ice => {
            for i in 0..18 {
                let x = left + n_hash(i as u32 * 23 + 2) * width;
                let y = top + n_hash(i as u32 * 41 + 17) * height;
                soft_orb(painter, egui::pos2(x, y), 16.0 + n_hash(i as u32 + 7) * 64.0, n_accent(), 12);
            }
            for i in 0..7 {
                let x = left + n_hash(i as u32 * 17 + 4) * width;
                let y = top + n_hash(i as u32 * 29 + 8) * height;
                let len = 40.0 + n_hash(i as u32 + 12) * 120.0;
                painter.line_segment([egui::pos2(x, y), egui::pos2(x + len * 0.35, y + len)], Stroke::new(1.0, n_alpha(n_accent(), 7)));
            }
        }
        ThemeKind::Violet => {
            for band in 0..5 {
                let mut points = Vec::with_capacity(48);
                for step in 0..48 {
                    let x = left + width * step as f32 / 47.0;
                    let phase = time * (0.14 + band as f32 * 0.018) + band as f32 * 0.9;
                    let y = top + height * (0.18 + band as f32 * 0.13) + (x / width * 6.2 + phase).sin() * 22.0;
                    points.push(egui::pos2(x, y));
                }
                painter.add(egui::Shape::line(points, Stroke::new(1.4, n_alpha(if band % 2 == 0 { n_accent() } else { n_amber() }, 10 + band as u8 * 2))));
            }
        }
        ThemeKind::Crimson => {
            let stripe = n_alpha(n_signal(), 10);
            for i in 0..18 {
                let x = left + i as f32 * 74.0 - (time * 7.0) % 74.0;
                painter.line_segment([egui::pos2(x, top), egui::pos2(x + 120.0, top + 120.0)], Stroke::new(3.0, stripe));
            }
            let pulse = ((time * 1.4).sin() * 0.5 + 0.5).powf(4.0);
            painter.rect_filled(Rect::from_min_max(rect.min, egui::pos2(rect.right(), rect.top() + 2.0)), 0.0, n_alpha(n_signal(), (pulse * 140.0) as u8));
        }
        ThemeKind::Blueprint => {
            let step = 24.0;
            let mut x = left;
            while x < left + width {
                painter.line_segment([egui::pos2(x, top), egui::pos2(x, top + height)], Stroke::new(0.6, n_alpha(n_accent(), 6)));
                x += step;
            }
            let mut y = top;
            while y < top + height {
                painter.line_segment([egui::pos2(left, y), egui::pos2(left + width, y)], Stroke::new(0.6, n_alpha(n_accent(), 6)));
                y += step;
            }
            for i in 0..8 {
                let y = top + height * i as f32 / 7.0;
                painter.line_segment([egui::pos2(left, y), egui::pos2(left + 16.0, y)], Stroke::new(1.0, n_alpha(n_accent(), 38)));
                painter.text(egui::pos2(left + 21.0, y), Align2::LEFT_CENTER, format!("{:02}", i), cz_mono(10.0), n_alpha(n_accent(), 35));
            }
        }
        ThemeKind::Brass => {
            let center = egui::pos2(left + width * 0.52, top + height * 0.47);
            for ring in 0..9 {
                let radius = 90.0 + ring as f32 * 58.0;
                n_draw_arc(painter, center, radius, radius, -2.6, 0.9, n_alpha(n_accent(), 12), 1.0);
                n_draw_arc(painter, center, radius * 0.98, radius * 0.98, 2.0, 4.2, n_alpha(n_amber(), 7), 0.7);
            }
            for i in 0..7 {
                let angle = i as f32 / 7.0 * TAU + time * 0.008;
                let p = center + egui::vec2(angle.cos(), angle.sin()) * 210.0;
                painter.circle_filled(p, 1.6, n_alpha(n_amber(), 60));
            }
        }
        ThemeKind::Verdant => {
            let center = egui::pos2(left + width * 0.54, top + height * 0.48);
            for ring in 0..8 {
                let radius = 70.0 + ring as f32 * 42.0;
                painter.circle_stroke(center, radius, Stroke::new(0.8, n_alpha(n_accent(), 8)));
                painter.circle_stroke(center, radius * 1.01, Stroke::new(0.6, n_alpha(n_amber(), 5)));
            }
            for i in 0..14 {
                let x = left + n_hash(i as u32 * 17 + 4) * width;
                let y = top + n_hash(i as u32 * 31 + 9) * height;
                soft_orb(painter, egui::pos2(x, y), 3.0 + n_hash(i as u32 + 2) * 8.0, n_accent(), 10);
            }
        }
        ThemeKind::Neon => {
            let scan = (time * 26.0) % height;
            for i in 0..3 {
                painter.line_segment([egui::pos2(left, top + scan + i as f32 * 2.0), egui::pos2(left + width, top + scan + i as f32 * 2.0)], Stroke::new(1.0, n_alpha(n_accent(), 22 - i as u8 * 5)));
            }
            for i in 0..22 {
                let x = left + n_hash(i as u32 * 13 + 2) * width;
                let y = top + n_hash(i as u32 * 37 + 6) * height;
                painter.circle_filled(egui::pos2(x, y), 1.0 + n_hash(i as u32 + 9) * 1.5, n_alpha(if i % 2 == 0 { n_accent() } else { n_signal() }, 100));
            }
            for i in 0..5 {
                let x = left + width * (0.08 + i as f32 * 0.21);
                painter.line_segment([egui::pos2(x, top), egui::pos2(x + 18.0, top + height)], Stroke::new(1.0, n_alpha(n_signal(), 6)));
            }
        }
        ThemeKind::Phosphor => {
            for i in 0..3 {
                let y = top + ((time * 12.0 + i as f32 * 210.0) % height);
                painter.line_segment([egui::pos2(left, y), egui::pos2(left + width, y)], Stroke::new(1.0, n_alpha(n_accent(), 20 - i as u8 * 4)));
            }
            let flicker = ((time * 8.0).sin() * 0.5 + 0.5).powf(7.0);
            painter.rect_filled(rect, 0.0, n_alpha(n_accent(), (flicker * 2.0) as u8));
        }
    }
}

pub fn paint_depth_atmosphere(
    painter: &egui::Painter,
    rect: Rect,
    time: f32,
    stage: Option<AuthStage>,
    elapsed: f32,
    pointer: Option<egui::Pos2>,
    intensity: f32,
) {
    let width = rect.width().max(1.0);
    let height = rect.height().max(1.0);
    let left = rect.left();
    let top = rect.top();
    let granted = stage == Some(AuthStage::Granted);
    let failed = stage == Some(AuthStage::Failed);
    let checking = stage == Some(AuthStage::Checking);
    let parallax = pointer
        .map(|p| egui::vec2((p.x / width - 0.5) * 2.0, (p.y / height - 0.5) * 2.0))
        .unwrap_or(egui::Vec2::ZERO);
    let tint = if failed { n_signal() } else if granted { n_accent() } else { n_accent() };
    let warm = n_amber();

    // FAR PLANE: broad, heavily defocused bokeh. Each orb is built from several
    // low-alpha discs so the edge dissolves instead of reading as a hard circle.
    for i in 0..16u32 {
        let depth = 0.18 + n_hash(i * 31 + 5) * 0.2;
        let drift = egui::vec2(
            (time * (0.018 + depth * 0.02) + n_hash(i * 7 + 2) * TAU).sin() * 22.0,
            (time * (0.012 + depth * 0.015) + n_hash(i * 11 + 8) * TAU).cos() * 14.0,
        );
        let base = egui::pos2(
            left + n_hash(i * 41 + 3) * width,
            top + n_hash(i * 59 + 17) * height,
        );
        let center = base + drift - parallax * (8.0 + depth * 18.0);
        let radius = 34.0 + n_hash(i * 13 + 6) * 96.0;
        let color = if i % 4 == 0 { warm } else if i % 5 == 0 { n_signal() } else { tint };
        let alpha = ((3.0 + depth * 8.0) * intensity).min(18.0) as u8;
        soft_orb(painter, center, radius, color, alpha);
    }

    // MID PLANE: fine stars with soft halos. Most are barely there.
    for i in 0..78u32 {
        let depth = 0.45 + n_hash(i * 23 + 7) * 0.25;
        let x = left + n_hash(i * 47 + 11) * width;
        let y = top + n_hash(i * 29 + 19) * height;
        let drift = egui::vec2(
            (time * (0.025 + depth * 0.03) + n_hash(i + 5) * TAU).sin() * 10.0,
            (time * (0.02 + depth * 0.025) + n_hash(i + 2) * TAU).cos() * 8.0,
        );
        let p = egui::pos2(x, y) + drift - parallax * (10.0 + depth * 12.0);
        let twinkle = 0.35 + 0.65 * ((time * (0.18 + n_hash(i * 3 + 8) * 0.42) + n_hash(i + 1) * TAU).sin() * 0.5 + 0.5);
        let color = if i % 19 == 0 { warm } else if i % 7 == 0 { n_signal() } else { n_white() };
        let alpha = ((twinkle * 58.0) * intensity).min(110.0) as u8;
        painter.circle_filled(p, 0.65 + n_hash(i * 17 + 3) * 1.2, n_alpha(color, alpha));
        if alpha > 60 {
            painter.circle_stroke(p, 2.0 + n_hash(i + 6) * 3.0, Stroke::new(0.5, n_alpha(color, alpha / 4)));
        }
    }

    // NEAR PLANE: sharp embers drifting upward. These carry the "spark" that
    // survives the blur and gives the depth field a focal anchor.
    for i in 0..30u32 {
        let speed = 8.0 + n_hash(i * 11 + 3) * 18.0;
        let base_x = left + n_hash(i * 23 + 7) * width;
        let base_y = top + height - ((n_hash(i * 37 + 13) * height + time * speed) % height);
        let sway = (time * (0.35 + n_hash(i + 4) * 0.5) + n_hash(i + 2) * TAU).sin() * (4.0 + n_hash(i + 9) * 10.0);
        let mut p = egui::pos2(base_x + sway, base_y) - parallax * (18.0 + n_hash(i + 1) * 12.0);
        let color = if i % 5 == 0 { n_signal() } else if i % 3 == 0 { warm } else { n_accent() };
        let (core_alpha, halo) = if checking {
            let converge = ((elapsed * 0.8 + n_hash(i + 5)) % 1.0) * 0.55;
            p = p + (rect.center() - p) * converge;
            ((1.0 - converge * 0.6) * 230.0, 9.0)
        } else if granted {
            let fly = (elapsed * (0.35 + n_hash(i + 6) * 0.5)).min(1.4);
            p += egui::vec2((p.x - rect.center().x) * fly * 0.18, (p.y - rect.center().y) * fly * 0.18);
            ((1.0 - fly / 1.5).max(0.0) * 235.0, 13.0 - fly * 4.0)
        } else if failed {
            let fall = (elapsed * (0.7 + n_hash(i + 7) * 0.5)).min(1.4);
            p.y += fall * 24.0;
            ((1.0 - fall / 1.6).max(0.0) * 220.0, 15.0 - fall * 5.0)
        } else {
            (140.0 + n_hash(i + 3) * 70.0, 7.0)
        };
        soft_orb(painter, p, halo, color, (core_alpha * 0.12) as u8);
        painter.circle_filled(p, 0.9 + n_hash(i + 8) * 1.3, n_alpha(color, core_alpha as u8));
        if i % 6 == 0 {
            let size = 3.0 + n_hash(i + 10) * 3.0;
            painter.line_segment([egui::pos2(p.x - size, p.y), egui::pos2(p.x + size, p.y)], Stroke::new(0.6, n_alpha(color, (core_alpha * 0.5) as u8)));
            painter.line_segment([egui::pos2(p.x, p.y - size), egui::pos2(p.x, p.y + size)], Stroke::new(0.6, n_alpha(color, (core_alpha * 0.5) as u8)));
        }
    }

    // Success: a warm/cool bloom pulls the whole focal plane forward.
    if granted && elapsed < 1.5 {
        let f = (elapsed / 1.5).clamp(0.0, 1.0);
        soft_orb(painter, rect.center(), 100.0 + f * 280.0, if f < 0.5 { n_white() } else { n_accent() }, (26.0 * (1.0 - f)) as u8);
    }
    if failed {
        let f = (elapsed / 1.4).clamp(0.0, 1.0);
        soft_orb(painter, rect.center(), 120.0 + f * 160.0, n_signal(), (20.0 * (1.0 - f)) as u8);
    }
}

fn n_project(x: f32, y: f32, z: f32, time: f32, cx: f32, cy: f32, scale: f32) -> (egui::Pos2, f32) {
    let a = 0.7 + time * 0.065;
    let (sa, ca) = a.sin_cos();
    let x1 = x * ca + z * sa;
    let z1 = -x * sa + z * ca;
    let y1 = y;
    let tilt = -0.34 + (time * 0.11).sin() * 0.07;
    let (st, ct) = tilt.sin_cos();
    let y2 = y1 * ct - z1 * st;
    let z2 = y1 * st + z1 * ct;
    let roll = (time * 0.045).sin() * 0.06;
    let (sr, cr) = roll.sin_cos();
    let x3 = x1 * cr - y2 * sr;
    let y3 = x1 * sr + y2 * cr;
    let persp = 1.0 / (1.0 + z2 * 0.18).max(0.45);
    (egui::pos2(cx + x3 * persp * scale, cy - y3 * persp * scale), z2)
}

fn n_draw_arc(painter: &egui::Painter, center: egui::Pos2, rx: f32, ry: f32, start: f32, end: f32, color: Color32, width: f32) {
    let count = 56;
    let mut points = Vec::with_capacity(count + 1);
    for i in 0..=count {
        let t = start + (end - start) * (i as f32 / count as f32);
        points.push(egui::pos2(center.x + t.cos() * rx, center.y + t.sin() * ry));
    }
    painter.add(egui::Shape::line(points, Stroke::new(width, color)));
}

pub fn paint_neural_core(
    painter: &egui::Painter,
    rect: Rect,
    time: f32,
    phase: Phase,
    pulse: Option<(Instant, Color32)>,
    gaze: Option<egui::Pos2>,
    core_texture: Option<&TextureHandle>,
) {
    let center = egui::pos2(rect.center().x + rect.width() * 0.015, rect.top() + rect.height() * 0.47);
    let breath = 1.0 + (time * 1.18).sin() * 0.009;
    let radius = (rect.width().min(rect.height()) * 0.35).clamp(130.0, 268.0) * breath;
    let tone = n_phase_color(phase);
    let painter = painter.with_clip_rect(rect);
    if let Some(texture) = core_texture {
        let size = rect.width().min(rect.height()) * 0.68;
        painter.image(
            texture.id(),
            Rect::from_center_size(center, egui::vec2(size, size)),
            Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            Color32::from_rgba_unmultiplied(255, 128, 72, 92),
        );
    }
    let blink = n_blink(time);

    let gaze_vec = gaze.map(|pos| pos - center).unwrap_or(egui::Vec2::ZERO);
    let gaze_distance = gaze_vec.length();
    let focus = (gaze_distance / 360.0).clamp(0.0, 1.0);
    let gaze_point = gaze.filter(|pos| rect.contains(*pos));
    let iris_shift = if gaze_distance > 1.0 {
        gaze_vec * (radius * 0.045 * focus / gaze_distance)
    } else {
        egui::Vec2::ZERO
    };

    // Halo is built from thin rings, not filled discs: a filled disc at this
    // scale reads as a rectangular wash once the canvas clips it.
    for layer in 0..34 {
        let f = layer as f32 / 33.0;
        let r = radius * (0.82 + f * 0.72);
        let alpha = (2.0 + (1.0 - f) * 3.0) as u8;
        painter.circle_stroke(center, r, Stroke::new(1.0_f32, n_alpha(tone, alpha)));
    }
    for layer in 0..5 {
        let r = radius * (1.0 + layer as f32 * 0.08);
        painter.circle_filled(center, r, Color32::from_rgba_unmultiplied(tone.r(), tone.g(), tone.b(), 2));
    }

    // Outer instrument rings, with a subtle asymmetric drift so the whole
    // organism feels like it is scanning rather than playing a loop.
    painter.circle_stroke(center, radius * 1.22, Stroke::new(1.0, n_alpha(tone, 18)));
    painter.circle_stroke(center, radius * 1.31, Stroke::new(1.0, n_alpha(tone, 9)));
    n_draw_arc(&painter, center, radius * 1.22, radius * 1.22, time * 0.08, time * 0.08 + 2.2, n_alpha(tone, 42), 1.0_f32);
    n_draw_arc(&painter, center, radius * 1.22, radius * 1.22, -time * 0.12 + 3.4, -time * 0.12 + 4.5, n_alpha(n_signal(), 28), 0.8_f32);
    n_draw_arc(&painter, center, radius * 1.31, radius * 1.31, -time * 0.035, -time * 0.035 + 5.0, n_alpha(n_amber(), 22), 0.8_f32);

    // Sphere nodes with independent drift. Nodes near the cursor brighten and
    // lean toward the gaze: the core appears to notice where you are.
    let count = 94usize;
    let mut nodes: Vec<(egui::Pos2, f32)> = Vec::with_capacity(count);
    for i in 0..count {
        let y = 1.0 - (i as f32 + 0.5) * 2.0 / count as f32;
        let r = (1.0 - y * y).max(0.0).sqrt();
        let phi = i as f32 * 2.399963 + time * 0.13;
        let (sx, cz) = n_project(r * phi.cos(), y, r * phi.sin(), time, center.x, center.y, radius);
        let drift = egui::vec2(
            (time * (0.32 + n_hash(i as u32 + 8) * 0.24) + n_hash(i as u32 + 3) * TAU).sin(),
            (time * (0.27 + n_hash(i as u32 + 31) * 0.21) + n_hash(i as u32 + 17) * TAU).cos(),
        ) * (0.8 + (cz + 1.0) * 1.4);
        let pull = if gaze_distance > 1.0 {
            let toward = (gaze.unwrap_or(center) - sx).normalized();
            toward * (focus * 2.2).min((gaze.unwrap_or(sx) - sx).length())
        } else {
            egui::Vec2::ZERO
        };
        nodes.push((sx + drift + pull, cz));
    }
    for i in 0..count {
        for j in (i + 1)..(i + 6).min(count) {
            let a = nodes[i];
            let b = nodes[j];
            let depth = (a.1 + b.1) * 0.5;
            let mid = a.0 + (b.0 - a.0) * 0.5;
            let near = gaze.map(|pos| (mid - pos).length()).unwrap_or(999.0);
            let glow = (1.0 - (near / (radius * 0.42)).clamp(0.0, 1.0)) * 18.0;
            let alpha = ((4.0 + (depth + 1.0) * 5.0) as f32 + glow).min(80.0) as u8;
            painter.line_segment([a.0, b.0], Stroke::new(0.7, n_alpha(tone, alpha)));
        }
    }
    for (index, (point, depth)) in nodes.iter().enumerate() {
        let near = gaze.map(|pos| (*point - pos).length()).unwrap_or(999.0);
        let glow = (1.0 - (near / (radius * 0.28)).clamp(0.0, 1.0));
        let alpha = (18.0 + (depth + 1.0) * 30.0 + glow * 120.0).min(235.0) as u8;
        let color = if glow > 0.35 { n_alpha(n_white(), alpha) } else if index % 23 == 0 { n_alpha(n_signal(), alpha) } else if index % 11 == 0 { n_alpha(n_amber(), alpha) } else { n_alpha(n_white(), alpha) };
        let size = 0.7 + (depth + 1.0) * 0.9 + glow * 1.2;
        painter.circle_filled(*point, size, color);
        if glow > 0.55 {
            painter.circle_stroke(*point, 3.0 + glow * 3.0, Stroke::new(0.7, n_alpha(tone, (glow * 110.0) as u8)));
        }
    }

    // Synaptic flashes: a handful of nodes fire independently. This is what
    // keeps the field alive even when the user is not moving the pointer.
    for i in 0..9 {
        let seed = n_hash(i as u32 * 71 + 19);
        let cycle = 3.2 + seed * 4.8;
        let local = ((time + seed * 13.7) % cycle) / cycle;
        if local < 0.12 {
            let flash = 1.0 - local / 0.12;
            let node = nodes[(i * 11 + 7) % nodes.len()];
            painter.circle_filled(node.0, 1.8 + flash * 2.2, n_alpha(if i % 3 == 0 { n_amber() } else { n_white() }, (flash * 190.0) as u8));
            painter.circle_stroke(node.0, 5.0 + (1.0 - flash) * 10.0, Stroke::new(0.6, n_alpha(tone, (flash * 75.0) as u8)));
        }
    }

    // Filament rings.
    for ring in 0..14 {
        let rr = 0.68 + n_hash(ring * 13 + 5) * 0.44;
        let tilt = 0.25 + n_hash(ring * 7 + 9) * 1.3;
        let spin = time * (0.08 + n_hash(ring * 3 + 1) * 0.13) * if ring % 2 == 0 { 1.0 } else { -1.0 };
        let phase_shift = n_hash(ring + 22) * TAU;
        let mut pts = Vec::with_capacity(59);
        for step in 0..=58 {
            let angle = spin + phase_shift + step as f32 / 58.0 * TAU;
            let x = angle.cos() * rr;
            let z = angle.sin() * rr;
            let y = (angle + tilt).sin() * 0.22 * (1.0 - rr * 0.25);
            let (point, _) = n_project(x, y, z, time * 0.35, center.x, center.y, radius);
            pts.push(point);
        }
        let color = if ring % 5 == 0 { n_alpha(n_signal(), 18) } else if ring % 3 == 0 { n_alpha(n_amber(), 12) } else { n_alpha(if ring % 2 == 0 { tone } else { n_white() }, 10) };
        painter.add(egui::Shape::line(pts, Stroke::new(if ring % 4 == 0 { 1.0 } else { 0.65 }, color)));
    }

    // The eye. A layered dark pupil, a rotating iris, and a slow blink make
    // the core read as a living aperture rather than a static target.
    let eye = center + iris_shift;
    painter.circle_filled(eye + egui::vec2(0.0, 2.0), radius * 0.27, Color32::from_rgba_unmultiplied(0, 0, 0, 130));
    painter.circle_filled(eye, radius * 0.25, Color32::from_rgba_unmultiplied(0, 0, 0, 235));
    painter.circle_stroke(eye, radius * 0.255, Stroke::new(1.0, n_alpha(tone, 78)));
    painter.circle_stroke(eye, radius * 0.19, Stroke::new(0.8, n_alpha(n_white(), 30)));

    let iris_turn = time * 0.32;
    for i in 0..72 {
        let angle = i as f32 / 72.0 * TAU + iris_turn;
        let inner = radius * (0.10 + (i as f32 / 72.0 * 9.0).sin() * 0.008);
        let outer = radius * (0.175 + (i as f32 * 1.7 + time * 0.7).sin() * 0.012);
        let color = if i % 17 == 0 { n_alpha(n_amber(), 80) } else if i % 11 == 0 { n_alpha(n_signal(), 52) } else { n_alpha(tone, 38) };
        painter.line_segment(
            [eye + egui::vec2(angle.cos() * inner, angle.sin() * inner), eye + egui::vec2(angle.cos() * outer, angle.sin() * outer)],
            Stroke::new(if i % 9 == 0 { 1.0 } else { 0.6 }, color),
        );
    }
    painter.circle_filled(eye, radius * 0.078 + (time * 1.6).sin() * 0.7, Color32::from_rgba_unmultiplied(1, 3, 4, 248));
    painter.circle_stroke(eye, radius * 0.078, Stroke::new(1.0, n_alpha(n_white(), 120)));
    painter.circle_filled(eye + egui::vec2(radius * 0.015, -radius * 0.022), 1.4, n_alpha(n_white(), 210));
    n_draw_arc(&painter, eye, radius * 0.18, radius * 0.11, time * 0.7, time * 0.7 + 4.6, n_alpha(n_white(), 95), 1.2_f32);

    if blink > 0.02 {
        let shutter = Rect::from_center_size(center, egui::vec2(radius * 0.44, radius * 0.16 * blink));
        painter.rect_filled(shutter, 0.0, Color32::from_rgba_unmultiplied(2, 5, 7, (blink * 242.0) as u8));
        painter.line_segment([shutter.left_center(), shutter.right_center()], Stroke::new(1.0, n_alpha(tone, (blink * 155.0) as u8)));
    }

    // Event pulse from live network messages.
    if let Some((started, color)) = pulse {
        let age = started.elapsed().as_secs_f32();
        if age < 1.8 {
            let f = age / 1.8;
            let rr = radius * (0.72 + f * 0.65);
            let alpha = ((1.0 - f) * 120.0) as u8;
            painter.circle_stroke(center, rr, Stroke::new(1.3, n_alpha(color, alpha)));
            painter.circle_stroke(center, rr * 1.035, Stroke::new(0.8, n_alpha(color, alpha / 2)));
            for i in 0..18 {
                let a = i as f32 / 18.0 * TAU + f * 0.8;
                let p = center + egui::vec2(a.cos() * rr, a.sin() * rr * 0.72);
                painter.circle_filled(p, 1.2, n_alpha(color, (alpha as f32 * 0.8) as u8));
            }
        }
    }

    // Cursor halo: the pointer becomes part of the field.
    if let Some(point) = gaze_point {
        let pulse_scale = 1.0 + (time * 4.0).sin() * 0.08;
        painter.circle_stroke(point, 9.0 * pulse_scale, Stroke::new(0.8, n_alpha(tone, 95)));
        painter.circle_stroke(point, 15.0 * pulse_scale, Stroke::new(0.5, n_alpha(tone, 42)));
        painter.line_segment([point + egui::vec2(-4.0, 0.0), point + egui::vec2(4.0, 0.0)], Stroke::new(0.8, n_alpha(n_white(), 120)));
        painter.line_segment([point + egui::vec2(0.0, -4.0), point + egui::vec2(0.0, 4.0)], Stroke::new(0.8, n_alpha(n_white(), 120)));
    }

    // Sparse signal markers around the core.
    for i in 0..4 {
        let a = time * (0.035 + i as f32 * 0.006) + i as f32 * TAU / 4.0;
        let point = egui::pos2(center.x + a.cos() * radius * 1.18, center.y + a.sin() * radius * 0.72);
        painter.circle_filled(point, 2.0, n_alpha(if i == 0 { n_signal() } else { tone }, 190));
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AuthStage {
    Checking,
    Granted,
    Failed,
}

fn n_smooth(value: f32) -> f32 {
    let x = value.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn n_auth_status(painter: &egui::Painter, center: egui::Pos2, width: f32, y: f32, left: &str, right: &str, tone: Color32, alpha: u8) {
    let left_pos = egui::pos2(center.x - width * 0.42, y);
    let right_pos = egui::pos2(center.x + width * 0.42, y);
    painter.text(left_pos, Align2::LEFT_CENTER, left, cz_mono(11.0), n_alpha(tone, alpha));
    painter.text(right_pos, Align2::RIGHT_CENTER, right, cz_mono(11.0), n_alpha(tone, alpha));
}

pub fn paint_auth_sequence(
    ctx: &egui::Context,
    stage: AuthStage,
    elapsed: f32,
    error: Option<&str>,
    identity: &str,
) {
    let screen = ctx.screen_rect();
    let time = ctx.input(|input| input.time) as f32;
    let pointer = ctx.input(|input| input.pointer.hover_pos());
    let tone = match stage {
        AuthStage::Checking => n_amber(),
        AuthStage::Granted => n_accent(),
        AuthStage::Failed => n_signal(),
    };
    let checking = stage == AuthStage::Checking;
    let granted = stage == AuthStage::Granted;
    let failed = stage == AuthStage::Failed;
    let elapsed = elapsed.max(0.0);

    // A short camera shake on denial; the success branch stays perfectly
    // centered, which makes the two outcomes feel like opposite states of the
    // same organism rather than two unrelated screens.
    let shake_amount = if failed {
        (1.0 - (elapsed / 1.8).clamp(0.0, 1.0)) * 7.0
    } else {
        0.0
    };
    let shake = egui::vec2(
        (elapsed * 71.0).sin() * shake_amount,
        (elapsed * 43.0).cos() * shake_amount * 0.45,
    );
    let center = egui::pos2(screen.center().x, screen.top() + screen.height() * 0.43) + shake;
    let radius = (screen.width().min(screen.height()) * 0.285).clamp(142.0, 238.0);
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("cz_neural_auth")));
    let reveal = n_smooth(elapsed / 0.35);
    let flash = if granted {
        (1.0 - (elapsed / 0.65).clamp(0.0, 1.0)).powi(2)
    } else {
        0.0
    };
    let fade_out = if failed {
        ((elapsed - 1.95) / 0.45).clamp(0.0, 1.0)
    } else {
        0.0
    };

    // Cold optical field. The overlay is intentionally almost opaque: the
    // token card disappears into the organism while the handshake runs.
    let veil_alpha = if failed {
        (174.0 - fade_out * 40.0) as u8
    } else {
        176
    };
    painter.rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(2, 5, 7, veil_alpha));
    paint_depth_atmosphere(&painter, screen, time, Some(stage), elapsed, pointer, if checking { 1.25 } else if granted { 1.45 } else { 1.1 });
    for layer in 0..18 {
        let f = layer as f32 / 17.0;
        painter.circle_stroke(center, radius * (0.72 + f * 1.1), Stroke::new(0.8, n_alpha(tone, (2.0 + (1.0 - f) * 3.0) as u8)));
    }

    // Horizontal scan lines and a very low-frequency vertical wash.
    let mut y = screen.top();
    while y < screen.bottom() {
        painter.line_segment([egui::pos2(screen.left(), y), egui::pos2(screen.right(), y)], Stroke::new(0.5, Color32::from_rgba_unmultiplied(0, 0, 0, 16)));
        y += 4.0;
    }
    for i in 0..7 {
        let band_y = center.y + (time * (7.0 + i as f32 * 2.0) + i as f32 * 113.0) % screen.height() - screen.height() * 0.5;
        painter.rect_filled(Rect::from_min_max(egui::pos2(screen.left(), band_y), egui::pos2(screen.right(), band_y + 1.0)), 0.0, n_alpha(tone, 3));
    }

    // The same iris language as the field core, scaled up for the handshake.
    let iris_shift = pointer
        .map(|pos| {
            let vector = pos - center;
            let length = vector.length();
            if length > radius * 0.055 { vector * (radius * 0.055 / length) } else { vector }
        })
        .unwrap_or(egui::Vec2::ZERO);
    let eye = center + iris_shift;
    let iris_radius = if granted { radius * (0.24 + flash * 0.05) } else if failed { radius * 0.22 } else { radius * 0.24 };
    painter.circle_filled(center, radius * 0.29, Color32::from_rgba_unmultiplied(0, 0, 0, 160));
    painter.circle_filled(eye, iris_radius, Color32::from_rgba_unmultiplied(0, 0, 0, 242));
    painter.circle_stroke(eye, iris_radius, Stroke::new(1.2, n_alpha(tone, 100)));
    for i in 0..96 {
        let a = i as f32 / 96.0 * TAU + time * (if failed { 0.9 } else { 0.22 });
        let inner = radius * if granted { 0.10 } else { 0.075 };
        let outer = radius * if granted { 0.235 } else if failed { 0.19 } else { 0.205 };
        let jag = if failed { (n_hash(i as u32 + 4) - 0.5) * 0.09 } else { 0.0 };
        let color = if i % 19 == 0 { n_alpha(n_amber(), 105) } else if i % 13 == 0 { n_alpha(n_signal(), if failed { 150 } else { 45 }) } else { n_alpha(tone, 42) };
        painter.line_segment(
            [
                eye + egui::vec2(a.cos() * (inner + jag * radius), a.sin() * (inner + jag * radius)),
                eye + egui::vec2(a.cos() * (outer + jag * radius), a.sin() * (outer + jag * radius)),
            ],
            Stroke::new(if i % 8 == 0 { 1.2 } else { 0.6 }, color),
        );
    }
    let pupil_r = if granted {
        radius * (0.055 + flash * 0.035)
    } else if failed {
        radius * (0.078 - (1.0 - (elapsed / 1.2).clamp(0.0, 1.0)) * 0.025)
    } else {
        radius * (0.06 + (time * 1.8).sin() * 0.006)
    };
    painter.circle_filled(eye, pupil_r, Color32::from_rgba_unmultiplied(1, 3, 4, 250));
    painter.circle_stroke(eye, pupil_r, Stroke::new(1.0, n_alpha(if failed { n_signal() } else { n_white() }, 150)));
    painter.circle_filled(eye + egui::vec2(radius * 0.012, -radius * 0.018), 1.6, n_alpha(n_white(), 225));

    // A chromatic iris flare at the moment recognition lands.
    if granted && elapsed < 0.9 {
        let f = (elapsed / 0.9).clamp(0.0, 1.0);
        painter.circle_stroke(eye, radius * (0.2 + f * 0.25), Stroke::new(1.4, n_alpha(n_white(), ((1.0 - f) * 160.0) as u8)));
        painter.circle_stroke(eye, radius * (0.12 + f * 0.18), Stroke::new(0.8, n_alpha(n_accent(), ((1.0 - f) * 110.0) as u8)));
    }

    // Orbital nodes. Checking runs a slow sweep; granted lights the whole ring
    // in one wave; failed makes only scattered, damaged contacts fire.
    for i in 0..72 {
        let a = i as f32 / 72.0 * TAU + time * 0.045;
        let wave = if checking {
            (0.45 + 0.55 * (time * 2.4 + i as f32 * 0.22).sin()) * reveal
        } else if granted {
            n_smooth((elapsed * 2.5 - i as f32 / 72.0 * 1.4).clamp(0.0, 1.0))
        } else {
            if n_hash(i as u32 + 3) > 0.35 { (time * 14.0 + i as f32 * 4.7).sin().abs() } else { 0.05 }
        };
        let orbit = radius * (1.13 + wave * 0.09 + if failed { (n_hash(i as u32 + 51) - 0.5) * 0.16 } else { 0.0 });
        let point = center + egui::vec2(a.cos() * orbit, a.sin() * orbit * 0.82);
        let node_alpha = (35.0 + wave * 190.0) as u8;
        let color = if failed && i % 5 == 0 { n_signal() } else if granted && i % 7 == 0 { n_white() } else { tone };
        painter.circle_filled(point, 1.0 + wave * 2.0, n_alpha(color, node_alpha));
        if wave > 0.35 {
            painter.line_segment([center, point], Stroke::new(0.55, n_alpha(color, (wave * 38.0) as u8)));
        }
    }

    // Inward particles during checking; outward debris on success/failure.
    for i in 0..84 {
        let seed = n_hash(i as u32 * 17 + 9);
        let a = seed * TAU + time * (0.15 + seed * 0.22);
        let (progress, alpha, color, size) = if checking {
            let p = (time * (0.22 + seed * 0.18) + seed * 7.3) % 1.0;
            (1.15 - p * 0.95, (p * (1.0 - p) * 260.0) as u8, tone, 1.0 + p * 1.2)
        } else if granted {
            let p = (elapsed * (0.7 + seed * 0.5) + seed * 0.4).clamp(0.0, 1.4);
            (0.35 + p * 1.55, ((1.0 - p / 1.4).max(0.0) * 150.0) as u8, if i % 4 == 0 { n_white() } else { n_accent() }, 1.4 - p * 0.5)
        } else {
            let p = (elapsed * (0.35 + seed * 0.28) + seed * 0.6).clamp(0.0, 1.6);
            (0.35 + p * 1.2, ((1.0 - p / 1.6).max(0.0) * 175.0) as u8, if i % 3 == 0 { n_amber() } else { n_signal() }, 1.2)
        };
        if alpha == 0 { continue; }
        let fall = if failed { progress * progress * 0.10 * radius } else { 0.0 };
        let point = center + egui::vec2(a.cos() * radius * progress, a.sin() * radius * progress * 0.82 + fall);
        painter.circle_filled(point, size, n_alpha(color, alpha));
    }

    // Outer calibration ring / progress sweep.
    let ring = radius * 1.08;
    painter.circle_stroke(center, ring, Stroke::new(0.9, n_alpha(tone, 55)));
    if checking {
        let sweep = (time * 1.15) % TAU;
        n_draw_arc(&painter, center, ring, ring, sweep, sweep + 1.8, n_alpha(n_accent(), 125), 1.8_f32);
        n_draw_arc(&painter, center, ring, ring, -sweep * 0.72 + 2.0, -sweep * 0.72 + 2.8, n_alpha(n_amber(), 100), 1.2_f32);
        for i in 0..8 {
            let a = i as f32 / 8.0 * TAU + time * 0.2;
            let p = center + egui::vec2(a.cos() * ring, a.sin() * ring);
            painter.circle_filled(p, 2.2, n_alpha(n_accent(), 155));
        }
    } else if granted {
        let progress = (elapsed / 1.0).clamp(0.0, 1.0);
        n_draw_arc(&painter, center, ring, ring, -std::f32::consts::FRAC_PI_2, -std::f32::consts::FRAC_PI_2 + TAU * progress, n_alpha(n_accent(), 190), 2.2_f32);
        for i in 0..8 {
            let a = i as f32 / 8.0 * TAU - std::f32::consts::FRAC_PI_2;
            let p = center + egui::vec2(a.cos() * ring, a.sin() * ring);
            painter.circle_filled(p, 2.0, n_alpha(n_accent(), (165.0 * progress) as u8));
        }
    } else {
        for i in 0..12 {
            let a = i as f32 / 12.0 * TAU;
            if n_hash(i as u32 + 6) > 0.42 {
                n_draw_arc(&painter, center, ring, ring, a, a + 0.16, n_alpha(n_signal(), 115), 1.4_f32);
            }
        }
    }

    // Camera-shutter aperture for success; fractured arcs for failure.
    if granted {
        let open = n_smooth((elapsed / 0.9).clamp(0.0, 1.0));
        for i in 0..8 {
            let a = i as f32 / 8.0 * TAU + elapsed * 0.3;
            let inner = radius * (0.30 + open * 0.55);
            let outer = radius * (1.02 + open * 0.22);
            let p1 = center + egui::vec2(a.cos() * inner, a.sin() * inner);
            let p2 = center + egui::vec2((a + 0.34).cos() * outer, (a + 0.34).sin() * outer);
            painter.line_segment([p1, p2], Stroke::new(1.0, n_alpha(n_accent(), (75.0 * open) as u8)));
        }
    }
    if failed {
        for i in 0..7 {
            let seed = n_hash(i as u32 * 13 + 2);
            let a = seed * TAU;
            let mut previous = center + egui::vec2(a.cos() * radius * 0.24, a.sin() * radius * 0.24);
            for step in 1..=7 {
                let frac = step as f32 / 7.0;
                let jitter = (n_hash(i as u32 * 17 + step as u32) - 0.5) * 0.22;
                let point = center + egui::vec2(a.cos() * radius * (0.24 + frac * 1.05) + jitter * radius, a.sin() * radius * (0.24 + frac * 0.72) + jitter * radius);
                painter.line_segment([previous, point], Stroke::new(if step % 2 == 0 { 1.2 } else { 0.7 }, n_alpha(n_signal(), (145.0 - frac * 55.0) as u8)));
                previous = point;
            }
        }
        for i in 0..9 {
            let gy = screen.top() + n_hash(i as u32 * 29 + 7) * screen.height();
            let gh = 2.0 + n_hash(i as u32 + 4) * 9.0;
            let offset = ((time * 6.0 + i as f32 * 2.3).sin() * 16.0) as f32;
            painter.rect_filled(Rect::from_min_max(egui::pos2(screen.left() + offset, gy), egui::pos2(screen.right() + offset, gy + gh)), 0.0, n_alpha(n_signal(), 8 + (i as u8 % 4) * 4));
        }
    }

    // Top label and a single-line status pair under the organism.
    painter.text(egui::pos2(center.x, screen.top() + 92.0), Align2::CENTER_CENTER, "CODE ZERO // NEURAL AUTH", cz_mono(12.0), n_alpha(tone, 155));
    painter.text(egui::pos2(center.x, screen.top() + 112.0), Align2::CENTER_CENTER, "识别链路 / IDENTITY HANDSHAKE", cz_mono(11.0), n_alpha(n_faint(), 160));

    let title = if checking { "正在识别" } else if granted { "接入确认" } else { "接入拒绝" };
    let sub = if checking { "SYNCHRONIZING / TOKEN HANDSHAKE" } else if granted { "ACCESS GRANTED / NEURAL LINK ESTABLISHED" } else { "ACCESS DENIED / SIGNATURE MISMATCH" };
    let title_y = center.y + radius * 0.92;
    let title_reveal = n_smooth((elapsed - 0.12) / 0.4);
    let title_clip = Rect::from_min_max(egui::pos2(screen.left(), title_y - 60.0), egui::pos2(screen.left() + screen.width() * title_reveal, title_y + 60.0));
    let title_painter = painter.with_clip_rect(title_clip);
    title_painter.text(egui::pos2(center.x, title_y), Align2::CENTER_CENTER, title, cz_display(if granted || failed { 48.0 } else { 42.0 }), n_alpha(if failed { n_signal() } else if granted { n_accent() } else { n_white() }, 240));
    painter.text(egui::pos2(center.x, title_y + 35.0), Align2::CENTER_CENTER, sub, cz_mono(12.0), n_alpha(tone, 175));

    let detail = if granted {
        format!("身份确认  /  {}", identity)
    } else if failed {
        error.unwrap_or("令牌校验失败").chars().take(52).collect::<String>()
    } else {
        "校验请求已发送，等待中继回应".to_owned()
    };
    painter.text(egui::pos2(center.x, title_y + 61.0), Align2::CENTER_CENTER, detail, cz_mono(12.0), n_alpha(if failed { n_signal() } else { n_white() }, 180));

    let status_y = screen.bottom() - 92.0;
    match stage {
        AuthStage::Checking => {
            n_auth_status(&painter, center, radius * 2.2, status_y, "TOKEN  //  RECEIVED", "RELAY  //  SYNCHRONIZING", tone, 135);
            n_auth_status(&painter, center, radius * 2.2, status_y + 18.0, "SIGNATURE  //  VERIFY", "NEURAL FIELD  //  LISTENING", n_faint(), 130);
            let dots = (time * 2.0).sin().abs();
            painter.text(egui::pos2(center.x, status_y + 46.0), Align2::CENTER_CENTER, if dots > 0.55 { "•••" } else { "· · ·" }, cz_mono(14.0), n_alpha(tone, 155));
        }
        AuthStage::Granted => {
            n_auth_status(&painter, center, radius * 2.2, status_y, "IDENTITY  //  VERIFIED", "CLEARANCE  //  GRANTED", n_accent(), 165);
            n_auth_status(&painter, center, radius * 2.2, status_y + 18.0, "RELAY  //  SYNCHRONIZED", "NEURAL FIELD  //  LINKED", n_accent(), 125);
        }
        AuthStage::Failed => {
            n_auth_status(&painter, center, radius * 2.2, status_y, "SIGNATURE  //  MISMATCH", "CLEARANCE  //  DENIED", n_signal(), 170);
            n_auth_status(&painter, center, radius * 2.2, status_y + 18.0, "RELAY  //  REJECTED", "TOKEN  //  NOT ACCEPTED", n_signal(), 125);
        }
    }

    // Success bloom: a mint flash that hands off to the dashboard.
    if granted {
        let bloom = (1.0 - (elapsed / 1.65).clamp(0.0, 1.0)).powi(2);
        painter.circle_filled(center, radius * (0.25 + elapsed * 0.55), n_alpha(n_accent(), (bloom * 8.0) as u8));
        for i in 0..3 {
            let rr = radius * (0.65 + elapsed * 0.55 + i as f32 * 0.1);
            painter.circle_stroke(center, rr, Stroke::new(1.2, n_alpha(n_accent(), (bloom * (85.0 - i as f32 * 20.0)) as u8)));
        }
        if elapsed > 1.45 {
            let veil = ((elapsed - 1.45) / 0.45).clamp(0.0, 1.0);
            painter.rect_filled(screen, 0.0, n_alpha(n_accent(), (veil * 34.0) as u8));
        }
    }
    if failed && elapsed > 1.9 {
        let veil = ((elapsed - 1.9) / 0.5).clamp(0.0, 1.0);
        painter.rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(2, 5, 7, (veil * 95.0) as u8));
    }
}


// ---------------------------------------------------------------------------
// NEURAL FIELD / live operations shell
// ---------------------------------------------------------------------------

impl CompanionApp {
    fn n_availability(&self) -> String {
        self.dashboard.as_ref()
            .and_then(|value| value.get("user"))
            .and_then(|value| value.get("availability"))
            .and_then(|value| value.as_str())
            .unwrap_or("off_duty")
            .to_owned()
    }

    fn n_unread(&self) -> u64 {
        self.notifications.as_ref()
            .and_then(|value| value.get("unreadCount"))
            .and_then(|value| value.as_u64())
            .or_else(|| self.dashboard.as_ref().and_then(|value| value.get("unreadCount")).and_then(|value| value.as_u64()))
            .unwrap_or(0)
    }

    fn n_role_label(&self) -> &'static str {
        match self.user_role().as_str() {
            "admin" => "调度台 / DISPATCH",
            "rescuer" => "认证救援员 / RESCUER",
            _ => "网络成员 / MEMBER",
        }
    }

    pub(crate) fn neural_title_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("neural_title_bar")
            .exact_height(46.0)
            .frame(egui::Frame::none().fill(Color32::from_rgba_unmultiplied(3, 8, 10, 246)))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let painter = ui.painter();
                painter.line_segment([egui::pos2(rect.left(), rect.bottom()), egui::pos2(rect.right(), rect.bottom())], Stroke::new(1.0, n_alpha(n_accent(), 42)));
                painter.rect_filled(Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - 2.0), rect.max), 0.0, Color32::from_rgb(14, 24, 26));
                ui.horizontal_centered(|ui| {
                    ui.add_space(12.0);
                    if let Some(texture) = &self.brand_texture {
                        ui.add(egui::Image::new((texture.id(), egui::vec2(24.0, 24.0))));
                    } else {
                        cz_lamp(ui, n_accent(), 4.0);
                    }
                    ui.add_space(8.0);
                    ui.label(RichText::new("CODE ").font(cz_display(15.0)).color(n_white()).strong());
                    ui.label(RichText::new("ZERO").font(cz_display(15.0)).color(n_accent()).strong());
                    ui.add_space(8.0);
                    ui.label(RichText::new("NEURAL FIELD").font(cz_mono(12.0)).color(n_faint()));
                    ui.add_space(12.0);
                    ui.label(RichText::new("●").font(cz_mono(12.0)).color(n_accent()));
                    ui.label(RichText::new("LIVE NETWORK").font(cz_mono(12.0)).color(n_accent()));
                    if self.n_unread() > 0 {
                        ui.add_space(8.0);
                        n_chip(ui, "INBOX", &format!("{:02}", self.n_unread()), n_amber());
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(6.0);
                        if cz_window_button(ui, 2).clicked() { ctx.send_viewport_cmd(ViewportCommand::Close); }
                        if cz_window_button(ui, 1).clicked() {
                            self.maximized = !self.maximized;
                            ctx.send_viewport_cmd(ViewportCommand::Maximized(self.maximized));
                        }
                        if cz_window_button(ui, 0).clicked() { ctx.send_viewport_cmd(ViewportCommand::Minimized(true)); }
                        if cz_window_button(ui, 3).clicked() { self.toggle_fullscreen(ctx); }
                        ui.add_space(10.0);
                        ui.label(RichText::new(Local::now().format("%H:%M:%S").to_string()).font(cz_mono(13.0)).color(n_white()));
                        ui.add_space(7.0);
                        ui.label(RichText::new("UTC").font(cz_mono(12.0)).color(n_faint()));
                        ui.add_space(7.0);
                        ui.label(RichText::new(Local::now().format("%H:%M:%S").to_string()).font(cz_mono(12.0)).color(n_faint()));
                        ui.add_space(12.0);
                        ui.label(RichText::new("CZ-07").font(cz_mono(12.0)).color(n_faint()));
                    });
                });
                let drag_rect = Rect::from_min_max(
                    egui::pos2(rect.left() + 4.0, rect.top() + 1.0),
                    egui::pos2(rect.right() - 170.0, rect.bottom() - 1.0),
                );
                let drag = ui.interact(drag_rect, ui.id().with("neural_title_drag"), Sense::click_and_drag());
                if drag.drag_started() { ctx.send_viewport_cmd(ViewportCommand::StartDrag); }
                if drag.double_clicked() {
                    self.maximized = !self.maximized;
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(self.maximized));
                }
            });
    }

    pub(crate) fn neural_status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("neural_status_bar")
            .exact_height(34.0)
            .frame(egui::Frame::none().fill(Color32::from_rgba_unmultiplied(3, 8, 10, 218)))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                ui.painter().line_segment([egui::pos2(rect.left(), rect.bottom()), egui::pos2(rect.right(), rect.bottom())], Stroke::new(1.0, n_alpha(n_accent(), 20)));
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add_space(12.0);
                    let phase_color = n_phase_color(self.phase);
                    ui.label(RichText::new("◉").font(cz_mono(12.0)).color(phase_color));
                    ui.label(RichText::new(self.phase.zh()).font(cz_mono(12.0)).color(phase_color).strong());
                    ui.add_space(14.0);
                    ui.label(RichText::new("GAME.LOG").font(cz_mono(12.0)).color(n_faint()));
                    ui.label(RichText::new(if self.log_status.starts_with("在线") { "LIVE" } else { "SYNC" }).font(cz_mono(12.0)).color(if self.log_status.starts_with("在线") { n_accent() } else { n_amber() }));
                    ui.add_space(14.0);
                    ui.label(RichText::new("SSE").font(cz_mono(12.0)).color(n_faint()));
                    ui.label(RichText::new(if self.sse_connected { "LINKED" } else { "POLL" }).font(cz_mono(12.0)).color(if self.sse_connected { n_accent() } else { n_amber() }));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(12.0);
                        let duty = self.n_availability() == "on_call";
                        n_chip(ui, "DUTY", if duty { "ON CALL" } else { "STANDBY" }, if duty { n_accent() } else { n_faint() });
                        ui.add_space(10.0);
                        ui.label(RichText::new(self.user_name()).font(cz_mono(12.0)).color(n_white()));
                        ui.label(RichText::new(self.n_role_label()).font(cz_mono(12.0)).color(n_faint()));
                        ui.add_space(12.0);
                        ui.label(RichText::new(format!("v{}", env!("CARGO_PKG_VERSION"))).font(cz_mono(12.0)).color(n_faint()));
                    });
                });
            });
    }

    pub(crate) fn neural_footer(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("neural_footer")
            .exact_height(24.0)
            .frame(egui::Frame::none().fill(Color32::from_rgba_unmultiplied(3, 8, 10, 242)))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                ui.painter().line_segment([egui::pos2(rect.left(), rect.top()), egui::pos2(rect.right(), rect.top())], Stroke::new(1.0, n_alpha(n_accent(), 30)));
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add_space(12.0);
                    ui.label(RichText::new("◉").font(cz_mono(12.0)).color(n_accent()));
                    ui.add_space(4.0);
                    ui.label(RichText::new(if self.linked { "REMOTE LINK ESTABLISHED" } else { "LOCAL TERMINAL" }).font(cz_mono(12.0)).color(n_accent()));
                    ui.add_space(10.0);
                    let reserved_right = 306.0;
                    let ticker_width = (ui.available_width() - reserved_right).max(0.0);
                    if ticker_width > 120.0 {
                        let (ticker_rect, response) = ui.allocate_exact_size(egui::vec2(ticker_width, 20.0), Sense::click());
                        self.paint_neural_ticker(ui, ticker_rect, &response);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(12.0);
                        ui.label(RichText::new(format!("{} / {}", self.hotkeys.down_label, self.hotkeys.safe_label)).font(cz_mono(12.0)).color(n_faint()));
                        ui.add_space(12.0);
                        ui.label(RichText::new("UEE RELAY / CH-08").font(cz_mono(12.0)).color(n_faint()));
                    });
                });
            });
    }

    fn paint_neural_ticker(&mut self, ui: &mut egui::Ui, rect: Rect, response: &egui::Response) {
        struct Piece {
            text: String,
            color: Color32,
            url: String,
        }
        let mut pieces: Vec<Piece> = Vec::new();
        let mut speed = 22.0f32;
        if let Some(value) = self.ticker.as_ref() {
            speed = value.get("speed").and_then(|value| value.as_f64()).unwrap_or(22.0) as f32;
            if value.get("enabled").and_then(|value| value.as_bool()).unwrap_or(true) {
                if let Some(announcements) = value.get("announcements").and_then(|value| value.as_array()) {
                    for announcement in announcements.iter().take(20) {
                        let text = announcement.get("text").and_then(|value| value.as_str()).unwrap_or("").trim();
                        if text.is_empty() { continue; }
                        let url = announcement.get("url").and_then(|value| value.as_str()).unwrap_or("").trim().to_owned();
                        pieces.push(Piece { text: text.to_owned(), color: n_white(), url });
                        pieces.push(Piece { text: "  ◆  ".to_owned(), color: n_alpha(n_accent(), 120), url: String::new() });
                    }
                }
                if let Some(items) = value.get("uex").and_then(|value| value.get("items")).and_then(|value| value.as_array()) {
                    for item in items.iter().take(200) {
                        let code = item.get("code").and_then(|value| value.as_str()).unwrap_or("UEX").to_owned();
                        let price = item.get("price").and_then(|value| value.as_f64()).unwrap_or(0.0);
                        let label = item.get("priceLabel").and_then(|value| value.as_str()).filter(|value| !value.is_empty()).map(str::to_owned).unwrap_or_else(|| {
                            if price > 0.0 { format!("{:.0}", price) } else { "—".to_owned() }
                        });
                        pieces.push(Piece { text: code, color: n_amber(), url: String::new() });
                        pieces.push(Piece { text: " ".to_owned(), color: n_faint(), url: String::new() });
                        pieces.push(Piece { text: label, color: if price > 0.0 { n_white() } else { n_faint() }, url: String::new() });
                        pieces.push(Piece { text: "  ·  ".to_owned(), color: n_alpha(n_amber(), 90), url: String::new() });
                    }
                }
            }
        }
        if pieces.is_empty() {
            ui.painter().text(
                egui::pos2(rect.left() + 2.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                "LIVE FEED // 公告与行情频道待命",
                cz_mono(12.0),
                n_alpha(n_faint(), 150),
            );
            return;
        }
        let font = cz_mono(12.0);
        let widths: Vec<f32> = pieces.iter().map(|piece| {
            ui.fonts(|fonts| fonts.layout_no_wrap(piece.text.clone(), font.clone(), piece.color).size().x)
        }).collect();
        let total_width: f32 = widths.iter().sum::<f32>().max(1.0);
        let dt = ui.input(|input| input.stable_dt).clamp(0.0, 0.1);
        self.ticker_offset += dt * speed.clamp(8.0, 80.0);
        if self.ticker_offset > total_width {
            self.ticker_offset -= total_width;
        }
        let clip = ui.painter().with_clip_rect(rect);
        let mut cycle_start = rect.left() - self.ticker_offset;
        while cycle_start < rect.right() {
            let mut x = cycle_start;
            for (piece, width) in pieces.iter().zip(widths.iter()) {
                if x + *width > rect.left() - 1.0 && x < rect.right() + 1.0 {
                    clip.text(egui::pos2(x, rect.center().y), egui::Align2::LEFT_CENTER, &piece.text, font.clone(), piece.color);
                }
                x += *width;
            }
            cycle_start += total_width;
        }
        if let Some(pointer) = response.hover_pos() {
            let cycle_x = pointer.x - rect.left() + self.ticker_offset;
            let mut cursor = 0.0;
            for (piece, width) in pieces.iter().zip(widths.iter()) {
                if !piece.url.is_empty() && cycle_x >= cursor && cycle_x <= cursor + *width {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    if response.clicked() {
                        crate::open_url(&piece.url);
                    }
                    break;
                }
                cursor += *width;
            }
        }
        ui.ctx().request_repaint_after(Duration::from_millis(16));
    }


    pub(crate) fn neural_left_rail(&mut self, ctx: &egui::Context) {
        let user = self.dashboard.as_ref().and_then(|value| value.get("user")).cloned().unwrap_or(serde_json::Value::Null);
        let counts = self.dashboard.as_ref().and_then(|value| value.get("counts")).cloned().unwrap_or(serde_json::Value::Null);
        let availability = self.n_availability();
        let callsign = n_str(&user, "callsign");
        let member_no = n_str(&user, "memberNo");
        let role = self.n_role_label().to_owned();
        let reputation = n_num(&user, "reputation");
        let total_rescues = n_num(&user, "totalRescues");
        let avg_rating = n_num(&user, "avgRating");
        let phase = self.phase;

        let screen_w = ctx.screen_rect().width();
        let rail_w = if screen_w < 1120.0 { 206.0 } else if screen_w > 1600.0 { 260.0 } else { 238.0 };
        egui::SidePanel::left("neural_left_rail")
            .exact_width(rail_w)
            .resizable(false)
            .frame(egui::Frame::none().fill(Color32::from_rgba_unmultiplied(3, 8, 10, 224)).inner_margin(egui::Margin { left: 8, right: 16, top: 0, bottom: 0 }))
            .show(ctx, |ui| {
                ui.add_space(11.0);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_width((ui.available_width() - 10.0).max(120.0));
                    ui.add_space(0.0);
                    n_card(ui, "OPERATOR", "身份链路", n_accent(), |ui| {
                        ui.horizontal(|ui| {
                            n_operator_avatar(ui, self.avatar_texture.as_ref(), if callsign.is_empty() { "SCANNING" } else { callsign.as_str() }, n_accent(), availability == "on_call");
                            ui.add_space(9.0);
                            ui.add_sized([ui.available_width(), 40.0], egui::Label::new(RichText::new(if callsign.is_empty() { "SCANNING" } else { callsign.as_str() }).font(cz_display(21.0)).color(n_white()).strong()).truncate());
                        });
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(role).font(cz_mono(12.0)).color(n_faint()));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                n_chip(ui, "DUTY", if availability == "on_call" { "ON" } else { "STBY" }, if availability == "on_call" { n_amber() } else { n_faint() });
                            });
                        });
                        ui.add_space(6.0);
                        let gap = 5.0;
                        let tile = ((ui.available_width() - gap * 2.0) / 3.0).max(56.0);
                        ui.horizontal(|ui| {
                            n_metric_tile(ui, tile, "ID", if member_no.is_empty() { "CZ----" } else { member_no.as_str() }, n_accent(), true, 12.5);
                            ui.add_space(gap);
                            n_metric_tile(ui, tile, "REP", &format!("{:.0}", reputation), n_amber(), reputation > 0.0, 12.5);
                            ui.add_space(gap);
                            n_metric_tile(ui, tile, "RES", &format!("{:.0}", total_rescues), n_accent(), total_rescues > 0.0, 12.5);
                        });
                        ui.add_space(4.0);
                        n_kv(ui, "平均评价", &format!("{:.2} ★", avg_rating), n_amber());
                        n_kv(ui, "RSI 校验", n_str(&user, "rsiStatus").as_str(), if n_str(&user, "rsiStatus") == "verified" { n_accent() } else { n_amber() });
                    });

                    n_card(ui, "PHASE", "现场状态", n_phase_color(phase), |ui| {
                        ui.horizontal(|ui| {
                            n_chip(ui, "STATE", phase.en(), n_phase_color(phase));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(RichText::new(if self.hotkeys.error.is_some() { "HOTKEY / ALT" } else { "HOTKEY / READY" }).font(cz_mono(12.0)).color(n_faint()));
                            });
                        });
                        ui.add_space(4.0);
                        let time = ui.input(|input| input.time);
                        paint_ecg(ui, 34.0, n_phase_color(phase), time);
                        ui.add_space(3.0);
                        n_kv(ui, "日志", &self.log_status, if self.log_status.starts_with("在线") { n_accent() } else { n_amber() });
                    });

                    let network_tone = if availability == "on_call" { n_amber() } else { n_accent() };
                    n_card(ui, "NETWORK", "全网脉冲", network_tone, |ui| {
                        let open = counts.get("open").and_then(|value| value.as_u64()).unwrap_or(0);
                        let active = counts.get("active").and_then(|value| value.as_u64()).unwrap_or(0);
                        let oncall = counts.get("onCall").and_then(|value| value.as_u64()).unwrap_or(0);
                        let gap = 6.0;
                        let tile = ((ui.available_width() - gap * 2.0) / 3.0).max(52.0);
                        ui.horizontal(|ui| {
                            n_metric_tile(ui, tile, "OPEN", &format!("{:02}", open), if open > 0 { n_signal() } else { n_accent() }, open > 0, 15.0);
                            ui.add_space(gap);
                            n_metric_tile(ui, tile, "ACTIVE", &format!("{:02}", active), n_accent(), active > 0, 15.0);
                            ui.add_space(gap);
                            n_metric_tile(ui, tile, "ON CALL", &format!("{:02}", oncall), n_amber(), oncall > 0, 15.0);
                        });
                        ui.add_space(5.0);
                        ui.label(RichText::new(if availability == "on_call" { "● 值班序列已激活 / LINKED" } else { "○ 当前离线 / MUTED" }).font(cz_mono(11.0)).color(if availability == "on_call" { n_amber() } else { n_faint() }));
                        ui.add_space(4.0);
                        if n_duty_button(ui, availability == "on_call", self.action_busy).clicked() {
                            self.toggle_duty();
                        }
                    });

                    n_card(ui, "QUICK LINK", "现场动作", n_accent(), |ui| {
                        if n_button(ui, "+  发布信标", n_signal(), true).clicked() {
                            self.action_error = None;
                            self.show_request = true;
                        }
                        ui.add_space(5.0);
                        if n_button(ui, "打开救援网络  ↗", n_accent(), true).clicked() { ui.ctx().open_url(egui::OpenUrl::new_tab(SITE_URL)); }
                        ui.add_space(5.0);
                        if n_button(ui, "进入星际市场  ↗", n_amber(), true).clicked() { ui.ctx().open_url(egui::OpenUrl::new_tab(format!("{}/#/market", SITE_URL))); }
                    });

                    let mut open_request = false;
                    n_card(ui, "LINK", "本地链路", n_accent(), |ui| {
                        n_kv(ui, "游戏日志", if self.log_status.starts_with("在线") { "在线 / 只读" } else { "等待接入" }, if self.log_status.starts_with("在线") { n_accent() } else { n_amber() });
                        n_kv(ui, "事件流", if self.sse_connected { "实时 / SSE" } else { "轮询 / 降级" }, if self.sse_connected { n_accent() } else { n_amber() });
                        n_kv(ui, "令牌", "本机加密配置", n_accent());
                        if n_button(ui, "同步 / 重新连接", n_accent(), true).clicked() { open_request = true; }
                    });
                    if open_request { self.reconnect(); }

                    n_card(ui, "SYSTEM", "终端", n_faint(), |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("字号").font(cz_mono(12.0)).color(n_faint()));
                            if flat_button(ui, "−", n_accent()).clicked() { self.adjust_font_scale(-0.05, ctx); }
                            ui.label(RichText::new(format!("{}%", self.font_percent())).font(cz_mono(12.0)).color(n_white()));
                            if flat_button(ui, "+", n_accent()).clicked() { self.adjust_font_scale(0.05, ctx); }
                        });
                        ui.add_space(2.0);
                        ui.horizontal_wrapped(|ui| {
                            if flat_button(ui, if self.sound_enabled { "SOUND / ON" } else { "SOUND / OFF" }, if self.sound_enabled { n_accent() } else { n_faint() }).clicked() { self.toggle_sound(); }
                            ui.label(RichText::new("自动刷新").font(cz_mono(12.0)).color(n_faint()));
                        });
                        ui.add_space(5.0);
                        if n_button(ui, "设置 / SETTINGS", n_accent(), true).clicked() { self.show_settings = true; }
                        ui.add_space(4.0);
                        ui.label(RichText::new(format!("v{}  /  NEURAL FIELD", env!("CARGO_PKG_VERSION"))).font(cz_mono(12.0)).color(n_faint()));
                    });
                    if let Some(error) = &self.action_error {
                        ui.add_space(2.0);
                        ui.label(RichText::new(error).font(cz_mono(12.0)).color(n_signal()));
                    }
                    ui.add_space(12.0);
                });
            });
    }

    fn neural_signal_card(&mut self, ui: &mut egui::Ui, open: &[serde_json::Value]) {
        let role = self.user_role();
        let my_id = self.dashboard.as_ref().and_then(|value| value.get("user")).and_then(|value| value.get("id")).and_then(|value| value.as_str()).unwrap_or("").to_owned();
        n_card(ui, "LIVE SIGNALS", "待响应", n_signal(), |ui| {
            if open.is_empty() {
                ui.label(RichText::new("全域静默 / NO ACTIVE DISTRESS").font(cz_mono(12.0)).color(n_faint()));
            }
            for beacon in open.iter().take(4) {
                let id = n_str(beacon, "id");
                let code = n_str(beacon, "code");
                let title = n_str(beacon, "title");
                let location = n_str(beacon, "location");
                let severity = n_str(beacon, "severity");
                let requester_id = beacon.get("requester").and_then(|value| value.get("id")).and_then(|value| value.as_str()).unwrap_or("");
                let is_own = !my_id.is_empty() && my_id == requester_id;
                let can_accept = (role == "rescuer" || role == "admin") && !is_own;
                let color = if severity == "critical" { n_signal() } else if severity == "urgent" { n_amber() } else { n_accent() };
                let mut accept = false;
                let mut brief = false;
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&code).font(cz_mono(12.0)).color(color).strong());
                    ui.label(RichText::new(severity_label_zh(&severity)).font(cz_mono(12.0)).color(n_faint()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if can_accept {
                            if n_small_button(ui, "接入 +", color).clicked() { accept = true; }
                        } else if is_own {
                            ui.label(RichText::new("我的").font(cz_mono(12.0)).color(n_amber()));
                        } else {
                            ui.label(RichText::new("RO").font(cz_mono(12.0)).color(n_faint()));
                        }
                    });
                });
                let line = if location.is_empty() { title } else { format!("{} / {}", title, location) };
                let response = ui.add(egui::Label::new(RichText::new(line).font(cz_mono(12.0)).color(n_faint())).truncate().sense(Sense::click()));
                if response.clicked() { brief = true; }
                ui.add_space(4.0);
                if accept { self.accept_beacon(id); }
                if brief { self.brief_target = Some(beacon.clone()); }
            }
        });
    }

    fn neural_market_card(&mut self, ui: &mut egui::Ui) {
        let listings = self.market.as_ref().and_then(|value| value.get("listings")).and_then(|value| value.as_array()).cloned().unwrap_or_default();
        n_card(ui, "MARKET PULSE", "星际市场", n_amber(), |ui| {
            if listings.is_empty() {
                ui.label(RichText::new(self.market.as_ref().map(|_| "暂无公开挂单").unwrap_or("同步市场链路...")).font(cz_mono(12.0)).color(n_faint()));
            }
            for listing in listings.iter().take(3) {
                let side = n_str(listing, "side");
                let kind = if side == "buy" { "求购" } else { "出售" };
                let item = n_str(listing, "itemName");
                let price = listing.get("unitPrice").and_then(|value| value.as_f64()).unwrap_or(0.0);
                let quantity = listing.get("quantity").and_then(|value| value.as_u64()).unwrap_or(0);
                let system = n_str(listing, "system");
                ui.horizontal(|ui| {
                    n_chip(ui, kind, &format!("{:.0}", quantity), if side == "buy" { n_accent() } else { n_amber() });
                    ui.add(egui::Label::new(RichText::new(item).font(cz_mono(12.0)).color(n_white()).strong()).truncate());
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(if system.is_empty() { "UEE".to_owned() } else { system }).font(cz_mono(12.0)).color(n_faint()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(format!("{:.0} aUEC", price)).font(cz_mono(12.0)).color(if price > 0.0 { n_amber() } else { n_accent() }));
                    });
                });
                ui.add_space(5.0);
            }
        });
    }

    fn neural_uec_card(&mut self, ui: &mut egui::Ui) {
        let value = self.uec_index.clone();
        n_card(ui, "UEC INDEX", "购买力指数", n_amber(), |ui| {
            let Some(value) = value else {
                ui.label(RichText::new("同步 UEX 货币指数...").font(cz_mono(12.0)).color(n_faint()));
                return;
            };
            let index = value.get("index").and_then(|row| row.as_f64()).unwrap_or(0.0);
            let change = value.get("change").and_then(|row| row.as_f64()).unwrap_or(0.0);
            let change_pct = value.get("changePct").and_then(|row| row.as_f64()).unwrap_or(0.0);
            let since = value.get("sinceBasePct").and_then(|row| row.as_f64()).unwrap_or(index - 100.0);
            let components = value.get("components").and_then(|row| row.as_u64()).unwrap_or(0);
            let window = value.get("windowDays").and_then(|row| row.as_u64()).unwrap_or(7);
            let tone = if change < 0.0 { n_signal() } else { n_accent() };
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{:.2}", index)).font(cz_display(29.0)).color(n_white()).strong());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(format!("{:+.2}%", change_pct)).font(cz_mono(12.0)).color(tone));
                    ui.label(RichText::new(format!("{} {:+.2}", if change < 0.0 { "▼" } else { "▲" }, change)).font(cz_mono(12.0)).color(tone).strong());
                });
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("自 2023-12 = 100").font(cz_mono(10.5)).color(n_faint()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(format!("{:+.2}%", since)).font(cz_mono(12.0)).color(if since >= 0.0 { n_accent() } else { n_signal() }));
                });
            });
            let points: Vec<f64> = value.get("history").and_then(|row| row.as_array()).map(|rows| {
                rows.iter().filter_map(|row| row.get("v").and_then(|v| v.as_f64())).collect()
            }).unwrap_or_default();
            n_uec_sparkline(ui, &points, tone);
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{} 商品", components)).font(cz_mono(10.5)).color(n_faint()));
                ui.label(RichText::new(format!("· {}d avg", window)).font(cz_mono(10.5)).color(n_faint()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new("UEX ↗").font(cz_mono(10.5)).color(n_alpha(n_amber(), 180)));
                });
            });
        });
    }

    fn neural_activity_card(&mut self, ui: &mut egui::Ui) {
        let activity = self.dashboard.as_ref().and_then(|value| value.get("activity")).and_then(|value| value.as_array()).cloned().unwrap_or_default();
        n_card(ui, "NETWORK WIRE", "实时动态", n_accent(), |ui| {
            if activity.is_empty() {
                ui.label(RichText::new("等待网络广播...").font(cz_mono(12.0)).color(n_faint()));
            }
            for item in activity.iter().take(5) {
                let message = n_str(item, "message");
                let kind = n_str(item, "kind");
                let color = if kind.contains("beacon") || kind.contains("rescue") { n_signal() } else if kind.contains("duty") || kind.contains("enlist") { n_accent() } else { n_faint() };
                ui.horizontal(|ui| {
                    ui.label(RichText::new("›").font(cz_mono(12.0)).color(color));
                    ui.add(egui::Label::new(RichText::new(message).font(cz_mono(12.0)).color(n_faint())).truncate());
                });
                ui.add_space(2.0);
            }
        });
    }

    fn neural_network_card(&mut self, ui: &mut egui::Ui) {
        let counts = self.dashboard.as_ref().and_then(|value| value.get("counts")).cloned().unwrap_or(serde_json::Value::Null);
        let leaderboard = self.dashboard.as_ref().and_then(|value| value.get("leaderboard")).and_then(|value| value.as_array()).cloned().unwrap_or_default();
        n_card(ui, "RESCUE CORPS", "值班序列", n_accent(), |ui| {
            let oncall = counts.get("onCall").and_then(|value| value.as_u64()).unwrap_or(0);
            let members = counts.get("members").and_then(|value| value.as_u64()).unwrap_or(0);
            let completed = counts.get("completed").and_then(|value| value.as_u64()).unwrap_or(0);
            ui.horizontal(|ui| {
                n_chip(ui, "ON CALL", &format!("{:02}", oncall), n_accent());
                n_chip(ui, "MEMBERS", &format!("{:02}", members), n_faint());
                n_chip(ui, "CLOSED", &format!("{:02}", completed), n_amber());
            });
            ui.add_space(5.0);
            for member in leaderboard.iter().take(3) {
                let callsign = n_str(member, "callsign");
                let rescues = member.get("totalRescues").and_then(|value| value.as_u64()).unwrap_or(0);
                let reputation = member.get("reputation").and_then(|value| value.as_f64()).unwrap_or(0.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&callsign).font(cz_mono(12.0)).color(n_white()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(format!("{:.0} REP / {:.0} RES", reputation, rescues)).font(cz_mono(12.0)).color(n_faint()));
                    });
                });
            }
        });
    }

    pub(crate) fn neural_right_rail(&mut self, ctx: &egui::Context) {
        let open = self.dashboard.as_ref().and_then(|value| value.get("openBeacons")).and_then(|value| value.as_array()).cloned().unwrap_or_default();
        let lottery = self.dashboard.as_ref().and_then(|value| value.get("lottery")).filter(|value| !value.is_null()).cloned();
        let screen_w = ctx.screen_rect().width();
        let rail_w = if screen_w < 1120.0 { 272.0 } else if screen_w > 1600.0 { 330.0 } else { 304.0 };
        egui::SidePanel::right("neural_right_rail")
            .exact_width(rail_w)
            .resizable(false)
            .frame(egui::Frame::none().fill(Color32::from_rgba_unmultiplied(3, 8, 10, 224)).inner_margin(egui::Margin { left: 8, right: 16, top: 0, bottom: 0 }))
            .show(ctx, |ui| {
                ui.add_space(11.0);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_width((ui.available_width() - 10.0).max(120.0));
                    self.neural_signal_card(ui, &open);
                    self.neural_market_card(ui);
                    self.neural_uec_card(ui);
                    self.neural_activity_card(ui);
                    self.neural_network_card(ui);
                    if let Some(lottery) = lottery {
                        let prize = n_str(&lottery, "prizeName");
                        let cost = lottery.get("entryCost").and_then(|value| value.as_u64()).unwrap_or(0);
                        n_card(ui, "LOTTERY", "网络活动", n_amber(), |ui| {
                            ui.label(RichText::new(prize).font(cz_mono(12.0)).color(n_white()).strong());
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("{} CREDITS / ENTRY", cost)).font(cz_mono(12.0)).color(n_faint()));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(RichText::new("OPEN").font(cz_mono(12.0)).color(n_amber()));
                                });
                            });
                        });
                    }
                    ui.add_space(12.0);
                });
            });
    }

    fn neural_event_strip(&mut self, ui: &mut egui::Ui) {
        egui::Frame::none()
            .fill(n_panel())
            .stroke(Stroke::new(1.0_f32, n_alpha(n_accent(), 30)))
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new("EVENT STREAM").font(cz_mono(12.0)).color(n_accent()).strong());
                    ui.label(RichText::new("本地审计 / 实时").font(cz_mono(12.0)).color(n_faint()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if flat_button(ui, "完整日志 / CTRL+L", n_faint()).clicked() {
                            self.show_log = true;
                            self.log_page = 0;
                        }
                    });
                });
                ui.add_space(2.0);
                for event in self.events.iter().rev().take(2) {
                    let color = match event.level { EventLevel::Info => n_faint(), EventLevel::Good => n_accent(), EventLevel::Warn => n_amber(), EventLevel::Signal => n_signal() };
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(event.at.format("%H:%M:%S").to_string()).font(cz_mono(12.0)).color(n_faint()));
                        ui.label(RichText::new(event.level.tag()).font(cz_mono(12.0)).color(color));
                        ui.add(egui::Label::new(RichText::new(&event.text).font(cz_mono(12.0)).color(n_faint())).truncate());
                    });
                }
            });
        ui.add_space(4.0);
    }

    fn neural_actions(&mut self, ui: &mut egui::Ui) {
        let central_width = ui.available_width().max(300.0);
        let width = (central_width - 8.0) / 3.0;
        ui.horizontal(|ui| {
            if n_action_tile(ui, width, "D", "倒地", "本地确认", n_signal()).clicked() {
                let ctx = ui.ctx().clone();
                self.action_down(&ctx);
            }
            ui.add_space(4.0);
            if n_action_tile(ui, width, "R", "恢复", "已恢复", n_accent()).clicked() {
                let ctx = ui.ctx().clone();
                self.action_safe(&ctx);
            }
            ui.add_space(4.0);
            if n_action_tile(ui, width, "X", "抑制", "主动重生", n_amber()).clicked() {
                let ctx = ui.ctx().clone();
                self.action_suppress(&ctx);
            }
        });
    }

    pub(crate) fn neural_main_console(&mut self, ctx: &egui::Context) {
        let phase = self.phase;
        let phase_color = n_phase_color(phase);
        let log_online = self.log_status.starts_with("在线");
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(Color32::TRANSPARENT).inner_margin(egui::Margin::symmetric(10, 0)))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let time = ui.input(|input| input.time) as f32;
                let gaze = ui.input(|input| input.pointer.hover_pos());
                if ui.input(|input| input.pointer.primary_clicked()) {
                    if let Some(point) = gaze {
                        let core_center = egui::pos2(rect.center().x + rect.width() * 0.015, rect.top() + rect.height() * 0.47);
                        if (point - core_center).length() < rect.width().min(rect.height()) * 0.42 {
                            self.last_pulse = Some((Instant::now(), n_accent()));
                        }
                    }
                }
                paint_neural_core(ui.painter(), rect, time, phase, self.last_pulse, gaze, self.cinematic_core.as_ref());
                n_veil(ui.painter(), rect);
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    ui.label(RichText::new("FIELD LINK").font(cz_mono(12.0)).color(n_accent()).strong());
                    ui.label(RichText::new("// 现场链路").font(cz_mono(12.0)).color(n_faint()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(14.0);
                        ui.label(RichText::new("TACTICAL CORE / 08").font(cz_mono(12.0)).color(n_faint()));
                        ui.add_space(10.0);
                        ui.label(RichText::new(if log_online { "GAME.LOG ✓" } else { "GAME.LOG …" }).font(cz_mono(12.0)).color(if log_online { n_accent() } else { n_amber() }));
                    });
                });
                ui.add_space(7.0);
                let card_width = (ui.available_width() * 0.56).clamp(300.0, 410.0);
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    ui.vertical(|ui| {
                        ui.set_max_width(card_width);
                        let frame = egui::Frame::none()
                            .fill(Color32::from_rgba_unmultiplied(3, 9, 11, 248))
                            .stroke(Stroke::new(1.0, n_alpha(phase_color, 44)))
                            .inner_margin(egui::Margin::symmetric(14, 12));
                        frame.show(ui, |ui| {
                            ui.set_width(card_width - 6.0);
                            ui.horizontal(|ui| {
                                n_chip(ui, "PHASE", phase.en(), phase_color);
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(RichText::new("AUTO-PUBLISH / LOCKED").font(cz_mono(12.0)).color(n_faint()));
                                });
                            });
                            ui.add_space(7.0);
                            ui.label(RichText::new(phase.zh()).font(cz_display(42.0)).color(n_white()).strong());
                            ui.label(RichText::new(match phase {
                                Phase::Standby => "等待游戏日志接入。链路确认后由人工决定下一步。",
                                Phase::Linked => "日志在线。若你已倒地，按确认键打开发布台。",
                                Phase::Downed => "已确认倒地。发布台已打开；填写位置后发送，或按抑制键退出。",
                                Phase::Safe => "已恢复。未接受的求援会自动关闭；已接单求援需联系调度台。",
                                Phase::Suppressed => "主动重生。正在自动中止本机求援，不计信誉扣分。",
                                Phase::Dead => "检测到本机死亡事件。正在自动中止本机求援。",
                            }).font(cz_mono(12.0)).color(n_faint()));
                            ui.add_space(10.0);
                            let time = ui.input(|input| input.time);
                            paint_ecg(ui, 32.0, phase_color, time);
                        });
                        ui.add_space(12.0);
                        let status = if self.linked { "REMOTE LINK / SECURE" } else { "LOCAL ONLY" };
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("●").font(cz_mono(12.0)).color(if self.linked { n_accent() } else { n_amber() }));
                            ui.label(RichText::new(status).font(cz_mono(12.0)).color(n_faint()));
                            ui.add_space(10.0);
                            ui.label(RichText::new(format!("NODE 07 / {}", self.user_name())).font(cz_mono(12.0)).color(n_faint()));
                        });
                    });
                });

                let bottom_h = if ui.available_height() < 250.0 { 148.0 } else { 198.0 };
                ui.add_space((ui.available_height() - bottom_h).max(10.0));
                self.mission_bar(ui);
                self.neural_event_strip(ui);
                self.neural_actions(ui);
                let bottom = ui.max_rect().bottom() - 2.0;
                ui.painter().text(egui::pos2(ui.max_rect().left() + 14.0, bottom), Align2::LEFT_BOTTOM, "A:\\CZ\\NEURAL> _", cz_mono(12.0), n_faint());
                ui.allocate_space(egui::vec2(ui.available_width(), 0.0));
            });
    }

    pub(crate) fn neural_link_screen(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(Color32::TRANSPARENT))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let time = ui.input(|input| input.time) as f32;
                let gaze = ui.input(|input| input.pointer.hover_pos());
                egui::Area::new(egui::Id::new("cz_auth_theme_btn"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(egui::pos2(rect.right() - 158.0, rect.top() + 54.0))
                    .show(ctx, |ui| {
                        if n_small_button(ui, &format!("主题 / {} ›", self.theme.short()), n_accent()).clicked() {
                            self.show_themes = true;
                        }
                    });
                paint_depth_atmosphere(ui.painter(), rect, time, None, 0.0, gaze, 1.15);
                paint_neural_core(ui.painter(), rect, time, Phase::Standby, self.last_pulse, gaze, self.cinematic_core.as_ref());
                n_veil(ui.painter(), rect);
                if self.config.cinematic {
                    ui.painter().rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(1, 3, 5, 54));
                }
                let auth_shell = Rect::from_center_size(rect.center() + egui::vec2(0.0, 14.0), egui::vec2((rect.width() * 0.54).clamp(540.0, 800.0), (rect.height() * 0.60).clamp(430.0, 550.0)));
                ui.painter().rect_filled(auth_shell, 0.0, Color32::from_rgba_unmultiplied(3, 8, 10, 214));
                ui.painter().rect_stroke(auth_shell, 0.0, Stroke::new(1.0_f32, n_alpha(n_accent(), 46)), egui::StrokeKind::Inside);
                cz_corners(ui.painter(), auth_shell.shrink(1.0), n_accent());
                for layer in 1..4 {
                    ui.painter().rect_stroke(auth_shell.expand(layer as f32 * 5.0), 0.0, Stroke::new(1.0, n_alpha(n_accent(), 12_u8.saturating_sub(layer as u8 * 3))), egui::StrokeKind::Outside);
                }
                let width = (auth_shell.width() - 64.0).clamp(420.0, 680.0);
                ui.add_space((rect.height() * 0.15).clamp(24.0, 120.0));
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("CODE ZERO // NEURAL ACCESS").font(cz_mono(12.0)).color(n_accent()));
                    ui.add_space(5.0);
                    ui.label(RichText::new("接入零号急救网络").font(cz_display(34.0)).color(n_white()).strong());
                    ui.label(RichText::new("本机现场终端 / 身份令牌认证 / 安全链路").font(cz_mono(12.0)).color(n_faint()));
                    ui.add_space(22.0);
                    let checking = self.auth_phase == AuthPhase::Checking;
                    let frame = egui::Frame::none()
                        .fill(Color32::from_rgba_unmultiplied(3, 9, 11, 246))
                        .stroke(Stroke::new(1.0, n_alpha(n_accent(), 60)))
                        .inner_margin(egui::Margin::symmetric(20, 18));
                    frame.show(ui, |ui| {
                        ui.set_width(width);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("SECURE LINK").font(cz_mono(12.0)).color(n_accent()).strong());
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(RichText::new(format!("v{} / CZ-07", env!("CARGO_PKG_VERSION"))).font(cz_mono(12.0)).color(n_faint()));
                            });
                        });
                        n_rule(ui, n_accent());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("TOKEN").font(cz_mono(12.0)).color(n_faint()));
                            ui.label(RichText::new("→").font(cz_mono(12.0)).color(n_accent()));
                            ui.label(RichText::new("网站个人档案 → 现场终端 → 生成后仅显示一次").font(cz_mono(12.0)).color(n_faint()));
                        });
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            let button_w = 124.0;
                            let input_w = (ui.available_width() - button_w - 10.0).max(120.0);
                            let response = ui.add_sized(
                                [input_w, 32.0],
                                egui::TextEdit::singleline(&mut self.token_input).font(cz_mono(14.0)).hint_text("czc_..."),
                            );
                            if self.token_input.trim().is_empty() && !response.has_focus() { response.request_focus(); }
                            if response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) { self.begin_auth(); }
                            ui.add_space(8.0);
                            if n_button(ui, if checking { "校验中..." } else { "执行接入  →" }, n_accent(), !checking).clicked() && !checking { self.begin_auth(); }
                        });
                        if let Some(error) = &self.auth_error {
                            ui.add_space(7.0);
                            ui.label(RichText::new(error).font(cz_mono(12.0)).color(n_signal()));
                        }
                        ui.add_space(9.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new("没有令牌？").font(cz_mono(12.0)).color(n_faint()));
                            let link_response = ui.add(egui::Link::new(
                                RichText::new("打开救援网络  ↗").font(cz_mono(12.0)).color(n_accent()),
                            ))
                            .on_hover_text("在浏览器打开 cz.cltbbs.com")
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                            if link_response.clicked() {
                                ui.ctx().copy_text(SITE_URL.to_owned());
                                ui.ctx().open_url(egui::OpenUrl::new_tab(SITE_URL));
                                self.browser_hint = Some(Instant::now());
                            }
                            ui.label(RichText::new("登录后从成员档案生成令牌。").font(cz_mono(12.0)).color(n_faint()));
                        });
                        if self.browser_hint.map(|started| started.elapsed() < Duration::from_secs(7)).unwrap_or(false) {
                            ui.add_space(4.0);
                            ui.label(RichText::new("已请求打开浏览器，同时复制了网址。").font(cz_mono(11.0)).color(n_faint()));
                        }
                    });
                    ui.add_space(16.0);
                    ui.label(RichText::new("TOKEN / LOCAL ENCRYPTED STORE    •    NETWORK / UEE RELAY CH-08").font(cz_mono(12.0)).color(n_faint()));
                });
            });
    }
}

pub fn paint_neural_overlay(ctx: &egui::Context) {
    let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::new("neural_post_overlay"));
    let painter = ctx.layer_painter(layer);
    let rect = ctx.screen_rect();
    painter.rect_filled(Rect::from_min_max(rect.min, egui::pos2(rect.right(), rect.top() + 1.0)), 0.0, Color32::from_rgba_unmultiplied(119, 244, 212, 12));
    let mut y = rect.top();
    while y < rect.bottom() {
        painter.line_segment([egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)], Stroke::new(1.0, Color32::from_rgba_unmultiplied(0, 0, 0, 18)));
        y += 4.0;
    }
    let vignette = Color32::from_rgba_unmultiplied(0, 0, 0, 30);
    painter.rect_filled(Rect::from_min_max(rect.min, egui::pos2(rect.right(), rect.top() + 48.0)), 0.0, vignette);
    painter.rect_filled(Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - 36.0), rect.max), 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 34));
}
