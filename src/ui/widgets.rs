use crate::config::{PresetMeta, TaskbarConfig};
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::motion::{ease_out_cubic, EntranceAnim, MotionEngine, PerfTier, SpringSpec};
use crate::ui::theme::{
    color32_to_hex, hex_to_color32, lerp_color, multiply_alpha, scale_color, tint_glass,
    with_alpha, DANGER_RED, GLASS_BORDER, GLASS_BORDER_HOVER, GLASS_CARD_ACTIVE, GLASS_CARD_FILL,
    GLASS_CARD_HOVER, GLASS_CONTROL_FILL, GLASS_CONTROL_HOVER, GLASS_MODAL_FILL,
    GLASS_TOAST_FILL, SUCCESS_GREEN, TEXT_MUTED, TEXT_PRIMARY,
};
use eframe::egui::epaint::RectShape;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Frame, Key, Layout, Margin, Rect,
    Response, Sense, Shadow, Stroke, StrokeKind, TextureId, Ui, Vec2,
};
use std::time::Instant;

/// Parameters for painting a true flat frosted-glass surface with whisper-thin border.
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
            radius: 12,
            specular_alpha: 0,
            glow_color: None,
            glow_alpha: 0,
            glow_blur: 0.0,
        }
    }
}

/// Paints a true flat-glass rectangle with an inside hairline border.
/// Outer neon blur halos and fake-3D top bevel lines are intentionally omitted.
pub fn paint_glass_surface(
    painter: &egui::Painter,
    rect: Rect,
    spec: GlassSurfaceSpec,
    perf_tier: PerfTier,
) {
    let _ = (
        spec.specular_alpha,
        spec.glow_color,
        spec.glow_alpha,
        spec.glow_blur,
        perf_tier,
    );
    let cr = CornerRadius::same(spec.radius);
    let stroke = if spec.border_width > 0.0 && spec.border.a() > 0 {
        Stroke::new(spec.border_width, spec.border)
    } else {
        Stroke::NONE
    };
    painter.add(RectShape::new(rect, cr, spec.fill, stroke, StrokeKind::Inside));
}

pub fn page_header(ui: &mut Ui, title: &str, subtitle: &str, entrance: EntranceAnim) {
    if entrance.offset_y.abs() > 0.05 {
        ui.add_space(entrance.offset_y.max(0.0));
    }
    ui.scope(|ui| {
        ui.set_opacity(entrance.alpha);
        ui.label(
            egui::RichText::new(title)
                .size(23.0)
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.add_space(2.0);
        ui.label(egui::RichText::new(subtitle).size(12.8).color(TEXT_MUTED));
    });
    ui.add_space(12.0);
}

/// Clean uppercase section label with generous flat breathing room (no noisy divider line).
pub fn section_label(ui: &mut Ui, text_upper: &str) {
    ui.add_space(14.0);
    ui.label(
        egui::RichText::new(text_upper)
            .size(10.5)
            .strong()
            .color(TEXT_MUTED),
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
            radius: 10,
        }
    }

    pub fn with_icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
}

/// Tactile flat-glass button with Apple `0.97` scale press feedback, aligned vector icon,
/// subtle hover tint, and click flash.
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
        (content_w + 26.0).max(80.0).min(ui.available_width().max(80.0))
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

        let (base_fill, hover_fill, base_border, hover_border, text_col) = match spec.tone {
            ButtonTone::Primary => (
                with_alpha(spec.accent, 235),
                scale_color(spec.accent, 1.12),
                Color32::TRANSPARENT,
                Color32::TRANSPARENT,
                Color32::WHITE,
            ),
            ButtonTone::Glass => (
                GLASS_CONTROL_FILL,
                GLASS_CONTROL_HOVER,
                GLASS_BORDER,
                GLASS_BORDER_HOVER,
                TEXT_PRIMARY,
            ),
            ButtonTone::Danger => (
                with_alpha(DANGER_RED, 28),
                with_alpha(DANGER_RED, 52),
                with_alpha(DANGER_RED, 88),
                with_alpha(DANGER_RED, 155),
                Color32::from_rgb(0xff, 0xb8, 0xb2),
            ),
            ButtonTone::Subtle => (
                Color32::TRANSPARENT,
                Color32::from_rgba_unmultiplied(255, 255, 255, 14),
                Color32::TRANSPARENT,
                GLASS_BORDER,
                TEXT_MUTED,
            ),
        };

        let mut fill = lerp_color(base_fill, hover_fill, anim.hover);
        if anim.press > 0.01 {
            fill = lerp_color(fill, with_alpha(Color32::BLACK, fill.a()), anim.press * 0.14);
        }
        if anim.click_flash > 0.01 {
            fill = lerp_color(
                fill,
                with_alpha(Color32::WHITE, fill.a().max(180)),
                anim.click_flash * 0.20,
            );
        }
        let border = lerp_color(base_border, hover_border, anim.hover);

        paint_glass_surface(
            ui.painter(),
            draw_rect,
            GlassSurfaceSpec {
                fill,
                border,
                border_width: if border.a() > 0 { 1.0 } else { 0.0 },
                radius: spec.radius,
                specular_alpha: 0,
                glow_color: None,
                glow_alpha: 0,
                glow_blur: 0.0,
            },
            motion.perf_tier(),
        );

        let clip = draw_rect.shrink2(Vec2::new(6.0, 2.0));
        let p = ui.painter().with_clip_rect(clip);
        let start_x = draw_rect.center().x - content_w * 0.5;
        let text_x = if let Some(icon) = spec.icon {
            let icon_center = egui::pos2(start_x + icon_sz * 0.5, draw_rect.center().y);
            paint_icon(&p, icon, icon_center, icon_sz, text_col);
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

/// Pure flat iOS / macOS spring toggle switch with `0.97` press scale and knob stretch.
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
        let off_track = Color32::from_rgba_unmultiplied(255, 255, 255, 28);
        let track_bg = lerp_color(off_track, accent, how_on.clamp(0.0, 1.0));
        let border_col = lerp_color(
            Color32::from_rgba_unmultiplied(255, 255, 255, 20),
            Color32::from_rgba_unmultiplied(255, 255, 255, 44),
            anim.hover.max(how_on.clamp(0.0, 1.0) * 0.3),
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
                specular_alpha: 0,
                glow_color: None,
                glow_alpha: 0,
                glow_blur: 0.0,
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
        painter.rect_filled(knob_rect, CornerRadius::same(knob_r), Color32::WHITE);
    }

    response
}

/// Flat glass segmented control with responsive width and smoothly gliding pill.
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
        2 => 88.0,
        3 => 78.0,
        _ => 70.0,
    };
    let track_h = 30.0;
    let total_w = (ideal_slot_w * count as f32 + 6.0).min(ui.available_width().max(120.0));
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
        let painter = ui.painter();
        paint_glass_surface(
            painter,
            track_rect,
            GlassSurfaceSpec {
                fill: Color32::from_rgba_unmultiplied(255, 255, 255, 10),
                border: GLASS_BORDER,
                border_width: 1.0,
                radius: 9,
                specular_alpha: 0,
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
                fill: tint_glass(Color32::from_rgba_unmultiplied(255, 255, 255, 26), accent, 0.22),
                border: Color32::from_rgba_unmultiplied(255, 255, 255, 34),
                border_width: 1.0,
                radius: 7,
                specular_alpha: 0,
                glow_color: None,
                glow_alpha: 0,
                glow_blur: 0.0,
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
                    lerp_color(TEXT_MUTED, TEXT_PRIMARY, anim.hover * 0.65),
                    Color32::WHITE,
                    active_t,
                );
                let clipped = painter.with_clip_rect(seg_rect.shrink2(Vec2::new(3.0, 0.0)));
                clipped.text(
                    label_rect.center(),
                    Align2::CENTER_CENTER,
                    options[idx].1,
                    FontId::proportional(11.6),
                    text_col,
                );
            }
        }
    }

    changed
}

/// Responsive flat-glass slider with spring-expanded Apple thumb and pill readout.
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
        painter.rect_filled(
            track_rect,
            CornerRadius::same(3),
            Color32::from_rgba_unmultiplied(255, 255, 255, 22),
        );
        let fill_w = (track_rect.width() * visual_t).max(0.0);
        let fill_rect = Rect::from_min_size(track_rect.min, Vec2::new(fill_w, track_rect.height()));
        painter.rect_filled(fill_rect, CornerRadius::same(3), accent);

        let thumb_center = egui::pos2(track_rect.left() + fill_w, track_rect.center().y);
        if active_anim > 0.02 {
            let halo_r = 10.5 + 2.6 * drag_anim;
            painter.circle_filled(
                thumb_center,
                halo_r,
                with_alpha(accent, ((32.0 + 34.0 * drag_anim) * active_anim) as u8),
            );
        }
        let thumb_r = 6.8 + 1.4 * active_anim - 0.6 * drag_anim;
        painter.circle_filled(thumb_center, thumb_r, Color32::WHITE);

        let pill_rect = Rect::from_min_size(
            egui::pos2(full_rect.right() - pill_w, full_rect.center().y - 12.0),
            Vec2::new(pill_w, 24.0),
        );
        paint_glass_surface(
            painter,
            pill_rect,
            GlassSurfaceSpec {
                fill: lerp_color(GLASS_CONTROL_FILL, GLASS_CONTROL_HOVER, active_anim),
                border: lerp_color(GLASS_BORDER, GLASS_BORDER_HOVER, active_anim),
                border_width: 1.0,
                radius: 7,
                specular_alpha: 0,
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
            FontId::monospace(10.8),
            lerp_color(TEXT_MUTED, TEXT_PRIMARY, 0.5 + 0.5 * active_anim),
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

/// True flat frosted-glass setting card with responsive stacking on narrow screens
/// and single-stepped hover spring (no oscillation bug).
pub fn setting_card<R>(
    ui: &mut Ui,
    motion: &mut MotionEngine,
    title: &str,
    description: &str,
    _accent: Color32,
    entrance: EntranceAnim,
    add_control: impl FnOnce(&mut Ui, &mut MotionEngine) -> R,
) -> R {
    let card_id = ui.make_persistent_id(("setting_card", title));
    // Read previous frame's hover value without stepping the spring twice in one frame.
    let hover_val = motion.peek_spring(card_id.with("hover")).clamp(0.0, 1.0);

    let bg = multiply_alpha(
        lerp_color(GLASS_CARD_FILL, GLASS_CARD_HOVER, hover_val),
        entrance.alpha,
    );
    let border = multiply_alpha(
        lerp_color(GLASS_BORDER, GLASS_BORDER_HOVER, hover_val),
        entrance.alpha,
    );

    if entrance.offset_y.abs() > 0.05 {
        ui.add_space(entrance.offset_y.max(0.0) * 0.35);
    }

    let stacked = ui.available_width() < 500.0;
    let frame = Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(16, 12));

    let inner = frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.set_opacity(entrance.alpha);
        if stacked {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new(title)
                        .size(13.2)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                if !description.is_empty() {
                    ui.label(
                        egui::RichText::new(description)
                            .size(11.6)
                            .color(TEXT_MUTED),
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
                    let text_w = (ui.available_width() - 248.0).max(160.0);
                    ui.set_max_width(text_w);
                    ui.label(
                        egui::RichText::new(title)
                            .size(13.2)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    if !description.is_empty() {
                        ui.label(
                            egui::RichText::new(description)
                                .size(11.6)
                                .color(TEXT_MUTED),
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
    let is_hovered = ui.rect_contains_pointer(card_rect);
    let _ = motion.spring(
        card_id.with("hover"),
        if is_hovered { 1.0 } else { 0.0 },
        SpringSpec::SNAPPY,
    );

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
                let anim = motion.press_hover(
                    b_resp.id,
                    resp.hovered() || b_resp.hovered(),
                    false,
                    false,
                );
                let draw_r = badge_rect.scale_from_center(anim.scale);
                paint_glass_surface(
                    ui.painter(),
                    draw_r,
                    GlassSurfaceSpec {
                        fill: GLASS_CONTROL_FILL,
                        border: lerp_color(GLASS_BORDER, GLASS_BORDER_HOVER, anim.hover),
                        border_width: 1.0,
                        radius: 8,
                        specular_alpha: 0,
                        glow_color: None,
                        glow_alpha: 0,
                        glow_blur: 0.0,
                    },
                    motion.perf_tier(),
                );
                let dot_c = egui::pos2(draw_r.left() + 13.0, draw_r.center().y);
                ui.painter().circle_filled(dot_c, 5.5, c);
                ui.painter().circle_stroke(
                    dot_c,
                    5.5,
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 80)),
                );
                let buf = format_hex_upper_buf(c);
                let hex_str = std::str::from_utf8(&buf).unwrap_or("#7C5CFF");
                ui.painter().text(
                    egui::pos2(draw_r.left() + 26.0, draw_r.center().y),
                    Align2::LEFT_CENTER,
                    hex_str,
                    FontId::monospace(10.8),
                    TEXT_PRIMARY,
                );
            }
        });
    });
    changed
}

/// True flat-glass preset card with `0.97` press scale, clipped non-overlapping header/subtitle,
/// and minimalist vector `Icon::Check` active badge.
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
        let active_clamped = active_t.clamp(0.0, 1.0);
        let c0 = hex_to_color32(preset.colors[0]);
        let draw_rect = rect
            .translate(Vec2::new(0.0, entrance.offset_y * 0.45))
            .scale_from_center(anim.scale * entrance.scale);

        let base_fill = lerp_color(GLASS_CARD_FILL, GLASS_CARD_HOVER, anim.hover);
        let fill = multiply_alpha(
            lerp_color(base_fill, tint_glass(GLASS_CARD_ACTIVE, c0, 0.14), active_clamped),
            entrance.alpha,
        );
        let border = multiply_alpha(
            lerp_color(
                lerp_color(GLASS_BORDER, GLASS_BORDER_HOVER, anim.hover),
                with_alpha(c0, 145),
                active_clamped,
            ),
            entrance.alpha,
        );

        paint_glass_surface(
            ui.painter(),
            draw_rect,
            GlassSurfaceSpec {
                fill,
                border,
                border_width: 1.0,
                radius: 13,
                specular_alpha: 0,
                glow_color: None,
                glow_alpha: 0,
                glow_blur: 0.0,
            },
            motion.perf_tier(),
        );

        let p = ui.painter();

        // Clipped header title so it never collides with top-right palette dots.
        let title_clip = Rect::from_min_max(
            draw_rect.left_top() + Vec2::new(14.0, 12.0),
            egui::pos2((draw_rect.right() - 78.0).max(draw_rect.left() + 80.0), draw_rect.top() + 34.0),
        );
        let title_p = p.with_clip_rect(title_clip);
        let title_galley = title_p.layout_no_wrap(
            preset.name.to_string(),
            FontId::proportional(13.2),
            multiply_alpha(TEXT_PRIMARY, entrance.alpha),
        );
        title_p.galley(title_clip.left_top(), title_galley, multiply_alpha(TEXT_PRIMARY, entrance.alpha));

        // 3 flat palette dots smoothly scaling on hover.
        for (i, hex) in preset.colors.iter().enumerate() {
            let spread = 15.0 + 1.5 * anim.hover;
            let cx = draw_rect.right() - 18.0 - (2 - i) as f32 * spread;
            let cy = draw_rect.top() + 20.0;
            let dot_r = 4.8 + 1.0 * anim.hover;
            p.circle_filled(
                egui::pos2(cx, cy),
                dot_r,
                multiply_alpha(hex_to_color32(hex), entrance.alpha),
            );
            p.circle_stroke(
                egui::pos2(cx, cy),
                dot_r,
                Stroke::new(1.0, multiply_alpha(with_alpha(Color32::WHITE, 60), entrance.alpha)),
            );
        }

        // Clipped subtitle area reserved strictly above the bottom active pill.
        let sub_rect = Rect::from_min_max(
            draw_rect.left_top() + Vec2::new(14.0, 37.0),
            draw_rect.right_bottom() - Vec2::new(14.0, 26.0),
        );
        let sub_p = p.with_clip_rect(sub_rect);
        let galley = sub_p.layout(
            preset.subtitle.to_string(),
            FontId::proportional(11.3),
            multiply_alpha(TEXT_MUTED, entrance.alpha),
            sub_rect.width(),
        );
        sub_p.galley(sub_rect.left_top(), galley, multiply_alpha(TEXT_MUTED, entrance.alpha));

        // Minimalist flat active pill with procedural Check vector icon.
        if active_t > 0.02 {
            let pill_scale = (0.76 + 0.24 * active_t).clamp(0.55, 1.12);
            let pill_rect = Rect::from_min_size(
                egui::pos2(draw_rect.right() - 78.0, draw_rect.bottom() - 26.0),
                Vec2::new(66.0, 19.0),
            )
            .scale_from_center(pill_scale);
            let a = (active_clamped * entrance.alpha).clamp(0.0, 1.0);
            p.rect_filled(
                pill_rect,
                CornerRadius::same(10),
                multiply_alpha(with_alpha(c0, 42), a),
            );
            p.rect_stroke(
                pill_rect,
                CornerRadius::same(10),
                Stroke::new(1.0, multiply_alpha(with_alpha(c0, 140), a)),
                StrokeKind::Inside,
            );
            paint_icon(
                p,
                Icon::Check,
                egui::pos2(pill_rect.left() + 13.0, pill_rect.center().y),
                10.0,
                multiply_alpha(Color32::WHITE, a),
            );
            p.text(
                egui::pos2(pill_rect.left() + 22.0, pill_rect.center().y),
                Align2::LEFT_CENTER,
                "Activo",
                FontId::proportional(10.0),
                multiply_alpha(Color32::WHITE, a),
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
        SpringSpec::SMOOTH,
    );

    let p = ui.painter_at(rect);
    p.image(
        wallpaper_tex,
        rect,
        Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    paint_glass_surface(
        &p,
        rect,
        GlassSurfaceSpec {
            fill: Color32::TRANSPARENT,
            border: GLASS_BORDER,
            border_width: 1.0,
            radius: 14,
            specular_alpha: 0,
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
        FontId::proportional(11.6),
        with_alpha(TEXT_PRIMARY, 220),
    );
    p.text(
        rect.right_top() + Vec2::new(-14.0, 12.0),
        Align2::RIGHT_TOP,
        style_label,
        FontId::monospace(10.2),
        with_alpha(TEXT_MUTED, 220),
    );

    if cfg.enabled && cfg.style == "hidden" {
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "Barra de tareas oculta (útil con la Barra Linux)",
            FontId::proportional(12.6),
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
            Color32::from_rgba_unmultiplied(24, 27, 36, 225),
            Color32::from_rgba_unmultiplied(255, 255, 255, 30),
        )
    } else {
        match cfg.style.as_str() {
            "transparent" => (
                with_alpha(base, 24),
                Color32::from_rgba_unmultiplied(255, 255, 255, 38),
            ),
            "blur" => (
                with_alpha(base, (cfg.opacity / 2).clamp(48, 210) as u8),
                Color32::from_rgba_unmultiplied(255, 255, 255, 42),
            ),
            "acrylic" => (
                with_alpha(base, cfg.opacity.clamp(38, 230) as u8),
                Color32::from_rgba_unmultiplied(255, 255, 255, 50),
            ),
            _ => (
                with_alpha(base, 248),
                Color32::from_rgba_unmultiplied(255, 255, 255, 36),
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
            specular_alpha: 0,
            glow_color: None,
            glow_alpha: 0,
            glow_blur: 0.0,
        },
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

    let bar_clip = p.with_clip_rect(bar_rect.shrink2(Vec2::new(4.0, 0.0)));
    for (i, ic) in icons.iter().enumerate().take(count) {
        let ir = Rect::from_min_size(
            egui::pos2(sx + i as f32 * (icon_sz + gap), sy),
            Vec2::splat(icon_sz),
        );
        bar_clip.rect_filled(ir, CornerRadius::same((icon_sz * 0.28).round().max(2.0) as u8), *ic);
    }

    if !cfg.hide_widgets && align_t > 0.5 && center_sx > bar_rect.left() + 46.0 {
        let wr = Rect::from_min_size(
            egui::pos2(bar_rect.left() + 12.0, bar_rect.center().y - 5.5),
            Vec2::new(24.0, 11.0),
        );
        bar_clip.rect_filled(
            wr,
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(255, 255, 255, 68),
        );
    }

    if bar_rect.width() > clock_w + 40.0 {
        bar_clip.text(
            egui::pos2(bar_rect.right() - 12.0, bar_rect.center().y),
            Align2::RIGHT_CENTER,
            clock_txt,
            FontId::monospace(9.8),
            with_alpha(TEXT_PRIMARY, 224),
        );
    }
    ui.add_space(6.0);
}

/// Floating responsive Dynamic-Island style flat-glass toast notification.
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
    let y_off = 14.0 - (1.0 - alpha) * 24.0;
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
                multiply_alpha(TEXT_PRIMARY, alpha),
                (max_w - 50.0).max(120.0),
            );
            let w = (galley.size().x + 50.0).clamp(180.0, max_w);
            let h = (galley.size().y + 20.0).max(38.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
            let draw_rect = rect.scale_from_center(0.92 + 0.08 * alpha);
            let p = ui.painter();

            paint_glass_surface(
                p,
                draw_rect,
                GlassSurfaceSpec {
                    fill: multiply_alpha(GLASS_TOAST_FILL, alpha),
                    border: multiply_alpha(GLASS_BORDER_HOVER, alpha),
                    border_width: 1.0,
                    radius: 16,
                    specular_alpha: 0,
                    glow_color: None,
                    glow_alpha: 0,
                    glow_blur: 0.0,
                },
                motion.perf_tier(),
            );

            let dot_pos = egui::pos2(draw_rect.left() + 18.0, draw_rect.center().y - 1.0);
            p.circle_filled(dot_pos, 3.6, multiply_alpha(SUCCESS_GREEN, alpha));

            p.galley(
                egui::pos2(
                    draw_rect.left() + 32.0,
                    draw_rect.center().y - galley.size().y * 0.5 - 1.0,
                ),
                galley,
                multiply_alpha(TEXT_PRIMARY, alpha),
            );

            let track_x0 = draw_rect.left() + 18.0;
            let track_w = (draw_rect.width() - 36.0).max(10.0);
            let track_y = draw_rect.bottom() - 3.5;
            p.line_segment(
                [
                    egui::pos2(track_x0, track_y),
                    egui::pos2(track_x0 + track_w * progress_left, track_y),
                ],
                Stroke::new(2.0, multiply_alpha(with_alpha(accent, 190), alpha)),
            );
        });
}

/// Centered responsive flat-glass confirmation modal with Escape and backdrop-click dismiss.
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
                Color32::from_rgba_unmultiplied(4, 6, 12, (168.0 * eased) as u8),
            );
            if open && resp.clicked() {
                result = Some(false);
            }
        });

    let card_w = (screen.width() - 48.0).clamp(260.0, 396.0);
    egui::Area::new(egui::Id::unique("winux_modal_card"))
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, [0.0, (1.0 - eased) * 12.0])
        .show(ctx, |ui| {
            ui.set_opacity(eased);
            let frame = Frame::new()
                .fill(multiply_alpha(GLASS_MODAL_FILL, eased))
                .stroke(Stroke::new(1.0, multiply_alpha(GLASS_BORDER_HOVER, eased)))
                .corner_radius(CornerRadius::same(16))
                .shadow(Shadow {
                    offset: [0, 14],
                    blur: 28,
                    spread: 0,
                    color: Color32::from_rgba_unmultiplied(0, 0, 0, (148.0 * eased) as u8),
                })
                .inner_margin(Margin::same(22));

            frame.show(ui, |ui| {
                ui.set_width((card_w - 44.0).max(200.0));
                ui.horizontal(|ui| {
                    let (badge, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                    ui.painter().circle_filled(
                        badge.center(),
                        15.0,
                        multiply_alpha(with_alpha(DANGER_RED, 34), eased),
                    );
                    ui.painter().circle_stroke(
                        badge.center(),
                        15.0,
                        Stroke::new(1.0, multiply_alpha(with_alpha(DANGER_RED, 95), eased)),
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
                            .color(TEXT_PRIMARY),
                    );
                });
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(
                        "¿Deseas restaurar la barra de tareas, bordes de ventana y desactivar los extras de Linux? Tu configuración guardada permanecerá segura.",
                    )
                    .size(12.5)
                    .color(TEXT_MUTED),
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
        });

    result
}
