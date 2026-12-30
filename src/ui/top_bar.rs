use crate::config::TopBarConfig;
use crate::core::system_stats::{format_rate, SystemSnapshot};
use crate::ui::theme::{hex_to_color32, with_alpha, TEXT_PRIMARY};
use chrono::{Datelike, Local, Timelike};
use eframe::egui::{
    self, Align, Color32, CornerRadius, Frame, Layout, Margin, Stroke, ViewportBuilder, ViewportId,
    WindowLevel,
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

pub fn show_top_bar(
    ctx: &egui::Context,
    cfg: &TopBarConfig,
    accent_hex: &str,
    snap: &SystemSnapshot,
    active_title: &str,
    workspace: &mut u8,
    screen_size: (f32, f32),
) -> TopBarActions {
    let mut actions = TopBarActions::default();
    let (sw, sh) = (screen_size.0.max(640.0), screen_size.1.max(360.0));
    let h = cfg.height.clamp(28, 44) as f32;
    let (x, y, w) = if cfg.style == "full_bar" {
        let pos_y = if cfg.position == "bottom" {
            sh - h
        } else {
            0.0
        };
        (0.0, pos_y, sw)
    } else {
        let pad_x = (sw * 0.015).max(14.0);
        let pos_y = if cfg.position == "bottom" {
            sh - h - 6.0
        } else {
            6.0
        };
        (pad_x, pos_y, (sw - pad_x * 2.0).max(480.0))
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

    ctx.show_viewport_immediate(viewport_id(), builder, |ui, _class| {
        let outer_frame = if is_islands {
            Frame::new().fill(Color32::TRANSPARENT)
        } else {
            Frame::new()
                .fill(Color32::from_rgba_unmultiplied(15, 18, 30, alpha))
                .stroke(Stroke::new(
                    if is_pill { 1.2 } else { 1.0 },
                    with_alpha(accent, if is_pill { 125 } else { 100 }),
                ))
                .corner_radius(CornerRadius::same(if is_pill { 12 } else { 0 }))
                .inner_margin(Margin::symmetric(8, 2))
        };

        let island_frame = || {
            if is_islands {
                Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(16, 19, 31, alpha))
                    .stroke(Stroke::new(1.0, with_alpha(accent, 125)))
                    .corner_radius(CornerRadius::same(11))
                    .inner_margin(Margin::symmetric(10, 2))
            } else {
                Frame::new().inner_margin(Margin::symmetric(4, 1))
            }
        };

        egui::CentralPanel::default()
            .frame(outer_frame)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    // Left island: logo, workspaces, active title
                    island_frame().show(ui, |ui| {
                        ui.horizontal_centered(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let logo_btn = egui::Button::new(
                                egui::RichText::new("❖ Winux")
                                    .size(11.0)
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            )
                            .fill(with_alpha(accent, 80))
                            .stroke(Stroke::new(1.0, with_alpha(accent, 155)))
                            .corner_radius(CornerRadius::same(7));
                            if ui.add(logo_btn).clicked() {
                                actions.launcher_clicked = true;
                            }

                            if cfg.show_workspaces {
                                for idx in 1u8..=4 {
                                    let active = *workspace == idx;
                                    let ws_btn = egui::Button::new(
                                        egui::RichText::new(idx.to_string())
                                            .size(11.0)
                                            .strong()
                                            .color(if active {
                                                Color32::WHITE
                                            } else {
                                                Color32::from_rgb(0x94, 0xa0, 0xc4)
                                            }),
                                    )
                                    .fill(if active {
                                        accent
                                    } else {
                                        Color32::from_rgba_unmultiplied(255, 255, 255, 18)
                                    })
                                    .stroke(Stroke::NONE)
                                    .corner_radius(CornerRadius::same(6))
                                    .min_size(egui::Vec2::new(22.0, 20.0));
                                    if ui.add(ws_btn).clicked() {
                                        *workspace = idx;
                                    }
                                }
                            }

                            if cfg.show_active_window {
                                let clean = if active_title.trim().is_empty() {
                                    "Escritorio"
                                } else {
                                    active_title.trim()
                                };
                                let short: String = if clean.chars().count() > 36 {
                                    format!("{}...", clean.chars().take(33).collect::<String>())
                                } else {
                                    clean.to_string()
                                };
                                ui.label(
                                    egui::RichText::new(short)
                                        .size(11.0)
                                        .color(Color32::from_rgb(0xcb, 0xd5, 0xe1)),
                                );
                            }
                        });
                    });

                    // Center clock
                    if cfg.show_clock {
                        ui.with_layout(
                            Layout::centered_and_justified(egui::Direction::LeftToRight),
                            |ui| {
                                island_frame().show(ui, |ui| {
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
                                            .size(12.0)
                                            .strong()
                                            .color(TEXT_PRIMARY),
                                    );
                                });
                            },
                        );
                    }

                    // Right telemetry island
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        island_frame().show(ui, |ui| {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 10.0;
                                if cfg.show_power_button {
                                    let pwr = egui::Button::new(
                                        egui::RichText::new("⏻")
                                            .size(12.5)
                                            .color(Color32::from_rgb(0xfe, 0xca, 0xca)),
                                    )
                                    .fill(Color32::from_rgba_unmultiplied(239, 68, 68, 72))
                                    .stroke(Stroke::new(
                                        1.0,
                                        Color32::from_rgba_unmultiplied(239, 68, 68, 165),
                                    ))
                                    .corner_radius(CornerRadius::same(7))
                                    .min_size(egui::Vec2::new(26.0, 20.0));
                                    if ui
                                        .add(pwr)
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
                                        "⚡"
                                    } else {
                                        ""
                                    };
                                    ui.label(
                                        egui::RichText::new(format!("{plug}{pct}%"))
                                            .size(11.0)
                                            .strong()
                                            .color(Color32::from_rgb(0xfb, 0xbf, 0x24)),
                                    );
                                }
                                if cfg.show_network {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "↓ {}",
                                            format_rate(snap.net_rx_kbps)
                                        ))
                                        .size(11.0)
                                        .strong()
                                        .color(Color32::from_rgb(0x4a, 0xde, 0x80)),
                                    );
                                }
                                if cfg.show_ram {
                                    ui.label(
                                        egui::RichText::new(format!("RAM {:.0}%", snap.ram_percent))
                                            .size(11.0)
                                            .strong()
                                            .color(Color32::from_rgb(0xc0, 0x84, 0xfc)),
                                    );
                                }
                                if cfg.show_cpu {
                                    ui.label(
                                        egui::RichText::new(format!("CPU {:.0}%", snap.cpu_percent))
                                            .size(11.0)
                                            .strong()
                                            .color(Color32::from_rgb(0x38, 0xbd, 0xf8)),
                                    );
                                }
                            });
                        });
                    });
                });
            });
    });

    actions
}
