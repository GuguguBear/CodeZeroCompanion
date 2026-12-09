use super::*;
use std::f32::consts::TAU;

const N_WHITE: Color32 = Color32::from_rgb(239, 248, 244);
const N_MINT: Color32 = Color32::from_rgb(119, 244, 212);
const N_SIGNAL: Color32 = Color32::from_rgb(255, 106, 72);
const N_AMBER: Color32 = Color32::from_rgb(255, 200, 116);
const N_BG: Color32 = Color32::from_rgb(3, 8, 10);
const N_PANEL: Color32 = Color32::from_rgba_premultiplied(4, 11, 12, 226);
const N_PANEL_2: Color32 = Color32::from_rgba_premultiplied(7, 15, 17, 218);
const N_LINE: Color32 = Color32::from_rgba_premultiplied(14, 29, 25, 30);
const N_FAINT: Color32 = Color32::from_rgba_premultiplied(66, 77, 75, 96);

fn n_hash(mut value: u32) -> f32 {
    value ^= value >> 16;
    value = value.wrapping_mul(0x7feb352d);
    value ^= value >> 15;
    value = value.wrapping_mul(0x846ca68b);
    value ^= value >> 16;
    (value as f32) / (u32::MAX as f32)
}

fn n_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

fn n_phase_color(phase: Phase) -> Color32 {
    match phase {
        Phase::Downed | Phase::Dead => N_SIGNAL,
        Phase::Suppressed => N_AMBER,
        Phase::Safe => N_MINT,
        _ => N_MINT,
    }
}

fn n_card(ui: &mut egui::Ui, title: &str, sub: &str, tone: Color32, add: impl FnOnce(&mut egui::Ui)) {
    let frame = egui::Frame::none()
        .fill(N_PANEL)
        .stroke(Stroke::new(1.0, n_alpha(tone, 40)))
        .inner_margin(egui::Margin::symmetric(11, 9));
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width().max(80.0));
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).font(cz_mono(12.0)).color(tone).strong());
            ui.add_space(3.0);
            ui.label(RichText::new(sub).font(cz_mono(12.0)).color(N_FAINT));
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
        ui.label(RichText::new(label).font(cz_mono(12.0)).color(N_FAINT));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(value).font(cz_mono(12.0)).color(tone));
        });
    });
    ui.add_space(2.0);
}

fn n_chip(ui: &mut egui::Ui, label: &str, value: &str, tone: Color32) {
    egui::Frame::none()
        .fill(n_alpha(tone, 14))
        .stroke(Stroke::new(1.0, n_alpha(tone, 48)))
        .inner_margin(egui::Margin::symmetric(6, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(label).font(cz_mono(12.0)).color(N_FAINT));
            ui.label(RichText::new(value).font(cz_mono(12.0)).color(tone).strong());
        });
}

fn n_button(ui: &mut egui::Ui, label: &str, tone: Color32, enabled: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 31.0), if enabled { Sense::click() } else { Sense::hover() });
    let hovered = response.hovered() && enabled;
    let fill = if hovered { n_alpha(tone, 25) } else { n_alpha(tone, 9) };
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, fill);
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, n_alpha(tone, if enabled { 80 } else { 28 })), egui::StrokeKind::Inside);
    painter.rect_filled(Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height())), 0.0, if enabled { tone } else { n_alpha(tone, 50) });
    painter.text(rect.center(), Align2::CENTER_CENTER, label, cz_mono(12.0), if enabled { tone } else { N_FAINT });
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
    painter.text(egui::pos2(rect.left() + 9.0, rect.top() + 31.0), Align2::LEFT_CENTER, sub, cz_mono(12.0), N_FAINT);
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

pub fn paint_neural_space(ctx: &egui::Context) {
    let painter = ctx.layer_painter(egui::LayerId::background());
    let rect = ctx.screen_rect();
    let time = ctx.input(|input| input.time) as f32;
    painter.rect_filled(rect, 0.0, N_BG);
    let left = rect.left();
    let top = rect.top();
    let width = rect.width().max(1.0);
    let height = rect.height().max(1.0);

    // Deep-space falloff, built from layered translucent ellipses.
    for layer in 0..22 {
        let f = layer as f32 / 21.0;
        let radius = width * (0.18 + f * 0.62);
        let alpha = (12.0 * (1.0 - f).powf(1.7)).max(0.0) as u8;
        painter.circle_filled(egui::pos2(left + width * 0.58, top + height * 0.42), radius, Color32::from_rgba_unmultiplied(12, 50, 54, alpha));
    }

    // Quiet engineering grid.
    let grid = Color32::from_rgba_unmultiplied(119, 244, 212, 8);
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

    // Sparse stars, deterministic and slow.
    for i in 0..84 {
        let sx = left + n_hash(i * 31 + 7) * width;
        let sy = top + n_hash(i * 61 + 13) * height;
        let twinkle = 0.35 + 0.65 * ((time * (0.18 + n_hash(i * 17 + 3) * 0.3) + n_hash(i + 2) * TAU).sin() * 0.5 + 0.5);
        let color = if i % 17 == 0 { n_alpha(N_SIGNAL, (twinkle * 55.0) as u8) } else if i % 7 == 0 { n_alpha(N_MINT, (twinkle * 70.0) as u8) } else { n_alpha(N_WHITE, (twinkle * 38.0) as u8) };
        painter.circle_filled(egui::pos2(sx, sy), 0.7 + n_hash(i * 5 + 19) * 1.1, color);
    }

    // Instrument horizon.
    let horizon = top + height * 0.79;
    painter.line_segment([egui::pos2(left, horizon), egui::pos2(left + width, horizon)], Stroke::new(1.0, Color32::from_rgba_unmultiplied(119, 244, 212, 14)));
    for i in 0..42 {
        let f = i as f32 / 41.0;
        let xx = left + width * f;
        let tick = if i % 6 == 0 { 8.0 } else { 3.0 };
        painter.line_segment([egui::pos2(xx, horizon - tick), egui::pos2(xx, horizon)], Stroke::new(1.0, Color32::from_rgba_unmultiplied(119, 244, 212, 18)));
    }

    // A very slow acquisition line.
    let scan_y = top + ((time * 18.0) % (height + 180.0)) - 80.0;
    for i in 0..3 {
        let alpha = [16u8, 7, 3][i];
        painter.line_segment([egui::pos2(left, scan_y + i as f32), egui::pos2(left + width, scan_y + i as f32)], Stroke::new(1.0, Color32::from_rgba_unmultiplied(119, 244, 212, alpha)));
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

pub fn paint_neural_core(painter: &egui::Painter, rect: Rect, time: f32, phase: Phase, pulse: Option<(Instant, Color32)>) {
    let center = egui::pos2(rect.center().x + rect.width() * 0.015, rect.top() + rect.height() * 0.47);
    let radius = (rect.width().min(rect.height()) * 0.35).clamp(130.0, 268.0);
    let tone = n_phase_color(phase);
    let painter = painter.with_clip_rect(rect);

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

    // Outer instrument rings.
    painter.circle_stroke(center, radius * 1.22, Stroke::new(1.0, n_alpha(tone, 18)));
    painter.circle_stroke(center, radius * 1.31, Stroke::new(1.0, n_alpha(tone, 9)));
    n_draw_arc(&painter, center, radius * 1.22, radius * 1.22, time * 0.08, time * 0.08 + 2.2, n_alpha(tone, 42), 1.0_f32);
    n_draw_arc(&painter, center, radius * 1.22, radius * 1.22, -time * 0.12 + 3.4, -time * 0.12 + 4.5, n_alpha(N_SIGNAL, 28), 0.8_f32);
    n_draw_arc(&painter, center, radius * 1.31, radius * 1.31, -time * 0.035, -time * 0.035 + 5.0, n_alpha(N_AMBER, 22), 0.8_f32);

    // Sphere nodes.
    let count = 94usize;
    let mut nodes: Vec<(egui::Pos2, f32)> = Vec::with_capacity(count);
    for i in 0..count {
        let y = 1.0 - (i as f32 + 0.5) * 2.0 / count as f32;
        let r = (1.0 - y * y).max(0.0).sqrt();
        let phi = i as f32 * 2.399963 + time * 0.13;
        let (sx, _cz) = n_project(r * phi.cos(), y, r * phi.sin(), time, center.x, center.y, radius);
        nodes.push((sx, _cz));
    }
    for i in 0..count {
        for j in (i + 1)..(i + 6).min(count) {
            let a = nodes[i];
            let b = nodes[j];
            let depth = (a.1 + b.1) * 0.5;
            let alpha = (4.0 + (depth + 1.0) * 5.0) as u8;
            painter.line_segment([a.0, b.0], Stroke::new(0.7, n_alpha(tone, alpha)));
        }
    }
    for (index, (point, depth)) in nodes.iter().enumerate() {
        let alpha = (18.0 + (depth + 1.0) * 30.0) as u8;
        let color = if index % 23 == 0 { n_alpha(N_SIGNAL, alpha) } else if index % 11 == 0 { n_alpha(N_AMBER, alpha) } else { n_alpha(N_WHITE, alpha) };
        painter.circle_filled(*point, 0.7 + (depth + 1.0) * 0.9, color);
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
        let color = if ring % 5 == 0 { n_alpha(N_SIGNAL, 18) } else if ring % 3 == 0 { n_alpha(N_AMBER, 12) } else { n_alpha(if ring % 2 == 0 { tone } else { N_WHITE }, 10) };
        painter.add(egui::Shape::line(pts, Stroke::new(if ring % 4 == 0 { 1.0 } else { 0.65 }, color)));
    }

    // Central vortex.
    for layer in (0..9).rev() {
        let f = layer as f32 / 8.0;
        painter.circle_filled(center, radius * (0.24 - f * 0.17).max(0.025), Color32::from_rgba_unmultiplied(0, 0, 0, (110.0 - f * 30.0) as u8));
    }
    painter.circle_stroke(center, radius * 0.255, Stroke::new(1.0, n_alpha(tone, 78)));
    painter.circle_stroke(center, radius * 0.19, Stroke::new(1.0, n_alpha(N_WHITE, 28)));
    n_draw_arc(&painter, center, radius * 0.18, radius * 0.11, time * 0.7, time * 0.7 + 4.6, n_alpha(N_WHITE, 95), 1.2_f32);
    painter.circle_filled(center, 2.2, n_alpha(N_WHITE, 220));

    // Event pulse from live network messages.
    if let Some((started, color)) = pulse {
        let age = started.elapsed().as_secs_f32();
        if age < 1.8 {
            let f = age / 1.8;
            let rr = radius * (0.72 + f * 0.65);
            let alpha = ((1.0 - f) * 120.0) as u8;
            painter.circle_stroke(center, rr, Stroke::new(1.3, n_alpha(color, alpha)));
            painter.circle_stroke(center, rr * 1.035, Stroke::new(0.8, n_alpha(color, alpha / 2)));
        }
    }

    // Sparse signal markers around the core.
    for i in 0..4 {
        let a = time * (0.035 + i as f32 * 0.006) + i as f32 * TAU / 4.0;
        let point = egui::pos2(center.x + a.cos() * radius * 1.18, center.y + a.sin() * radius * 0.72);
        painter.circle_filled(point, 2.0, n_alpha(if i == 0 { N_SIGNAL } else { tone }, 190));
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
                painter.line_segment([egui::pos2(rect.left(), rect.bottom()), egui::pos2(rect.right(), rect.bottom())], Stroke::new(1.0, n_alpha(N_MINT, 42)));
                painter.rect_filled(Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - 2.0), rect.max), 0.0, Color32::from_rgb(14, 24, 26));
                ui.horizontal_centered(|ui| {
                    ui.add_space(12.0);
                    if let Some(texture) = &self.brand_texture {
                        ui.add(egui::Image::new((texture.id(), egui::vec2(24.0, 24.0))));
                    } else {
                        cz_lamp(ui, N_MINT, 4.0);
                    }
                    ui.add_space(8.0);
                    ui.label(RichText::new("CODE ").font(cz_display(15.0)).color(N_WHITE).strong());
                    ui.label(RichText::new("ZERO").font(cz_display(15.0)).color(N_MINT).strong());
                    ui.add_space(8.0);
                    ui.label(RichText::new("NEURAL FIELD").font(cz_mono(12.0)).color(N_FAINT));
                    ui.add_space(12.0);
                    ui.label(RichText::new("●").font(cz_mono(12.0)).color(N_MINT));
                    ui.label(RichText::new("LIVE NETWORK").font(cz_mono(12.0)).color(N_MINT));
                    if self.n_unread() > 0 {
                        ui.add_space(8.0);
                        n_chip(ui, "INBOX", &format!("{:02}", self.n_unread()), N_AMBER);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(6.0);
                        if cz_window_button(ui, 2).clicked() { ctx.send_viewport_cmd(ViewportCommand::Close); }
                        if cz_window_button(ui, 1).clicked() {
                            self.maximized = !self.maximized;
                            ctx.send_viewport_cmd(ViewportCommand::Maximized(self.maximized));
                        }
                        if cz_window_button(ui, 0).clicked() { ctx.send_viewport_cmd(ViewportCommand::Minimized(true)); }
                        ui.add_space(10.0);
                        ui.label(RichText::new(Local::now().format("%H:%M:%S").to_string()).font(cz_mono(13.0)).color(N_WHITE));
                        ui.add_space(7.0);
                        ui.label(RichText::new("UTC").font(cz_mono(12.0)).color(N_FAINT));
                        ui.add_space(7.0);
                        ui.label(RichText::new(Local::now().format("%H:%M:%S").to_string()).font(cz_mono(12.0)).color(N_FAINT));
                        ui.add_space(12.0);
                        ui.label(RichText::new("CZ-07").font(cz_mono(12.0)).color(N_FAINT));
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
                ui.painter().line_segment([egui::pos2(rect.left(), rect.bottom()), egui::pos2(rect.right(), rect.bottom())], Stroke::new(1.0, n_alpha(N_MINT, 20)));
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add_space(12.0);
                    let phase_color = n_phase_color(self.phase);
                    ui.label(RichText::new("◉").font(cz_mono(12.0)).color(phase_color));
                    ui.label(RichText::new(self.phase.zh()).font(cz_mono(12.0)).color(phase_color).strong());
                    ui.add_space(14.0);
                    ui.label(RichText::new("GAME.LOG").font(cz_mono(12.0)).color(N_FAINT));
                    ui.label(RichText::new(if self.log_status.starts_with("在线") { "LIVE" } else { "SYNC" }).font(cz_mono(12.0)).color(if self.log_status.starts_with("在线") { N_MINT } else { N_AMBER }));
                    ui.add_space(14.0);
                    ui.label(RichText::new("SSE").font(cz_mono(12.0)).color(N_FAINT));
                    ui.label(RichText::new(if self.sse_connected { "LINKED" } else { "POLL" }).font(cz_mono(12.0)).color(if self.sse_connected { N_MINT } else { N_AMBER }));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(12.0);
                        let duty = self.n_availability() == "on_call";
                        n_chip(ui, "DUTY", if duty { "ON CALL" } else { "STANDBY" }, if duty { N_MINT } else { N_FAINT });
                        ui.add_space(10.0);
                        ui.label(RichText::new(self.user_name()).font(cz_mono(12.0)).color(N_WHITE));
                        ui.label(RichText::new(self.n_role_label()).font(cz_mono(12.0)).color(N_FAINT));
                        ui.add_space(12.0);
                        ui.label(RichText::new(format!("v{}", env!("CARGO_PKG_VERSION"))).font(cz_mono(12.0)).color(N_FAINT));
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
                ui.painter().line_segment([egui::pos2(rect.left(), rect.top()), egui::pos2(rect.right(), rect.top())], Stroke::new(1.0, n_alpha(N_MINT, 30)));
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add_space(12.0);
                    ui.label(RichText::new("◉").font(cz_mono(12.0)).color(N_MINT));
                    ui.label(RichText::new(if self.linked { "REMOTE LINK ESTABLISHED" } else { "LOCAL TERMINAL" }).font(cz_mono(12.0)).color(N_MINT));
                    ui.add_space(14.0);
                    if let Some(event) = self.events.last() {
                        ui.label(RichText::new(&event.text).font(cz_mono(12.0)).color(N_FAINT));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(12.0);
                        ui.label(RichText::new(format!("{} / {}", self.hotkeys.down_label, self.hotkeys.safe_label)).font(cz_mono(12.0)).color(N_FAINT));
                        ui.add_space(12.0);
                        ui.label(RichText::new("UEE RELAY / CH-08").font(cz_mono(12.0)).color(N_FAINT));
                    });
                });
            });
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

        egui::SidePanel::left("neural_left_rail")
            .exact_width(238.0)
            .resizable(false)
            .frame(egui::Frame::none().fill(Color32::from_rgba_unmultiplied(3, 8, 10, 196)).inner_margin(egui::Margin::symmetric(8, 0)))
            .show(ctx, |ui| {
                ui.add_space(11.0);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.add_space(0.0);
                    n_card(ui, "OPERATOR", "身份链路", N_MINT, |ui| {
                        ui.add_sized([ui.available_width(), 28.0], egui::Label::new(RichText::new(if callsign.is_empty() { "SCANNING" } else { callsign.as_str() }).font(cz_display(21.0)).color(N_WHITE).strong()).truncate());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(role).font(cz_mono(12.0)).color(N_FAINT));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                n_chip(ui, "DUTY", if availability == "on_call" { "ON" } else { "STBY" }, if availability == "on_call" { N_MINT } else { N_FAINT });
                            });
                        });
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            n_chip(ui, "ID", if member_no.is_empty() { "CZ----" } else { member_no.as_str() }, N_MINT);
                            n_chip(ui, "REP", &format!("{:.0}", reputation), N_AMBER);
                            n_chip(ui, "RES", &format!("{:.0}", total_rescues), N_MINT);
                        });
                        ui.add_space(4.0);
                        n_kv(ui, "平均评价", &format!("{:.2} ★", avg_rating), N_AMBER);
                        n_kv(ui, "RSI 校验", n_str(&user, "rsiStatus").as_str(), if n_str(&user, "rsiStatus") == "verified" { N_MINT } else { N_AMBER });
                    });

                    n_card(ui, "PHASE", "现场状态", n_phase_color(phase), |ui| {
                        ui.horizontal(|ui| {
                            n_chip(ui, "STATE", phase.en(), n_phase_color(phase));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(RichText::new(if self.hotkeys.error.is_some() { "HOTKEY / ALT" } else { "HOTKEY / READY" }).font(cz_mono(12.0)).color(N_FAINT));
                            });
                        });
                        ui.add_space(4.0);
                        let time = ui.input(|input| input.time);
                        paint_ecg(ui, 34.0, n_phase_color(phase), time);
                        ui.add_space(3.0);
                        n_kv(ui, "日志", &self.log_status, if self.log_status.starts_with("在线") { N_MINT } else { N_AMBER });
                    });

                    n_card(ui, "NETWORK", "全网脉冲", N_MINT, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            let open = counts.get("open").and_then(|value| value.as_u64()).unwrap_or(0);
                            let active = counts.get("active").and_then(|value| value.as_u64()).unwrap_or(0);
                            let oncall = counts.get("onCall").and_then(|value| value.as_u64()).unwrap_or(0);
                            n_chip(ui, "OPEN", &format!("{:02}", open), if open > 0 { N_SIGNAL } else { N_MINT });
                            n_chip(ui, "ACTIVE", &format!("{:02}", active), N_MINT);
                            n_chip(ui, "ON CALL", &format!("{:02}", oncall), N_AMBER);
                        });
                        ui.add_space(5.0);
                        n_button(ui, if availability == "on_call" { "结束本轮值班  /  OFF DUTY" } else { "进入值班序列  /  GO ON CALL" }, if availability == "on_call" { N_AMBER } else { N_MINT }, !self.action_busy).clicked().then(|| self.toggle_duty());
                    });

                    n_card(ui, "QUICK LINK", "现场动作", N_MINT, |ui| {
                        if n_button(ui, "+  发布急救信标", N_SIGNAL, true).clicked() {
                            self.action_error = None;
                            self.show_request = true;
                        }
                        ui.add_space(5.0);
                        if n_button(ui, "打开救援网络  ↗", N_MINT, true).clicked() { ui.ctx().open_url(egui::OpenUrl::new_tab(SITE_URL)); }
                        ui.add_space(5.0);
                        if n_button(ui, "进入星际市场  ↗", N_AMBER, true).clicked() { ui.ctx().open_url(egui::OpenUrl::new_tab(format!("{}/#/market", SITE_URL))); }
                    });

                    let mut open_request = false;
                    n_card(ui, "LINK", "本地链路", N_MINT, |ui| {
                        n_kv(ui, "游戏日志", if self.log_status.starts_with("在线") { "在线 / 只读" } else { "等待接入" }, if self.log_status.starts_with("在线") { N_MINT } else { N_AMBER });
                        n_kv(ui, "事件流", if self.sse_connected { "实时 / SSE" } else { "轮询 / 降级" }, if self.sse_connected { N_MINT } else { N_AMBER });
                        n_kv(ui, "令牌", "本机加密配置", N_MINT);
                        if n_button(ui, "同步 / 重新连接", N_MINT, true).clicked() { open_request = true; }
                    });
                    if open_request { self.reconnect(); }

                    n_card(ui, "SYSTEM", "终端", N_FAINT, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("字号").font(cz_mono(12.0)).color(N_FAINT));
                            if flat_button(ui, "−", N_MINT).clicked() { self.adjust_font_scale(-0.05, ctx); }
                            ui.label(RichText::new(format!("{}%", self.font_percent())).font(cz_mono(12.0)).color(N_WHITE));
                            if flat_button(ui, "+", N_MINT).clicked() { self.adjust_font_scale(0.05, ctx); }
                        });
                        ui.add_space(2.0);
                        ui.horizontal_wrapped(|ui| {
                            if flat_button(ui, if self.sound_enabled { "SOUND / ON" } else { "SOUND / OFF" }, if self.sound_enabled { N_MINT } else { N_FAINT }).clicked() { self.toggle_sound(); }
                            ui.label(RichText::new("自动刷新").font(cz_mono(12.0)).color(N_FAINT));
                        });
                        ui.add_space(4.0);
                        ui.label(RichText::new(format!("v{}  /  NEURAL FIELD", env!("CARGO_PKG_VERSION"))).font(cz_mono(12.0)).color(N_FAINT));
                    });
                    if let Some(error) = &self.action_error {
                        ui.add_space(2.0);
                        ui.label(RichText::new(error).font(cz_mono(12.0)).color(N_SIGNAL));
                    }
                    ui.add_space(12.0);
                });
            });
    }

    fn neural_signal_card(&mut self, ui: &mut egui::Ui, open: &[serde_json::Value]) {
        let role = self.user_role();
        let my_id = self.dashboard.as_ref().and_then(|value| value.get("user")).and_then(|value| value.get("id")).and_then(|value| value.as_str()).unwrap_or("").to_owned();
        n_card(ui, "LIVE SIGNALS", "待响应", N_SIGNAL, |ui| {
            if open.is_empty() {
                ui.label(RichText::new("全域静默 / NO ACTIVE DISTRESS").font(cz_mono(12.0)).color(N_FAINT));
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
                let color = if severity == "critical" { N_SIGNAL } else if severity == "urgent" { N_AMBER } else { N_MINT };
                let mut accept = false;
                let mut brief = false;
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&code).font(cz_mono(12.0)).color(color).strong());
                    ui.label(RichText::new(severity_label_zh(&severity)).font(cz_mono(12.0)).color(N_FAINT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if can_accept {
                            if n_small_button(ui, "接入 +", color).clicked() { accept = true; }
                        } else if is_own {
                            ui.label(RichText::new("我的").font(cz_mono(12.0)).color(N_AMBER));
                        } else {
                            ui.label(RichText::new("RO").font(cz_mono(12.0)).color(N_FAINT));
                        }
                    });
                });
                let line = if location.is_empty() { title } else { format!("{} / {}", title, location) };
                let response = ui.add(egui::Label::new(RichText::new(line).font(cz_mono(12.0)).color(N_FAINT)).truncate().sense(Sense::click()));
                if response.clicked() { brief = true; }
                ui.add_space(4.0);
                if accept { self.accept_beacon(id); }
                if brief { self.brief_target = Some(beacon.clone()); }
            }
        });
    }

    fn neural_market_card(&mut self, ui: &mut egui::Ui) {
        let listings = self.market.as_ref().and_then(|value| value.get("listings")).and_then(|value| value.as_array()).cloned().unwrap_or_default();
        n_card(ui, "MARKET PULSE", "星际市场", N_AMBER, |ui| {
            if listings.is_empty() {
                ui.label(RichText::new(self.market.as_ref().map(|_| "暂无公开挂单").unwrap_or("同步市场链路...")).font(cz_mono(12.0)).color(N_FAINT));
            }
            for listing in listings.iter().take(3) {
                let side = n_str(listing, "side");
                let kind = if side == "buy" { "求购" } else { "出售" };
                let item = n_str(listing, "itemName");
                let price = listing.get("unitPrice").and_then(|value| value.as_f64()).unwrap_or(0.0);
                let quantity = listing.get("quantity").and_then(|value| value.as_u64()).unwrap_or(0);
                let system = n_str(listing, "system");
                ui.horizontal(|ui| {
                    n_chip(ui, kind, &format!("{:.0}", quantity), if side == "buy" { N_MINT } else { N_AMBER });
                    ui.add(egui::Label::new(RichText::new(item).font(cz_mono(12.0)).color(N_WHITE).strong()).truncate());
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(if system.is_empty() { "UEE".to_owned() } else { system }).font(cz_mono(12.0)).color(N_FAINT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(format!("{:.0} aUEC", price)).font(cz_mono(12.0)).color(if price > 0.0 { N_AMBER } else { N_MINT }));
                    });
                });
                ui.add_space(5.0);
            }
        });
    }

    fn neural_activity_card(&mut self, ui: &mut egui::Ui) {
        let activity = self.dashboard.as_ref().and_then(|value| value.get("activity")).and_then(|value| value.as_array()).cloned().unwrap_or_default();
        n_card(ui, "NETWORK WIRE", "实时动态", N_MINT, |ui| {
            if activity.is_empty() {
                ui.label(RichText::new("等待网络广播...").font(cz_mono(12.0)).color(N_FAINT));
            }
            for item in activity.iter().take(5) {
                let message = n_str(item, "message");
                let kind = n_str(item, "kind");
                let color = if kind.contains("beacon") || kind.contains("rescue") { N_SIGNAL } else if kind.contains("duty") || kind.contains("enlist") { N_MINT } else { N_FAINT };
                ui.horizontal(|ui| {
                    ui.label(RichText::new("›").font(cz_mono(12.0)).color(color));
                    ui.add(egui::Label::new(RichText::new(message).font(cz_mono(12.0)).color(N_FAINT)).truncate());
                });
                ui.add_space(2.0);
            }
        });
    }

    fn neural_network_card(&mut self, ui: &mut egui::Ui) {
        let counts = self.dashboard.as_ref().and_then(|value| value.get("counts")).cloned().unwrap_or(serde_json::Value::Null);
        let leaderboard = self.dashboard.as_ref().and_then(|value| value.get("leaderboard")).and_then(|value| value.as_array()).cloned().unwrap_or_default();
        n_card(ui, "RESCUE CORPS", "值班序列", N_MINT, |ui| {
            let oncall = counts.get("onCall").and_then(|value| value.as_u64()).unwrap_or(0);
            let members = counts.get("members").and_then(|value| value.as_u64()).unwrap_or(0);
            let completed = counts.get("completed").and_then(|value| value.as_u64()).unwrap_or(0);
            ui.horizontal(|ui| {
                n_chip(ui, "ON CALL", &format!("{:02}", oncall), N_MINT);
                n_chip(ui, "MEMBERS", &format!("{:02}", members), N_FAINT);
                n_chip(ui, "CLOSED", &format!("{:02}", completed), N_AMBER);
            });
            ui.add_space(5.0);
            for member in leaderboard.iter().take(3) {
                let callsign = n_str(member, "callsign");
                let rescues = member.get("totalRescues").and_then(|value| value.as_u64()).unwrap_or(0);
                let reputation = member.get("reputation").and_then(|value| value.as_f64()).unwrap_or(0.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&callsign).font(cz_mono(12.0)).color(N_WHITE));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(format!("{:.0} REP / {:.0} RES", reputation, rescues)).font(cz_mono(12.0)).color(N_FAINT));
                    });
                });
            }
        });
    }

    pub(crate) fn neural_right_rail(&mut self, ctx: &egui::Context) {
        let open = self.dashboard.as_ref().and_then(|value| value.get("openBeacons")).and_then(|value| value.as_array()).cloned().unwrap_or_default();
        let lottery = self.dashboard.as_ref().and_then(|value| value.get("lottery")).filter(|value| !value.is_null()).cloned();
        egui::SidePanel::right("neural_right_rail")
            .exact_width(304.0)
            .resizable(false)
            .frame(egui::Frame::none().fill(Color32::from_rgba_unmultiplied(3, 8, 10, 196)).inner_margin(egui::Margin::symmetric(8, 0)))
            .show(ctx, |ui| {
                ui.add_space(11.0);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    self.neural_signal_card(ui, &open);
                    self.neural_market_card(ui);
                    self.neural_activity_card(ui);
                    self.neural_network_card(ui);
                    if let Some(lottery) = lottery {
                        let prize = n_str(&lottery, "prizeName");
                        let cost = lottery.get("entryCost").and_then(|value| value.as_u64()).unwrap_or(0);
                        n_card(ui, "LOTTERY", "网络活动", N_AMBER, |ui| {
                            ui.label(RichText::new(prize).font(cz_mono(12.0)).color(N_WHITE).strong());
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("{} CREDITS / ENTRY", cost)).font(cz_mono(12.0)).color(N_FAINT));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(RichText::new("OPEN").font(cz_mono(12.0)).color(N_AMBER));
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
            .fill(N_PANEL)
            .stroke(Stroke::new(1.0_f32, n_alpha(N_MINT, 30)))
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new("EVENT STREAM").font(cz_mono(12.0)).color(N_MINT).strong());
                    ui.label(RichText::new("本地审计 / 实时").font(cz_mono(12.0)).color(N_FAINT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if flat_button(ui, "完整日志 / CTRL+L", N_FAINT).clicked() {
                            self.show_log = true;
                            self.log_page = 0;
                        }
                    });
                });
                ui.add_space(2.0);
                for event in self.events.iter().rev().take(2) {
                    let color = match event.level { EventLevel::Info => N_FAINT, EventLevel::Good => N_MINT, EventLevel::Warn => N_AMBER, EventLevel::Signal => N_SIGNAL };
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(event.at.format("%H:%M:%S").to_string()).font(cz_mono(12.0)).color(N_FAINT));
                        ui.label(RichText::new(event.level.tag()).font(cz_mono(12.0)).color(color));
                        ui.add(egui::Label::new(RichText::new(&event.text).font(cz_mono(12.0)).color(N_FAINT)).truncate());
                    });
                }
            });
        ui.add_space(4.0);
    }

    fn neural_actions(&mut self, ui: &mut egui::Ui) {
        let central_width = (ui.ctx().screen_rect().width() - 238.0 - 304.0 - 22.0).max(300.0);
        let width = (central_width - 8.0) / 3.0;
        ui.horizontal(|ui| {
            if n_action_tile(ui, width, "D", "倒地", "本地确认", N_SIGNAL).clicked() {
                let ctx = ui.ctx().clone();
                self.action_down(&ctx);
            }
            ui.add_space(4.0);
            if n_action_tile(ui, width, "R", "恢复", "已恢复", N_MINT).clicked() {
                let ctx = ui.ctx().clone();
                self.action_safe(&ctx);
            }
            ui.add_space(4.0);
            if n_action_tile(ui, width, "X", "抑制", "主动重生", N_AMBER).clicked() {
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
                paint_neural_core(ui.painter(), rect, time, phase, self.last_pulse);
                n_veil(ui.painter(), rect);
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    ui.label(RichText::new("FIELD LINK").font(cz_mono(12.0)).color(N_MINT).strong());
                    ui.label(RichText::new("// 现场链路").font(cz_mono(12.0)).color(N_FAINT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(14.0);
                        ui.label(RichText::new("TACTICAL CORE / 08").font(cz_mono(12.0)).color(N_FAINT));
                        ui.add_space(10.0);
                        ui.label(RichText::new(if log_online { "GAME.LOG ✓" } else { "GAME.LOG …" }).font(cz_mono(12.0)).color(if log_online { N_MINT } else { N_AMBER }));
                    });
                });
                ui.add_space(7.0);
                let card_width = (ui.available_width() * 0.56).clamp(300.0, 410.0);
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    ui.vertical(|ui| {
                        ui.set_max_width(card_width);
                        let frame = egui::Frame::none()
                            .fill(Color32::from_rgba_unmultiplied(3, 9, 11, 224))
                            .stroke(Stroke::new(1.0, n_alpha(phase_color, 44)))
                            .inner_margin(egui::Margin::symmetric(14, 12));
                        frame.show(ui, |ui| {
                            ui.set_width(card_width - 6.0);
                            ui.horizontal(|ui| {
                                n_chip(ui, "PHASE", phase.en(), phase_color);
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(RichText::new("AUTO-PUBLISH / LOCKED").font(cz_mono(12.0)).color(N_FAINT));
                                });
                            });
                            ui.add_space(7.0);
                            ui.label(RichText::new(phase.zh()).font(cz_display(42.0)).color(N_WHITE).strong());
                            ui.label(RichText::new(match phase {
                                Phase::Standby => "等待游戏日志接入。链路确认后由人工决定下一步。",
                                Phase::Linked => "日志在线。若你已倒地，按确认键打开发布台。",
                                Phase::Downed => "已确认倒地。发布台已打开；填写位置后发送，或按抑制键退出。",
                                Phase::Safe => "已恢复。未接受的求援会自动关闭；已接单求援需联系调度台。",
                                Phase::Suppressed => "主动重生。正在自动中止本机求援，不计信誉扣分。",
                                Phase::Dead => "检测到本机死亡事件。正在自动中止本机求援。",
                            }).font(cz_mono(12.0)).color(N_FAINT));
                            ui.add_space(10.0);
                            let time = ui.input(|input| input.time);
                            paint_ecg(ui, 32.0, phase_color, time);
                        });
                        ui.add_space(12.0);
                        let status = if self.linked { "REMOTE LINK / SECURE" } else { "LOCAL ONLY" };
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("●").font(cz_mono(12.0)).color(if self.linked { N_MINT } else { N_AMBER }));
                            ui.label(RichText::new(status).font(cz_mono(12.0)).color(N_FAINT));
                            ui.add_space(10.0);
                            ui.label(RichText::new(format!("NODE 07 / {}", self.user_name())).font(cz_mono(12.0)).color(N_FAINT));
                        });
                    });
                });

                let bottom_h = if ui.available_height() < 250.0 { 148.0 } else { 198.0 };
                ui.add_space((ui.available_height() - bottom_h).max(10.0));
                self.mission_bar(ui);
                self.neural_event_strip(ui);
                self.neural_actions(ui);
                let bottom = ui.max_rect().bottom() - 2.0;
                ui.painter().text(egui::pos2(ui.max_rect().left() + 14.0, bottom), Align2::LEFT_BOTTOM, "A:\\CZ\\NEURAL> _", cz_mono(12.0), N_FAINT);
                ui.allocate_space(egui::vec2(ui.available_width(), 0.0));
            });
    }

    pub(crate) fn neural_link_screen(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(Color32::TRANSPARENT))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let time = ui.input(|input| input.time) as f32;
                paint_neural_core(ui.painter(), rect, time, Phase::Standby, self.last_pulse);
                n_veil(ui.painter(), rect);
                let auth_shell = Rect::from_center_size(rect.center() + egui::vec2(0.0, 18.0), egui::vec2((rect.width() * 0.58).clamp(540.0, 700.0), (rect.height() * 0.70).clamp(450.0, 590.0)));
                ui.painter().rect_filled(auth_shell, 0.0, Color32::from_rgba_unmultiplied(3, 8, 10, 202));
                ui.painter().rect_stroke(auth_shell, 0.0, Stroke::new(1.0_f32, n_alpha(N_MINT, 34)), egui::StrokeKind::Inside);
                let width = (rect.width() - 40.0).clamp(420.0, 590.0);
                ui.add_space((rect.height() * 0.18).max(28.0));
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("CODE ZERO // NEURAL ACCESS").font(cz_mono(12.0)).color(N_MINT));
                    ui.add_space(5.0);
                    ui.label(RichText::new("接入零号急救网络").font(cz_display(34.0)).color(N_WHITE).strong());
                    ui.label(RichText::new("本机现场终端 / 身份令牌认证 / 安全链路").font(cz_mono(12.0)).color(N_FAINT));
                    ui.add_space(22.0);
                    let checking = self.auth_phase == AuthPhase::Checking;
                    let frame = egui::Frame::none()
                        .fill(Color32::from_rgba_unmultiplied(3, 9, 11, 228))
                        .stroke(Stroke::new(1.0, n_alpha(N_MINT, 60)))
                        .inner_margin(egui::Margin::symmetric(20, 18));
                    frame.show(ui, |ui| {
                        ui.set_width(width);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("SECURE LINK").font(cz_mono(12.0)).color(N_MINT).strong());
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(RichText::new(format!("v{} / CZ-07", env!("CARGO_PKG_VERSION"))).font(cz_mono(12.0)).color(N_FAINT));
                            });
                        });
                        n_rule(ui, N_MINT);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("TOKEN").font(cz_mono(12.0)).color(N_FAINT));
                            ui.label(RichText::new("→").font(cz_mono(12.0)).color(N_MINT));
                            ui.label(RichText::new("网站个人档案 → 现场终端 → 生成后仅显示一次").font(cz_mono(12.0)).color(N_FAINT));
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
                            if n_button(ui, if checking { "校验中..." } else { "执行接入  →" }, N_MINT, !checking).clicked() && !checking { self.begin_auth(); }
                        });
                        if let Some(error) = &self.auth_error {
                            ui.add_space(7.0);
                            ui.label(RichText::new(error).font(cz_mono(12.0)).color(N_SIGNAL));
                        }
                        ui.add_space(9.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new("没有令牌？").font(cz_mono(12.0)).color(N_FAINT));
                            let link_response = ui.add(egui::Link::new(
                                RichText::new("打开救援网络  ↗").font(cz_mono(12.0)).color(N_MINT),
                            ))
                            .on_hover_text("在浏览器打开 cz.cltbbs.com")
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                            if link_response.clicked() {
                                ui.ctx().copy_text(SITE_URL.to_owned());
                                ui.ctx().open_url(egui::OpenUrl::new_tab(SITE_URL));
                                self.browser_hint = Some(Instant::now());
                            }
                            ui.label(RichText::new("登录后从成员档案生成令牌。").font(cz_mono(12.0)).color(N_FAINT));
                        });
                        if self.browser_hint.map(|started| started.elapsed() < Duration::from_secs(7)).unwrap_or(false) {
                            ui.add_space(4.0);
                            ui.label(RichText::new("已请求打开浏览器，同时复制了网址。").font(cz_mono(11.0)).color(N_FAINT));
                        }
                    });
                    ui.add_space(16.0);
                    ui.label(RichText::new("TOKEN / LOCAL ENCRYPTED STORE    •    NETWORK / UEE RELAY CH-08").font(cz_mono(12.0)).color(N_FAINT));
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
