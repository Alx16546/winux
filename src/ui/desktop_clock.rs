use crate::config::TopBarConfig;
use crate::ui::motion::{ease_in_out_cubic, MotionEngine, SpringSpec};
use crate::ui::theme::{multiply_alpha, ThemeMode};
use chrono::{Datelike, Local, Timelike};
use eframe::egui::{
    self, Align2, Color32, ColorImage, FontId, Frame, Margin, Pos2, Rect, TextureHandle,
    TextureOptions, Vec2, ViewportBuilder, ViewportCommand, ViewportId, WindowLevel,
};
use std::f32::consts::PI;

pub const DESKTOP_CLOCK_TITLE: &str = "Winux Desktop Clock";

const ES_DAYS_CAP: [&str; 7] = ["Lun", "Mar", "Mié", "Jue", "Vie", "Sáb", "Dom"];
const ES_MONTHS_LOWER: [&str; 12] = [
    "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
];

pub fn viewport_id() -> ViewportId {
    ViewportId::from_hash_of("winux_desktop_clock")
}

/// Formats the localized desktop lockscreen date header, e.g. `"Vie 1 de ene"`.
pub fn format_desktop_date_parts(weekday_mon0: u32, day: u32, month1: u32) -> String {
    let day_name = ES_DAYS_CAP[(weekday_mon0 as usize).min(6)];
    let mon_name = ES_MONTHS_LOWER[(month1.saturating_sub(1) as usize).min(11)];
    format!("{day_name} {day} de {mon_name}")
}

pub fn format_desktop_date_now() -> String {
    let now = Local::now();
    format_desktop_date_parts(
        now.weekday().num_days_from_monday(),
        now.day(),
        now.month(),
    )
}

/// Formats the main clock digits and optional AM/PM suffix based on `TopBarConfig`.
pub fn format_desktop_time_now(cfg: &TopBarConfig) -> (String, Option<&'static str>) {
    let now = Local::now();
    if cfg.clock_24h {
        let s = if cfg.clock_show_seconds {
            format!("{:02}:{:02}:{:02}", now.hour(), now.minute(), now.second())
        } else {
            format!("{:02}:{:02}", now.hour(), now.minute())
        };
        (s, None)
    } else {
        let (pm, h12) = now.hour12();
        let suf = if pm { "PM" } else { "AM" };
        let s = if cfg.clock_show_seconds {
            format!("{h12}:{:02}:{:02}", now.minute(), now.second())
        } else {
            format!("{h12}:{:02}", now.minute())
        };
        (s, Some(suf))
    }
}

// ---------------------------------------------------------------------------
// Analytical SDF Liquid Glass Glyph Engine (iOS 26 / SF Pro Rounded Lockscreen)
// ---------------------------------------------------------------------------

#[inline]
fn sd_rounded_box(p: Vec2, half: Vec2, r: f32) -> f32 {
    let r = r.min(half.x).min(half.y).max(0.0);
    let q = Vec2::new(p.x.abs() - half.x + r, p.y.abs() - half.y + r);
    let outside = Vec2::new(q.x.max(0.0), q.y.max(0.0)).length();
    let inside = q.x.max(q.y).min(0.0);
    outside + inside - r
}

#[inline]
fn sd_box(p: Vec2, half: Vec2) -> f32 {
    let d = Vec2::new(p.x.abs() - half.x, p.y.abs() - half.y);
    Vec2::new(d.x.max(0.0), d.y.max(0.0)).length() + d.x.max(d.y).min(0.0)
}

#[inline]
fn sd_segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let denom = ba.length_sq().max(1e-6);
    let h = (pa.dot(ba) / denom).clamp(0.0, 1.0);
    (pa - ba * h).length()
}

#[inline]
fn sd_circle(p: Vec2, c: Vec2, r: f32) -> f32 {
    (p - c).length() - r
}

/// Signed distance to a closed 2D convex or simple polygon (CCW or CW).
fn sd_polygon(p: Vec2, pts: &[Vec2]) -> f32 {
    let n = pts.len();
    if n < 3 {
        return 1.0;
    }
    let mut d = (p - pts[0]).length_sq();
    let mut s = 1.0f32;
    let mut j = n - 1;
    for i in 0..n {
        let e = pts[j] - pts[i];
        let w = p - pts[i];
        let b = w - e * (w.dot(e) / e.length_sq().max(1e-6)).clamp(0.0, 1.0);
        d = d.min(b.length_sq());
        let c0 = p.y >= pts[i].y;
        let c1 = p.y < pts[j].y;
        let c2 = e.x * w.y > e.y * w.x;
        if (c0 && c1 && c2) || (!c0 && !c1 && !c2) {
            s = -s;
        }
        j = i;
    }
    s * d.sqrt()
}

/// Signed distance to a circular arc centerline from `a0` to `a1` (radians, `a1 >= a0`),
/// measured with standard screen coordinates (`+x` right, `+y` down).
fn sd_arc_centerline(p: Vec2, center: Vec2, radius: f32, a0: f32, a1: f32) -> f32 {
    let rel = p - center;
    let mid = 0.5 * (a0 + a1);
    let half_span = (0.5 * (a1 - a0)).abs().min(PI);
    // Rotate `rel` so the arc bisector lies along +x.
    let cm = mid.cos();
    let sm = mid.sin();
    let rx = rel.x * cm + rel.y * sm;
    let ry = (-rel.x * sm + rel.y * cm).abs();
    let ang = ry.atan2(rx);
    if ang <= half_span {
        (rel.length() - radius).abs()
    } else {
        let end = Vec2::new(half_span.cos() * radius, half_span.sin() * radius);
        (Vec2::new(rx, ry) - end).length()
    }
}

/// Signed distance to a quadratic Bezier centerline (evaluated via 12 piecewise segments).
fn sd_quad_bezier(p: Vec2, p0: Vec2, p1: Vec2, p2: Vec2) -> f32 {
    const STEPS: usize = 12;
    let mut best = f32::INFINITY;
    let mut prev = p0;
    for i in 1..=STEPS {
        let t = i as f32 / STEPS as f32;
        let inv = 1.0 - t;
        let cur = p0 * (inv * inv) + p1 * (2.0 * inv * t) + p2 * (t * t);
        best = best.min(sd_segment(p, prev, cur));
        prev = cur;
    }
    best
}

/// Smooth polynomial union to blend overlapping glyph strokes without harsh seams.
#[inline]
fn smin(a: f32, b: f32, k: f32) -> f32 {
    if k <= 1e-5 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

/// Normalized horizontal advance width for a glyph in units where digit height = 1.0.
pub fn glyph_advance(ch: char) -> f32 {
    match ch {
        '1' => 0.44,
        ':' => 0.24,
        '0' | '2' | '3' | '4' | '5' | '6' | '7' | '8' | '9' => 0.62,
        _ => 0.30,
    }
}

/// Evaluates the exact signed distance field (negative inside, positive outside) for a
/// bold tall rounded-lockscreen glyph (`0`–`9`, `:`) centered at `(0, 0)` with height `1.0`.
/// Geometry is tuned to match the SF Pro Rounded / iOS 26 Liquid Glass aesthetic.
pub fn eval_glyph_sdf(ch: char, p: Vec2) -> f32 {
    // Common bold stroke half-thickness (full wall ≈ 0.144 of glyph height) and crisp corner radius.
    let half_w = 0.072f32;
    let corner_r = 0.018f32;

    match ch {
        '0' => {
            // Tall modern Apple rounded stadium with crisp oval counter.
            let outer = sd_rounded_box(p, Vec2::new(0.275, 0.492), 0.232);
            let inner = sd_rounded_box(p, Vec2::new(0.132, 0.348), 0.126);
            outer.max(-inner)
        }
        '1' => {
            // Single clean polygon (vertical stem + angled top-left beak, flat bottom, no foot serif)
            // with uniform corner rounding so there is zero step at the top-left junction.
            sd_polygon(
                p,
                &[
                    Vec2::new(0.010, -0.474),
                    Vec2::new(0.128, -0.474),
                    Vec2::new(0.128, 0.474),
                    Vec2::new(-0.016, 0.474),
                    Vec2::new(-0.016, -0.320),
                    Vec2::new(-0.175, -0.205),
                    Vec2::new(-0.175, -0.332),
                ],
            ) - corner_r
        }
        '2' => {
            // Open upper arch flowing smoothly down a sweeping diagonal into a flush flat rounded base.
            let arch_c = Vec2::new(-0.005, -0.228);
            let arch = sd_arc_centerline(p, arch_c, 0.192, -PI * 0.94, PI * 0.14) - half_w;
            let leg = sd_quad_bezier(
                p,
                Vec2::new(0.184, -0.198),
                Vec2::new(0.155, 0.035),
                Vec2::new(-0.184, 0.418),
            ) - half_w;
            let base = sd_box(p - Vec2::new(0.008, 0.406), Vec2::new(0.244, 0.066)) - corner_r;
            let combined = smin(arch, leg, 0.012).min(base);
            combined.max(p.y - 0.491).max(-0.491 - p.y)
        }
        '3' => {
            // Two balanced open rounded bowls meeting smoothly at a crisp central waist.
            let top_c = Vec2::new(-0.012, -0.248);
            let bot_c = Vec2::new(-0.010, 0.214);
            let top_arc = sd_arc_centerline(p, top_c, 0.172, -PI * 0.86, PI * 0.50) - half_w;
            let bot_arc = sd_arc_centerline(p, bot_c, 0.206, -PI * 0.50, PI * 0.88) - half_w;
            let waist = sd_segment(p, Vec2::new(-0.042, -0.028), Vec2::new(0.022, -0.028))
                - (half_w * 0.76);
            smin(smin(top_arc, waist, 0.014), bot_arc, 0.014)
        }
        '4' => {
            // Vertical right stem + horizontal crossbar + clean angled left diagonal.
            let stem = sd_box(p - Vec2::new(0.118, 0.0), Vec2::new(0.066, 0.474)) - corner_r;
            let bar = sd_box(p - Vec2::new(0.010, 0.175), Vec2::new(0.252, 0.064)) - corner_r;
            let diag = sd_polygon(
                p,
                &[
                    Vec2::new(0.048, -0.474),
                    Vec2::new(0.178, -0.474),
                    Vec2::new(-0.125, 0.195),
                    Vec2::new(-0.242, 0.195),
                    Vec2::new(-0.242, 0.095),
                ],
            ) - corner_r;
            stem.min(bar).min(diag)
        }
        '5' => {
            // Flat top bar + crisp left stem flowing smoothly into a generous lower bowl.
            let top_bar = sd_box(p - Vec2::new(0.006, -0.408), Vec2::new(0.220, 0.066)) - corner_r;
            let left_stem =
                sd_box(p - Vec2::new(-0.148, -0.225), Vec2::new(0.064, 0.215)) - corner_r;
            let bowl_c = Vec2::new(-0.014, 0.198);
            let bowl = sd_arc_centerline(p, bowl_c, 0.220, -PI * 0.72, PI * 0.86) - half_w;
            let bridge = sd_segment(
                p,
                Vec2::new(-0.148, -0.045),
                Vec2::new(-0.085, -0.020),
            ) - (half_w * 0.90);
            smin(top_bar.min(left_stem), smin(bridge, bowl, 0.022), 0.015)
        }
        '6' => {
            // Smooth tall outer curve flowing directly into a crisp balanced lower loop.
            let loop_outer = sd_rounded_box(
                p - Vec2::new(0.0, 0.184),
                Vec2::new(0.268, 0.308),
                0.232,
            );
            let loop_inner = sd_rounded_box(
                p - Vec2::new(0.0, 0.184),
                Vec2::new(0.126, 0.166),
                0.118,
            );
            let lower_loop = loop_outer.max(-loop_inner);

            // Tangent-matched Bezier starting vertically along the left wall of lower_loop (x = -0.196).
            let spine = sd_quad_bezier(
                p,
                Vec2::new(-0.196, 0.190),
                Vec2::new(-0.200, -0.355),
                Vec2::new(0.130, -0.418),
            ) - half_w;
            let merged = smin(lower_loop, spine, 0.018);
            merged.max(-loop_inner)
        }
        '7' => {
            // Single clean silhouette: flat top bar seamlessly meeting the diagonal leg at top-right.
            let top_bar = sd_box(p - Vec2::new(0.002, -0.408), Vec2::new(0.242, 0.066)) - corner_r;
            let leg = sd_polygon(
                p,
                &[
                    Vec2::new(0.105, -0.474),
                    Vec2::new(0.244, -0.474),
                    Vec2::new(0.244, -0.355),
                    Vec2::new(-0.024, 0.474),
                    Vec2::new(-0.164, 0.474),
                    Vec2::new(0.095, -0.342),
                ],
            ) - corner_r;
            top_bar.min(leg)
        }
        '8' => {
            // Two balanced stacked rounded ovals with crisp inner counters.
            let top_o = sd_rounded_box(
                p - Vec2::new(0.0, -0.242),
                Vec2::new(0.246, 0.250),
                0.210,
            );
            let top_i = sd_rounded_box(
                p - Vec2::new(0.0, -0.242),
                Vec2::new(0.110, 0.116),
                0.098,
            );
            let bot_o = sd_rounded_box(
                p - Vec2::new(0.0, 0.212),
                Vec2::new(0.274, 0.280),
                0.232,
            );
            let bot_i = sd_rounded_box(
                p - Vec2::new(0.0, 0.212),
                Vec2::new(0.134, 0.140),
                0.122,
            );
            let outer = smin(top_o, bot_o, 0.035);
            outer.max(-top_i).max(-bot_i)
        }
        '9' => {
            // Exact typographic 180-degree inversion of 6.
            eval_glyph_sdf('6', Vec2::new(-p.x, -p.y))
        }
        ':' => {
            // Two crisp round glass colon dots matching photo-1.jpg.
            let top_dot = sd_circle(p, Vec2::new(0.0, -0.175), 0.072);
            let bot_dot = sd_circle(p, Vec2::new(0.0, 0.175), 0.072);
            top_dot.min(bot_dot)
        }
        _ => 1.0,
    }
}

/// Evaluates the combined Liquid Glass SDF across an entire time string (e.g. `"12:00"`),
/// returning `(width_units, glyph_centers_and_chars)`.
fn layout_glyph_string(text: &str) -> (f32, Vec<(char, f32, f32)>) {
    let gap = 0.055f32;
    let chars: Vec<char> = text.chars().collect();
    let mut total_w = 0.0f32;
    let mut items = Vec::with_capacity(chars.len());
    for (i, &ch) in chars.iter().enumerate() {
        let adv = glyph_advance(ch);
        let cx = total_w + adv * 0.5;
        items.push((ch, cx, adv));
        total_w += adv;
        if i + 1 < chars.len() {
            let next = chars[i + 1];
            let pair_gap = if ch == ':' || next == ':' {
                gap * 0.55
            } else if ch == '1' || next == '1' {
                gap * 0.72
            } else {
                gap
            };
            total_w += pair_gap;
        }
    }
    (total_w, items)
}

/// Rasterizes the Liquid Glass clock digits (`"12:00"`, etc.) into an anti-aliased RGBA
/// `ColorImage` with translucent frosted glass body, inner optical bevel, crisp hairline
/// rim outline on outer & inner contours, and soft ambient drop shadow.
pub fn render_liquid_glass_digits_image(
    text: &str,
    digit_height_px: usize,
    light_mode: bool,
) -> ColorImage {
    let h_px = digit_height_px.clamp(48, 340);
    let pad = (h_px as f32 * 0.14).ceil() as usize;
    let (total_w_units, items) = layout_glyph_string(text);
    let content_w_px = (total_w_units * h_px as f32).ceil().max(16.0) as usize;
    let img_w = content_w_px + pad * 2;
    let img_h = h_px + pad * 2;

    let inv_h = 1.0 / h_px as f32;
    let pad_f = pad as f32;
    let h_f = h_px as f32;

    let mut pixels = vec![Color32::TRANSPARENT; img_w * img_h];

    // Precompute per-glyph pixel bounding boxes for fast evaluation (< 1.5 ms for 540x210).
    let shadow_margin_u = 10.0 * inv_h;
    let glyph_boxes: Vec<(char, f32, usize, usize)> = items
        .iter()
        .map(|&(ch, cx, adv)| {
            let min_u = cx - adv * 0.5 - shadow_margin_u - 0.10;
            let max_u = cx + adv * 0.5 + shadow_margin_u + 0.10;
            let x0 = ((min_u * h_f + pad_f).floor().max(0.0) as usize).min(img_w);
            let x1 = ((max_u * h_f + pad_f).ceil().max(0.0) as usize).min(img_w);
            (ch, cx, x0, x1)
        })
        .collect();

    // Rim & bevel parameters in physical pixels (delicate crisp 1.1px rim matching photo-1.jpg).
    let rim_half_px = (h_f * 0.0052).clamp(0.60, 1.15);
    let bevel_px = (h_f * 0.020).clamp(2.0, 4.8);
    let shadow_px = (h_f * 0.032).clamp(2.5, 7.5);
    let eps_u = inv_h;

    for py in 0..img_h {
        let ny_global = (py as f32 + 0.5 - pad_f) * inv_h - 0.5;
        if ny_global.abs() > 0.5 + shadow_margin_u + 0.05 {
            continue;
        }
        let v_grad = (ny_global + 0.5).clamp(0.0, 1.0); // 0 at top, 1 at bottom
        let row_offset = py * img_w;

        for &(ch, cx, x0, x1) in &glyph_boxes {
            for px in x0..x1 {
                let gx = (px as f32 + 0.5 - pad_f) * inv_h - cx;
                let p = Vec2::new(gx, ny_global);
                let d_u = eval_glyph_sdf(ch, p);
                let d_px = d_u * h_f;
                if d_px > shadow_px + 2.0 {
                    continue;
                }

                // 1. Subtle neutral ambient shadow outside contour (gentle depth on any wallpaper).
                let shadow_a = if d_px > -0.5 && d_px < shadow_px {
                    let s = ((d_px + 0.5) / shadow_px).clamp(0.0, 1.0);
                    let falloff = (1.0 - s) * (1.0 - s);
                    let peak = if light_mode { 0.06 } else { 0.22 };
                    peak * falloff
                } else {
                    0.0
                };

                // 2. Frosted translucent Liquid Glass body fill (d_px <= 0, AA over 1px).
                let fill_cov = (0.5 - d_px).clamp(0.0, 1.0);

                // 3. Delicate crisp hairline contour rim (outer + inner holes simultaneously).
                let rim_cov =
                    (1.0 - (d_px.abs() - rim_half_px + 0.5).clamp(0.0, 1.0)).clamp(0.0, 1.0);

                // 4. Directional optical glass inner bevel highlight near contour.
                let mut bevel_boost = 0.0f32;
                if fill_cov > 0.01 && d_px > -bevel_px {
                    let dx = eval_glyph_sdf(ch, p + Vec2::new(eps_u, 0.0)) - d_u;
                    let dy = eval_glyph_sdf(ch, p + Vec2::new(0.0, eps_u)) - d_u;
                    let len = (dx * dx + dy * dy).sqrt().max(1e-5);
                    let nx = dx / len;
                    let ny = dy / len;
                    // Studio top-left light source matching Winux Liquid Glass optics.
                    let light_dot = (-nx * 0.48 - ny * 0.88).clamp(0.0, 1.0);
                    let edge_t = (1.0 - (-d_px / bevel_px).clamp(0.0, 1.0)).powf(1.6);
                    bevel_boost = edge_t * (0.28 + 0.72 * light_dot);
                }

                // Compose layers in premultiplied float RGBA.
                let mut r = 0.0f32;
                let mut g = 0.0f32;
                let mut b = 0.0f32;
                let mut a = 0.0f32;

                // Layer A: Soft ambient shadow
                if shadow_a > 0.002 {
                    let sr = 18.0 / 255.0;
                    let sg = 24.0 / 255.0;
                    let sb = 36.0 / 255.0;
                    r = sr * shadow_a;
                    g = sg * shadow_a;
                    b = sb * shadow_a;
                    a = shadow_a;
                }

                // Layer B: Airy frosted Liquid Glass translucent white body (matches photo-1.jpg)
                if fill_cov > 0.002 {
                    let body_alpha = if light_mode {
                        (0.76 - 0.12 * v_grad + 0.16 * bevel_boost).clamp(0.0, 0.92) * fill_cov
                    } else {
                        (0.36 - 0.08 * v_grad + 0.24 * bevel_boost).clamp(0.0, 0.78) * fill_cov
                    };
                    let br = 1.0;
                    let bg = 1.0;
                    let bb = 1.0;
                    let inv_ba = 1.0 - body_alpha;
                    r = br * body_alpha + r * inv_ba;
                    g = bg * body_alpha + g * inv_ba;
                    b = bb * body_alpha + b * inv_ba;
                    a = body_alpha + a * inv_ba;
                }

                // Layer C: Razor-sharp hairline glass outline (matching photo-1.jpg contour)
                if rim_cov > 0.002 {
                    let (rr, rg, rb, rim_a) = if light_mode {
                        // Delicate silver-graphite hairline readable over bright misty skies.
                        (165.0 / 255.0, 170.0 / 255.0, 178.0 / 255.0, 0.56 * rim_cov)
                    } else {
                        // Luminous frosted crystal rim readable on dark & medium wallpapers.
                        (0.95, 0.97, 1.0, 0.78 * rim_cov)
                    };
                    let inv_ra = 1.0 - rim_a;
                    r = rr * rim_a + r * inv_ra;
                    g = rg * rim_a + g * inv_ra;
                    b = rb * rim_a + b * inv_ra;
                    a = rim_a + a * inv_ra;
                }

                if a > 0.002 {
                    let existing = pixels[row_offset + px];
                    let nr = (r / a).clamp(0.0, 1.0);
                    let ng = (g / a).clamp(0.0, 1.0);
                    let nb = (b / a).clamp(0.0, 1.0);
                    let na = a.clamp(0.0, 1.0);
                    let out_col = Color32::from_rgba_unmultiplied(
                        (nr * 255.0).round() as u8,
                        (ng * 255.0).round() as u8,
                        (nb * 255.0).round() as u8,
                        (na * 255.0).round() as u8,
                    );
                    if existing == Color32::TRANSPARENT || out_col.a() > existing.a() {
                        pixels[row_offset + px] = out_col;
                    }
                }
            }
        }
    }

    ColorImage::new([img_w, img_h], pixels)
}

#[derive(Default)]
pub struct DesktopClockRuntimeState {
    last_geom: Option<(f32, f32, f32, f32)>,
    last_visible: Option<bool>,
    last_passthrough: Option<bool>,
    cached_key: Option<(String, usize, bool)>,
    cached_tex: Option<TextureHandle>,
    pub motion: MotionEngine,
    pub morph_t: f32,
}

impl DesktopClockRuntimeState {
    pub fn reset(&mut self) {
        self.last_geom = None;
        self.last_visible = None;
        self.last_passthrough = None;
        self.morph_t = 0.0;
    }

    /// Advances the smooth morph spring toward `target_desktop_empty` (`1.0` on empty desktop,
    /// `0.0` when windows are open or fullscreen) and returns the current `morph_t ∈ [0.0, 1.0]`.
    pub fn step_morph(&mut self, ctx: &egui::Context, target_active: bool) -> f32 {
        self.motion.begin_frame(ctx);
        let target = if target_active { 1.0 } else { 0.0 };
        let id = egui::Id::unique("winux_desktop_clock_morph");
        let val = self
            .motion
            .spring_from(id, target, self.morph_t, SpringSpec::GENTLE)
            .clamp(0.0, 1.0);
        self.morph_t = val;
        self.motion.end_frame(ctx);
        val
    }
}

/// Computes the logical viewport rect `(x, y, w, h)` for the Desktop Liquid Glass Clock
/// spanning smoothly from the Linux Bar's clock origin to the upper-center lockscreen area.
pub fn compute_desktop_clock_viewport_rect(
    screen_size: (f32, f32),
    top_bar_cfg: &TopBarConfig,
) -> (f32, f32, f32, f32) {
    let sw = screen_size.0.max(640.0);
    let sh = screen_size.1.max(360.0);
    let has_seconds = top_bar_cfg.clock_show_seconds;
    let w = if has_seconds {
        (sw * 0.62).clamp(440.0, 860.0)
    } else {
        (sw * 0.48).clamp(360.0, 680.0)
    }
    .min(sw - 32.0);
    let h = (sh * 0.38).clamp(220.0, 360.0).min(sh - 32.0);
    let x = ((sw - w) * 0.5).max(8.0);
    let y = if top_bar_cfg.position == "bottom" {
        (sh * 0.12).clamp(24.0, (sh - h - 24.0).max(16.0))
    } else {
        // Start right at the top edge so the clock can smoothly glide downward from the Top Bar.
        4.0
    };
    (x, y, w, h)
}

/// Paints the morphing Liquid Glass Desktop Clock inside `rect` at progress `morph_t ∈ [0, 1]`.
/// Extracted for deterministic unit testing and visual verification.
#[allow(clippy::too_many_arguments)]
pub fn paint_desktop_clock_contents(
    ui: &mut egui::Ui,
    rect: Rect,
    cfg: &TopBarConfig,
    time_text: &str,
    ampm: Option<&str>,
    date_text: &str,
    theme_mode: ThemeMode,
    morph_t: f32,
    runtime: &mut DesktopClockRuntimeState,
) {
    let t = morph_t.clamp(0.0, 1.0);
    if t <= 0.004 {
        return;
    }

    let eased = ease_in_out_cubic(t);
    let fade_in = ((t - 0.06) / 0.46).clamp(0.0, 1.0);
    let fade = ease_in_out_cubic(fade_in);
    if fade <= 0.004 {
        return;
    }

    let light_mode = theme_mode.is_light();
    let base_digit_h = if cfg.clock_show_seconds {
        (rect.height() * 0.46).clamp(72.0, 152.0)
    } else {
        (rect.height() * 0.58).clamp(92.0, 198.0)
    };
    let ppp = ui.ctx().pixels_per_point().clamp(1.0, 2.5);
    let tex_digit_h = ((base_digit_h * ppp).round() as usize).clamp(72, 320);

    let cache_key = (time_text.to_string(), tex_digit_h, light_mode);
    if runtime.cached_key.as_ref() != Some(&cache_key) || runtime.cached_tex.is_none() {
        let img = render_liquid_glass_digits_image(time_text, tex_digit_h, light_mode);
        let tex = ui.ctx().load_texture(
            "winux_desktop_liquid_glass_clock",
            img,
            TextureOptions::LINEAR,
        );
        runtime.cached_tex = Some(tex);
        runtime.cached_key = Some(cache_key);
    }

    let Some(tex) = &runtime.cached_tex else {
        return;
    };

    let tex_size_px = tex.resolution_vec2();
    let full_size = tex_size_px / ppp;
    // Clamp width to fit cleanly inside viewport with margin.
    let width_fit = ((rect.width() - 28.0).max(120.0) / full_size.x.max(1.0)).min(1.0);
    let target_size = full_size * width_fit;

    // Smooth morph trajectory: glides out from the Linux Bar's clock center and scales up smoothly.
    let scale = 0.24 + 0.76 * eased;
    let draw_size = target_size * scale;

    let start_y = if cfg.position == "bottom" {
        rect.bottom() - 22.0
    } else {
        rect.top() + (cfg.margin_y.clamp(0, 24) as f32) + (cfg.height.clamp(28, 44) as f32) * 0.5
    };
    let target_center_y = rect.top() + rect.height() * 0.62;
    let center_y = start_y + (target_center_y - start_y) * eased;
    let center = Pos2::new(rect.center().x, center_y);

    let digit_rect = Rect::from_center_size(center, draw_size);
    let painter = ui.painter();

    // 1. Date header above the giant clock ("Vie 1 de ene"), matching photo-1.jpg typography.
    if cfg.clock_show_date && !date_text.is_empty() {
        let date_t = ((t - 0.16) / 0.54).clamp(0.0, 1.0);
        let date_alpha = ease_in_out_cubic(date_t);
        if date_alpha > 0.01 {
            let date_font_sz = (base_digit_h * 0.165 * width_fit).clamp(16.0, 27.0)
                * (0.72 + 0.28 * date_alpha);
            let date_gap = (base_digit_h * 0.045).clamp(4.0, 12.0);
            let raw_date_y = digit_rect.top() - date_gap - (1.0 - date_alpha) * 8.0;
            let date_pos = Pos2::new(center.x, raw_date_y.max(rect.top() + date_font_sz + 4.0));
            let font = FontId::proportional(date_font_sz);

            // Soft neutral backdrop halo so the bold date reads effortlessly on any wallpaper.
            let shadow_col = if light_mode {
                Color32::from_rgba_unmultiplied(255, 255, 255, (125.0 * date_alpha).round() as u8)
            } else {
                Color32::from_rgba_unmultiplied(8, 12, 20, (145.0 * date_alpha).round() as u8)
            };
            painter.text(
                date_pos + Vec2::new(0.0, 1.4),
                Align2::CENTER_BOTTOM,
                date_text,
                font.clone(),
                shadow_col,
            );

            let date_ink = if light_mode {
                // Refined smoky charcoal matching photo-1.jpg's "Vie 1 de ene".
                multiply_alpha(Color32::from_rgb(0x52, 0x57, 0x60), date_alpha * 0.92)
            } else {
                multiply_alpha(Color32::from_rgb(0xf4, 0xf6, 0xfb), date_alpha * 0.95)
            };

            // Crisp subpixel synthetic bold so embedded Regular sans renders with true bold weight.
            for offset in [
                Vec2::new(-0.45, 0.0),
                Vec2::new(0.45, 0.0),
                Vec2::new(0.0, -0.30),
                Vec2::new(0.0, 0.30),
                Vec2::ZERO,
            ] {
                painter.text(
                    date_pos + offset,
                    Align2::CENTER_BOTTOM,
                    date_text,
                    font.clone(),
                    date_ink,
                );
            }
        }
    }

    // 2. Giant Liquid Glass digits texture (1 textured quad, < 0.1ms/frame during 60 FPS morph!).
    let tint = Color32::from_rgba_unmultiplied(255, 255, 255, (255.0 * fade).round() as u8);
    painter.image(
        tex.id(),
        digit_rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        tint,
    );

    // 3. Optional subtle glass AM/PM badge when 12h format is selected.
    if let Some(suf) = ampm {
        let suf_alpha = fade * 0.86;
        let suf_font = FontId::proportional((base_digit_h * 0.115 * scale).clamp(10.0, 18.0));
        let suf_pos = Pos2::new(
            (digit_rect.right() + 4.0).min(rect.right() - 18.0),
            digit_rect.bottom() - draw_size.y * 0.16,
        );
        let suf_col = if light_mode {
            multiply_alpha(Color32::from_rgb(0x52, 0x57, 0x60), suf_alpha)
        } else {
            multiply_alpha(Color32::from_rgb(0xf2, 0xf5, 0xfc), suf_alpha)
        };
        painter.text(suf_pos, Align2::LEFT_BOTTOM, suf, suf_font, suf_col);
    }
}

/// Renders the transparent, click-through Desktop Liquid Glass Clock viewport.
/// Returns `true` when the viewport is currently visible (for chrome stripping / z-order).
#[allow(clippy::too_many_arguments)]
pub fn show_desktop_clock(
    ctx: &egui::Context,
    top_bar_cfg: &TopBarConfig,
    screen_size: (f32, f32),
    theme_mode: ThemeMode,
    morph_t: f32,
    runtime: &mut DesktopClockRuntimeState,
) -> bool {
    let visible = morph_t > 0.004;
    if !visible && runtime.last_visible != Some(true) {
        return false;
    }

    let geom = compute_desktop_clock_viewport_rect(screen_size, top_bar_cfg);
    let (x, y, w, h) = geom;
    let (time_text, ampm) = format_desktop_time_now(top_bar_cfg);
    let date_text = format_desktop_date_now();

    let builder = ViewportBuilder::default()
        .with_title(DESKTOP_CLOCK_TITLE)
        .with_decorations(false)
        .with_transparent(true)
        .with_taskbar(false)
        .with_resizable(false)
        .with_mouse_passthrough(true)
        .with_window_level(WindowLevel::Normal)
        .with_position([x, y])
        .with_inner_size([w, h]);

    ctx.show_viewport_immediate(viewport_id(), builder, |ui, _class| {
        if runtime.last_visible != Some(visible) {
            ui.ctx().send_viewport_cmd(ViewportCommand::Visible(visible));
            runtime.last_visible = Some(visible);
        }
        if runtime.last_passthrough != Some(true) {
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::MousePassthrough(true));
            runtime.last_passthrough = Some(true);
        }

        let geom_changed = runtime.last_geom.is_none_or(|prev| {
            (prev.0 - x).abs() > 0.5
                || (prev.1 - y).abs() > 0.5
                || (prev.2 - w).abs() > 0.5
                || (prev.3 - h).abs() > 0.5
        });
        if geom_changed {
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::OuterPosition(egui::pos2(x, y)));
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(w, h)));
            runtime.last_geom = Some(geom);
        }

        if visible {
            egui::CentralPanel::default()
                .frame(Frame::NONE.inner_margin(Margin::ZERO))
                .show(ui, |ui| {
                    let rect = ui.max_rect();
                    paint_desktop_clock_contents(
                        ui,
                        rect,
                        top_bar_cfg,
                        &time_text,
                        ampm,
                        &date_text,
                        theme_mode,
                        morph_t,
                        runtime,
                    );
                });
        }
    });

    visible
}
