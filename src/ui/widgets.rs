use crate::config::{PresetMeta, TaskbarConfig};
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::motion::{
    ease_out_cubic, EntranceAnim, MotionEngine, PerfTier, SpringSpec, UiQualityMode,
};
use crate::ui::theme::{
    color32_to_hex, hex_to_color32, lerp_color, multiply_alpha, scale_color, tint_glass,
    with_alpha, DANGER_RED, GLASS_BORDER, GLASS_CARD_FILL, SUCCESS_GREEN, ThemeMode, ThemePalette,
};
use eframe::egui::epaint::{Mesh, RectShape, Shape};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Frame, Key, Layout, Margin, Pos2, Rect,
    Response, Sense, Shadow, Stroke, StrokeKind, TextureId, Ui, Vec2,
};
use std::f32::consts::FRAC_PI_2;
use std::time::Instant;

/// Parameters for painting a Liquid Glass surface tuned for Modo Oscuro or Modo Claro.
pub struct GlassSurfaceSpec {
    pub fill: Color32,
    pub border: Color32,
    pub border_width: f32,
    pub radius: u8,
    pub specular_alpha: u8,
    pub glow_color: Option<Color32>,
    pub glow_alpha: u8,
    pub glow_blur: f32,
}

impl Default for GlassSurfaceSpec {
    fn default() -> Self {
        Self {
            fill: GLASS_CARD_FILL,
            border: GLASS_BORDER,
            border_width: 1.0,
            radius: 14,
            specular_alpha: 150,
            glow_color: None,
            glow_alpha: 20,
            glow_blur: 6.0,
        }
    }
}

/// Samples a rounded rectangle perimeter clockwise with exact outward unit normals.
fn rounded_rect_perimeter(rect: Rect, radius: f32, corner_steps: usize) -> Vec<(Pos2, Vec2)> {
    let w = rect.width();
    let h = rect.height();
    let r = radius.min(w * 0.5).min(h * 0.5).max(0.0);
    let steps = corner_steps.max(1);
    let mut pts = Vec::with_capacity(4 * (steps + 1));

    let corners = [
        (
            Pos2::new(rect.left() + r, rect.top() + r),
            std::f32::consts::PI,
        ),
        (
            Pos2::new(rect.right() - r, rect.top() + r),
            3.0 * FRAC_PI_2,
        ),
        (Pos2::new(rect.right() - r, rect.bottom() - r), 0.0),
        (Pos2::new(rect.left() + r, rect.bottom() - r), FRAC_PI_2),
    ];

    for (center, start_angle) in corners {
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let a = start_angle + t * FRAC_PI_2;
            let nx = a.cos();
            let ny = a.sin();
            let p = Pos2::new(center.x + nx * r, center.y + ny * r);
            pts.push((p, Vec2::new(nx, ny)));
        }
    }
    pts
}

/// Builds draw shapes for a themed Liquid Glass surface (Dark or Light).
pub fn build_themed_glass_shapes(
    rect: Rect,
    spec: GlassSurfaceSpec,
    theme: ThemeMode,
    perf_tier: PerfTier,
) -> Vec<Shape> {
    if rect.width() < 4.0 || rect.height() < 4.0 {
        return Vec::new();
    }
    let cr = CornerRadius::same(spec.radius);
    let base_stroke = if spec.border_width > 0.0 && spec.border.a() > 0 {
        Stroke::new(spec.border_width, spec.border)
    } else {
        Stroke::NONE
    };
    let is_light = theme.is_light();

    let mut shapes = Vec::with_capacity(4);
    let min_dim = rect.width().min(rect.height());
    let radius_f = (spec.radius as f32).min(min_dim * 0.5);
    let corner_steps = if perf_tier == PerfTier::Full { 5 } else { 3 };

    // 1. Soft floating ambient drop shadow.
    if spec.glow_blur > 0.5 && perf_tier == PerfTier::Full {
        let shadow_off = (spec.glow_blur * 0.42).round().clamp(2.0, 12.0) as i8;
        let shadow_blur = spec.glow_blur.round().clamp(6.0, 28.0) as u8;
        let raw_alpha = (spec.glow_blur * 4.2).clamp(24.0, 108.0);
        let shadow = Shadow {
            offset: [0, shadow_off],
            blur: shadow_blur,
            spread: 0,
            color: if is_light {
                Color32::from_rgba_unmultiplied(15, 23, 42, (raw_alpha * 0.30).round() as u8)
            } else {
                Color32::from_rgba_unmultiplied(3, 7, 18, raw_alpha.round() as u8)
            },
        };
        shapes.push(Shape::from(shadow.as_shape(rect, cr)));
    }

    // 2. Frosted translucent crystal body + hairline border.
    shapes.push(Shape::from(RectShape::new(
        rect,
        cr,
        spec.fill,
        base_stroke,
        StrokeKind::Inside,
    )));

    // 3. Inner volumetric glass glaze (single convex fan Mesh).
    if spec.glow_alpha > 0 && rect.width() >= 10.0 && rect.height() >= 10.0 {
        let glaze_rect = rect.shrink(1.0);
        let glaze_r = (radius_f - 1.0).max(0.0);
        let perim = rounded_rect_perimeter(glaze_rect, glaze_r, corner_steps);
        let n_pts = perim.len();
        if n_pts >= 4 {
            let mut mesh = Mesh::default();
            let center_a = if is_light {
                spec.glow_alpha / 3
            } else {
                spec.glow_alpha / 4
            };
            mesh.colored_vertex(
                glaze_rect.center(),
                Color32::from_rgba_unmultiplied(255, 255, 255, center_a),
            );

            let light_dir = Vec2::new(-0.66, -0.75);
            let tint = spec.glow_color.unwrap_or(Color32::from_rgb(56, 130, 246));

            for &(pos, normal) in &perim {
                let ndl = normal.dot(light_dir);
                let col = if ndl > 0.0 {
                    let boost = if is_light { 1.15 } else { 1.0 };
                    let a = (spec.glow_alpha as f32 * ndl * boost)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                    Color32::from_rgba_unmultiplied(255, 255, 255, a)
                } else {
                    let depth = (-ndl).clamp(0.0, 1.0);
                    let factor = if is_light { 0.24 } else { 0.55 };
                    let a = (spec.glow_alpha as f32 * factor * depth)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                    if spec.glow_color.is_some() {
                        if is_light {
                            Color32::from_rgba_unmultiplied(
                                (tint.r() as f32 * 0.5 + 110.0).min(255.0) as u8,
                                (tint.g() as f32 * 0.5 + 115.0).min(255.0) as u8,
                                (tint.b() as f32 * 0.5 + 125.0).min(255.0) as u8,
                                a,
                            )
                        } else {
                            Color32::from_rgba_unmultiplied(
                                (tint.r() as f32 * 0.45 + 10.0) as u8,
                                (tint.g() as f32 * 0.45 + 14.0) as u8,
                                (tint.b() as f32 * 0.45 + 26.0) as u8,
                                a,
                            )
                        }
                    } else if is_light {
                        Color32::from_rgba_unmultiplied(148, 163, 184, a)
                    } else {
                        Color32::from_rgba_unmultiplied(8, 12, 24, a)
                    }
                };
                mesh.colored_vertex(pos, col);
            }

            for i in 0..n_pts {
                let next = (i + 1) % n_pts;
                mesh.indices.push(0);
                mesh.indices.push((i + 1) as u32);
                mesh.indices.push((next + 1) as u32);
            }
            shapes.push(Shape::mesh(mesh));
        }
    }

    // 4. Curved directional Liquid Glass dual-arc specular rim + inner caustic band.
    if spec.specular_alpha > 0 && rect.width() >= 8.0 && rect.height() >= 8.0 {
        let perim = rounded_rect_perimeter(rect, radius_f, corner_steps);
        let n_pts = perim.len();
        if n_pts >= 4 {
            let outer_w = 1.45f32.min(min_dim * 0.12).max(0.75);
            let inner_w = (radius_f * 0.44)
                .clamp(3.0, 7.0)
                .min(min_dim * 0.24)
                .max(outer_w + 0.5);
            let clamp_box = rect.shrink(0.5);
            let clamp_pos = |p: Pos2| {
                Pos2::new(
                    p.x.clamp(clamp_box.left(), clamp_box.right()),
                    p.y.clamp(clamp_box.top(), clamp_box.bottom()),
                )
            };

            let spec_f = spec.specular_alpha as f32 * if is_light { 1.05 } else { 1.0 };
            let primary_dir = Vec2::new(-0.64, -0.77);
            let counter_dir = Vec2::new(0.64, 0.77);
            let prism_tr_dir = Vec2::new(0.72, -0.69);
            let prism_bl_dir = Vec2::new(-0.72, 0.69);
            let do_prism = perf_tier == PerfTier::Full && spec.glow_color.is_some();
            let bl_tint = spec
                .glow_color
                .map(|c| lerp_color(c, Color32::from_rgb(196, 181, 253), 0.55))
                .unwrap_or(Color32::from_rgb(196, 181, 253));

            let mut mesh = Mesh::default();
            mesh.vertices.reserve(n_pts * 3);
            mesh.indices.reserve(n_pts * 12);

            for &(pos, normal) in &perim {
                let p1 = normal.dot(primary_dir).max(0.0).powf(2.0);
                let p2 = normal.dot(counter_dir).max(0.0).powf(2.4) * 0.78;
                let rim_intensity = (0.14 + p1 + p2).clamp(0.0, 1.0);
                let rim_alpha = (spec_f * rim_intensity).round().clamp(0.0, 255.0) as u8;

                let (mut rr, mut rg, mut rb) = (255.0f32, 255.0f32, 255.0f32);
                if do_prism && !is_light {
                    let tr_w = normal.dot(prism_tr_dir).max(0.0).powf(1.8) * 0.55;
                    let bl_w = normal.dot(prism_bl_dir).max(0.0).powf(1.8) * 0.42;
                    rr = rr * (1.0 - tr_w) + 125.0 * tr_w;
                    rg = rg * (1.0 - tr_w) + 211.0 * tr_w;
                    rb = rb * (1.0 - tr_w) + 252.0 * tr_w;

                    rr = rr * (1.0 - bl_w) + bl_tint.r() as f32 * bl_w;
                    rg = rg * (1.0 - bl_w) + bl_tint.g() as f32 * bl_w;
                    rb = rb * (1.0 - bl_w) + bl_tint.b() as f32 * bl_w;
                }
                let rim_r = rr.round().clamp(0.0, 255.0) as u8;
                let rim_g = rg.round().clamp(0.0, 255.0) as u8;
                let rim_b = rb.round().clamp(0.0, 255.0) as u8;

                let outer_col = Color32::from_rgba_unmultiplied(rim_r, rim_g, rim_b, rim_alpha);
                let mid_alpha = (spec_f * 0.24 * rim_intensity).round().clamp(0.0, 255.0) as u8;
                let mid_col = Color32::from_rgba_unmultiplied(rim_r, rim_g, rim_b, mid_alpha);
                let inner_col = Color32::from_rgba_unmultiplied(rim_r, rim_g, rim_b, 0);

                mesh.colored_vertex(clamp_pos(pos), outer_col);
                mesh.colored_vertex(clamp_pos(pos - normal * outer_w), mid_col);
                mesh.colored_vertex(clamp_pos(pos - normal * inner_w), inner_col);
            }

            for i in 0..n_pts {
                let next = (i + 1) % n_pts;
                let a0 = (i * 3) as u32;
                let a1 = a0 + 1;
                let a2 = a0 + 2;
                let b0 = (next * 3) as u32;
                let b1 = b0 + 1;
                let b2 = b0 + 2;

                mesh.indices.extend_from_slice(&[a0, b0, b1, a0, b1, a1]);
                mesh.indices.extend_from_slice(&[a1, b1, b2, a1, b2, a2]);
            }
            shapes.push(Shape::mesh(mesh));
        }
    }

    shapes
}

/// Builds draw shapes for a Liquid Glass surface (Quality Mode) or a single flat `RectShape` (legacy compat).
pub fn build_glass_surface_shapes(
    rect: Rect,
    spec: GlassSurfaceSpec,
    mode: UiQualityMode,
    perf_tier: PerfTier,
) -> Vec<Shape> {
    if rect.width() < 4.0 || rect.height() < 4.0 {
        return Vec::new();
    }
    if !mode.is_quality() {
        let cr = CornerRadius::same(spec.radius);
        let base_stroke = if spec.border_width > 0.0 && spec.border.a() > 0 {
            Stroke::new(spec.border_width, spec.border)
        } else {
            Stroke::NONE
        };
        return vec![Shape::from(RectShape::new(
            rect,
            cr,
            spec.fill,
            base_stroke,
            StrokeKind::Inside,
        ))];
    }
    build_themed_glass_shapes(rect, spec, ThemeMode::Dark, perf_tier)
}

pub fn paint_themed_glass_surface(
    painter: &egui::Painter,
    rect: Rect,
    spec: GlassSurfaceSpec,
    theme: ThemeMode,
    perf_tier: PerfTier,
) {
    for shape in build_themed_glass_shapes(rect, spec, theme, perf_tier) {
        painter.add(shape);
    }
}

/// Paints a Liquid Glass surface (legacy compatibility wrapper).
pub fn paint_glass_surface(
    painter: &egui::Painter,
    rect: Rect,
    spec: GlassSurfaceSpec,
    mode: UiQualityMode,
    perf_tier: PerfTier,
) {
    for shape in build_glass_surface_shapes(rect, spec, mode, perf_tier) {
        painter.add(shape);
    }
}

#[inline]
fn active_palette(ui: &Ui) -> ThemePalette {
    let mode = if ui.visuals().dark_mode {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    ThemePalette::for_mode(mode)
}

pub fn page_header(ui: &mut Ui, title: &str, subtitle: &str, entrance: EntranceAnim) {
    let pal = active_palette(ui);
    if entrance.offset_y.abs() > 0.05 {
        ui.add_space(entrance.offset_y.max(0.0));
    }
    ui.scope(|ui| {
        ui.set_opacity(entrance.alpha);
        ui.label(
            egui::RichText::new(title)
                .size(23.5)
                .strong()
                .color(pal.text_primary),
        );
        ui.add_space(2.0);
        ui.label(
            egui::RichText::new(subtitle)
                .size(12.8)
                .color(pal.text_muted),
        );
    });
    ui.add_space(12.0);
}

/// Clean uppercase section label with generous breathing room.
pub fn section_label(ui: &mut Ui, text_upper: &str) {
    let pal = active_palette(ui);
    ui.add_space(14.0);
    ui.label(
        egui::RichText::new(text_upper)
            .size(10.5)
            .strong()
            .color(pal.text_muted),
    );
    ui.add_space(6.0);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonTone {
    Primary,
    Glass,
    Danger,
    Subtle,
}

pub struct ButtonSpec<'a> {
    pub label: &'a str,
    pub icon: Option<Icon>,
    pub tone: ButtonTone,
    pub accent: Color32,
    pub min_height: f32,
    pub full_width: bool,
    pub radius: u8,
}

impl<'a> ButtonSpec<'a> {
    pub fn new(label: &'a str, tone: ButtonTone, accent: Color32) -> Self {
        Self {
            label,
            icon: None,
            tone,
            accent,
            min_height: 34.0,
            full_width: false,
            radius: 12,
        }
    }

    pub fn with_icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
}

/// Tactile Liquid Glass capsule button with Apple `0.97` scale press feedback,
/// soft click ripple, animated icon lift, and Dark/Light theme adaptation.
pub fn apple_button(ui: &mut Ui, motion: &mut MotionEngine, spec: ButtonSpec<'_>) -> Response {
    let font = FontId::proportional(12.6);
    let icon_sz = 14.0f32;
    let icon_gap = 7.0f32;
    let galley = ui
        .painter()
        .layout_no_wrap(spec.label.to_string(), font, Color32::WHITE);
    let content_w = if spec.icon.is_some() {
        icon_sz + icon_gap + galley.size().x
    } else {
        galley.size().x
    };
    let desired_w = if spec.full_width {
        ui.available_width().max(60.0)
    } else {
        (content_w + 28.0)
            .max(82.0)
            .min(ui.available_width().max(82.0))
    };
    let desired = Vec2::new(desired_w, spec.min_height);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());

    if ui.is_rect_visible(rect) {
        let theme = motion.theme_mode();
        let pal = motion.palette();
        let is_light = theme.is_light();
        let anim = motion.press_hover(
            response.id,
            response.hovered(),
            response.is_pointer_button_down_on(),
            response.clicked(),
        );
        let draw_rect = rect.scale_from_center(anim.scale);

        let (base_fill, hover_fill, base_border, hover_border, text_col, spec_a, glow_a, blur, glow_col) =
            match spec.tone {
                ButtonTone::Primary => (
                    with_alpha(spec.accent, 232),
                    scale_color(spec.accent, if is_light { 0.92 } else { 1.12 }),
                    Color32::TRANSPARENT,
                    Color32::TRANSPARENT,
                    Color32::WHITE,
                    190u8,
                    36u8,
                    11.0f32,
                    Some(spec.accent),
                ),
                ButtonTone::Glass => (
                    pal.control_fill,
                    pal.control_hover,
                    pal.border,
                    pal.border_hover,
                    pal.text_primary,
                    (175.0 + 55.0 * anim.hover).round() as u8,
                    (26.0 + 16.0 * anim.hover).round() as u8,
                    8.0 + 5.0 * anim.hover,
                    Some(spec.accent),
                ),
                ButtonTone::Danger => (
                    with_alpha(DANGER_RED, if is_light { 26 } else { 34 }),
                    with_alpha(DANGER_RED, if is_light { 44 } else { 58 }),
                    with_alpha(DANGER_RED, if is_light { 112 } else { 96 }),
                    with_alpha(DANGER_RED, 175),
                    pal.danger_text,
                    150u8,
                    22u8,
                    7.0f32,
                    Some(DANGER_RED),
                ),
                ButtonTone::Subtle => (
                    Color32::TRANSPARENT,
                    pal.hover_tint,
                    Color32::TRANSPARENT,
                    pal.border,
                    pal.text_muted,
                    (90.0 * anim.hover).round() as u8,
                    (14.0 * anim.hover).round() as u8,
                    0.0f32,
                    None,
                ),
            };

        let mut fill = lerp_color(base_fill, hover_fill, anim.hover);
        if anim.press > 0.01 {
            let press_tint = if is_light {
                Color32::from_rgb(15, 23, 42)
            } else {
                Color32::BLACK
            };
            fill = lerp_color(fill, with_alpha(press_tint, fill.a()), anim.press * 0.12);
        }
        if anim.click_flash > 0.01 {
            fill = lerp_color(
                fill,
                with_alpha(Color32::WHITE, fill.a().max(185)),
                anim.click_flash * 0.22,
            );
        }
        let border = lerp_color(base_border, hover_border, anim.hover);

        if !matches!(spec.tone, ButtonTone::Subtle) {
            ui.painter().rect_stroke(
                draw_rect.expand(0.5),
                CornerRadius::same(spec.radius.saturating_add(1)),
                Stroke::new(
                    0.75,
                    if is_light {
                        Color32::from_rgba_unmultiplied(15, 23, 42, 24)
                    } else {
                        Color32::from_rgba_unmultiplied(2, 6, 16, 78)
                    },
                ),
                StrokeKind::Outside,
            );
        }

        paint_themed_glass_surface(
            ui.painter(),
            draw_rect,
            GlassSurfaceSpec {
                fill,
                border,
                border_width: if border.a() > 0 { 1.0 } else { 0.0 },
                radius: spec.radius,
                specular_alpha: spec_a,
                glow_color: glow_col,
                glow_alpha: glow_a,
                glow_blur: blur,
            },
            theme,
            motion.perf_tier(),
        );

        let clip = draw_rect.shrink2(Vec2::new(4.0, 2.0));
        let p = ui.painter().with_clip_rect(clip);

        // Soft expanding tactile ripple ring on click.
        if anim.click_flash > 0.02 {
            let ripple_t = 1.0 - anim.click_flash;
            let max_r = draw_rect.width().max(draw_rect.height()) * 0.65;
            p.circle_filled(
                draw_rect.center(),
                6.0 + max_r * ripple_t,
                with_alpha(Color32::WHITE, (42.0 * anim.click_flash) as u8),
            );
        }

        let start_x = draw_rect.center().x - content_w * 0.5;
        let text_x = if let Some(icon) = spec.icon {
            let icon_scale = (1.0 + 0.07 * anim.hover - 0.06 * anim.press).clamp(0.9, 1.12);
            let icon_center = egui::pos2(start_x + icon_sz * 0.5, draw_rect.center().y);
            paint_icon(&p, icon, icon_center, icon_sz * icon_scale, text_col);
            start_x + icon_sz + icon_gap
        } else {
            start_x
        };
        let text_pos = egui::pos2(text_x, draw_rect.center().y - galley.size().y * 0.5);
        p.galley(text_pos, galley, text_col);
    }

    response
}

pub fn primary_button(
    ui: &mut Ui,
    motion: &mut MotionEngine,
    label: &str,
    accent: Color32,
) -> Response {
    apple_button(ui, motion, ButtonSpec::new(label, ButtonTone::Primary, accent))
}

pub fn primary_button_icon(
    ui: &mut Ui,
    motion: &mut MotionEngine,
    icon: Icon,
    label: &str,
    accent: Color32,
    full_width: bool,
) -> Response {
    let mut spec = ButtonSpec::new(label, ButtonTone::Primary, accent).with_icon(icon);
    spec.full_width = full_width;
    if full_width {
        spec.min_height = 36.0;
    }
    apple_button(ui, motion, spec)
}

pub fn primary_button_full(
    ui: &mut Ui,
    motion: &mut MotionEngine,
    label: &str,
    accent: Color32,
) -> Response {
    let mut spec = ButtonSpec::new(label, ButtonTone::Primary, accent);
    spec.full_width = true;
    spec.min_height = 36.0;
    apple_button(ui, motion, spec)
}

pub fn glass_button(
    ui: &mut Ui,
    motion: &mut MotionEngine,
    label: &str,
    accent: Color32,
    full_width: bool,
) -> Response {
    let mut spec = ButtonSpec::new(label, ButtonTone::Glass, accent);
    spec.full_width = full_width;
    apple_button(ui, motion, spec)
}

pub fn glass_button_icon(
    ui: &mut Ui,
    motion: &mut MotionEngine,
    icon: Icon,
    label: &str,
    accent: Color32,
    full_width: bool,
) -> Response {
    let mut spec = ButtonSpec::new(label, ButtonTone::Glass, accent).with_icon(icon);
    spec.full_width = full_width;
    apple_button(ui, motion, spec)
}

pub fn danger_button(
    ui: &mut Ui,
    motion: &mut MotionEngine,
    label: &str,
    full_width: bool,
) -> Response {
    let mut spec = ButtonSpec::new(label, ButtonTone::Danger, DANGER_RED);
    spec.full_width = full_width;
    apple_button(ui, motion, spec)
}

pub fn danger_button_icon(
    ui: &mut Ui,
    motion: &mut MotionEngine,
    icon: Icon,
    label: &str,
    full_width: bool,
) -> Response {
    let mut spec = ButtonSpec::new(label, ButtonTone::Danger, DANGER_RED).with_icon(icon);
    spec.full_width = full_width;
    apple_button(ui, motion, spec)
}

/// iOS / macOS spring toggle switch with `0.97` press scale, knob stretch,
/// glass rim highlight in Quality Mode, and flat pill styling in Performance Mode.
pub fn toggle_switch(
    ui: &mut Ui,
    motion: &mut MotionEngine,
    on: &mut bool,
    accent: Color32,
) -> Response {
    let desired_size = Vec2::new(46.0, 26.0);
    let (rect, mut response) = ui.allocate_exact_size(desired_size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }

    if ui.is_rect_visible(rect) {
        let theme = motion.theme_mode();
        let pal = motion.palette();
        let held = response.is_pointer_button_down_on();
        let anim = motion.press_hover(response.id, response.hovered(), held, response.clicked());
        let how_on = motion
            .spring(
                response.id.with("pos"),
                if *on { 1.0 } else { 0.0 },
                SpringSpec::BOUNCY,
            )
            .clamp(-0.08, 1.08);
        let stretch = motion
            .spring(
                response.id.with("stretch"),
                if held { 1.0 } else { 0.0 },
                SpringSpec::SNAPPY,
            )
            .clamp(0.0, 1.0);

        let track_rect = rect.scale_from_center(anim.scale);
        let clamped_on = how_on.clamp(0.0, 1.0);
        let track_bg = lerp_color(pal.toggle_off_track, accent, clamped_on);
        let border_col = lerp_color(
            pal.border,
            pal.border_hover,
            anim.hover.max(clamped_on * 0.35),
        );

        let painter = ui.painter();
        let track_r = (track_rect.height() * 0.5).round() as u8;
        paint_themed_glass_surface(
            painter,
            track_rect,
            GlassSurfaceSpec {
                fill: track_bg,
                border: border_col,
                border_width: 1.0,
                radius: track_r,
                specular_alpha: 135,
                glow_color: if how_on > 0.15 { Some(accent) } else { None },
                glow_alpha: (24.0 * clamped_on) as u8,
                glow_blur: if clamped_on > 0.2 { 6.0 * clamped_on } else { 0.0 },
            },
            theme,
            motion.perf_tier(),
        );

        // Fluid mid-flight droplet stretch + Apple press stretch while held.
        let mid_flight = 1.0 - (2.0 * clamped_on - 1.0).abs();
        let knob_h = (track_rect.height() - 6.0).max(16.0);
        let knob_w = knob_h + mid_flight * 6.5 + 5.0 * stretch;
        let left_x = track_rect.left() + 3.0;
        let right_x = track_rect.right() - 3.0 - knob_w;
        let knob_x = left_x + (right_x - left_x) * how_on;
        let knob_rect = Rect::from_min_size(
            egui::pos2(knob_x, track_rect.center().y - knob_h * 0.5),
            Vec2::new(knob_w, knob_h),
        );
        let knob_r = (knob_h * 0.5).round() as u8;
        painter.add(Shape::from(
            Shadow {
                offset: [0, 2],
                blur: 5,
                spread: 0,
                color: if theme.is_light() {
                    Color32::from_rgba_unmultiplied(15, 23, 42, 42)
                } else {
                    Color32::from_rgba_unmultiplied(0, 0, 0, 75)
                },
            }
            .as_shape(knob_rect, CornerRadius::same(knob_r)),
        ));
        painter.rect_filled(knob_rect, CornerRadius::same(knob_r), Color32::WHITE);
    }

    response
}

/// Glass segmented control with responsive width, recessed trough, and velocity-stretching FLUID pill.
pub fn glass_segmented(
    ui: &mut Ui,
    motion: &mut MotionEngine,
    id_salt: &str,
    current: &mut String,
    options: &[(&str, &str)],
    accent: Color32,
) -> bool {
    let count = options.len().max(1);
    let ideal_slot_w = match count {
        2 => 124.0,
        3 => 86.0,
        _ => 74.0,
    };
    let track_h = 30.0;
    let total_w = (ideal_slot_w * count as f32 + 6.0).min(ui.available_width().max(140.0));
    let (track_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, track_h), Sense::hover());

    let mut changed = false;
    let mut active_idx = options
        .iter()
        .position(|(k, _)| *k == current.as_str())
        .unwrap_or(0);

    let base_id = ui.make_persistent_id(id_salt);
    let inner = track_rect.shrink(3.0);
    let seg_w = inner.width() / count as f32;

    let mut slot_resps: [Option<(Rect, Response)>; 6] = [None, None, None, None, None, None];
    let limit = count.min(6);
    for (idx, slot) in slot_resps.iter_mut().enumerate().take(limit) {
        let seg_rect = Rect::from_min_size(
            egui::pos2(inner.left() + idx as f32 * seg_w, inner.top()),
            Vec2::new(seg_w, inner.height()),
        );
        let resp = ui.interact(seg_rect, base_id.with(("seg", idx)), Sense::click());
        if resp.clicked() && *current != options[idx].0 {
            *current = options[idx].0.to_string();
            active_idx = idx;
            changed = true;
        }
        *slot = Some((seg_rect, resp));
    }

    if ui.is_rect_visible(track_rect) {
        let theme = motion.theme_mode();
        let pal = motion.palette();
        let painter = ui.painter();
        paint_themed_glass_surface(
            painter,
            track_rect,
            GlassSurfaceSpec {
                fill: pal.trough_fill,
                border: pal.border,
                border_width: 1.0,
                radius: 10,
                specular_alpha: 95,
                glow_color: None,
                glow_alpha: 0,
                glow_blur: 0.0,
            },
            theme,
            motion.perf_tier(),
        );

        let slide_id = base_id.with("slide");
        let slide_idx = motion
            .spring(slide_id, active_idx as f32, SpringSpec::FLUID)
            .clamp(0.0, (count - 1) as f32);
        let vel = motion.spring_velocity(slide_id).abs();
        let stretch_x = (vel * 2.2).clamp(0.0, seg_w * 0.22);
        let base_pill = Rect::from_min_size(
            egui::pos2(inner.left() + slide_idx * seg_w, inner.top()),
            Vec2::new(seg_w, inner.height()),
        );
        let pill_rect = base_pill
            .expand2(Vec2::new(stretch_x * 0.5, 0.0))
            .intersect(inner);
        let pill_fill = if theme.is_light() {
            tint_glass(Color32::from_rgba_unmultiplied(255, 255, 255, 245), accent, 0.14)
        } else {
            tint_glass(Color32::from_rgba_unmultiplied(255, 255, 255, 44), accent, 0.26)
        };
        let pill_border = if theme.is_light() {
            with_alpha(accent, 96)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 62)
        };
        paint_themed_glass_surface(
            painter,
            pill_rect,
            GlassSurfaceSpec {
                fill: pill_fill,
                border: pill_border,
                border_width: 1.0,
                radius: 8,
                specular_alpha: 195,
                glow_color: Some(accent),
                glow_alpha: 32,
                glow_blur: 5.0,
            },
            theme,
            motion.perf_tier(),
        );

        let active_txt = if theme.is_light() {
            pal.text_primary
        } else {
            Color32::WHITE
        };
        for (idx, item) in slot_resps.iter().enumerate().take(limit) {
            if let Some((seg_rect, resp)) = item {
                let anim = motion.press_hover(
                    resp.id,
                    resp.hovered(),
                    resp.is_pointer_button_down_on(),
                    resp.clicked(),
                );
                let dist = (slide_idx - idx as f32).abs();
                let active_t = (1.0 - dist).clamp(0.0, 1.0);
                let label_rect = seg_rect.scale_from_center(anim.scale);
                let text_col = lerp_color(
                    lerp_color(pal.text_muted, pal.text_primary, anim.hover * 0.65),
                    active_txt,
                    active_t,
                );
                let clipped = painter.with_clip_rect(seg_rect.shrink2(Vec2::new(3.0, 0.0)));
                clipped.text(
                    label_rect.center(),
                    Align2::CENTER_CENTER,
                    options[idx].1,
                    FontId::proportional(11.4),
                    text_col,
                );
            }
        }
    }

    changed
}

/// Responsive Liquid Glass slider with spring-expanded Apple thumb and popping readout pill.
pub fn glass_slider_f32(
    ui: &mut Ui,
    motion: &mut MotionEngine,
    id_salt: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    readout: &str,
    accent: Color32,
) -> bool {
    let min = *range.start();
    let max = (*range.end()).max(min + f32::EPSILON);
    let desired_w = ui.available_width().clamp(160.0, 224.0);
    let desired = Vec2::new(desired_w, 28.0);
    let (full_rect, mut resp) = ui.allocate_exact_size(desired, Sense::click_and_drag());

    let pill_w = 54.0;
    let track_rect = Rect::from_min_max(
        egui::pos2(full_rect.left() + 8.0, full_rect.center().y - 2.5),
        egui::pos2(full_rect.right() - pill_w - 14.0, full_rect.center().y + 2.5),
    );
    let mut changed = false;

    if (resp.dragged() || resp.clicked())
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let t = ((pos.x - track_rect.left()) / track_rect.width().max(1.0)).clamp(0.0, 1.0);
        let next = min + (max - min) * t;
        if (next - *value).abs() > f32::EPSILON {
            *value = next;
            changed = true;
            resp.mark_changed();
        }
    }

    if ui.is_rect_visible(full_rect) {
        let theme = motion.theme_mode();
        let pal = motion.palette();
        let base_id = ui.make_persistent_id(id_salt);
        let raw_t = ((*value - min) / (max - min)).clamp(0.0, 1.0);
        let visual_t = if resp.dragged() {
            raw_t
        } else {
            motion
                .spring(base_id.with("val"), raw_t, SpringSpec::SNAPPY)
                .clamp(0.0, 1.0)
        };
        let active_anim = motion.spring(
            base_id.with("act"),
            if resp.hovered() || resp.dragged() {
                1.0
            } else {
                0.0
            },
            SpringSpec::SNAPPY,
        );
        let drag_anim = motion.spring(
            base_id.with("drag"),
            if resp.dragged() { 1.0 } else { 0.0 },
            SpringSpec::ELASTIC,
        );

        let painter = ui.painter();
        painter.rect_filled(track_rect, CornerRadius::same(3), pal.slider_track);
        let fill_w = (track_rect.width() * visual_t).max(0.0);
        let fill_rect = Rect::from_min_size(track_rect.min, Vec2::new(fill_w, track_rect.height()));
        painter.rect_filled(fill_rect, CornerRadius::same(3), accent);

        let thumb_center = egui::pos2(track_rect.left() + fill_w, track_rect.center().y);
        if active_anim > 0.02 {
            let halo_r = 11.0 + 3.2 * drag_anim.max(0.0);
            painter.circle_filled(
                thumb_center,
                halo_r,
                with_alpha(accent, ((40.0 + 40.0 * drag_anim.max(0.0)) * active_anim) as u8),
            );
        }
        let thumb_r = 6.8 + 1.6 * active_anim - 0.4 * drag_anim;
        if theme.is_light() {
            painter.circle_stroke(
                thumb_center,
                thumb_r + 0.4,
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(15, 23, 42, 40)),
            );
        }
        painter.circle_filled(thumb_center, thumb_r, Color32::WHITE);

        let pill_rect = Rect::from_min_size(
            egui::pos2(full_rect.right() - pill_w, full_rect.center().y - 12.0),
            Vec2::new(pill_w, 24.0),
        )
        .scale_from_center(1.0 + 0.05 * drag_anim.clamp(0.0, 1.0));
        paint_themed_glass_surface(
            painter,
            pill_rect,
            GlassSurfaceSpec {
                fill: lerp_color(pal.control_fill, pal.control_hover, active_anim),
                border: lerp_color(pal.border, pal.border_hover, active_anim),
                border_width: 1.0,
                radius: 8,
                specular_alpha: 140,
                glow_color: if active_anim > 0.1 {
                    Some(accent)
                } else {
                    None
                },
                glow_alpha: 20,
                glow_blur: 0.0,
            },
            theme,
            motion.perf_tier(),
        );
        painter.text(
            pill_rect.center(),
            Align2::CENTER_CENTER,
            readout,
            FontId::monospace(10.8),
            lerp_color(pal.text_muted, pal.text_primary, 0.5 + 0.5 * active_anim),
        );
    }

    changed
}

pub fn glass_slider_i32(
    ui: &mut Ui,
    motion: &mut MotionEngine,
    id_salt: &str,
    value: &mut i32,
    range: std::ops::RangeInclusive<i32>,
    readout: &str,
    accent: Color32,
) -> bool {
    let mut fval = *value as f32;
    let min = *range.start() as f32;
    let max = *range.end() as f32;
    let changed = glass_slider_f32(ui, motion, id_salt, &mut fval, min..=max, readout, accent);
    let rounded = fval.round() as i32;
    if changed && rounded != *value {
        *value = rounded.clamp(*range.start(), *range.end());
        return true;
    }
    false
}

/// Liquid Glass setting card (Quality Mode) or crisp flat card (Performance Mode)
/// with responsive stacking on narrow screens and single-stepped hover spring (no oscillation bug).
pub fn setting_card<R: Default>(
    ui: &mut Ui,
    motion: &mut MotionEngine,
    title: &str,
    description: &str,
    accent: Color32,
    entrance: EntranceAnim,
    add_control: impl FnOnce(&mut Ui, &mut MotionEngine) -> R,
) -> R {
    let card_id = ui.make_persistent_id(("setting_card", title));

    if entrance.offset_y.abs() > 0.05 {
        ui.add_space(entrance.offset_y.max(0.0) * 0.35);
    }

    let avail_w = ui.available_width();
    let stacked = avail_w < 500.0;
    let height_key = card_id.with(("h", stacked, (avail_w / 40.0).round() as i32));
    let approx_h = if stacked { 108.0 } else { 70.0 };
    let est_h = ui
        .ctx()
        .data(|d| d.get_temp::<f32>(height_key))
        .unwrap_or(approx_h);
    let predicted = Rect::from_min_size(ui.cursor().min, Vec2::new(avail_w.max(1.0), est_h));
    if !ui.is_rect_visible(predicted.expand(48.0)) {
        ui.allocate_exact_size(Vec2::new(avail_w.max(1.0), est_h), Sense::hover());
        ui.add_space(6.0);
        return R::default();
    }

    // Read previous frame's hover value without stepping the spring twice in one frame.
    let hover_val = motion.peek_spring(card_id.with("hover")).clamp(0.0, 1.0);
    let theme = motion.theme_mode();
    let pal = motion.palette();

    let bg = multiply_alpha(lerp_color(pal.card_fill, pal.card_hover, hover_val), entrance.alpha);
    let border = multiply_alpha(lerp_color(pal.border, pal.border_hover, hover_val), entrance.alpha);

    let bg_slot = ui.painter().add(Shape::Noop);
    let frame = Frame::NONE.inner_margin(Margin::symmetric(16, 12));

    let inner = frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.set_opacity(entrance.alpha);
        if stacked {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new(title)
                        .size(13.2)
                        .strong()
                        .color(pal.text_primary),
                );
                if !description.is_empty() {
                    ui.label(
                        egui::RichText::new(description)
                            .size(11.6)
                            .color(pal.text_muted),
                    );
                }
                ui.add_space(8.0);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    add_control(ui, motion)
                })
                .inner
            })
            .inner
        } else {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    let text_w = (ui.available_width() - 258.0).max(160.0);
                    ui.set_max_width(text_w);
                    ui.label(
                        egui::RichText::new(title)
                            .size(13.2)
                            .strong()
                            .color(pal.text_primary),
                    );
                    if !description.is_empty() {
                        ui.label(
                            egui::RichText::new(description)
                                .size(11.6)
                                .color(pal.text_muted),
                        );
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    add_control(ui, motion)
                })
                .inner
            })
            .inner
        }
    });

    let card_rect = inner.response.rect;
    ui.ctx()
        .data_mut(|d| d.insert_temp(height_key, card_rect.height()));
    if ui.is_rect_visible(card_rect) {
        let shapes = build_themed_glass_shapes(
            card_rect,
            GlassSurfaceSpec {
                fill: bg,
                border,
                border_width: 1.0,
                radius: 14,
                specular_alpha: ((135.0 + 60.0 * hover_val) * entrance.alpha).round() as u8,
                glow_color: Some(accent),
                glow_alpha: ((18.0 + 14.0 * hover_val) * entrance.alpha).round() as u8,
                glow_blur: (6.0 + 4.0 * hover_val) * entrance.alpha,
            },
            theme,
            motion.perf_tier(),
        );
        ui.painter().set(bg_slot, Shape::Vec(shapes));

        let is_hovered = ui.rect_contains_pointer(card_rect);
        let _ = motion.spring(
            card_id.with("hover"),
            if is_hovered { 1.0 } else { 0.0 },
            SpringSpec::SNAPPY,
        );
    }

    ui.add_space(6.0);
    inner.inner
}

/// Zero-allocation stack formatter for `#RRGGBB` uppercase hex display.
fn format_hex_upper_buf(c: Color32) -> [u8; 7] {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    [
        b'#',
        HEX[(c.r() >> 4) as usize],
        HEX[(c.r() & 0x0f) as usize],
        HEX[(c.g() >> 4) as usize],
        HEX[(c.g() & 0x0f) as usize],
        HEX[(c.b() >> 4) as usize],
        HEX[(c.b() & 0x0f) as usize],
    ]
}

pub fn color_swatch(
    ui: &mut Ui,
    motion: &mut MotionEngine,
    id_salt: &str,
    hex_color: &mut String,
) -> bool {
    let c = hex_to_color32(hex_color);
    let mut rgb = [c.r(), c.g(), c.b()];
    let mut changed = false;

    ui.push_id(id_salt, |ui| {
        ui.horizontal(|ui| {
            let resp = ui.color_edit_button_srgb(&mut rgb);
            if resp.changed() {
                *hex_color = color32_to_hex(Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
                changed = true;
            }
            let (badge_rect, b_resp) =
                ui.allocate_exact_size(Vec2::new(84.0, 26.0), Sense::hover());
            if ui.is_rect_visible(badge_rect) {
                let theme = motion.theme_mode();
                let pal = motion.palette();
                let anim = motion.press_hover(
                    b_resp.id,
                    resp.hovered() || b_resp.hovered(),
                    false,
                    false,
                );
                let draw_r = badge_rect.scale_from_center(anim.scale);
                paint_themed_glass_surface(
                    ui.painter(),
                    draw_r,
                    GlassSurfaceSpec {
                        fill: pal.control_fill,
                        border: lerp_color(pal.border, pal.border_hover, anim.hover),
                        border_width: 1.0,
                        radius: 8,
                        specular_alpha: 135,
                        glow_color: Some(c),
                        glow_alpha: 20,
                        glow_blur: 0.0,
                    },
                    theme,
                    motion.perf_tier(),
                );
                let dot_c = egui::pos2(draw_r.left() + 13.0, draw_r.center().y);
                ui.painter().circle_filled(dot_c, 5.5, c);
                ui.painter().circle_stroke(
                    dot_c,
                    5.5,
                    Stroke::new(
                        1.0,
                        if theme.is_light() {
                            Color32::from_rgba_unmultiplied(15, 23, 42, 48)
                        } else {
                            Color32::from_rgba_unmultiplied(255, 255, 255, 95)
                        },
                    ),
                );
                let buf = format_hex_upper_buf(c);
                let hex_str = std::str::from_utf8(&buf).unwrap_or("#7C5CFF");
                ui.painter().text(
                    egui::pos2(draw_r.left() + 26.0, draw_r.center().y),
                    Align2::LEFT_CENTER,
                    hex_str,
                    FontId::monospace(10.8),
                    pal.text_primary,
                );
            }
        });
    });
    changed
}

/// Liquid Glass preset card with `0.97` press scale, staggered dot lift, and bouncing active badge.
pub fn preset_card(
    ui: &mut Ui,
    motion: &mut MotionEngine,
    preset: &PresetMeta,
    active: bool,
    entrance: EntranceAnim,
) -> bool {
    let desired = Vec2::new(ui.available_width(), 96.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());

    if ui.is_rect_visible(rect) {
        let theme = motion.theme_mode();
        let pal = motion.palette();
        let is_light = theme.is_light();
        let anim = motion.press_hover(
            response.id,
            response.hovered(),
            response.is_pointer_button_down_on(),
            response.clicked(),
        );
        let active_t = motion.spring(
            response.id.with("active"),
            if active { 1.0 } else { 0.0 },
            SpringSpec::ELASTIC,
        );
        let active_clamped = active_t.clamp(0.0, 1.0);
        let c0 = hex_to_color32(preset.colors[0]);
        let draw_rect = rect
            .translate(Vec2::new(0.0, entrance.offset_y * 0.45 - 1.5 * anim.hover))
            .scale_from_center(anim.scale * entrance.scale);

        let base_fill = lerp_color(pal.card_fill, pal.card_hover, anim.hover);
        let active_fill = tint_glass(pal.card_active, c0, if is_light { 0.14 } else { 0.18 });
        let fill = multiply_alpha(lerp_color(base_fill, active_fill, active_clamped), entrance.alpha);
        let border = multiply_alpha(
            lerp_color(
                lerp_color(pal.border, pal.border_hover, anim.hover),
                with_alpha(c0, if is_light { 165 } else { 175 }),
                active_clamped,
            ),
            entrance.alpha,
        );

        paint_themed_glass_surface(
            ui.painter(),
            draw_rect,
            GlassSurfaceSpec {
                fill,
                border,
                border_width: 1.0,
                radius: 16,
                specular_alpha: ((145.0 + 75.0 * anim.hover.max(active_clamped)) * entrance.alpha)
                    .round() as u8,
                glow_color: Some(c0),
                glow_alpha: ((24.0 + 12.0 * active_clamped.max(anim.hover)) * entrance.alpha)
                    .round() as u8,
                glow_blur: (8.0 + 5.0 * anim.hover) * entrance.alpha,
            },
            theme,
            motion.perf_tier(),
        );

        let p = ui.painter();

        let title_clip = Rect::from_min_max(
            draw_rect.left_top() + Vec2::new(14.0, 12.0),
            egui::pos2(
                (draw_rect.right() - 78.0).max(draw_rect.left() + 80.0),
                draw_rect.top() + 34.0,
            ),
        );
        let title_p = p.with_clip_rect(title_clip);
        let title_galley = title_p.layout_no_wrap(
            preset.name.to_string(),
            FontId::proportional(13.2),
            multiply_alpha(pal.text_primary, entrance.alpha),
        );
        title_p.galley(
            title_clip.left_top(),
            title_galley,
            multiply_alpha(pal.text_primary, entrance.alpha),
        );

        // 3 palette dots with staggered micro-lift on hover.
        for (i, hex) in preset.colors.iter().enumerate() {
            let spread = 15.0 + 1.8 * anim.hover;
            let lift_wave = (anim.hover * (1.0 + i as f32 * 0.25)).min(1.3);
            let cx = draw_rect.right() - 18.0 - (2 - i) as f32 * spread;
            let cy = draw_rect.top() + 20.0 - lift_wave * 2.0;
            let dot_r = 4.8 + 1.0 * anim.hover;
            p.circle_filled(
                egui::pos2(cx, cy),
                dot_r,
                multiply_alpha(hex_to_color32(hex), entrance.alpha),
            );
            p.circle_stroke(
                egui::pos2(cx, cy),
                dot_r,
                Stroke::new(
                    1.0,
                    multiply_alpha(
                        if is_light {
                            Color32::from_rgba_unmultiplied(15, 23, 42, 42)
                        } else {
                            with_alpha(Color32::WHITE, 82)
                        },
                        entrance.alpha,
                    ),
                ),
            );
        }

        let sub_rect = Rect::from_min_max(
            draw_rect.left_top() + Vec2::new(14.0, 37.0),
            draw_rect.right_bottom() - Vec2::new(14.0, 26.0),
        );
        let sub_p = p.with_clip_rect(sub_rect);
        let galley = sub_p.layout(
            preset.subtitle.to_string(),
            FontId::proportional(11.3),
            multiply_alpha(pal.text_muted, entrance.alpha),
            sub_rect.width(),
        );
        sub_p.galley(
            sub_rect.left_top(),
            galley,
            multiply_alpha(pal.text_muted, entrance.alpha),
        );

        if active_t > 0.02 {
            let pill_scale = (0.72 + 0.28 * active_t).clamp(0.55, 1.15);
            let pill_rect = Rect::from_min_size(
                egui::pos2(draw_rect.right() - 78.0, draw_rect.bottom() - 26.0),
                Vec2::new(66.0, 19.0),
            )
            .scale_from_center(pill_scale);
            let a = (active_clamped * entrance.alpha).clamp(0.0, 1.0);
            let badge_fg = if is_light {
                scale_color(c0, 0.72)
            } else {
                Color32::WHITE
            };
            paint_themed_glass_surface(
                p,
                pill_rect,
                GlassSurfaceSpec {
                    fill: multiply_alpha(with_alpha(c0, if is_light { 36 } else { 58 }), a),
                    border: multiply_alpha(with_alpha(c0, 155), a),
                    border_width: 1.0,
                    radius: 10,
                    specular_alpha: (175.0 * a).round() as u8,
                    glow_color: None,
                    glow_alpha: 0,
                    glow_blur: 0.0,
                },
                theme,
                motion.perf_tier(),
            );
            paint_icon(
                p,
                Icon::Check,
                egui::pos2(pill_rect.left() + 13.0, pill_rect.center().y),
                10.0,
                multiply_alpha(badge_fg, a),
            );
            p.text(
                egui::pos2(pill_rect.left() + 22.0, pill_rect.center().y),
                Align2::LEFT_CENTER,
                "Activo",
                FontId::proportional(10.0),
                multiply_alpha(badge_fg, a),
            );
        }
    }

    response.clicked()
}

/// Live miniature desktop with smooth atmospheric wallpaper texture and
/// responsive spring-morphed taskbar dock geometry.
pub fn taskbar_preview(
    ui: &mut Ui,
    motion: &mut MotionEngine,
    cfg: &TaskbarConfig,
    wallpaper_tex: TextureId,
) {
    let desired = Vec2::new(ui.available_width(), 150.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }

    let theme = motion.theme_mode();
    let pal = motion.palette();
    let pid = ui.make_persistent_id("winux_taskbar_preview");
    let target_h = match cfg.size.as_str() {
        "small" => 28.0,
        "large" => 42.0,
        _ => 34.0,
    };
    let is_dock = cfg.enabled && cfg.floating_dock;
    let target_margin = if is_dock {
        (rect.width() * (cfg.dock_margin_percent as f32 / 100.0)).clamp(6.0, rect.width() * 0.28)
    } else {
        4.0
    };
    let target_bottom = if is_dock { 10.0 } else { 4.0 };
    let target_rad = if is_dock {
        (cfg.dock_corner_radius as f32).min(target_h * 0.5)
    } else {
        4.0
    };
    let target_align = if cfg.alignment == "left" { 0.0 } else { 1.0 };

    let bar_h = motion.spring_from(pid.with("h"), target_h, target_h, SpringSpec::GENTLE);
    let margin_x = motion.spring_from(
        pid.with("mx"),
        target_margin,
        target_margin,
        SpringSpec::GENTLE,
    );
    let bottom_pad = motion.spring_from(
        pid.with("bp"),
        target_bottom,
        target_bottom,
        SpringSpec::GENTLE,
    );
    let rad_f = motion.spring_from(pid.with("rad"), target_rad, target_rad, SpringSpec::GENTLE);
    let align_t = motion.spring_from(
        pid.with("align"),
        target_align,
        target_align,
        SpringSpec::FLUID,
    );
    let hover_wave = motion.spring(
        pid.with("hw"),
        if resp.hovered() { 1.0 } else { 0.0 },
        SpringSpec::SNAPPY,
    );

    let p = ui.painter_at(rect);
    p.image(
        wallpaper_tex,
        rect,
        Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    paint_themed_glass_surface(
        &p,
        rect,
        GlassSurfaceSpec {
            fill: Color32::TRANSPARENT,
            border: pal.border_hover,
            border_width: 1.0,
            radius: 14,
            specular_alpha: 165,
            glow_color: None,
            glow_alpha: 0,
            glow_blur: 10.0,
        },
        theme,
        motion.perf_tier(),
    );

    let style_label = if !cfg.enabled {
        "WINDOWS DEFAULT"
    } else {
        match cfg.style.as_str() {
            "acrylic" => "ACRÍLICO",
            "blur" => "BLUR",
            "transparent" => "TRANSPARENTE",
            "solid" => "SÓLIDO",
            "hidden" => "OCULTA",
            _ => "DEFAULT",
        }
    };
    let header_txt = if is_dock {
        "Vista previa en vivo  •  Dock flotante"
    } else {
        "Vista previa en vivo"
    };
    // Preview wallpaper is always twilight dark, so keep white caption contrast on top of it.
    p.text(
        rect.left_top() + Vec2::new(14.0, 12.0),
        Align2::LEFT_TOP,
        header_txt,
        FontId::proportional(11.6),
        Color32::from_rgba_unmultiplied(245, 247, 250, 232),
    );
    p.text(
        rect.right_top() + Vec2::new(-14.0, 12.0),
        Align2::RIGHT_TOP,
        style_label,
        FontId::monospace(10.2),
        Color32::from_rgba_unmultiplied(203, 213, 225, 232),
    );

    if cfg.enabled && cfg.style == "hidden" {
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "Barra de tareas oculta (útil con la Barra Linux)",
            FontId::proportional(12.6),
            Color32::from_rgba_unmultiplied(203, 213, 225, 215),
        );
        return;
    }

    let bar_rect = Rect::from_min_max(
        egui::pos2(rect.left() + margin_x, rect.bottom() - bar_h - bottom_pad),
        egui::pos2(rect.right() - margin_x, rect.bottom() - bottom_pad),
    );
    let radius = rad_f.clamp(0.0, bar_h * 0.5).round() as u8;

    let base = hex_to_color32(&cfg.color);
    let (target_fill, target_border) = if !cfg.enabled || cfg.style == "default" {
        (
            Color32::from_rgba_unmultiplied(24, 27, 36, 225),
            Color32::from_rgba_unmultiplied(255, 255, 255, 42),
        )
    } else {
        match cfg.style.as_str() {
            "transparent" => (
                with_alpha(base, 24),
                Color32::from_rgba_unmultiplied(255, 255, 255, 50),
            ),
            "blur" => (
                with_alpha(base, (cfg.opacity / 2).clamp(48, 210) as u8),
                Color32::from_rgba_unmultiplied(255, 255, 255, 54),
            ),
            "acrylic" => (
                with_alpha(base, cfg.opacity.clamp(38, 230) as u8),
                Color32::from_rgba_unmultiplied(255, 255, 255, 66),
            ),
            _ => (
                with_alpha(base, 248),
                Color32::from_rgba_unmultiplied(255, 255, 255, 46),
            ),
        }
    };

    // Spring-morph fill RGB and alpha smoothly when switching style/color/opacity.
    let fill_r = motion
        .spring_from(pid.with("fr"), target_fill.r() as f32, target_fill.r() as f32, SpringSpec::SMOOTH)
        .clamp(0.0, 255.0) as u8;
    let fill_g = motion
        .spring_from(pid.with("fg"), target_fill.g() as f32, target_fill.g() as f32, SpringSpec::SMOOTH)
        .clamp(0.0, 255.0) as u8;
    let fill_b = motion
        .spring_from(pid.with("fb"), target_fill.b() as f32, target_fill.b() as f32, SpringSpec::SMOOTH)
        .clamp(0.0, 255.0) as u8;
    let fill_a = motion
        .spring_from(pid.with("fa"), target_fill.a() as f32, target_fill.a() as f32, SpringSpec::SMOOTH)
        .clamp(0.0, 255.0) as u8;
    let smooth_fill = Color32::from_rgba_unmultiplied(fill_r, fill_g, fill_b, fill_a);

    paint_themed_glass_surface(
        &p,
        bar_rect,
        GlassSurfaceSpec {
            fill: smooth_fill,
            border: target_border,
            border_width: 1.0,
            radius,
            specular_alpha: 160,
            glow_color: None,
            glow_alpha: 24,
            glow_blur: 6.0,
        },
        ThemeMode::Dark,
        motion.perf_tier(),
    );

    let mut icons = [Color32::TRANSPARENT; 7];
    let mut count = 0usize;
    icons[count] = Color32::from_rgb(56, 189, 248);
    count += 1;
    if !cfg.hide_search {
        icons[count] = Color32::from_rgb(203, 213, 225);
        count += 1;
    }
    if !cfg.hide_task_view {
        icons[count] = Color32::from_rgb(148, 163, 184);
        count += 1;
    }
    icons[count] = Color32::from_rgb(124, 92, 255);
    count += 1;
    icons[count] = Color32::from_rgb(245, 158, 11);
    count += 1;
    icons[count] = Color32::from_rgb(48, 209, 88);
    count += 1;
    icons[count] = Color32::from_rgb(255, 69, 58);
    count += 1;

    let clock_txt = if cfg.show_clock_seconds {
        "20:06:42"
    } else {
        "20:06"
    };
    let clock_w = if cfg.show_clock_seconds { 58.0 } else { 40.0 };
    let avail_icons = (bar_rect.width() - clock_w - 32.0).max(40.0);

    let mut icon_sz = (bar_h - 14.0).clamp(11.0, 20.0);
    let mut gap = 7.0f32;
    let raw_total = count as f32 * icon_sz + (count.saturating_sub(1)) as f32 * gap;
    if raw_total > avail_icons {
        let shrink = (avail_icons / raw_total.max(1.0)).clamp(0.45, 1.0);
        icon_sz = (icon_sz * shrink).max(8.0);
        gap = (gap * shrink).max(3.0);
    }

    let total_w = count as f32 * icon_sz + (count.saturating_sub(1)) as f32 * gap;
    let left_sx = bar_rect.left() + 12.0;
    let max_sx = (bar_rect.right() - clock_w - 18.0 - total_w).max(left_sx);
    let center_sx = (bar_rect.center().x - total_w * 0.5).clamp(left_sx, max_sx);
    let sx = left_sx + (center_sx - left_sx) * align_t;
    let sy = bar_rect.center().y - icon_sz * 0.5;

    let bar_clip = p.with_clip_rect(bar_rect.expand2(Vec2::new(4.0, 4.0)));
    let wave_phase = (motion.elapsed_time() * 4.2) as f32;
    for (i, ic) in icons.iter().enumerate().take(count) {
        let lift = if hover_wave > 0.02 {
            ((wave_phase - i as f32 * 0.55).sin().max(0.0)) * 3.0 * hover_wave
        } else {
            0.0
        };
        let ir = Rect::from_min_size(
            egui::pos2(sx + i as f32 * (icon_sz + gap), sy - lift),
            Vec2::splat(icon_sz),
        );
        bar_clip.rect_filled(
            ir,
            CornerRadius::same((icon_sz * 0.28).round().max(2.0) as u8),
            *ic,
        );
    }

    if !cfg.hide_widgets && align_t > 0.5 && center_sx > bar_rect.left() + 46.0 {
        let wr = Rect::from_min_size(
            egui::pos2(bar_rect.left() + 12.0, bar_rect.center().y - 5.5),
            Vec2::new(24.0, 11.0),
        );
        bar_clip.rect_filled(
            wr,
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(255, 255, 255, 76),
        );
    }

    if bar_rect.width() > clock_w + 40.0 {
        bar_clip.text(
            egui::pos2(bar_rect.right() - 12.0, bar_rect.center().y),
            Align2::RIGHT_CENTER,
            clock_txt,
            FontId::monospace(9.8),
            Color32::from_rgba_unmultiplied(245, 247, 250, 224),
        );
    }
    ui.add_space(6.0);
}

/// Floating responsive Dynamic-Island style Liquid Glass toast notification.
pub fn glass_toast(
    ctx: &egui::Context,
    motion: &mut MotionEngine,
    toast: &mut Option<(String, Instant)>,
    accent: Color32,
) {
    const TOTAL_LIFE: f32 = 4.2;
    let Some((msg, ts)) = toast.as_ref() else {
        return;
    };
    let elapsed = ts.elapsed().as_secs_f32();
    if elapsed >= TOTAL_LIFE {
        *toast = None;
        return;
    }

    let enter = motion.spring_from(
        egui::Id::unique("winux_toast_enter"),
        if elapsed < TOTAL_LIFE - 0.35 { 1.0 } else { 0.0 },
        0.0,
        SpringSpec::BOUNCY,
    );
    if elapsed < TOTAL_LIFE {
        motion.mark_active();
    }

    let theme = motion.theme_mode();
    let pal = motion.palette();
    let alpha = enter.clamp(0.0, 1.0);
    let y_off = 14.0 - (1.0 - alpha) * 28.0;
    let morph_scale = (0.78 + 0.22 * enter).clamp(0.70, 1.08);
    let progress_left = (1.0 - elapsed / TOTAL_LIFE).clamp(0.0, 1.0);
    let text = msg.clone();
    let max_w = (ctx.content_rect().width() - 48.0).clamp(200.0, 520.0);

    egui::Area::new(egui::Id::unique("winux_dynamic_toast"))
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_TOP, [0.0, y_off])
        .interactable(false)
        .show(ctx, |ui| {
            let galley = ui.painter().layout(
                text,
                FontId::proportional(12.3),
                multiply_alpha(pal.text_primary, alpha),
                (max_w - 50.0).max(120.0),
            );
            let w = (galley.size().x + 50.0).clamp(180.0, max_w);
            let h = (galley.size().y + 20.0).max(38.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
            let draw_rect = rect.scale_from_center(morph_scale);
            let p = ui.painter();

            paint_themed_glass_surface(
                p,
                draw_rect,
                GlassSurfaceSpec {
                    fill: multiply_alpha(pal.toast_fill, alpha),
                    border: multiply_alpha(pal.border_hover, alpha),
                    border_width: 1.0,
                    radius: 19,
                    specular_alpha: (205.0 * alpha).round() as u8,
                    glow_color: Some(accent),
                    glow_alpha: (28.0 * alpha).round() as u8,
                    glow_blur: 16.0 * alpha,
                },
                theme,
                motion.perf_tier(),
            );

            // Pulsing live status dot ring.
            let dot_pos = egui::pos2(draw_rect.left() + 18.0, draw_rect.center().y - 1.0);
            let pulse = (elapsed * 4.5).sin() * 0.5 + 0.5;
            p.circle_filled(
                dot_pos,
                5.4 + 2.4 * pulse,
                multiply_alpha(with_alpha(SUCCESS_GREEN, (58.0 * (1.0 - pulse)) as u8), alpha),
            );
            p.circle_filled(dot_pos, 3.6, multiply_alpha(SUCCESS_GREEN, alpha));

            p.galley(
                egui::pos2(
                    draw_rect.left() + 32.0,
                    draw_rect.center().y - galley.size().y * 0.5 - 1.0,
                ),
                galley,
                multiply_alpha(pal.text_primary, alpha),
            );

            let track_x0 = draw_rect.left() + 18.0;
            let track_w = (draw_rect.width() - 36.0).max(10.0);
            let track_y = draw_rect.bottom() - 3.5;
            p.line_segment(
                [
                    egui::pos2(track_x0, track_y),
                    egui::pos2(track_x0 + track_w * progress_left, track_y),
                ],
                Stroke::new(2.0, multiply_alpha(with_alpha(accent, 195), alpha)),
            );
        });
}

/// Centered responsive Liquid Glass confirmation modal with FLUID pop-in, Escape, and backdrop-click dismiss.
/// Returns `Some(true)` to confirm, `Some(false)` to cancel, `None` while undecided.
pub fn glass_confirm_modal(
    ctx: &egui::Context,
    motion: &mut MotionEngine,
    open: bool,
    accent: Color32,
) -> Option<bool> {
    let t = motion
        .spring(
            egui::Id::unique("winux_restore_modal_anim"),
            if open { 1.0 } else { 0.0 },
            SpringSpec::FLUID,
        );
    let clamped_t = t.clamp(0.0, 1.0);

    if !open && clamped_t < 0.01 {
        return None;
    }

    let theme = motion.theme_mode();
    let pal = motion.palette();
    let screen = ctx.content_rect();
    let eased = ease_out_cubic(clamped_t);
    let modal_scale = (0.91 + 0.09 * t).clamp(0.86, 1.04);
    let mut result = None;

    if open && ctx.input(|i| i.key_pressed(Key::Escape)) {
        result = Some(false);
    }

    egui::Area::new(egui::Id::unique("winux_modal_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(
                rect,
                CornerRadius::ZERO,
                with_alpha(pal.scrim_color, (pal.scrim_alpha as f32 * eased) as u8),
            );
            if open && resp.clicked() {
                result = Some(false);
            }
        });

    let card_w = (screen.width() - 48.0).clamp(260.0, 396.0);
    egui::Area::new(egui::Id::unique("winux_modal_card"))
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, [0.0, (1.0 - eased) * 14.0])
        .show(ctx, |ui| {
            ui.set_opacity(eased);
            let bg_slot = ui.painter().add(Shape::Noop);
            let frame = Frame::NONE.inner_margin(Margin::same(22));

            let inner = frame.show(ui, |ui| {
                ui.set_width((card_w - 44.0).max(200.0));
                ui.horizontal(|ui| {
                    let (badge, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                    paint_themed_glass_surface(
                        ui.painter(),
                        badge,
                        GlassSurfaceSpec {
                            fill: multiply_alpha(with_alpha(DANGER_RED, 38), eased),
                            border: multiply_alpha(with_alpha(DANGER_RED, 110), eased),
                            border_width: 1.0,
                            radius: 15,
                            specular_alpha: (170.0 * eased).round() as u8,
                            glow_color: Some(DANGER_RED),
                            glow_alpha: (22.0 * eased).round() as u8,
                            glow_blur: 0.0,
                        },
                        theme,
                        motion.perf_tier(),
                    );
                    paint_icon(
                        ui.painter(),
                        Icon::Warning,
                        badge.center(),
                        15.0,
                        multiply_alpha(DANGER_RED, eased),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new("Restaurar Windows original")
                            .size(16.0)
                            .strong()
                            .color(pal.text_primary),
                    );
                });
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(
                        "¿Deseas restaurar la barra de tareas, bordes de ventana y desactivar los extras de Linux? Tu configuración guardada permanecerá segura.",
                    )
                    .size(12.5)
                    .color(pal.text_muted),
                );
                ui.add_space(16.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                    if danger_button_icon(ui, motion, Icon::Restore, "Sí, restaurar todo", false)
                        .clicked()
                    {
                        result = Some(true);
                    }
                    if glass_button(ui, motion, "Cancelar", accent, false).clicked() {
                        result = Some(false);
                    }
                });
            });

            let shapes = build_themed_glass_shapes(
                inner.response.rect.scale_from_center(modal_scale),
                GlassSurfaceSpec {
                    fill: multiply_alpha(pal.modal_fill, eased),
                    border: multiply_alpha(pal.border_hover, eased),
                    border_width: 1.0,
                    radius: 18,
                    specular_alpha: (210.0 * eased).round() as u8,
                    glow_color: Some(accent),
                    glow_alpha: (28.0 * eased).round() as u8,
                    glow_blur: 20.0 * eased,
                },
                theme,
                motion.perf_tier(),
            );
            ui.painter().set(bg_slot, Shape::Vec(shapes));
        });

    result
}
