use crate::effects::{AnimationKind, BlackHolePalette};
use crate::ui::theme::{lerp_color, with_alpha, ThemeMode, SUCCESS_GREEN};
use eframe::egui::epaint::PathShape;
use eframe::egui::{Color32, CornerRadius, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2};
use std::f32::consts::{PI, TAU};

fn bh_palette_colors(palette: BlackHolePalette) -> (Color32, Color32, Color32) {
    match palette {
        BlackHolePalette::Interstellar => (
            Color32::from_rgb(255, 224, 150),
            Color32::from_rgb(245, 158, 11),
            Color32::from_rgb(124, 92, 255),
        ),
        BlackHolePalette::CosmicViolet => (
            Color32::from_rgb(233, 213, 255),
            Color32::from_rgb(168, 85, 247),
            Color32::from_rgb(56, 189, 248),
        ),
        BlackHolePalette::BlueStar => (
            Color32::from_rgb(224, 242, 254),
            Color32::from_rgb(56, 189, 248),
            Color32::from_rgb(99, 102, 241),
        ),
        BlackHolePalette::Crimson => (
            Color32::from_rgb(254, 226, 226),
            Color32::from_rgb(244, 63, 94),
            Color32::from_rgb(245, 158, 11),
        ),
    }
}

fn clamp_pos(p: Pos2, bounds: Rect) -> Pos2 {
    Pos2::new(
        p.x.clamp(bounds.left(), bounds.right()),
        p.y.clamp(bounds.top(), bounds.bottom()),
    )
}

fn rot(dx: f32, dy: f32, angle: f32) -> Vec2 {
    let (s, c) = angle.sin_cos();
    Vec2::new(dx * c - dy * s, dx * s + dy * c)
}

/// Paints a crisp, anti-aliased procedural vector miniature for an animation card or power menu preview.
/// Never calls `with_clip_rect` so batching stays minimal and stays strictly inside `rect.shrink(4.0)`.
pub fn paint_animation_graphic(
    painter: &Painter,
    kind: AnimationKind,
    rect: Rect,
    accent: Color32,
    palette: BlackHolePalette,
    theme: ThemeMode,
) {
    if rect.width() < 20.0 || rect.height() < 16.0 {
        return;
    }

    let canvas = rect.shrink(4.0);
    let inner = canvas.shrink(3.0);
    let c = canvas.center();
    let w = inner.width();
    let h = inner.height();
    let m = w.min(h);
    let rad = (m * 0.20).clamp(6.0, 12.0) as u8;

    let bg = match kind {
        AnimationKind::RetroScope => Color32::from_rgb(8, 17, 14),
        AnimationKind::RetroArcade => Color32::from_rgb(13, 12, 26),
        AnimationKind::SystemdLinux => Color32::from_rgb(11, 13, 18),
        AnimationKind::MinimalIris => {
            if theme.is_light() {
                Color32::from_rgb(22, 25, 32)
            } else {
                Color32::from_rgb(12, 14, 19)
            }
        }
        _ => Color32::from_rgb(10, 12, 18),
    };
    let frame_border = if theme.is_light() {
        Color32::from_rgba_unmultiplied(15, 23, 42, 42)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 28)
    };

    painter.rect_filled(canvas, CornerRadius::same(rad), bg);
    painter.rect_stroke(
        canvas,
        CornerRadius::same(rad),
        Stroke::new(1.0, frame_border),
        StrokeKind::Inside,
    );

    match kind {
        AnimationKind::BlackHole => {
            let (hot, mid, cool) = bh_palette_colors(palette);
            let tilt = -0.26f32;
            let ea = (w * 0.42).max(6.0);
            let eb = (m * 0.14).max(2.5);
            let hr = (m * 0.21).max(3.5);

            // Outer warped accretion ellipse (back arc)
            let mut back_pts = Vec::with_capacity(19);
            for i in 0..=18 {
                let a = PI + (i as f32 / 18.0) * PI;
                let v = rot(a.cos() * ea, a.sin() * eb, tilt);
                back_pts.push(clamp_pos(c + v, inner));
            }
            painter.add(PathShape::line(
                back_pts,
                Stroke::new(1.3, with_alpha(cool, 165)),
            ));

            // Event horizon shadow & sharp photon ring
            painter.circle_filled(c, hr, Color32::from_rgb(2, 3, 6));
            painter.circle_stroke(c, hr + 1.0, Stroke::new(1.4, hot));
            painter.circle_stroke(c, hr + 3.2, Stroke::new(0.8, with_alpha(mid, 125)));

            // Front relativistic accretion arc
            let mut front_pts = Vec::with_capacity(21);
            for i in 0..=20 {
                let a = (i as f32 / 20.0) * PI;
                let v = rot(a.cos() * ea, a.sin() * eb, tilt);
                front_pts.push(clamp_pos(c + v, inner));
            }
            painter.add(PathShape::line(
                front_pts,
                Stroke::new(2.0, mid),
            ));
            let mut core_pts = Vec::with_capacity(15);
            for i in 0..=14 {
                let a = 0.22 + (i as f32 / 14.0) * (PI - 0.44);
                let v = rot(a.cos() * (ea * 0.78), a.sin() * (eb * 0.88), tilt);
                core_pts.push(clamp_pos(c + v, inner));
            }
            painter.add(PathShape::line(core_pts, Stroke::new(1.0, hot)));

            // Pinpoint orbital markers
            painter.circle_filled(clamp_pos(c + Vec2::new(-w * 0.34, -h * 0.26), inner), 1.3, hot);
            painter.circle_filled(clamp_pos(c + Vec2::new(w * 0.36, -h * 0.18), inner), 1.0, cool);
        }
        AnimationKind::Supernova => {
            let (hot, mid, cool) = bh_palette_colors(palette);
            let outer_r = m * 0.42;
            let inner_r = m * 0.24;

            painter.circle_stroke(c, outer_r, Stroke::new(1.1, with_alpha(cool, 170)));
            painter.circle_stroke(c, inner_r, Stroke::new(1.6, with_alpha(mid, 220)));

            // Crisp 8-point diffraction spikes
            for i in 0..8 {
                let ang = (i as f32) * (TAU / 8.0);
                let len = if i % 2 == 0 { m * 0.46 } else { m * 0.27 };
                let col = if i % 2 == 0 {
                    with_alpha(hot, 225)
                } else {
                    with_alpha(mid, 175)
                };
                let p0 = clamp_pos(c + rot(len * 0.22, 0.0, ang), inner);
                let p1 = clamp_pos(c + rot(len, 0.0, ang), inner);
                painter.line_segment([p0, p1], Stroke::new(if i % 2 == 0 { 1.4 } else { 1.0 }, col));
            }

            painter.circle_filled(c, (m * 0.12).max(2.5), Color32::WHITE);
            painter.circle_stroke(c, (m * 0.15).max(3.2), Stroke::new(1.0, hot));
        }
        AnimationKind::MinimalIris => {
            let outer_r = m * 0.43;
            let pupil_r = m * 0.17;
            let silver = Color32::from_rgb(226, 232, 240);

            painter.circle_stroke(c, outer_r, Stroke::new(1.2, with_alpha(silver, 170)));
            painter.circle_stroke(c, outer_r * 0.78, Stroke::new(0.8, with_alpha(accent, 145)));

            // 6 precision shutter blades
            for i in 0..6 {
                let a = i as f32 * (TAU / 6.0) + 0.18;
                let p0 = clamp_pos(c + rot(pupil_r, 0.0, a), inner);
                let p1 = clamp_pos(c + rot(outer_r * 0.96, 0.0, a + 0.56), inner);
                painter.line_segment([p0, p1], Stroke::new(1.2, with_alpha(silver, 210)));
            }

            // Cardinal calibration ticks
            for i in 0..4 {
                let a = i as f32 * (PI * 0.5);
                let t0 = clamp_pos(c + rot(outer_r * 0.85, 0.0, a), inner);
                let t1 = clamp_pos(c + rot(outer_r * 1.06, 0.0, a), inner);
                painter.line_segment([t0, t1], Stroke::new(1.1, accent));
            }

            painter.circle_filled(c, pupil_r, Color32::from_rgb(4, 5, 8));
            painter.circle_stroke(c, pupil_r, Stroke::new(1.3, accent));
        }
        AnimationKind::RetroArcade => {
            let magenta = Color32::from_rgb(255, 72, 168);
            let cyan = Color32::from_rgb(56, 224, 255);
            let amber = Color32::from_rgb(255, 196, 72);
            let horizon_y = c.y + h * 0.05;

            // Sun disc above horizon with clean horizontal scan slices
            let sun_r = (m * 0.30).max(5.0);
            let sun_c = Pos2::new(c.x, horizon_y - sun_r * 0.12);
            painter.circle_filled(sun_c, sun_r, amber);
            painter.circle_stroke(sun_c, sun_r, Stroke::new(1.0, magenta));
            for i in 0..4 {
                let sy = horizon_y - sun_r * (0.14 + i as f32 * 0.18);
                let sh = (1.1 + i as f32 * 0.45).min(2.6);
                let slice = Rect::from_center_size(
                    Pos2::new(c.x, sy),
                    Vec2::new((sun_r * 2.1).min(w - 2.0), sh),
                );
                painter.rect_filled(slice, CornerRadius::same(1), bg);
            }

            // Cover lower sun below horizon
            let floor_rect = Rect::from_min_max(Pos2::new(inner.left(), horizon_y), inner.max);
            painter.rect_filled(floor_rect, CornerRadius::same(2), bg);

            // Perspective grid floor
            painter.line_segment(
                [Pos2::new(inner.left(), horizon_y), Pos2::new(inner.right(), horizon_y)],
                Stroke::new(1.4, magenta),
            );
            for i in 1..=3 {
                let t = (i as f32 / 3.2).powf(1.35);
                let gy = horizon_y + (inner.bottom() - horizon_y) * t;
                painter.line_segment(
                    [Pos2::new(inner.left(), gy), Pos2::new(inner.right(), gy)],
                    Stroke::new(0.9, with_alpha(cyan, 165)),
                );
            }
            for k in -3..=3 {
                let fk = k as f32 / 3.0;
                let top_p = Pos2::new(c.x + fk * (w * 0.10), horizon_y);
                let bot_p = Pos2::new(c.x + fk * (w * 0.48), inner.bottom());
                painter.line_segment([top_p, bot_p], Stroke::new(0.9, with_alpha(cyan, 185)));
            }
        }
        AnimationKind::RetroScope => {
            let phosphor = Color32::from_rgb(72, 255, 168);
            let grid_col = Color32::from_rgba_unmultiplied(72, 255, 168, 42);

            // Graticule hairlines
            for i in 1..4 {
                let gx = inner.left() + w * (i as f32 / 4.0);
                painter.line_segment(
                    [Pos2::new(gx, inner.top()), Pos2::new(gx, inner.bottom())],
                    Stroke::new(0.7, grid_col),
                );
            }
            for j in 1..3 {
                let gy = inner.top() + h * (j as f32 / 3.0);
                painter.line_segment(
                    [Pos2::new(inner.left(), gy), Pos2::new(inner.right(), gy)],
                    Stroke::new(0.7, grid_col),
                );
            }

            // Secondary harmonic echo trace
            let mut echo = Vec::with_capacity(25);
            let mut main = Vec::with_capacity(25);
            for i in 0..=24 {
                let u = i as f32 / 24.0;
                let env = (1.0 - (2.0 * u - 1.0).powi(2)).max(0.08).sqrt();
                let x = inner.left() + 2.0 + u * (w - 4.0);
                let y1 = c.y - (u * TAU * 2.2).sin() * (h * 0.34) * env;
                let y2 = c.y - (u * TAU * 2.2 - 0.55).sin() * (h * 0.24) * env;
                main.push(clamp_pos(Pos2::new(x, y1), inner));
                echo.push(clamp_pos(Pos2::new(x, y2), inner));
            }
            painter.add(PathShape::line(echo, Stroke::new(1.0, with_alpha(phosphor, 95))));
            painter.add(PathShape::line(main, Stroke::new(1.7, phosphor)));

            // Bright trigger dot at center crossing
            painter.circle_filled(c, 2.2, Color32::from_rgb(214, 255, 232));
        }
        AnimationKind::CrtTv => {
            let cyan = Color32::from_rgb(125, 232, 255);
            let bezel = inner.shrink2(Vec2::new(w * 0.08, h * 0.08));
            painter.rect_stroke(
                bezel,
                CornerRadius::same((m * 0.16).clamp(4.0, 9.0) as u8),
                Stroke::new(1.2, Color32::from_rgba_unmultiplied(186, 230, 253, 145)),
                StrokeKind::Inside,
            );

            // Collapse beam
            let beam_w = bezel.width() * 0.86;
            painter.line_segment(
                [Pos2::new(c.x - beam_w * 0.5, c.y), Pos2::new(c.x + beam_w * 0.5, c.y)],
                Stroke::new(1.6, cyan),
            );
            painter.line_segment(
                [Pos2::new(c.x - beam_w * 0.28, c.y), Pos2::new(c.x + beam_w * 0.28, c.y)],
                Stroke::new(2.4, Color32::WHITE),
            );
            painter.circle_filled(c, (m * 0.085).max(2.0), Color32::WHITE);
            painter.circle_stroke(c, (m * 0.17).max(3.5), Stroke::new(0.8, with_alpha(cyan, 110)));

            // Corner standby LED
            painter.circle_filled(
                Pos2::new(bezel.right() - 5.0, bezel.bottom() - 4.5),
                1.5,
                SUCCESS_GREEN,
            );
        }
        AnimationKind::SystemdLinux => {
            // Rounded miniature TTY header + 4 [OK] pill rows
            let hdr = Rect::from_min_size(inner.left_top(), Vec2::new(w, (h * 0.20).clamp(5.0, 9.0)));
            painter.rect_filled(hdr, CornerRadius::same(3), Color32::from_rgb(28, 33, 46));
            for (idx, col) in [
                Color32::from_rgb(255, 95, 86),
                Color32::from_rgb(255, 189, 46),
                SUCCESS_GREEN,
            ]
            .into_iter()
            .enumerate()
            {
                painter.circle_filled(
                    Pos2::new(hdr.left() + 5.0 + idx as f32 * 5.5, hdr.center().y),
                    1.5,
                    col,
                );
            }

            let rows_top = hdr.bottom() + 4.0;
            let row_step = ((inner.bottom() - rows_top - 4.0) / 4.0).max(4.0);
            let fracs = [0.76f32, 0.58, 0.84, 0.44];
            for (idx, frac) in fracs.into_iter().enumerate() {
                let ry = rows_top + idx as f32 * row_step;
                if ry + 3.0 > inner.bottom() {
                    break;
                }
                let ok_pill = Rect::from_min_size(Pos2::new(inner.left() + 1.0, ry), Vec2::new(11.0, 3.8));
                painter.rect_filled(
                    ok_pill,
                    CornerRadius::same(2),
                    if idx == 3 { accent } else { SUCCESS_GREEN },
                );
                let line_x = ok_pill.right() + 4.0;
                let line_w = ((inner.right() - line_x - 2.0) * frac).max(6.0);
                let bar = Rect::from_min_size(Pos2::new(line_x, ry + 0.4), Vec2::new(line_w, 3.0));
                painter.rect_filled(
                    bar,
                    CornerRadius::same(2),
                    Color32::from_rgba_unmultiplied(203, 213, 225, 175),
                );
            }
        }
        AnimationKind::MatrixDissolve => {
            let emerald = Color32::from_rgb(48, 229, 128);
            let head = Color32::from_rgb(224, 255, 236);
            let cols = 7usize;
            let step = w / cols as f32;
            let heights = [0.68f32, 0.90, 0.52, 0.82, 0.62, 0.94, 0.48];
            for (i, frac) in heights.into_iter().enumerate() {
                let cx = inner.left() + step * (i as f32 + 0.5);
                let y_end = inner.top() + h * frac;
                let segs = 3usize;
                let seg_h = ((y_end - inner.top()) / segs as f32).max(2.5);
                for s in 0..segs {
                    let sy0 = inner.top() + s as f32 * seg_h + 1.0;
                    let sy1 = (sy0 + seg_h - 2.4).min(y_end);
                    if sy1 <= sy0 {
                        continue;
                    }
                    let t = (s + 1) as f32 / segs as f32;
                    let col = lerp_color(with_alpha(emerald, 70), emerald, t);
                    let r = Rect::from_min_max(Pos2::new(cx - 1.3, sy0), Pos2::new(cx + 1.3, sy1));
                    painter.rect_filled(r, CornerRadius::same(1), col);
                }
                painter.circle_filled(clamp_pos(Pos2::new(cx, y_end), inner), 1.8, head);
            }
        }
        AnimationKind::GlitchVortex => {
            let cyan = Color32::from_rgb(56, 224, 255);
            let pink = Color32::from_rgb(255, 72, 168);

            let slices = [
                (0.18f32, -0.06, 0.52, cyan),
                (0.36, 0.08, 0.66, pink),
                (0.54, -0.10, 0.72, accent),
                (0.72, 0.05, 0.48, cyan),
            ];
            for (yf, xoff, wf, col) in slices {
                let bar = Rect::from_center_size(
                    Pos2::new(c.x + w * xoff, inner.top() + h * yf),
                    Vec2::new(w * wf, (h * 0.10).clamp(2.5, 4.5)),
                );
                painter.rect_filled(bar, CornerRadius::same(2), with_alpha(col, 215));
            }
            // Crisp rotated wireframe chevron overlay
            let chev_r = m * 0.25;
            painter.add(PathShape::line(
                vec![
                    clamp_pos(Pos2::new(c.x - chev_r, c.y - chev_r * 0.45), inner),
                    clamp_pos(Pos2::new(c.x, c.y + chev_r * 0.65), inner),
                    clamp_pos(Pos2::new(c.x + chev_r, c.y - chev_r * 0.45), inner),
                ],
                Stroke::new(1.6, Color32::WHITE),
            ));
        }
    }
}

/// Paints a crisp procedural vector emblem for the WinuxFetch HUD.
pub fn paint_fetch_logo_graphic(painter: &Painter, style: &str, rect: Rect, accent: Color32) {
    let c = rect.center();
    let m = rect.width().min(rect.height());
    let rad = (m * 0.26).clamp(8.0, 14.0) as u8;

    painter.rect_filled(
        rect,
        CornerRadius::same(rad),
        with_alpha(accent, 22),
    );
    painter.rect_stroke(
        rect,
        CornerRadius::same(rad),
        Stroke::new(1.0, with_alpha(accent, 110)),
        StrokeKind::Inside,
    );

    match style {
        "arch" => {
            let r = m * 0.34;
            let apex = Pos2::new(c.x, c.y - r);
            let bl = Pos2::new(c.x - r * 0.92, c.y + r * 0.92);
            let br = Pos2::new(c.x + r * 0.92, c.y + r * 0.92);
            let nl = Pos2::new(c.x - r * 0.26, c.y + r * 0.92);
            let nr = Pos2::new(c.x + r * 0.26, c.y + r * 0.92);
            let nt = Pos2::new(c.x, c.y + r * 0.26);
            painter.add(PathShape::closed_line(
                vec![apex, br, nr, nt, nl, bl],
                Stroke::new(2.0, accent),
            ));
            painter.line_segment(
                [Pos2::new(c.x - r * 0.36, c.y - r * 0.08), Pos2::new(c.x + r * 0.14, c.y - r * 0.22)],
                Stroke::new(1.3, with_alpha(Color32::WHITE, 190)),
            );
        }
        "tux" => {
            let body = Rect::from_center_size(c + Vec2::new(0.0, m * 0.03), Vec2::new(m * 0.48, m * 0.62));
            painter.rect_filled(body, CornerRadius::same((m * 0.22) as u8), Color32::from_rgb(24, 28, 38));
            painter.rect_stroke(
                body,
                CornerRadius::same((m * 0.22) as u8),
                Stroke::new(1.2, with_alpha(accent, 180)),
                StrokeKind::Inside,
            );
            let belly = Rect::from_center_size(c + Vec2::new(0.0, m * 0.12), Vec2::new(m * 0.30, m * 0.36));
            painter.rect_filled(belly, CornerRadius::same((m * 0.15) as u8), Color32::from_rgb(241, 245, 249));
            let eye_y = c.y - m * 0.14;
            painter.circle_filled(Pos2::new(c.x - m * 0.09, eye_y), m * 0.055, Color32::WHITE);
            painter.circle_filled(Pos2::new(c.x + m * 0.09, eye_y), m * 0.055, Color32::WHITE);
            painter.circle_filled(Pos2::new(c.x - m * 0.08, eye_y), m * 0.025, Color32::BLACK);
            painter.circle_filled(Pos2::new(c.x + m * 0.08, eye_y), m * 0.025, Color32::BLACK);
            let beak = vec![
                Pos2::new(c.x - m * 0.09, c.y - m * 0.05),
                Pos2::new(c.x + m * 0.09, c.y - m * 0.05),
                Pos2::new(c.x, c.y + m * 0.04),
            ];
            painter.add(PathShape::convex_polygon(beak, Color32::from_rgb(251, 191, 36), Stroke::NONE));
            let foot_y = body.bottom() - m * 0.03;
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(c.x - m * 0.14, foot_y), Vec2::new(m * 0.16, m * 0.08)),
                CornerRadius::same(4),
                Color32::from_rgb(245, 158, 11),
            );
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(c.x + m * 0.14, foot_y), Vec2::new(m * 0.16, m * 0.08)),
                CornerRadius::same(4),
                Color32::from_rgb(245, 158, 11),
            );
        }
        "minimal" => {
            let box_r = Rect::from_center_size(c, Vec2::splat(m * 0.62));
            painter.rect_stroke(
                box_r,
                CornerRadius::same((m * 0.16).clamp(6.0, 10.0) as u8),
                Stroke::new(1.8, accent),
                StrokeKind::Inside,
            );
            let s = m * 0.17;
            painter.add(PathShape::line(
                vec![
                    Pos2::new(c.x - s * 1.15, c.y - s * 0.72),
                    Pos2::new(c.x - s * 0.55, c.y + s * 0.76),
                    Pos2::new(c.x, c.y - s * 0.25),
                    Pos2::new(c.x + s * 0.55, c.y + s * 0.76),
                    Pos2::new(c.x + s * 1.15, c.y - s * 0.72),
                ],
                Stroke::new(2.0, Color32::WHITE),
            ));
            painter.circle_filled(Pos2::new(box_r.right() - 5.0, box_r.top() + 5.0), 2.2, accent);
        }
        _ => {
            // Rounded 2x2 glass pane "winux" emblem
            let gap = (m * 0.06).max(2.5);
            let tile = (m * 0.26).max(8.0);
            let cr = CornerRadius::same((tile * 0.30).clamp(3.0, 6.0) as u8);
            for (ix, iy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let ox = if ix == 0 { -tile * 0.5 - gap * 0.5 } else { tile * 0.5 + gap * 0.5 };
                let oy = if iy == 0 { -tile * 0.5 - gap * 0.5 } else { tile * 0.5 + gap * 0.5 };
                let tr = Rect::from_center_size(c + Vec2::new(ox, oy), Vec2::splat(tile));
                let fill = if ix == 1 && iy == 0 {
                    accent
                } else {
                    with_alpha(accent, if ix == iy { 195 } else { 135 })
                };
                painter.rect_filled(tr, cr, fill);
                painter.rect_stroke(
                    tr,
                    cr,
                    Stroke::new(0.8, with_alpha(Color32::WHITE, 120)),
                    StrokeKind::Inside,
                );
            }
        }
    }
}
