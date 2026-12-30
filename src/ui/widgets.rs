use crate::config::{PresetMeta, TaskbarConfig};
use crate::ui::theme::{
    color32_to_hex, hex_to_color32, scale_color, with_alpha, BG_CARD, BG_CARD_HOVER, BORDER_SUBTLE,
    DANGER_RED, TEXT_MUTED, TEXT_PRIMARY,
};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Frame, Layout, Margin, Rect, Response,
    Sense, Stroke, StrokeKind, Ui, Vec2,
};

pub fn page_header(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.label(
        egui::RichText::new(title)
            .size(22.0)
            .strong()
            .color(TEXT_PRIMARY),
    );
    ui.add_space(2.0);
    ui.label(egui::RichText::new(subtitle).size(13.0).color(TEXT_MUTED));
    ui.add_space(10.0);
}

pub fn section_label(ui: &mut Ui, text: &str) {
    ui.add_space(10.0);
    ui.label(
        egui::RichText::new(text.to_uppercase())
            .size(11.0)
            .strong()
            .color(Color32::from_rgb(0x7c, 0x88, 0xad)),
    );
    ui.add_space(4.0);
}

/// Smooth custom-painted pill toggle switch matching Winux v1.0 design.
pub fn toggle_switch(ui: &mut Ui, on: &mut bool, accent: Color32) -> Response {
    let desired_size = Vec2::new(46.0, 24.0);
    let (rect, mut response) = ui.allocate_exact_size(desired_size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool_responsive(response.id, *on);
        let bg = if *on {
            accent
        } else {
            Color32::from_rgb(0x2a, 0x30, 0x4a)
        };
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(12), bg);
        if response.hovered() {
            painter.rect_stroke(
                rect,
                CornerRadius::same(12),
                Stroke::new(1.0, with_alpha(TEXT_PRIMARY, 100)),
                StrokeKind::Inside,
            );
        }
        let thumb_x = egui::lerp((rect.left() + 12.0)..=(rect.right() - 12.0), how_on);
        let center = egui::pos2(thumb_x, rect.center().y);
        painter.circle_filled(center, 8.5, TEXT_PRIMARY);
    }
    response
}

pub fn primary_button(ui: &mut Ui, label: &str, accent: Color32) -> Response {
    let btn = egui::Button::new(egui::RichText::new(label).strong().color(Color32::WHITE))
        .fill(accent)
        .stroke(Stroke::new(1.0, scale_color(accent, 1.15)))
        .corner_radius(CornerRadius::same(9))
        .min_size(Vec2::new(0.0, 34.0));
    ui.add(btn)
}

pub fn danger_button(ui: &mut Ui, label: &str) -> Response {
    let btn = egui::Button::new(
        egui::RichText::new(label)
            .strong()
            .color(Color32::from_rgb(0xfc, 0xa5, 0xa5)),
    )
    .fill(with_alpha(DANGER_RED, 42))
    .stroke(Stroke::new(1.0, with_alpha(DANGER_RED, 130)))
    .corner_radius(CornerRadius::same(9))
    .min_size(Vec2::new(0.0, 34.0));
    ui.add(btn)
}

pub fn setting_card<R>(
    ui: &mut Ui,
    title: &str,
    description: &str,
    add_control: impl FnOnce(&mut Ui) -> R,
) -> R {
    let frame = Frame::new()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(16, 11));
    let inner = frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                let text_w = (ui.available_width() - 240.0).max(160.0);
                ui.set_max_width(text_w);
                ui.label(
                    egui::RichText::new(title)
                        .size(13.5)
                        .strong()
                        .color(Color32::from_rgb(0xf1, 0xf5, 0xf9)),
                );
                if !description.is_empty() {
                    ui.label(
                        egui::RichText::new(description)
                            .size(12.0)
                            .color(Color32::from_rgb(0x8f, 0x9b, 0xc0)),
                    );
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| add_control(ui))
                .inner
        })
        .inner
    });
    ui.add_space(5.0);
    inner.inner
}

pub fn color_swatch(ui: &mut Ui, id_salt: &str, hex_color: &mut String) -> bool {
    let c = hex_to_color32(hex_color);
    let mut rgb = [c.r(), c.g(), c.b()];
    let mut changed = false;
    let luma = 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
    let text_col = if luma > 165.0 {
        Color32::from_rgb(0x0d, 0x0f, 0x18)
    } else {
        TEXT_PRIMARY
    };

    ui.push_id(id_salt, |ui| {
        ui.horizontal(|ui| {
            let resp = ui.color_edit_button_srgb(&mut rgb);
            if resp.changed() {
                *hex_color = color32_to_hex(Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
                changed = true;
            }
            let badge = Frame::new()
                .fill(c)
                .stroke(Stroke::new(1.0, with_alpha(Color32::WHITE, 70)))
                .corner_radius(CornerRadius::same(7))
                .inner_margin(Margin::symmetric(10, 4));
            badge.show(ui, |ui| {
                ui.label(
                    egui::RichText::new(hex_color.to_ascii_uppercase())
                        .size(11.5)
                        .strong()
                        .color(text_col),
                );
            });
        });
    });
    changed
}

pub fn preset_card(ui: &mut Ui, preset: &PresetMeta, active: bool) -> bool {
    let border_col = if active {
        hex_to_color32(preset.colors[0])
    } else {
        BORDER_SUBTLE
    };
    let desired = Vec2::new(ui.available_width(), 88.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());
    let bg = if active {
        BG_CARD_HOVER
    } else if response.hovered() {
        Color32::from_rgb(0x1f, 0x25, 0x40)
    } else {
        BG_CARD
    };

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(12), bg);
        p.rect_stroke(
            rect,
            CornerRadius::same(12),
            Stroke::new(
                if active || response.hovered() { 1.6 } else { 1.0 },
                if response.hovered() && !active {
                    hex_to_color32(preset.colors[0])
                } else {
                    border_col
                },
            ),
            StrokeKind::Inside,
        );

        p.text(
            rect.left_top() + Vec2::new(14.0, 14.0),
            Align2::LEFT_TOP,
            preset.name,
            FontId::proportional(13.5),
            TEXT_PRIMARY,
        );

        // 3 palette dots top-right
        for (i, hex) in preset.colors.iter().enumerate() {
            let cx = rect.right() - 18.0 - (2 - i) as f32 * 18.0;
            let cy = rect.top() + 21.0;
            p.circle_filled(egui::pos2(cx, cy), 6.0, hex_to_color32(hex));
            p.circle_stroke(
                egui::pos2(cx, cy),
                6.0,
                Stroke::new(1.0, with_alpha(Color32::WHITE, 90)),
            );
        }

        let sub_rect = Rect::from_min_max(
            rect.left_top() + Vec2::new(14.0, 42.0),
            rect.right_bottom() - Vec2::new(14.0, 10.0),
        );
        let galley = p.layout(
            preset.subtitle.to_string(),
            FontId::proportional(11.5),
            TEXT_MUTED,
            sub_rect.width(),
        );
        p.galley(sub_rect.left_top(), galley, TEXT_MUTED);
    }

    response.clicked()
}

/// Live miniature desktop showing real-time taskbar customization.
pub fn taskbar_preview(ui: &mut Ui, cfg: &TaskbarConfig) {
    let desired = Vec2::new(ui.available_width(), 146.0);
    let (rect, _resp) = ui.allocate_exact_size(desired, Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }

    let p = ui.painter_at(rect);
    p.rect_filled(
        rect,
        CornerRadius::same(12),
        Color32::from_rgb(0x18, 0x16, 0x3b),
    );
    // Decorative nebula blobs so acrylic/blur transparency is immediately visible
    p.circle_filled(
        rect.left_top() + Vec2::new(rect.width() * 0.25, rect.height() * 0.65),
        rect.height() * 0.58,
        Color32::from_rgba_unmultiplied(124, 92, 255, 82),
    );
    p.circle_filled(
        rect.left_top() + Vec2::new(rect.width() * 0.72, rect.height() * 0.72),
        rect.height() * 0.52,
        Color32::from_rgba_unmultiplied(0, 212, 255, 65),
    );
    p.circle_filled(
        rect.left_top() + Vec2::new(rect.width() * 0.50, rect.height() * 0.80),
        rect.height() * 0.42,
        Color32::from_rgba_unmultiplied(245, 158, 11, 56),
    );
    p.rect_stroke(
        rect,
        CornerRadius::same(12),
        Stroke::new(1.2, Color32::from_rgb(0x2c, 0x34, 0x54)),
        StrokeKind::Inside,
    );

    let style_label = if cfg.enabled {
        cfg.style.to_ascii_uppercase()
    } else {
        "WINDOWS DEFAULT".to_string()
    };
    let dock_suffix = if cfg.floating_dock {
        "  •  Dock flotante"
    } else {
        ""
    };
    p.text(
        rect.left_top() + Vec2::new(14.0, 12.0),
        Align2::LEFT_TOP,
        format!("Vista previa en vivo  •  Estilo: {style_label}{dock_suffix}"),
        FontId::proportional(12.0),
        with_alpha(TEXT_PRIMARY, 200),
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

    let bar_h = match cfg.size.as_str() {
        "small" => 28.0,
        "large" => 42.0,
        _ => 34.0,
    };
    let margin_x = if cfg.enabled && cfg.floating_dock {
        (rect.width() * (cfg.dock_margin_percent as f32 / 100.0)).clamp(4.0, rect.width() * 0.28)
    } else {
        2.0
    };
    let bottom_pad = if cfg.enabled && cfg.floating_dock {
        8.0
    } else {
        2.0
    };
    let bar_rect = Rect::from_min_max(
        egui::pos2(rect.left() + margin_x, rect.bottom() - bar_h - bottom_pad),
        egui::pos2(rect.right() - margin_x, rect.bottom() - bottom_pad),
    );
    let radius = if cfg.enabled && cfg.floating_dock {
        (cfg.dock_corner_radius as f32).min(bar_h * 0.5) as u8
    } else {
        0
    };

    let base = hex_to_color32(&cfg.color);
    let (fill, border) = if !cfg.enabled || cfg.style == "default" {
        (
            Color32::from_rgba_unmultiplied(28, 32, 46, 225),
            Color32::from_rgba_unmultiplied(255, 255, 255, 38),
        )
    } else {
        match cfg.style.as_str() {
            "transparent" => (
                with_alpha(base, 20),
                Color32::from_rgba_unmultiplied(255, 255, 255, 45),
            ),
            "blur" => (
                with_alpha(base, (cfg.opacity / 2).clamp(55, 220) as u8),
                Color32::from_rgba_unmultiplied(255, 255, 255, 62),
            ),
            "acrylic" => (
                with_alpha(base, cfg.opacity.clamp(40, 235) as u8),
                Color32::from_rgba_unmultiplied(255, 255, 255, 82),
            ),
            _ => (
                with_alpha(base, 252),
                Color32::from_rgba_unmultiplied(255, 255, 255, 50),
            ),
        }
    };

    p.rect_filled(bar_rect, CornerRadius::same(radius), fill);
    p.rect_stroke(
        bar_rect,
        CornerRadius::same(radius),
        Stroke::new(1.1, border),
        StrokeKind::Inside,
    );

    let mut icons = vec![Color32::from_rgb(56, 189, 248)];
    if !cfg.hide_search {
        icons.push(Color32::from_rgb(203, 213, 225));
    }
    if !cfg.hide_task_view {
        icons.push(Color32::from_rgb(148, 163, 184));
    }
    icons.extend([
        Color32::from_rgb(124, 92, 255),
        Color32::from_rgb(245, 158, 11),
        Color32::from_rgb(34, 197, 94),
        Color32::from_rgb(244, 63, 94),
    ]);

    let icon_sz = (bar_h - 14.0).max(14.0);
    let gap = 8.0;
    let total_w = icons.len() as f32 * (icon_sz + gap) - gap;
    let sx = if cfg.alignment == "left" {
        bar_rect.left() + 14.0
    } else {
        bar_rect.center().x - total_w * 0.5
    };
    let sy = bar_rect.center().y - icon_sz * 0.5;
    for (i, ic) in icons.iter().enumerate() {
        let ir = Rect::from_min_size(
            egui::pos2(sx + i as f32 * (icon_sz + gap), sy),
            Vec2::splat(icon_sz),
        );
        p.rect_filled(ir, CornerRadius::same(4), *ic);
    }

    if !cfg.hide_widgets && cfg.alignment == "center" {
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
        with_alpha(TEXT_PRIMARY, 225),
    );
    ui.add_space(6.0);
}
