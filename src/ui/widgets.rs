use crate::config::{PresetMeta, TaskbarConfig};
use crate::ui::motion::{ease_out_cubic, EntranceAnim, MotionEngine, PerfTier, SpringSpec};
use crate::ui::theme::{
    color32_to_hex, hex_to_color32, lerp_color, multiply_alpha, scale_color, tint_glass,
    with_alpha, DANGER_RED, GLASS_BORDER, GLASS_BORDER_HOVER, GLASS_CARD_ACTIVE, GLASS_CARD_FILL,
    GLASS_CARD_HOVER, GLASS_CONTROL_FILL, GLASS_CONTROL_HOVER, GLASS_MODAL_FILL,
    GLASS_SPECULAR_TOP, GLASS_TOAST_FILL, SUCCESS_GREEN, TEXT_MUTED, TEXT_PRIMARY,
};
use eframe::egui::epaint::RectShape;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Frame, Layout, Margin, Rect, Response,
    Sense, Shadow, Stroke, StrokeKind, Ui, Vec2,
};
use std::time::Instant;

/// Parameters for painting a flat frosted-glass surface with top specular hairline.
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
            radius: 13,
            specular_alpha: 42,
            glow_color: None,
            glow_alpha: 0,
            glow_blur: 10.0,
        }
    }
}

/// Paints a flat-glass rectangle with inside hairline border and top specular edge.
/// Decorative outer blur glow only renders when `PerfTier::Full` is active.
pub fn paint_glass_surface(
    painter: &egui::Painter,
    rect: Rect,
    spec: GlassSurfaceSpec,
    perf_tier: PerfTier,
) {
    let cr = CornerRadius::same(spec.radius);
    if let Some(gc) = spec.glow_color
        && spec.glow_alpha > 0
        && perf_tier == PerfTier::Full
    {
        painter.add(
            RectShape::filled(rect, cr, with_alpha(gc, spec.glow_alpha))
                .with_blur_width(spec.glow_blur),
        );
    }

    painter.add(RectShape::new(
        rect,
        cr,
        spec.fill,
        Stroke::new(spec.border_width, spec.border),
        StrokeKind::Inside,
    ));

    // Crisp 1px top specular highlight characteristic of flat glassmorphism.
    if spec.specular_alpha > 0 && rect.width() > (spec.radius as f32 * 2.0 + 6.0) {
        let inset = (spec.radius as f32 * 0.72).max(6.0);
        let y = rect.top() + 1.0;
        let line_col = Color32::from_rgba_unmultiplied(255, 255, 255, spec.specular_alpha);
        painter.line_segment(
            [egui::pos2(rect.left() + inset, y), egui::pos2(rect.right() - inset, y)],
            Stroke::new(1.0, line_col),
        );
    }
}

pub fn page_header(ui: &mut Ui, title: &str, subtitle: &str, entrance: EntranceAnim) {
    if entrance.offset_y.abs() > 0.05 {
        ui.add_space(entrance.offset_y.max(0.0));
    }
    ui.scope(|ui| {
        ui.set_opacity(entrance.alpha);
        ui.label(
            egui::RichText::new(title)
                .size(24.0)
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.add_space(2.0);
        ui.label(egui::RichText::new(subtitle).size(13.0).color(TEXT_MUTED));
    });
    ui.add_space(12.0);
}

/// Zero-allocation uppercase section divider label (pass pre-uppercased `&str` literals).
pub fn section_label(ui: &mut Ui, text_upper: &str) {
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(text_upper)
                .size(10.5)
                .strong()
                .color(Color32::from_rgb(0x8c, 0x99, 0xbd)),
        );
        let avail = ui.available_width();
        if avail > 20.0 {
            let (line_rect, _) = ui.allocate_exact_size(Vec2::new(avail, 10.0), Sense::hover());
            let y = line_rect.center().y;
            ui.painter().line_segment(
                [
                    egui::pos2(line_rect.left() + 6.0, y),
                    egui::pos2(line_rect.right(), y),
                ],
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 16)),
            );
        }
    });
    ui.add_space(5.0);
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
            tone,
            accent,
            min_height: 34.0,
            full_width: false,
            radius: 10,
        }
    }
}

/// Tactile flat-glass button with Apple `0.97` scale press feedback, hover lift,
/// top specular highlight, and click shimmer flash.
pub fn apple_button(ui: &mut Ui, motion: &mut MotionEngine, spec: ButtonSpec<'_>) -> Response {
    let font = FontId::proportional(12.8);
    let galley = ui
        .painter()
        .layout_no_wrap(spec.label.to_string(), font, Color32::WHITE);
    let desired_w = if spec.full_width {
        ui.available_width().max(60.0)
    } else {
        (galley.size().x + 28.0).max(88.0)
    };
    let desired = Vec2::new(desired_w, spec.min_height);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());

    if ui.is_rect_visible(rect) {
        let anim = motion.press_hover(
            response.id,
            response.hovered(),
            response.is_pointer_button_down_on(),
            response.clicked(),
        );
        let draw_rect = rect.scale_from_center(anim.scale);

        let (base_fill, hover_fill, base_border, hover_border, text_col, glow_col) = match spec.tone
        {
            ButtonTone::Primary => (
                with_alpha(spec.accent, 226),
                scale_color(spec.accent, 1.14),
                with_alpha(Color32::WHITE, 72),
                with_alpha(Color32::WHITE, 130),
                Color32::WHITE,
                Some(spec.accent),
            ),
            ButtonTone::Glass => (
                GLASS_CONTROL_FILL,
                GLASS_CONTROL_HOVER,
                GLASS_BORDER,
                GLASS_BORDER_HOVER,
                TEXT_PRIMARY,
                Some(spec.accent),
            ),
            ButtonTone::Danger => (
                with_alpha(DANGER_RED, 42),
                with_alpha(DANGER_RED, 76),
                with_alpha(DANGER_RED, 125),
                with_alpha(DANGER_RED, 210),
                Color32::from_rgb(0xff, 0xb4, 0xae),
                Some(DANGER_RED),
            ),
            ButtonTone::Subtle => (
                Color32::TRANSPARENT,
                Color32::from_rgba_unmultiplied(255, 255, 255, 18),
                Color32::TRANSPARENT,
                GLASS_BORDER,
                Color32::from_rgb(0xb8, 0xc2, 0xde),
                None,
            ),
        };

        let mut fill = lerp_color(base_fill, hover_fill, anim.hover);
        if anim.press > 0.01 {
            fill = lerp_color(fill, with_alpha(Color32::BLACK, fill.a()), anim.press * 0.14);
        }
        if anim.click_flash > 0.01 {
            fill = lerp_color(fill, with_alpha(Color32::WHITE, fill.a().max(210)), anim.click_flash * 0.22);
        }
        let border = lerp_color(base_border, hover_border, anim.hover);
        let spec_alpha = match spec.tone {
            ButtonTone::Primary => (68.0 + 42.0 * anim.hover) as u8,
            ButtonTone::Subtle => (28.0 * anim.hover) as u8,
            _ => (34.0 + 36.0 * anim.hover) as u8,
        };
        let glow_alpha = if matches!(spec.tone, ButtonTone::Primary) {
            (22.0 + 28.0 * anim.hover) as u8
        } else {
            (18.0 * anim.hover) as u8
        };

        paint_glass_surface(
            ui.painter(),
            draw_rect,
            GlassSurfaceSpec {
                fill,
                border,
                border_width: 1.0,
                radius: spec.radius,
                specular_alpha: spec_alpha,
                glow_color: glow_col,
                glow_alpha,
                glow_blur: 10.0,
            },
            motion.perf_tier(),
        );

        let text_pos = draw_rect.center() - galley.size() * 0.5;
        ui.painter().galley(text_pos, galley, text_col);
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

/// iOS / macOS spring toggle switch with `0.97` press scale and knob squash-and-stretch.
pub fn toggle_switch(
    ui: &mut Ui,
    motion: &mut MotionEngine,
    on: &mut bool,
    accent: Color32,
) -> Response {
    let desired_size = Vec2::new(48.0, 26.0);
    let (rect, mut response) = ui.allocate_exact_size(desired_size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }

    if ui.is_rect_visible(rect) {
        let held = response.is_pointer_button_down_on();
        let anim = motion.press_hover(response.id, response.hovered(), held, response.clicked());
        let how_on = motion
            .spring(response.id.with("pos"), if *on { 1.0 } else { 0.0 }, SpringSpec::BOUNCY)
            .clamp(-0.08, 1.08);
        let stretch = motion
            .spring(
                response.id.with("stretch"),
                if held { 1.0 } else { 0.0 },
                SpringSpec::SNAPPY,
            )
            .clamp(0.0, 1.0);

        let track_rect = rect.scale_from_center(anim.scale);
        let off_track = Color32::from_rgba_unmultiplied(255, 255, 255, 34);
        let track_bg = lerp_color(off_track, accent, how_on.clamp(0.0, 1.0));
        let border_col = lerp_color(
            Color32::from_rgba_unmultiplied(255, 255, 255, 28),
            with_alpha(Color32::WHITE, 96),
            anim.hover.max(how_on.clamp(0.0, 1.0) * 0.4),
        );

        let painter = ui.painter();
        let track_r = (track_rect.height() * 0.5).round() as u8;
        paint_glass_surface(
            painter,
            track_rect,
            GlassSurfaceSpec {
                fill: track_bg,
                border: border_col,
                border_width: 1.0,
                radius: track_r,
                specular_alpha: (32.0 + 36.0 * how_on.clamp(0.0, 1.0)) as u8,
                glow_color: Some(accent),
                glow_alpha: (30.0 * how_on.clamp(0.0, 1.0) * (0.5 + 0.5 * anim.hover)) as u8,
                glow_blur: 9.0,
            },
            motion.perf_tier(),
        );

        // Apple-style horizontal knob stretch while held down.
        let knob_h = (track_rect.height() - 6.0).max(16.0);
        let knob_w = knob_h + 5.0 * stretch;
        let left_x = track_rect.left() + 3.0;
        let right_x = track_rect.right() - 3.0 - knob_w;
        let knob_x = left_x + (right_x - left_x) * how_on;
        let knob_rect = Rect::from_min_size(
            egui::pos2(knob_x, track_rect.center().y - knob_h * 0.5),
            Vec2::new(knob_w, knob_h),
        );
        let knob_r = (knob_h * 0.5).round() as u8;

        // Subtle knob shadow + crisp white pill knob.
        painter.rect_filled(
            knob_rect.translate(Vec2::new(0.0, 1.5)),
            CornerRadius::same(knob_r),
            Color32::from_rgba_unmultiplied(0, 0, 0, 72),
        );
        painter.rect_filled(knob_rect, CornerRadius::same(knob_r), Color32::WHITE);
    }

    response
}

/// Apple macOS segmented glass control with a smoothly gliding frosted active pill.
pub fn glass_segmented(
    ui: &mut Ui,
    motion: &mut MotionEngine,
    id_salt: &str,
    current: &mut String,
    options: &[(&str, &str)],
    accent: Color32,
) -> bool {
    let count = options.len().max(1);
    let slot_w = match count {
        2 => 92.0,
        3 => 82.0,
        _ => 72.0,
    };
    let track_h = 30.0;
    let total_w = slot_w * count as f32 + 6.0;
    let (track_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, track_h), Sense::hover());

    let mut changed = false;
    let mut active_idx = options
        .iter()
        .position(|(k, _)| *k == current.as_str())
        .unwrap_or(0);

    let base_id = ui.make_persistent_id(id_salt);
    let inner = track_rect.shrink(3.0);
    let seg_w = inner.width() / count as f32;

    // Gather interactions before drawing sliding pill so selection responds immediately.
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
        let painter = ui.painter();
        paint_glass_surface(
            painter,
            track_rect,
            GlassSurfaceSpec {
                fill: Color32::from_rgba_unmultiplied(10, 12, 22, 165),
                border: GLASS_BORDER,
                border_width: 1.0,
                radius: 10,
                specular_alpha: 20,
                glow_color: None,
                glow_alpha: 0,
                glow_blur: 0.0,
            },
            motion.perf_tier(),
        );

        let slide_idx = motion
            .spring(base_id.with("slide"), active_idx as f32, SpringSpec::SMOOTH)
            .clamp(0.0, (count - 1) as f32);
        let pill_rect = Rect::from_min_size(
            egui::pos2(inner.left() + slide_idx * seg_w, inner.top()),
            Vec2::new(seg_w, inner.height()),
        );
        paint_glass_surface(
            painter,
            pill_rect,
            GlassSurfaceSpec {
                fill: tint_glass(Color32::from_rgba_unmultiplied(54, 62, 92, 215), accent, 0.28),
                border: with_alpha(lerp_color(Color32::WHITE, accent, 0.45), 115),
                border_width: 1.0,
                radius: 7,
                specular_alpha: 72,
                glow_color: Some(accent),
                glow_alpha: 28,
                glow_blur: 8.0,
            },
            motion.perf_tier(),
        );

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
                    lerp_color(TEXT_MUTED, TEXT_PRIMARY, anim.hover * 0.6),
                    Color32::WHITE,
                    active_t,
                );
                painter.text(
                    label_rect.center(),
                    Align2::CENTER_CENTER,
                    options[idx].1,
                    FontId::proportional(11.8),
                    text_col,
                );
            }
        }
    }

    changed
}

/// Custom flat-glass slider with spring-expanded Apple thumb, focus halo, and pill readout.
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
    let desired = Vec2::new(224.0, 28.0);
    let (full_rect, mut resp) = ui.allocate_exact_size(desired, Sense::click_and_drag());

    let pill_w = 56.0;
    let track_rect = Rect::from_min_max(
        egui::pos2(full_rect.left() + 8.0, full_rect.center().y - 3.0),
        egui::pos2(full_rect.right() - pill_w - 14.0, full_rect.center().y + 3.0),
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
            SpringSpec::PRESS,
        );

        let painter = ui.painter();
        // Track background
        painter.rect_filled(
            track_rect,
            CornerRadius::same(3),
            Color32::from_rgba_unmultiplied(255, 255, 255, 26),
        );
        // Active track fill
        let fill_w = (track_rect.width() * visual_t).max(0.0);
        let fill_rect = Rect::from_min_size(track_rect.min, Vec2::new(fill_w, track_rect.height()));
        painter.rect_filled(fill_rect, CornerRadius::same(3), accent);

        // Thumb with hover expansion & focus halo when dragging
        let thumb_center = egui::pos2(track_rect.left() + fill_w, track_rect.center().y);
        if active_anim > 0.02 {
            let halo_r = 11.5 + 3.0 * drag_anim;
            painter.circle_filled(
                thumb_center,
                halo_r,
                with_alpha(accent, ((38.0 + 42.0 * drag_anim) * active_anim) as u8),
            );
        }
        let thumb_r = 7.0 + 1.8 * active_anim - 0.8 * drag_anim;
        painter.circle_filled(
            thumb_center + Vec2::new(0.0, 1.2),
            thumb_r,
            Color32::from_rgba_unmultiplied(0, 0, 0, 90),
        );
        painter.circle_filled(thumb_center, thumb_r, Color32::WHITE);
        painter.circle_stroke(
            thumb_center,
            thumb_r,
            Stroke::new(1.0, with_alpha(accent, (95.0 + 110.0 * active_anim) as u8)),
        );

        // Sleek flat-glass readout capsule
        let pill_rect = Rect::from_min_size(
            egui::pos2(full_rect.right() - pill_w, full_rect.center().y - 12.0),
            Vec2::new(pill_w, 24.0),
        );
        paint_glass_surface(
            painter,
            pill_rect,
            GlassSurfaceSpec {
                fill: lerp_color(
                    GLASS_CONTROL_FILL,
                    tint_glass(GLASS_CONTROL_HOVER, accent, 0.22),
                    active_anim,
                ),
                border: lerp_color(GLASS_BORDER, with_alpha(accent, 145), active_anim),
                border_width: 1.0,
                radius: 7,
                specular_alpha: (24.0 + 30.0 * active_anim) as u8,
                glow_color: None,
                glow_alpha: 0,
                glow_blur: 0.0,
            },
            motion.perf_tier(),
        );
        painter.text(
            pill_rect.center(),
            Align2::CENTER_CENTER,
            readout,
            FontId::monospace(11.0),
            lerp_color(TEXT_MUTED, TEXT_PRIMARY, 0.45 + 0.55 * active_anim),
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

/// Frosted glass setting row card with animated left accent hover bar and staggered entrance.
pub fn setting_card<R>(
    ui: &mut Ui,
    motion: &mut MotionEngine,
    title: &str,
    description: &str,
    accent: Color32,
    entrance: EntranceAnim,
    add_control: impl FnOnce(&mut Ui, &mut MotionEngine) -> R,
) -> R {
    let card_id = ui.make_persistent_id(("setting_card", title));
    let hover_val = motion.spring(card_id.with("hover"), 0.0, SpringSpec::SNAPPY);

    let bg = multiply_alpha(lerp_color(GLASS_CARD_FILL, GLASS_CARD_HOVER, hover_val), entrance.alpha);
    let border = multiply_alpha(
        lerp_color(GLASS_BORDER, with_alpha(lerp_color(Color32::WHITE, accent, 0.45), 68), hover_val),
        entrance.alpha,
    );

    if entrance.offset_y.abs() > 0.05 {
        ui.add_space(entrance.offset_y.max(0.0) * 0.4);
    }

    let frame = Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(13))
        .inner_margin(Margin::symmetric(16, 11));

    let inner = frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.set_opacity(entrance.alpha);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                let text_w = (ui.available_width() - 260.0).max(150.0);
                ui.set_max_width(text_w);
                ui.label(
                    egui::RichText::new(title)
                        .size(13.5)
                        .strong()
                        .color(Color32::from_rgb(0xf2, 0xf6, 0xfc)),
                );
                if !description.is_empty() {
                    ui.label(
                        egui::RichText::new(description)
                            .size(11.8)
                            .color(Color32::from_rgb(0x94, 0xa0, 0xc2)),
                    );
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                add_control(ui, motion)
            })
            .inner
        })
        .inner
    });

    let card_rect = inner.response.rect;
    let is_hovered = ui.rect_contains_pointer(card_rect);
    let next_hover = motion.spring(
        card_id.with("hover"),
        if is_hovered { 1.0 } else { 0.0 },
        SpringSpec::SNAPPY,
    );

    if ui.is_rect_visible(card_rect) {
        let p = ui.painter();
        // Top glass specular line
        if card_rect.width() > 30.0 {
            let y = card_rect.top() + 1.0;
            p.line_segment(
                [
                    egui::pos2(card_rect.left() + 12.0, y),
                    egui::pos2(card_rect.right() - 12.0, y),
                ],
                Stroke::new(
                    1.0,
                    multiply_alpha(
                        with_alpha(GLASS_SPECULAR_TOP, (30.0 + 36.0 * next_hover) as u8),
                        entrance.alpha,
                    ),
                ),
            );
        }
        // Animated left 3px accent pill growing vertically on hover
        if next_hover > 0.02 {
            let bar_h = (card_rect.height() - 16.0).max(8.0) * next_hover;
            let bar_rect = Rect::from_center_size(
                egui::pos2(card_rect.left() + 2.5, card_rect.center().y),
                Vec2::new(3.0, bar_h),
            );
            p.rect_filled(
                bar_rect,
                CornerRadius::same(2),
                multiply_alpha(with_alpha(accent, (215.0 * next_hover) as u8), entrance.alpha),
            );
        }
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
            let (badge_rect, b_resp) = ui.allocate_exact_size(Vec2::new(86.0, 26.0), Sense::hover());
            if ui.is_rect_visible(badge_rect) {
                let anim = motion.press_hover(b_resp.id, resp.hovered() || b_resp.hovered(), false, false);
                let draw_r = badge_rect.scale_from_center(anim.scale);
                paint_glass_surface(
                    ui.painter(),
                    draw_r,
                    GlassSurfaceSpec {
                        fill: GLASS_CONTROL_FILL,
                        border: lerp_color(GLASS_BORDER, with_alpha(c, 165), anim.hover),
                        border_width: 1.0,
                        radius: 8,
                        specular_alpha: 34,
                        glow_color: None,
                        glow_alpha: 0,
                        glow_blur: 0.0,
                    },
                    motion.perf_tier(),
                );
                let dot_c = egui::pos2(draw_r.left() + 13.0, draw_r.center().y);
                ui.painter().circle_filled(dot_c, 6.0, c);
                ui.painter().circle_stroke(
                    dot_c,
                    6.0,
                    Stroke::new(1.0, with_alpha(Color32::WHITE, 120)),
                );
                let buf = format_hex_upper_buf(c);
                let hex_str = std::str::from_utf8(&buf).unwrap_or("#7C5CFF");
                ui.painter().text(
                    egui::pos2(draw_r.left() + 26.0, draw_r.center().y),
                    Align2::LEFT_CENTER,
                    hex_str,
                    FontId::monospace(11.0),
                    TEXT_PRIMARY,
                );
            }
        });
    });
    changed
}

/// Interactive flat-glass preset card with `0.97` press scale, animated active pill,
/// and palette dot expansion on hover.
pub fn preset_card(
    ui: &mut Ui,
    motion: &mut MotionEngine,
    preset: &PresetMeta,
    active: bool,
    entrance: EntranceAnim,
) -> bool {
    let desired = Vec2::new(ui.available_width(), 92.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());

    if ui.is_rect_visible(rect) {
        let anim = motion.press_hover(
            response.id,
            response.hovered(),
            response.is_pointer_button_down_on(),
            response.clicked(),
        );
        let active_t = motion.spring(
            response.id.with("active"),
            if active { 1.0 } else { 0.0 },
            SpringSpec::BOUNCY,
        );
        let c0 = hex_to_color32(preset.colors[0]);
        let draw_rect = rect
            .translate(Vec2::new(0.0, entrance.offset_y * 0.5))
            .scale_from_center(anim.scale * entrance.scale);

        let base_fill = lerp_color(GLASS_CARD_FILL, GLASS_CARD_HOVER, anim.hover);
        let fill = multiply_alpha(
            lerp_color(base_fill, tint_glass(GLASS_CARD_ACTIVE, c0, 0.14), active_t.clamp(0.0, 1.0)),
            entrance.alpha,
        );
        let border = multiply_alpha(
            lerp_color(
                GLASS_BORDER,
                with_alpha(c0, 195),
                anim.hover.max(active_t.clamp(0.0, 1.0)),
            ),
            entrance.alpha,
        );

        paint_glass_surface(
            ui.painter(),
            draw_rect,
            GlassSurfaceSpec {
                fill,
                border,
                border_width: if active_t > 0.2 { 1.4 } else { 1.0 },
                radius: 14,
                specular_alpha: ((38.0 + 42.0 * anim.hover.max(active_t.clamp(0.0, 1.0))) * entrance.alpha) as u8,
                glow_color: Some(c0),
                glow_alpha: ((24.0 * active_t.clamp(0.0, 1.0) + 18.0 * anim.hover) * entrance.alpha) as u8,
                glow_blur: 14.0,
            },
            motion.perf_tier(),
        );

        let p = ui.painter();
        p.text(
            draw_rect.left_top() + Vec2::new(14.0, 14.0),
            Align2::LEFT_TOP,
            preset.name,
            FontId::proportional(13.5),
            multiply_alpha(TEXT_PRIMARY, entrance.alpha),
        );

        // 3 palette dots smoothly scaling and spreading on hover.
        for (i, hex) in preset.colors.iter().enumerate() {
            let spread = 17.0 + 3.0 * anim.hover;
            let cx = draw_rect.right() - 18.0 - (2 - i) as f32 * spread;
            let cy = draw_rect.top() + 21.0;
            let dot_r = 5.5 + 1.5 * anim.hover;
            p.circle_filled(
                egui::pos2(cx, cy),
                dot_r,
                multiply_alpha(hex_to_color32(hex), entrance.alpha),
            );
            p.circle_stroke(
                egui::pos2(cx, cy),
                dot_r,
                Stroke::new(1.0, multiply_alpha(with_alpha(Color32::WHITE, 95), entrance.alpha)),
            );
        }

        let sub_rect = Rect::from_min_max(
            draw_rect.left_top() + Vec2::new(14.0, 40.0),
            draw_rect.right_bottom() - Vec2::new(14.0, 12.0),
        );
        let galley = p.layout(
            preset.subtitle.to_string(),
            FontId::proportional(11.4),
            multiply_alpha(TEXT_MUTED, entrance.alpha),
            sub_rect.width(),
        );
        p.galley(sub_rect.left_top(), galley, multiply_alpha(TEXT_MUTED, entrance.alpha));

        // Animated "✓ Activo" glass pill popping in with bouncy spring.
        if active_t > 0.02 {
            let pill_scale = (0.7 + 0.3 * active_t).clamp(0.5, 1.15);
            let pill_rect = Rect::from_min_size(
                egui::pos2(draw_rect.right() - 78.0, draw_rect.bottom() - 28.0),
                Vec2::new(66.0, 20.0),
            )
            .scale_from_center(pill_scale);
            let a = (active_t.clamp(0.0, 1.0) * entrance.alpha).clamp(0.0, 1.0);
            p.rect_filled(
                pill_rect,
                CornerRadius::same(10),
                multiply_alpha(with_alpha(c0, 62), a),
            );
            p.rect_stroke(
                pill_rect,
                CornerRadius::same(10),
                Stroke::new(1.0, multiply_alpha(with_alpha(c0, 185), a)),
                StrokeKind::Inside,
            );
            p.text(
                pill_rect.center(),
                Align2::CENTER_CENTER,
                "✓ Activo",
                FontId::proportional(10.0),
                multiply_alpha(Color32::WHITE, a),
            );
        }
    }

    response.clicked()
}

/// Live miniature desktop with spring-morphed height, dock margin, corner radius,
/// opacity, and icon alignment. Zero per-frame heap allocations.
pub fn taskbar_preview(ui: &mut Ui, motion: &mut MotionEngine, cfg: &TaskbarConfig) {
    let desired = Vec2::new(ui.available_width(), 150.0);
    let (rect, _resp) = ui.allocate_exact_size(desired, Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }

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
        3.0
    };
    let target_bottom = if is_dock { 10.0 } else { 3.0 };
    let target_rad = if is_dock {
        (cfg.dock_corner_radius as f32).min(target_h * 0.5)
    } else {
        2.0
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
        SpringSpec::SMOOTH,
    );

    let p = ui.painter_at(rect);
    p.rect_filled(rect, CornerRadius::same(14), Color32::from_rgb(0x11, 0x15, 0x2c));
    p.circle_filled(
        rect.left_top() + Vec2::new(rect.width() * 0.24, rect.height() * 0.65),
        rect.height() * 0.56,
        Color32::from_rgba_unmultiplied(124, 92, 255, 76),
    );
    p.circle_filled(
        rect.left_top() + Vec2::new(rect.width() * 0.72, rect.height() * 0.72),
        rect.height() * 0.50,
        Color32::from_rgba_unmultiplied(0, 212, 255, 62),
    );
    p.circle_filled(
        rect.left_top() + Vec2::new(rect.width() * 0.50, rect.height() * 0.80),
        rect.height() * 0.42,
        Color32::from_rgba_unmultiplied(245, 158, 11, 52),
    );
    paint_glass_surface(
        &p,
        rect,
        GlassSurfaceSpec {
            fill: Color32::from_rgba_unmultiplied(12, 16, 30, 42),
            border: GLASS_BORDER_HOVER,
            border_width: 1.0,
            radius: 14,
            specular_alpha: 48,
            glow_color: None,
            glow_alpha: 0,
            glow_blur: 0.0,
        },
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
    p.text(
        rect.left_top() + Vec2::new(14.0, 12.0),
        Align2::LEFT_TOP,
        header_txt,
        FontId::proportional(11.8),
        with_alpha(TEXT_PRIMARY, 215),
    );
    p.text(
        rect.right_top() + Vec2::new(-14.0, 12.0),
        Align2::RIGHT_TOP,
        style_label,
        FontId::monospace(10.5),
        with_alpha(TEXT_PRIMARY, 185),
    );

    if cfg.enabled && cfg.style == "hidden" {
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "Barra de tareas oculta (útil con la Barra Linux)",
            FontId::proportional(13.0),
            TEXT_MUTED,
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
            Color32::from_rgba_unmultiplied(28, 32, 46, 225),
            Color32::from_rgba_unmultiplied(255, 255, 255, 42),
        )
    } else {
        match cfg.style.as_str() {
            "transparent" => (
                with_alpha(base, 24),
                Color32::from_rgba_unmultiplied(255, 255, 255, 52),
            ),
            "blur" => (
                with_alpha(base, (cfg.opacity / 2).clamp(55, 220) as u8),
                Color32::from_rgba_unmultiplied(255, 255, 255, 68),
            ),
            "acrylic" => (
                with_alpha(base, cfg.opacity.clamp(40, 235) as u8),
                Color32::from_rgba_unmultiplied(255, 255, 255, 86),
            ),
            _ => (
                with_alpha(base, 250),
                Color32::from_rgba_unmultiplied(255, 255, 255, 54),
            ),
        }
    };

    paint_glass_surface(
        &p,
        bar_rect,
        GlassSurfaceSpec {
            fill: target_fill,
            border: target_border,
            border_width: 1.0,
            radius,
            specular_alpha: 64,
            glow_color: None,
            glow_alpha: 0,
            glow_blur: 0.0,
        },
        motion.perf_tier(),
    );

    // Fixed stack array avoids heap allocation on every frame.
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
    icons[count] = Color32::from_rgb(34, 197, 94);
    count += 1;
    icons[count] = Color32::from_rgb(244, 63, 94);
    count += 1;

    let icon_sz = (bar_h - 14.0).max(14.0);
    let gap = 8.0;
    let total_w = count as f32 * (icon_sz + gap) - gap;
    let left_sx = bar_rect.left() + 14.0;
    let center_sx = bar_rect.center().x - total_w * 0.5;
    let sx = left_sx + (center_sx - left_sx) * align_t;
    let sy = bar_rect.center().y - icon_sz * 0.5;
    for (i, ic) in icons.iter().enumerate().take(count) {
        let ir = Rect::from_min_size(
            egui::pos2(sx + i as f32 * (icon_sz + gap), sy),
            Vec2::splat(icon_sz),
        );
        p.rect_filled(ir, CornerRadius::same(4), *ic);
    }

    if !cfg.hide_widgets && align_t > 0.5 {
        let wr = Rect::from_min_size(
            egui::pos2(bar_rect.left() + 12.0, bar_rect.center().y - 6.0),
            Vec2::new(26.0, 12.0),
        );
        p.rect_filled(
            wr,
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(255, 255, 255, 85),
        );
    }

    let clock_txt = if cfg.show_clock_seconds {
        "20:06:42"
    } else {
        "20:06"
    };
    p.text(
        egui::pos2(bar_rect.right() - 12.0, bar_rect.center().y),
        Align2::RIGHT_CENTER,
        clock_txt,
        FontId::monospace(10.0),
        with_alpha(TEXT_PRIMARY, 228),
    );
    ui.add_space(6.0);
}

/// Floating Dynamic-Island style glass toast notification that never shifts layout.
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

    let alpha = enter.clamp(0.0, 1.0);
    let y_off = 14.0 - (1.0 - alpha) * 28.0;
    let progress_left = (1.0 - elapsed / TOTAL_LIFE).clamp(0.0, 1.0);
    let text = msg.clone();

    egui::Area::new(egui::Id::unique("winux_dynamic_toast"))
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_TOP, [0.0, y_off])
        .interactable(false)
        .show(ctx, |ui| {
            let galley = ui.painter().layout_no_wrap(
                text,
                FontId::proportional(12.5),
                multiply_alpha(TEXT_PRIMARY, alpha),
            );
            let w = (galley.size().x + 50.0).clamp(180.0, 560.0);
            let h = 38.0;
            let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
            let draw_rect = rect.scale_from_center(0.90 + 0.10 * alpha);
            let p = ui.painter();

            paint_glass_surface(
                p,
                draw_rect,
                GlassSurfaceSpec {
                    fill: multiply_alpha(GLASS_TOAST_FILL, alpha),
                    border: multiply_alpha(with_alpha(accent, 145), alpha),
                    border_width: 1.0,
                    radius: 19,
                    specular_alpha: (64.0 * alpha) as u8,
                    glow_color: Some(accent),
                    glow_alpha: (32.0 * alpha) as u8,
                    glow_blur: 14.0,
                },
                motion.perf_tier(),
            );

            // Pulsing live accent status dot
            let pulse = 0.72 + 0.28 * (motion.elapsed_time() as f32 * 5.0).sin().abs();
            let dot_pos = egui::pos2(draw_rect.left() + 18.0, draw_rect.center().y - 1.0);
            p.circle_filled(
                dot_pos,
                6.0 * pulse,
                multiply_alpha(with_alpha(SUCCESS_GREEN, 65), alpha),
            );
            p.circle_filled(dot_pos, 3.8, multiply_alpha(SUCCESS_GREEN, alpha));

            p.galley(
                egui::pos2(draw_rect.left() + 32.0, draw_rect.center().y - galley.size().y * 0.5 - 1.0),
                galley,
                multiply_alpha(TEXT_PRIMARY, alpha),
            );

            // Thin countdown progress line inside bottom of pill
            let track_x0 = draw_rect.left() + 20.0;
            let track_w = (draw_rect.width() - 40.0).max(10.0);
            let track_y = draw_rect.bottom() - 4.0;
            p.line_segment(
                [
                    egui::pos2(track_x0, track_y),
                    egui::pos2(track_x0 + track_w * progress_left, track_y),
                ],
                Stroke::new(2.0, multiply_alpha(with_alpha(accent, 195), alpha)),
            );
        });
}

/// Centered frosted glass confirmation modal scaling smoothly from `0.92 -> 1.0`.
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
            SpringSpec::SMOOTH,
        )
        .clamp(0.0, 1.0);

    if !open && t < 0.01 {
        return None;
    }

    let screen = ctx.content_rect();
    let eased = ease_out_cubic(t);

    // Dimmed backdrop covering the window
    egui::Area::new(egui::Id::unique("winux_modal_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(
                rect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(4, 6, 12, (165.0 * eased) as u8),
            );
            let _ = resp;
        });

    let mut result = None;
    egui::Area::new(egui::Id::unique("winux_modal_card"))
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, [0.0, (1.0 - eased) * 14.0])
        .show(ctx, |ui| {
            ui.set_opacity(eased);
            let frame = Frame::new()
                .fill(multiply_alpha(GLASS_MODAL_FILL, eased))
                .stroke(Stroke::new(1.0, multiply_alpha(GLASS_BORDER_HOVER, eased)))
                .corner_radius(CornerRadius::same(18))
                .shadow(Shadow {
                    offset: [0, 14],
                    blur: 32,
                    spread: 0,
                    color: Color32::from_rgba_unmultiplied(0, 0, 0, (165.0 * eased) as u8),
                })
                .inner_margin(Margin::same(22));

            let shown = frame.show(ui, |ui| {
                ui.set_width(390.0);
                ui.label(
                    egui::RichText::new("Restaurar Windows original")
                        .size(17.0)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(
                        "¿Deseas restaurar la barra de tareas, bordes de ventana y desactivar los extras de Linux? Tu configuración guardada permanecerá segura.",
                    )
                    .size(12.8)
                    .color(TEXT_MUTED),
                );
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    if danger_button(ui, motion, "Sí, restaurar todo", false).clicked() {
                        result = Some(true);
                    }
                    ui.add_space(4.0);
                    if glass_button(ui, motion, "Cancelar", accent, false).clicked() {
                        result = Some(false);
                    }
                });
            });

            if ui.is_rect_visible(shown.response.rect) {
                let r = shown.response.rect;
                let y = r.top() + 1.0;
                ui.painter().line_segment(
                    [egui::pos2(r.left() + 16.0, y), egui::pos2(r.right() - 16.0, y)],
                    Stroke::new(1.0, multiply_alpha(GLASS_SPECULAR_TOP, eased)),
                );
            }
        });

    result
}
