use crate::config::TopBarConfig;
use crate::core::system_stats::{format_rate, SystemSnapshot};
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::motion::{PerfTier, UiQualityMode};
use crate::ui::theme::{
    hex_to_color32, surface_fill_for_mode, with_alpha, BORDER_SUBTLE, DANGER_RED,
    GLASS_BORDER_HOVER, PERF_SIDEBAR_FILL, TEXT_MUTED, TEXT_PRIMARY,
};
use crate::ui::widgets::{build_glass_surface_shapes, GlassSurfaceSpec};
use chrono::{Datelike, Local, Timelike};
use eframe::egui::epaint::Shape;
use eframe::egui::{
    self, Align, Color32, CornerRadius, Frame, Layout, Margin, Rect, Sense, Stroke, UiBuilder,
    Vec2, ViewportBuilder, ViewportId, WindowLevel,
};

const ES_DAYS: [&str; 7] = ["lun", "mar", "mié", "jue", "vie", "sáb", "dom"];
const ES_MONTHS: [&str; 12] = [
    "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
];

#[derive(Debug, Default)]
pub struct TopBarActions {
    pub launcher_clicked: bool,
    pub power_clicked: bool,
}

pub fn viewport_id() -> ViewportId {
    ViewportId::from_hash_of("winux_top_bar")
}

#[allow(clippy::too_many_arguments)]
pub fn show_top_bar(
    ctx: &egui::Context,
    cfg: &TopBarConfig,
    accent_hex: &str,
    snap: &SystemSnapshot,
    active_title: &str,
    workspace: &mut u8,
    screen_size: (f32, f32),
    ui_mode: UiQualityMode,
) -> TopBarActions {
    let mut actions = TopBarActions::default();
    let (sw, sh) = (screen_size.0.max(480.0), screen_size.1.max(360.0));
    let h = cfg.height.clamp(28, 44) as f32;
    let (x, y, w) = if cfg.style == "full_bar" {
        let pos_y = if cfg.position == "bottom" {
            sh - h
        } else {
            0.0
        };
        (0.0, pos_y, sw)
    } else {
        let pad_x = (sw * 0.015).clamp(10.0, 20.0);
        let pos_y = if cfg.position == "bottom" {
            sh - h - 6.0
        } else {
            6.0
        };
        (pad_x, pos_y, (sw - pad_x * 2.0).max(400.0))
    };

    let builder = ViewportBuilder::default()
        .with_title("Winux Top Bar")
        .with_decorations(false)
        .with_transparent(true)
        .with_taskbar(false)
        .with_resizable(false)
        .with_window_level(WindowLevel::AlwaysOnTop)
        .with_position([x, y])
        .with_inner_size([w, h]);

    let accent = hex_to_color32(accent_hex);
    let alpha = cfg.opacity.clamp(60, 255) as u8;
    let is_islands = cfg.style == "islands";
    let is_pill = cfg.style == "floating_pill";
    let is_quality = ui_mode.is_quality();
    let bar_rad = if is_pill { 12u8 } else { 0u8 };

    ctx.show_viewport_immediate(viewport_id(), builder, |ui, _class| {
        let outer_frame = if is_islands {
            Frame::new().fill(Color32::TRANSPARENT)
        } else if is_quality {
            Frame::NONE.inner_margin(Margin::symmetric(8, 2))
        } else {
            Frame::new()
                .fill(with_alpha(PERF_SIDEBAR_FILL, alpha.max(210)))
                .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(bar_rad))
                .inner_margin(Margin::symmetric(8, 2))
        };

        let show_island = |ui: &mut egui::Ui, add_contents: &mut dyn FnMut(&mut egui::Ui)| {
            if is_islands && is_quality {
                let bg_slot = ui.painter().add(Shape::Noop);
                let inner = Frame::NONE
                    .inner_margin(Margin::symmetric(10, 2))
                    .show(ui, add_contents);
                let shapes = build_glass_surface_shapes(
                    inner.response.rect,
                    GlassSurfaceSpec {
                        fill: Color32::from_rgba_unmultiplied(16, 22, 36, alpha),
                        border: GLASS_BORDER_HOVER,
                        border_width: 1.0,
                        radius: 11,
                        specular_alpha: 175,
                        glow_color: Some(accent),
                        glow_alpha: 24,
                        glow_blur: 0.0,
                    },
                    ui_mode,
                    PerfTier::Full,
                );
                ui.painter().set(bg_slot, Shape::Vec(shapes));
            } else {
                let frame = if is_islands {
                    Frame::new()
                        .fill(surface_fill_for_mode(
                            Color32::from_rgba_unmultiplied(16, 22, 36, alpha),
                            with_alpha(PERF_SIDEBAR_FILL, alpha.max(215)),
                            ui_mode,
                        ))
                        .stroke(Stroke::new(
                            1.0,
                            surface_fill_for_mode(GLASS_BORDER_HOVER, BORDER_SUBTLE, ui_mode),
                        ))
                        .corner_radius(CornerRadius::same(11))
                        .inner_margin(Margin::symmetric(10, 2))
                } else {
                    Frame::new().inner_margin(Margin::symmetric(4, 1))
                };
                frame.show(ui, add_contents);
            }
        };

        egui::CentralPanel::default()
            .frame(outer_frame)
            .show(ui, |ui| {
                let bar_rect = ui.max_rect();
                if !is_islands && is_quality {
                    let bg_slot = ui.painter().add(Shape::Noop);
                    let shapes = build_glass_surface_shapes(
                        bar_rect.expand2(Vec2::new(8.0, 2.0)),
                        GlassSurfaceSpec {
                            fill: Color32::from_rgba_unmultiplied(16, 22, 36, alpha),
                            border: GLASS_BORDER_HOVER,
                            border_width: 1.0,
                            radius: bar_rad,
                            specular_alpha: 175,
                            glow_color: Some(accent),
                            glow_alpha: 24,
                            glow_blur: 0.0,
                        },
                        ui_mode,
                        PerfTier::Full,
                    );
                    ui.painter().set(bg_slot, Shape::Vec(shapes));
                }
                let center_w = if cfg.show_clock {
                    158.0f32.min(bar_rect.width() * 0.34)
                } else {
                    0.0
                };
                let center_rect = Rect::from_center_size(
                    bar_rect.center(),
                    Vec2::new(center_w, bar_rect.height()),
                );
                let left_right_edge = if cfg.show_clock {
                    (center_rect.left() - 8.0).max(bar_rect.left() + 40.0)
                } else {
                    bar_rect.center().x - 4.0
                };
                let right_left_edge = if cfg.show_clock {
                    (center_rect.right() + 8.0).min(bar_rect.right() - 40.0)
                } else {
                    bar_rect.center().x + 4.0
                };

                let left_rect = Rect::from_min_max(
                    bar_rect.min,
                    egui::pos2(left_right_edge, bar_rect.bottom()),
                );
                let right_rect = Rect::from_min_max(
                    egui::pos2(right_left_edge, bar_rect.top()),
                    bar_rect.max,
                );

                // Left island: logo, workspaces, active title
                ui.scope_builder(
                    UiBuilder::new()
                        .max_rect(left_rect)
                        .layout(Layout::left_to_right(Align::Center)),
                    |ui| {
                        show_island(ui, &mut |ui| {
                            ui.horizontal_centered(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                let (logo_rect, logo_resp) = ui.allocate_exact_size(
                                    Vec2::new(66.0, 20.0),
                                    Sense::click(),
                                );
                                let bg_a = if logo_resp.hovered() { 95 } else { 58 };
                                ui.painter().rect_filled(
                                    logo_rect,
                                    CornerRadius::same(6),
                                    with_alpha(accent, bg_a),
                                );
                                ui.painter().rect_stroke(
                                    logo_rect,
                                    CornerRadius::same(6),
                                    Stroke::new(1.0, with_alpha(accent, 130)),
                                    egui::StrokeKind::Inside,
                                );
                                paint_icon(
                                    ui.painter(),
                                    Icon::Brand,
                                    egui::pos2(logo_rect.left() + 12.0, logo_rect.center().y),
                                    11.0,
                                    TEXT_PRIMARY,
                                );
                                ui.painter().text(
                                    egui::pos2(logo_rect.left() + 23.0, logo_rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    "Winux",
                                    egui::FontId::proportional(10.8),
                                    TEXT_PRIMARY,
                                );
                                if logo_resp.clicked() {
                                    actions.launcher_clicked = true;
                                }

                                if cfg.show_workspaces {
                                    for idx in 1u8..=4 {
                                        let active = *workspace == idx;
                                        let ws_btn = egui::Button::new(
                                            egui::RichText::new(idx.to_string())
                                                .size(10.8)
                                                .strong()
                                                .color(if active {
                                                    Color32::WHITE
                                                } else {
                                                    TEXT_MUTED
                                                }),
                                        )
                                        .fill(if active {
                                            accent
                                        } else {
                                            Color32::from_rgba_unmultiplied(255, 255, 255, 16)
                                        })
                                        .stroke(Stroke::NONE)
                                        .corner_radius(CornerRadius::same(5))
                                        .min_size(Vec2::new(20.0, 19.0));
                                        if ui.add(ws_btn).clicked() {
                                            *workspace = idx;
                                        }
                                    }
                                }

                                if cfg.show_active_window && left_rect.width() >= 260.0 {
                                    let clean = if active_title.trim().is_empty() {
                                        "Escritorio"
                                    } else {
                                        active_title.trim()
                                    };
                                    let max_chars = ((left_rect.width() - 190.0) / 6.5)
                                        .floor()
                                        .clamp(8.0, 36.0)
                                        as usize;
                                    let short: String = if clean.chars().count() > max_chars {
                                        format!(
                                            "{}...",
                                            clean
                                                .chars()
                                                .take(max_chars.saturating_sub(3))
                                                .collect::<String>()
                                        )
                                    } else {
                                        clean.to_string()
                                    };
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(short)
                                                .size(10.8)
                                                .color(Color32::from_rgb(0xc8, 0xd1, 0xe0)),
                                        )
                                        .truncate(),
                                    );
                                }
                            });
                        });
                    },
                );

                // Center clock island (fixed bounds so it never crushes right telemetry).
                if cfg.show_clock {
                    ui.scope_builder(
                        UiBuilder::new()
                            .max_rect(center_rect)
                            .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
                        |ui| {
                            show_island(ui, &mut |ui| {
                                let now = Local::now();
                                let day = ES_DAYS[now.weekday().num_days_from_monday() as usize];
                                let mon = ES_MONTHS[(now.month().saturating_sub(1)) as usize];
                                let txt = format!(
                                    "{day} {:02} {mon}  •  {:02}:{:02}",
                                    now.day(),
                                    now.hour(),
                                    now.minute()
                                );
                                ui.label(
                                    egui::RichText::new(txt)
                                        .size(11.4)
                                        .strong()
                                        .color(TEXT_PRIMARY),
                                );
                            });
                        },
                    );
                }

                // Right telemetry island
                ui.scope_builder(
                    UiBuilder::new()
                        .max_rect(right_rect)
                        .layout(Layout::right_to_left(Align::Center)),
                    |ui| {
                        show_island(ui, &mut |ui| {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 9.0;
                                if cfg.show_power_button {
                                    let (pwr_rect, pwr_resp) = ui.allocate_exact_size(
                                        Vec2::new(24.0, 20.0),
                                        Sense::click(),
                                    );
                                    let bg_a = if pwr_resp.hovered() { 95 } else { 52 };
                                    ui.painter().rect_filled(
                                        pwr_rect,
                                        CornerRadius::same(6),
                                        with_alpha(DANGER_RED, bg_a),
                                    );
                                    ui.painter().rect_stroke(
                                        pwr_rect,
                                        CornerRadius::same(6),
                                        Stroke::new(1.0, with_alpha(DANGER_RED, 130)),
                                        egui::StrokeKind::Inside,
                                    );
                                    paint_icon(
                                        ui.painter(),
                                        Icon::Power,
                                        pwr_rect.center(),
                                        11.5,
                                        Color32::from_rgb(0xfe, 0xca, 0xca),
                                    );
                                    if pwr_resp
                                        .on_hover_text("Abrir Menú de Energía Winux")
                                        .clicked()
                                    {
                                        actions.power_clicked = true;
                                    }
                                }
                                if cfg.show_battery
                                    && let Some(pct) = snap.battery_percent
                                {
                                    let plug = if snap.battery_plugged == Some(true) {
                                        "+"
                                    } else {
                                        ""
                                    };
                                    ui.label(
                                        egui::RichText::new(format!("BAT {pct}%{plug}"))
                                            .size(10.6)
                                            .strong()
                                            .color(Color32::from_rgb(0xfb, 0xbf, 0x24)),
                                    );
                                }
                                if cfg.show_network && right_rect.width() >= 250.0 {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "RX {}",
                                            format_rate(snap.net_rx_kbps)
                                        ))
                                        .size(10.6)
                                        .strong()
                                        .color(Color32::from_rgb(0x4a, 0xde, 0x80)),
                                    );
                                }
                                if cfg.show_ram {
                                    ui.label(
                                        egui::RichText::new(format!("RAM {:.0}%", snap.ram_percent))
                                            .size(10.6)
                                            .strong()
                                            .color(Color32::from_rgb(0xc0, 0x84, 0xfc)),
                                    );
                                }
                                if cfg.show_cpu {
                                    ui.label(
                                        egui::RichText::new(format!("CPU {:.0}%", snap.cpu_percent))
                                            .size(10.6)
                                            .strong()
                                            .color(Color32::from_rgb(0x38, 0xbd, 0xf8)),
                                    );
                                }
                            });
                        });
                    },
                );
            });
    });

    actions
}
