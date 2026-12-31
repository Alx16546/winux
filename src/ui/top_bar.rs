use crate::config::TopBarConfig;
use crate::core::system_stats::{format_rate, SystemSnapshot};
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::motion::{PerfTier, UiQualityMode};
use crate::ui::theme::{
    hex_to_color32, surface_fill_for_mode, with_alpha, BORDER_SUBTLE, DANGER_RED,
    GLASS_BORDER_HOVER, PERF_SIDEBAR_FILL, TEXT_MUTED, TEXT_PRIMARY, WARNING_AMBER,
};
use crate::ui::widgets::{build_glass_surface_shapes, GlassSurfaceSpec};
use chrono::{Datelike, Local, Timelike};
use eframe::egui::epaint::Shape;
use eframe::egui::{
    self, Align, Color32, CornerRadius, Frame, Layout, Margin, Rect, Sense, Stroke, UiBuilder,
    Vec2, ViewportBuilder, ViewportCommand, ViewportId, WindowLevel,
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

#[derive(Debug, Default)]
pub struct TopBarRuntimeState {
    last_geom: Option<(f32, f32, f32, f32)>,
}

pub fn viewport_id() -> ViewportId {
    ViewportId::from_hash_of("winux_top_bar")
}

fn format_topbar_clock(cfg: &TopBarConfig) -> String {
    let now = Local::now();
    let time_str = if cfg.clock_24h {
        if cfg.clock_show_seconds {
            format!("{:02}:{:02}:{:02}", now.hour(), now.minute(), now.second())
        } else {
            format!("{:02}:{:02}", now.hour(), now.minute())
        }
    } else {
        let (pm, h12) = now.hour12();
        let suf = if pm { "PM" } else { "AM" };
        if cfg.clock_show_seconds {
            format!("{h12:02}:{:02}:{:02} {suf}", now.minute(), now.second())
        } else {
            format!("{h12:02}:{:02} {suf}", now.minute())
        }
    };

    if cfg.clock_show_date {
        let day = ES_DAYS[now.weekday().num_days_from_monday() as usize];
        let mon = ES_MONTHS[(now.month().saturating_sub(1)) as usize];
        format!("{day} {:02} {mon}  •  {time_str}", now.day())
    } else {
        time_str
    }
}

#[allow(clippy::too_many_arguments)]
pub fn show_top_bar(
    ctx: &egui::Context,
    cfg: &TopBarConfig,
    global_accent_hex: &str,
    snap: &SystemSnapshot,
    active_title: &str,
    workspace: &mut u8,
    screen_size: (f32, f32),
    ui_mode: UiQualityMode,
    runtime: &mut TopBarRuntimeState,
    preparing_power: bool,
) -> TopBarActions {
    let mut actions = TopBarActions::default();
    let (sw, sh) = (screen_size.0.max(480.0), screen_size.1.max(360.0));
    let h = cfg.height.clamp(28, 44) as f32;
    let margin_y = cfg.margin_y.clamp(0, 24) as f32;
    let (x, y, w) = if cfg.style == "full_bar" {
        let pos_y = if cfg.position == "bottom" {
            sh - h
        } else {
            0.0
        };
        (0.0, pos_y, sw)
    } else {
        let pad_x = (cfg.margin_x.clamp(0, 64) as f32).min(sw * 0.25);
        let pos_y = if cfg.position == "bottom" {
            (sh - h - margin_y).max(0.0)
        } else {
            margin_y
        };
        (pad_x, pos_y, (sw - pad_x * 2.0).max(400.0))
    };

    let ws_count = cfg.workspace_count.clamp(1, 8) as u8;
    *workspace = (*workspace).clamp(1, ws_count);

    let builder = ViewportBuilder::default()
        .with_title("Winux Top Bar")
        .with_decorations(false)
        .with_transparent(true)
        .with_taskbar(false)
        .with_resizable(false)
        .with_window_level(WindowLevel::AlwaysOnTop)
        .with_position([x, y])
        .with_inner_size([w, h]);

    let accent_hex = if cfg.use_custom_accent {
        cfg.accent_color.as_str()
    } else {
        global_accent_hex
    };
    let accent = hex_to_color32(accent_hex);
    let bg_base = hex_to_color32(&cfg.bg_color);
    let alpha = cfg.opacity.clamp(60, 255) as u8;
    let bar_fill = with_alpha(bg_base, alpha);
    let perf_fill = with_alpha(
        if cfg.bg_color.eq_ignore_ascii_case("#101624") {
            PERF_SIDEBAR_FILL
        } else {
            bg_base
        },
        alpha.max(210),
    );
    let is_islands = cfg.style == "islands";
    let is_full = cfg.style == "full_bar";
    let is_quality = ui_mode.is_quality();
    let bar_rad = if is_full {
        0u8
    } else {
        cfg.corner_radius.clamp(0, 22) as u8
    };
    let geom = (x, y, w, h);

    ctx.show_viewport_immediate(viewport_id(), builder, |ui, _class| {
        let geom_changed = runtime.last_geom.is_none_or(|prev| {
            (prev.0 - geom.0).abs() > 0.5
                || (prev.1 - geom.1).abs() > 0.5
                || (prev.2 - geom.2).abs() > 0.5
                || (prev.3 - geom.3).abs() > 0.5
        });
        if geom_changed {
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::OuterPosition(egui::pos2(x, y)));
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(w, h)));
            runtime.last_geom = Some(geom);
        }

        let outer_frame = if is_islands {
            Frame::new().fill(Color32::TRANSPARENT)
        } else if is_quality {
            Frame::NONE.inner_margin(Margin::symmetric(8, 2))
        } else {
            Frame::new()
                .fill(perf_fill)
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
                        fill: bar_fill,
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
            } else {
                let frame = if is_islands {
                    Frame::new()
                        .fill(surface_fill_for_mode(
                            bar_fill,
                            with_alpha(perf_fill, alpha.max(215)),
                            ui_mode,
                        ))
                        .stroke(Stroke::new(
                            1.0,
                            surface_fill_for_mode(GLASS_BORDER_HOVER, BORDER_SUBTLE, ui_mode),
                        ))
                        .corner_radius(CornerRadius::same(bar_rad))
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
                            fill: bar_fill,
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

                let clock_txt = if cfg.show_clock {
                    Some(format_topbar_clock(cfg))
                } else {
                    None
                };
                let center_w = if let Some(txt) = &clock_txt {
                    let galley = ui.painter().layout_no_wrap(
                        txt.clone(),
                        egui::FontId::proportional(11.4),
                        TEXT_PRIMARY,
                    );
                    (galley.size().x + 28.0)
                        .clamp(92.0, bar_rect.width() * 0.36)
                } else {
                    0.0
                };
                let center_rect = Rect::from_center_size(
                    bar_rect.center(),
                    Vec2::new(center_w, bar_rect.height()),
                );
                let left_right_edge = if clock_txt.is_some() {
                    (center_rect.left() - 8.0).max(bar_rect.left() + 40.0)
                } else {
                    bar_rect.center().x - 4.0
                };
                let right_left_edge = if clock_txt.is_some() {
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

                // Left island: launcher button, workspaces, active window title
                ui.scope_builder(
                    UiBuilder::new()
                        .max_rect(left_rect)
                        .layout(Layout::left_to_right(Align::Center)),
                    |ui| {
                        show_island(ui, &mut |ui| {
                            ui.horizontal_centered(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                let mut used_left_w = 16.0f32;
                                if cfg.show_launcher_button {
                                    let lbl = if cfg.launcher_label.trim().is_empty() {
                                        "Winux"
                                    } else {
                                        cfg.launcher_label.trim()
                                    };
                                    let lbl_galley = ui.painter().layout_no_wrap(
                                        lbl.to_string(),
                                        egui::FontId::proportional(10.8),
                                        TEXT_PRIMARY,
                                    );
                                    let btn_w = (lbl_galley.size().x + 32.0).clamp(56.0, 148.0);
                                    let (logo_rect, logo_resp) = ui.allocate_exact_size(
                                        Vec2::new(btn_w, 20.0),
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
                                    let l_clip = ui.painter().with_clip_rect(
                                        logo_rect.shrink2(Vec2::new(6.0, 1.0)),
                                    );
                                    l_clip.galley(
                                        egui::pos2(
                                            logo_rect.left() + 23.0,
                                            logo_rect.center().y - lbl_galley.size().y * 0.5,
                                        ),
                                        lbl_galley,
                                        TEXT_PRIMARY,
                                    );
                                    if logo_resp.clicked() {
                                        actions.launcher_clicked = true;
                                    }
                                    used_left_w += btn_w + 6.0;
                                }

                                if cfg.show_workspaces {
                                    for idx in 1u8..=ws_count {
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
                                        used_left_w += 26.0;
                                    }
                                }

                                let remaining = left_rect.width() - used_left_w;
                                if cfg.show_active_window && remaining >= 64.0 {
                                    let clean = if active_title.trim().is_empty() {
                                        "Escritorio"
                                    } else {
                                        active_title.trim()
                                    };
                                    let max_chars = ((remaining - 16.0) / 6.5)
                                        .floor()
                                        .clamp(8.0, 42.0)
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

                // Center clock island
                if let Some(txt) = clock_txt {
                    ui.scope_builder(
                        UiBuilder::new()
                            .max_rect(center_rect)
                            .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
                        |ui| {
                            show_island(ui, &mut |ui| {
                                ui.label(
                                    egui::RichText::new(txt.as_str())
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
                                    let pwr_col = if preparing_power {
                                        WARNING_AMBER
                                    } else {
                                        DANGER_RED
                                    };
                                    let bg_a = if pwr_resp.hovered() || preparing_power {
                                        95
                                    } else {
                                        52
                                    };
                                    ui.painter().rect_filled(
                                        pwr_rect,
                                        CornerRadius::same(6),
                                        with_alpha(pwr_col, bg_a),
                                    );
                                    ui.painter().rect_stroke(
                                        pwr_rect,
                                        CornerRadius::same(6),
                                        Stroke::new(1.0, with_alpha(pwr_col, 145)),
                                        egui::StrokeKind::Inside,
                                    );
                                    paint_icon(
                                        ui.painter(),
                                        Icon::Power,
                                        pwr_rect.center(),
                                        11.5,
                                        if preparing_power {
                                            Color32::from_rgb(0xfe, 0xf3, 0xc7)
                                        } else {
                                            Color32::from_rgb(0xfe, 0xca, 0xca)
                                        },
                                    );
                                    let tip = if preparing_power {
                                        "Precargando animación de apagado..."
                                    } else if cfg.confirm_power_action {
                                        "Apagar equipo (animación precargada + confirmación)"
                                    } else {
                                        "Abrir Menú de Energía Winux"
                                    };
                                    if pwr_resp.on_hover_text(tip).clicked() {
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
