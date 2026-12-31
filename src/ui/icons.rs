use eframe::egui::epaint::PathShape;
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Stroke, StrokeKind, Vec2};
use std::f32::consts::{PI, TAU};

/// Minimalist procedural vector icons (SF Symbols / Lucide style)
/// rendered with exact geometric centering and zero Unicode fallback dependencies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Brand,
    Home,
    Effects,
    Taskbar,
    TopBar,
    Terminal,
    Settings,
    Play,
    Power,
    Restart,
    Moon,
    Sun,
    Lock,
    Preview,
    Launcher,
    Shortcut,
    Restore,
    Export,
    Import,
    Check,
    ChevronRight,
    Warning,
    AppGrid,
    Calc,
    Refresh,
    Sparkle,
    Bolt,
    Widgets,
}

impl Icon {
    pub const ALL: &'static [Icon] = &[
        Icon::Brand,
        Icon::Home,
        Icon::Effects,
        Icon::Taskbar,
        Icon::TopBar,
        Icon::Terminal,
        Icon::Settings,
        Icon::Play,
        Icon::Power,
        Icon::Restart,
        Icon::Moon,
        Icon::Sun,
        Icon::Lock,
        Icon::Preview,
        Icon::Launcher,
        Icon::Shortcut,
        Icon::Restore,
        Icon::Export,
        Icon::Import,
        Icon::Check,
        Icon::ChevronRight,
        Icon::Warning,
        Icon::AppGrid,
        Icon::Calc,
        Icon::Refresh,
        Icon::Sparkle,
        Icon::Bolt,
        Icon::Widgets,
    ];
}

#[inline]
fn pt(center: Pos2, size: f32, nx: f32, ny: f32) -> Pos2 {
    egui::pos2(center.x + nx * size, center.y + ny * size)
}

fn arc_points(
    center: Pos2,
    radius: f32,
    start_rad: f32,
    end_rad: f32,
    steps: usize,
) -> Vec<Pos2> {
    let n = steps.max(2);
    let mut pts = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let a = start_rad + (end_rad - start_rad) * t;
        pts.push(egui::pos2(center.x + a.cos() * radius, center.y + a.sin() * radius));
    }
    pts
}

/// Paints a crisp minimalist geometric icon strictly within `[-0.48, +0.48] * size` around `center`.
pub fn paint_icon(painter: &egui::Painter, icon: Icon, center: Pos2, size: f32, color: Color32) {
    let s = size.max(6.0);
    let sw = (s * 0.105).clamp(1.35, 2.2);
    let stroke = Stroke::new(sw, color);
    let p = |nx: f32, ny: f32| pt(center, s, nx, ny);

    match icon {
        Icon::Brand => {
            let diamond = vec![p(0.0, -0.42), p(0.42, 0.0), p(0.0, 0.42), p(-0.42, 0.0)];
            painter.add(PathShape::closed_line(diamond, stroke));
            painter.circle_filled(center, 0.13 * s, color);
        }
        Icon::Home => {
            let roof = vec![p(-0.42, -0.02), p(0.0, -0.40), p(0.42, -0.02)];
            painter.add(PathShape::line(roof, stroke));
            let walls = vec![p(-0.30, 0.06), p(-0.30, 0.38), p(0.30, 0.38), p(0.30, 0.06)];
            painter.add(PathShape::line(walls, stroke));
        }
        Icon::Effects => {
            painter.circle_stroke(center, 0.20 * s, stroke);
            painter.line_segment([p(0.0, -0.44), p(0.0, -0.30)], stroke);
            painter.line_segment([p(0.0, 0.30), p(0.0, 0.44)], stroke);
            painter.line_segment([p(-0.44, 0.0), p(-0.30, 0.0)], stroke);
            painter.line_segment([p(0.30, 0.0), p(0.44, 0.0)], stroke);
        }
        Icon::Taskbar => {
            let frame = Rect::from_min_max(p(-0.42, -0.32), p(0.42, 0.32));
            let r = (s * 0.12).clamp(1.5, 4.0) as u8;
            painter.rect_stroke(frame, CornerRadius::same(r), stroke, StrokeKind::Middle);
            let bar = Rect::from_min_max(p(-0.24, 0.12), p(0.24, 0.22));
            painter.rect_filled(bar, CornerRadius::same((s * 0.05).max(1.0) as u8), color);
        }
        Icon::TopBar => {
            let frame = Rect::from_min_max(p(-0.42, -0.32), p(0.42, 0.32));
            let r = (s * 0.12).clamp(1.5, 4.0) as u8;
            painter.rect_stroke(frame, CornerRadius::same(r), stroke, StrokeKind::Middle);
            let bar = Rect::from_min_max(p(-0.30, -0.22), p(0.30, -0.12));
            painter.rect_filled(bar, CornerRadius::same((s * 0.05).max(1.0) as u8), color);
        }
        Icon::Terminal => {
            let frame = Rect::from_min_max(p(-0.42, -0.32), p(0.42, 0.32));
            let r = (s * 0.12).clamp(1.5, 4.0) as u8;
            painter.rect_stroke(frame, CornerRadius::same(r), stroke, StrokeKind::Middle);
            let chev = vec![p(-0.24, -0.10), p(-0.08, 0.02), p(-0.24, 0.14)];
            painter.add(PathShape::line(chev, stroke));
            painter.line_segment([p(0.02, 0.14), p(0.24, 0.14)], stroke);
        }
        Icon::Settings => {
            let tracks = [(-0.26f32, -0.14f32), (0.0, 0.18), (0.26, -0.04)];
            for (ty, kx) in tracks {
                painter.line_segment([p(-0.40, ty), p(0.40, ty)], stroke);
                painter.circle_filled(p(kx, ty), (0.10 * s).clamp(1.8, 3.6), color);
            }
        }
        Icon::Play => {
            let tri = vec![p(-0.22, -0.34), p(0.36, 0.0), p(-0.22, 0.34)];
            painter.add(PathShape::convex_polygon(tri, color, Stroke::NONE));
        }
        Icon::Power => {
            let start = -50.0f32.to_radians();
            let end = 230.0f32.to_radians();
            let pts = arc_points(center, 0.34 * s, start, end, 20);
            painter.add(PathShape::line(pts, stroke));
            painter.line_segment([p(0.0, -0.42), p(0.0, -0.04)], stroke);
        }
        Icon::Restart => {
            let start = -15.0f32.to_radians();
            let end = 270.0f32.to_radians();
            let pts = arc_points(center, 0.33 * s, start, end, 20);
            painter.add(PathShape::line(pts, stroke));
            // Arrowhead near top-right pointing clockwise along tangent
            let arrow = vec![p(0.14, -0.41), p(0.34, -0.33), p(0.24, -0.12)];
            painter.add(PathShape::line(arrow, stroke));
        }
        Icon::Moon => {
            let outer = arc_points(center, 0.36 * s, -0.38 * PI, 1.08 * PI, 18);
            let inner_c = p(0.18, -0.14);
            let mut crescent = outer;
            let inner = arc_points(inner_c, 0.30 * s, 0.96 * PI, -0.18 * PI, 14);
            crescent.extend(inner);
            for pt_ref in &mut crescent {
                pt_ref.x = pt_ref.x.clamp(center.x - 0.46 * s, center.x + 0.46 * s);
                pt_ref.y = pt_ref.y.clamp(center.y - 0.46 * s, center.y + 0.46 * s);
            }
            painter.add(PathShape::closed_line(crescent, stroke));
        }
        Icon::Sun => {
            painter.circle_stroke(center, 0.19 * s, stroke);
            for i in 0..8 {
                let a = i as f32 * (TAU / 8.0);
                let (ca, sa) = (a.cos(), a.sin());
                painter.line_segment(
                    [p(ca * 0.30, sa * 0.30), p(ca * 0.42, sa * 0.42)],
                    stroke,
                );
            }
        }
        Icon::Lock => {
            let body = Rect::from_min_max(p(-0.32, -0.04), p(0.32, 0.40));
            let r = (s * 0.12).clamp(1.5, 4.0) as u8;
            painter.rect_stroke(body, CornerRadius::same(r), stroke, StrokeKind::Middle);
            let shackle_c = p(0.0, -0.18);
            let mut shackle = Vec::with_capacity(14);
            shackle.push(p(-0.19, -0.04));
            shackle.extend(arc_points(shackle_c, 0.19 * s, PI, TAU, 10));
            shackle.push(p(0.19, -0.04));
            painter.add(PathShape::line(shackle, stroke));
            painter.circle_filled(p(0.0, 0.18), (0.065 * s).clamp(1.2, 2.8), color);
        }
        Icon::Preview => {
            let mut eye = Vec::with_capacity(24);
            for i in 0..=12 {
                let t = i as f32 / 12.0;
                let nx = -0.44 + 0.88 * t;
                let ny = -(t * PI).sin() * 0.28;
                eye.push(p(nx, ny));
            }
            for i in 1..=11 {
                let t = 1.0 - i as f32 / 12.0;
                let nx = -0.44 + 0.88 * t;
                let ny = (t * PI).sin() * 0.28;
                eye.push(p(nx, ny));
            }
            painter.add(PathShape::closed_line(eye, stroke));
            painter.circle_filled(center, 0.125 * s, color);
        }
        Icon::Launcher => {
            let lens_c = p(-0.07, -0.07);
            painter.circle_stroke(lens_c, 0.27 * s, stroke);
            painter.line_segment([p(0.13, 0.13), p(0.38, 0.38)], stroke);
        }
        Icon::Shortcut => {
            let box_open = vec![
                p(0.02, -0.32),
                p(-0.34, -0.32),
                p(-0.34, 0.34),
                p(0.32, 0.34),
                p(0.32, -0.02),
            ];
            painter.add(PathShape::line(box_open, stroke));
            painter.line_segment([p(-0.04, 0.04), p(0.38, -0.38)], stroke);
            let head = vec![p(0.14, -0.38), p(0.38, -0.38), p(0.38, -0.14)];
            painter.add(PathShape::line(head, stroke));
        }
        Icon::Restore => {
            let pts = arc_points(center, 0.33 * s, -155.0f32.to_radians(), 105.0f32.to_radians(), 20);
            painter.add(PathShape::line(pts, stroke));
            let head = vec![p(-0.38, -0.28), p(-0.30, -0.10), p(-0.10, -0.16)];
            painter.add(PathShape::line(head, stroke));
        }
        Icon::Export => {
            let tray = vec![p(-0.36, 0.08), p(-0.36, 0.36), p(0.36, 0.36), p(0.36, 0.08)];
            painter.add(PathShape::line(tray, stroke));
            painter.line_segment([p(0.0, 0.14), p(0.0, -0.36)], stroke);
            let head = vec![p(-0.20, -0.16), p(0.0, -0.36), p(0.20, -0.16)];
            painter.add(PathShape::line(head, stroke));
        }
        Icon::Import => {
            let tray = vec![p(-0.36, 0.08), p(-0.36, 0.36), p(0.36, 0.36), p(0.36, 0.08)];
            painter.add(PathShape::line(tray, stroke));
            painter.line_segment([p(0.0, -0.36), p(0.0, 0.14)], stroke);
            let head = vec![p(-0.20, -0.06), p(0.0, 0.14), p(0.20, -0.06)];
            painter.add(PathShape::line(head, stroke));
        }
        Icon::Check => {
            let check = vec![p(-0.34, 0.02), p(-0.08, 0.28), p(0.36, -0.24)];
            painter.add(PathShape::line(check, stroke));
        }
        Icon::ChevronRight => {
            let chev = vec![p(-0.14, -0.28), p(0.16, 0.0), p(-0.14, 0.28)];
            painter.add(PathShape::line(chev, stroke));
        }
        Icon::Warning => {
            let tri = vec![p(0.0, -0.40), p(0.42, 0.34), p(-0.42, 0.34)];
            painter.add(PathShape::closed_line(tri, stroke));
            painter.line_segment([p(0.0, -0.14), p(0.0, 0.10)], stroke);
            painter.circle_filled(p(0.0, 0.23), (0.055 * s).clamp(1.1, 2.5), color);
        }
        Icon::AppGrid => {
            let hs = Vec2::splat(0.14 * s);
            let r = (s * 0.06).clamp(1.0, 3.0) as u8;
            for (cx, cy) in [(-0.20, -0.20), (0.20, -0.20), (-0.20, 0.20), (0.20, 0.20)] {
                let rect = Rect::from_center_size(p(cx, cy), hs * 2.0);
                painter.rect_stroke(rect, CornerRadius::same(r), stroke, StrokeKind::Middle);
            }
        }
        Icon::Calc => {
            let frame = Rect::from_min_max(p(-0.38, -0.38), p(0.38, 0.38));
            let r = (s * 0.12).clamp(1.5, 4.0) as u8;
            painter.rect_stroke(frame, CornerRadius::same(r), stroke, StrokeKind::Middle);
            // Clean minus/equals glyph centered inside
            painter.line_segment([p(-0.18, -0.10), p(0.18, -0.10)], stroke);
            painter.line_segment([p(-0.18, 0.12), p(0.18, 0.12)], stroke);
        }
        Icon::Refresh => {
            let top_arc = arc_points(center, 0.32 * s, -150.0f32.to_radians(), -25.0f32.to_radians(), 10);
            painter.add(PathShape::line(top_arc, stroke));
            let bot_arc = arc_points(center, 0.32 * s, 30.0f32.to_radians(), 155.0f32.to_radians(), 10);
            painter.add(PathShape::line(bot_arc, stroke));
            painter.add(PathShape::line(
                vec![p(0.14, -0.18), p(0.29, -0.14), p(0.31, -0.31)],
                stroke,
            ));
            painter.add(PathShape::line(
                vec![p(-0.14, 0.18), p(-0.29, 0.14), p(-0.31, 0.31)],
                stroke,
            ));
        }
        Icon::Sparkle => {
            // Minimalist 4-point star/crystal for Liquid Glass Quality Mode.
            let star = vec![
                p(0.0, -0.44),
                p(0.11, -0.11),
                p(0.44, 0.0),
                p(0.11, 0.11),
                p(0.0, 0.44),
                p(-0.11, 0.11),
                p(-0.44, 0.0),
                p(-0.11, -0.11),
            ];
            painter.add(PathShape::closed_line(star, stroke));
            painter.circle_filled(p(0.32, -0.32), (0.055 * s).clamp(1.0, 2.2), color);
        }
        Icon::Bolt => {
            // Crisp lightning bolt inset slightly so sharp miter joins stay inside icon bounds.
            let bolt = vec![
                p(0.06, -0.34),
                p(-0.22, 0.04),
                p(-0.01, 0.04),
                p(-0.06, 0.34),
                p(0.22, -0.04),
                p(0.01, -0.04),
            ];
            painter.add(PathShape::closed_line(bolt, stroke));
        }
        Icon::Widgets => {
            // 2x2 rounded tiles; the top-right tile is a circle (clock-like widget).
            let r = (s * 0.07).clamp(1.0, 3.0) as u8;
            let tl = Rect::from_min_max(p(-0.40, -0.40), p(-0.06, -0.06));
            let bl = Rect::from_min_max(p(-0.40, 0.06), p(-0.06, 0.40));
            let br = Rect::from_min_max(p(0.06, 0.06), p(0.40, 0.40));
            painter.rect_stroke(tl, CornerRadius::same(r), stroke, StrokeKind::Middle);
            painter.rect_stroke(bl, CornerRadius::same(r), stroke, StrokeKind::Middle);
            painter.rect_filled(br, CornerRadius::same(r), color);
            painter.circle_stroke(p(0.23, -0.23), 0.17 * s, stroke);
        }
    }
}
