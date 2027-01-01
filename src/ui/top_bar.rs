use crate::config::TopBarConfig;
use crate::core::system_stats::{format_rate, SystemSnapshot};
use crate::platform::win32_types::{compute_top_bar_rect_in_appbar, WinRect};
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::motion::{MotionEngine, PerfTier, SpringSpec};
use crate::ui::theme::{
    contrast_text_on, hex_to_color32, is_light_color, lerp_color, multiply_alpha, with_alpha,
    ThemeMode, ThemePalette, DANGER_RED, WARNING_AMBER,
};
use crate::ui::widgets::{build_themed_glass_shapes, GlassSurfaceSpec};
use chrono::{Datelike, Local, Timelike};
use eframe::egui::epaint::Shape;
use eframe::egui::{
    self, Align, Color32, CornerRadius, Frame, Layout, Margin, Rect, Sense, Stroke, UiBuilder,
    Vec2, ViewportBuilder, ViewportCommand, ViewportId, WindowLevel,
};
use std::time::{Duration, Instant};

const ES_DAYS: [&str; 7] = ["lun", "mar", "mié", "jue", "vie", "sáb", "dom"];
const ES_MONTHS: [&str; 12] = [
    "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
];

#[derive(Debug, Default)]
pub struct TopBarActions {
    pub launcher_clicked: bool,
    pub power_clicked: bool,
}

#[derive(Default)]
pub struct TopBarRuntimeState {
    last_geom: Option<(f32, f32, f32, f32)>,
    last_ppp: Option<f32>,
    last_drift_fix: Option<Instant>,
    last_visible: Option<bool>,
    /// 0.0 = clock lives inside Top Bar; 1.0 = clock has morphed into Desktop Liquid Glass Clock.
    pub clock_morph_t: f32,
    /// 0.0 = telemetry lives inside Top Bar; 1.0 = telemetry merged into WinuxFetch on desktop.
    pub perf_morph_t: f32,
    pub motion: MotionEngine,
}

impl TopBarRuntimeState {
    pub fn last_ppp(&self) -> Option<f32> {
        self.last_ppp
    }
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

/// Renders the Linux Top Bar contents directly into `ui`.
/// Extracted from `show_viewport_immediate` so layout & shape invariants can be unit-tested.
#[allow(clippy::too_many_arguments)]
pub fn render_top_bar_contents(
    ui: &mut egui::Ui,
    cfg: &TopBarConfig,
    global_accent_hex: &str,
    snap: &SystemSnapshot,
    active_title: &str,
    workspace: &mut u8,
    theme_mode: ThemeMode,
    runtime: &mut TopBarRuntimeState,
    preparing_power: bool,
) -> TopBarActions {
    let mut actions = TopBarActions::default();
    let ws_count = cfg.workspace_count.clamp(1, 8) as u8;
    *workspace = (*workspace).clamp(1, ws_count);

    let accent_hex = if cfg.use_custom_accent {
        cfg.accent_color.as_str()
    } else {
        global_accent_hex
    };
    let accent = hex_to_color32(accent_hex);
    let bg_base = if theme_mode.is_light() && cfg.bg_color.eq_ignore_ascii_case("#101624") {
        Color32::from_rgb(0xf4, 0xf7, 0xfc)
    } else {
        hex_to_color32(&cfg.bg_color)
    };
    let light_bar = is_light_color(bg_base);
    let bar_theme_mode = if light_bar {
        ThemeMode::Light
    } else {
        ThemeMode::Dark
    };
    let pal = ThemePalette::for_mode(bar_theme_mode);
    let alpha = cfg.opacity.clamp(60, 255) as u8;
    let bar_fill = with_alpha(bg_base, alpha);
    let bar_border = pal.border_hover;
    let text_primary = pal.text_primary;
    let text_muted = pal.text_muted;
    let is_islands = cfg.style == "islands";
    let is_full = cfg.style == "full_bar";
    let bar_rad = if is_full {
        0u8
    } else {
        cfg.corner_radius.clamp(0, 22) as u8
    };

    runtime.motion.set_theme_mode(bar_theme_mode);
    runtime.motion.begin_frame(ui.ctx());
    let bar_theme = runtime.motion.theme_mode();
    if preparing_power {
        runtime.motion.mark_active();
    }

    let outer_frame = if is_islands {
        // 1px vertical breathing room keeps island borders and specular rim unclipped.
        Frame::NONE.inner_margin(Margin::symmetric(0, 1))
    } else {
        Frame::NONE.inner_margin(Margin::symmetric(8, 2))
    };

    egui::CentralPanel::default()
        .frame(outer_frame)
        .show(ui, |ui| {
            let bar_rect = ui.max_rect();
            let island_top = bar_rect.top();
            let island_bottom = bar_rect.bottom();

            if !is_islands {
                let bg_slot = ui.painter().add(Shape::Noop);
                let shapes = build_themed_glass_shapes(
                    bar_rect.expand2(Vec2::new(8.0, 2.0)),
                    GlassSurfaceSpec {
                        fill: bar_fill,
                        border: bar_border,
                        border_width: 1.0,
                        radius: bar_rad,
                        specular_alpha: 115,
                        glow_color: None,
                        glow_alpha: 12,
                        glow_blur: 0.0,
                    },
                    bar_theme,
                    PerfTier::Full,
                );
                ui.painter().set(bg_slot, Shape::Vec(shapes));
            }

            let show_island = |ui: &mut egui::Ui, add_contents: &mut dyn FnMut(&mut egui::Ui)| {
                if is_islands {
                    let bg_slot = ui.painter().add(Shape::Noop);
                    let inner = Frame::NONE
                        .inner_margin(Margin::symmetric(12, 2))
                        .show(ui, add_contents);
                    let r = inner.response.rect;
                    // Force uniform vertical height across Left, Center, and Right islands.
                    let island_rect = Rect::from_min_max(
                        egui::pos2(r.left(), island_top),
                        egui::pos2(r.right(), island_bottom),
                    );
                    let shapes = build_themed_glass_shapes(
                        island_rect,
                        GlassSurfaceSpec {
                            fill: bar_fill,
                            border: bar_border,
                            border_width: 1.0,
                            radius: bar_rad,
                            specular_alpha: 110,
                            glow_color: None,
                            glow_alpha: 10,
                            glow_blur: 0.0,
                        },
                        bar_theme,
                        PerfTier::Full,
                    );
                    ui.painter().set(bg_slot, Shape::Vec(shapes));
                } else {
                    Frame::new()
                        .inner_margin(Margin::symmetric(4, 1))
                        .show(ui, add_contents);
                }
            };

            let clock_morph = runtime.clock_morph_t.clamp(0.0, 1.0);
            let perf_morph = runtime.perf_morph_t.clamp(0.0, 1.0);
            let clock_vis = (1.0 - (clock_morph / 0.44).clamp(0.0, 1.0)).powf(1.25);
            let perf_vis = (1.0 - (perf_morph / 0.46).clamp(0.0, 1.0)).powf(1.25);
            let show_bar_clock = cfg.show_clock && clock_vis > 0.015;
            let show_bar_telemetry = perf_vis > 0.015;

            let clock_txt = if show_bar_clock {
                Some(format_topbar_clock(cfg))
            } else {
                None
            };
            let center_w = if let Some(txt) = &clock_txt {
                let galley = ui.painter().layout_no_wrap(
                    txt.clone(),
                    egui::FontId::proportional(11.4),
                    text_primary,
                );
                (galley.size().x + 28.0).clamp(92.0, bar_rect.width() * 0.36)
            } else {
                0.0
            };
            let clock_slide_y = (1.0 - clock_vis)
                * if cfg.position == "bottom" {
                    -7.0
                } else {
                    7.0
                };
            let center_rect = Rect::from_center_size(
                bar_rect.center() + Vec2::new(0.0, clock_slide_y),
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

            let has_left =
                cfg.show_launcher_button || cfg.show_workspaces || cfg.show_active_window;
            let has_telemetry = show_bar_telemetry
                && (cfg.show_cpu || cfg.show_ram || cfg.show_network || cfg.show_battery);
            let has_right = cfg.show_power_button || has_telemetry;

            // Left island: animated launcher, gliding workspace pill, active window title
            if has_left {
                ui.scope_builder(
                    UiBuilder::new()
                        .max_rect(left_rect)
                        .layout(Layout::left_to_right(Align::Center)),
                    |ui| {
                        show_island(ui, &mut |ui| {
                            ui.horizontal_centered(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                let mut used_left_w = 24.0f32;
                                if cfg.show_launcher_button {
                                    let lbl = if cfg.launcher_label.trim().is_empty() {
                                        "Winux"
                                    } else {
                                        cfg.launcher_label.trim()
                                    };
                                    let lbl_galley = ui.painter().layout_no_wrap(
                                        lbl.to_string(),
                                        egui::FontId::proportional(10.8),
                                        text_primary,
                                    );
                                    let btn_w = (lbl_galley.size().x + 32.0).clamp(56.0, 148.0);
                                    let (logo_rect, logo_resp) = ui.allocate_exact_size(
                                        Vec2::new(btn_w, 20.0),
                                        Sense::click(),
                                    );
                                    let anim = runtime.motion.press_hover(
                                        logo_resp.id,
                                        logo_resp.hovered(),
                                        logo_resp.is_pointer_button_down_on(),
                                        logo_resp.clicked(),
                                    );
                                    let draw_logo = logo_rect.scale_from_center(anim.scale);
                                    let bg_a = if is_islands {
                                        (34.0 + 44.0 * anim.hover) as u8
                                    } else {
                                        (46.0 + 48.0 * anim.hover) as u8
                                    };
                                    ui.painter().rect_filled(
                                        draw_logo,
                                        CornerRadius::same(10),
                                        with_alpha(accent, bg_a),
                                    );
                                    if !is_islands {
                                        ui.painter().rect_stroke(
                                            draw_logo,
                                            CornerRadius::same(10),
                                            Stroke::new(1.0, with_alpha(accent, 130)),
                                            egui::StrokeKind::Inside,
                                        );
                                    }
                                    paint_icon(
                                        ui.painter(),
                                        Icon::Brand,
                                        egui::pos2(draw_logo.left() + 12.0, draw_logo.center().y),
                                        11.0 * (1.0 + 0.08 * anim.hover),
                                        if light_bar {
                                            text_primary
                                        } else {
                                            Color32::WHITE
                                        },
                                    );
                                    let l_clip = ui.painter().with_clip_rect(
                                        draw_logo.shrink2(Vec2::new(6.0, 1.0)),
                                    );
                                    l_clip.galley(
                                        egui::pos2(
                                            draw_logo.left() + 23.0,
                                            draw_logo.center().y - lbl_galley.size().y * 0.5,
                                        ),
                                        lbl_galley,
                                        text_primary,
                                    );
                                    if logo_resp.clicked() {
                                        actions.launcher_clicked = true;
                                    }
                                    used_left_w += btn_w + 6.0;
                                }

                                if cfg.show_workspaces {
                                    let ws_slot = ui.painter().add(Shape::Noop);
                                    let mut first_rect = Rect::NOTHING;
                                    let step_w = 20.0 + 6.0;
                                    let ws_id = egui::Id::unique("winux_topbar_ws_slide");
                                    let active_idx = (*workspace).saturating_sub(1) as f32;
                                    let slide_idx = runtime
                                        .motion
                                        .spring(ws_id, active_idx, SpringSpec::FLUID)
                                        .clamp(0.0, ws_count.saturating_sub(1) as f32);

                                    for idx in 1u8..=ws_count {
                                        let (ws_rect, ws_resp) = ui.allocate_exact_size(
                                            Vec2::new(20.0, 19.0),
                                            Sense::click(),
                                        );
                                        if idx == 1 {
                                            first_rect = ws_rect;
                                        }
                                        let w_anim = runtime.motion.press_hover(
                                            ws_resp.id,
                                            ws_resp.hovered(),
                                            ws_resp.is_pointer_button_down_on(),
                                            ws_resp.clicked(),
                                        );
                                        let draw_ws = ws_rect.scale_from_center(w_anim.scale);
                                        let dist = (slide_idx - (idx - 1) as f32).abs();
                                        let act_t = (1.0 - dist).clamp(0.0, 1.0);
                                        let inactive_bg = if light_bar {
                                            Color32::from_rgba_unmultiplied(15, 23, 42, 16)
                                        } else {
                                            Color32::from_rgba_unmultiplied(255, 255, 255, 14)
                                        };
                                        if act_t < 0.9 && (!is_islands || w_anim.hover > 0.05) {
                                            ui.painter().rect_filled(
                                                draw_ws,
                                                CornerRadius::same(9),
                                                lerp_color(
                                                    inactive_bg,
                                                    pal.control_hover,
                                                    w_anim.hover * 0.6,
                                                ),
                                            );
                                        }
                                        ui.painter().text(
                                            draw_ws.center(),
                                            egui::Align2::CENTER_CENTER,
                                            idx.to_string(),
                                            egui::FontId::proportional(10.8),
                                            lerp_color(text_muted, contrast_text_on(accent), act_t),
                                        );
                                        if ws_resp.clicked() {
                                            *workspace = idx;
                                        }
                                        used_left_w += step_w;
                                    }
                                    if first_rect != Rect::NOTHING {
                                        let vel = runtime.motion.spring_velocity(ws_id).abs();
                                        let stretch = (vel * 2.0).clamp(0.0, 7.0);
                                        let pill = Rect::from_min_size(
                                            egui::pos2(
                                                first_rect.left() + slide_idx * step_w,
                                                first_rect.top(),
                                            ),
                                            Vec2::new(20.0, 19.0),
                                        )
                                        .expand2(Vec2::new(stretch * 0.5, 0.0));
                                        ui.painter().set(
                                            ws_slot,
                                            Shape::rect_filled(pill, CornerRadius::same(9), accent),
                                        );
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
                                                .color(pal.text_body),
                                        )
                                        .truncate(),
                                    );
                                }
                            });
                        });
                    },
                );
            }

            // Center clock island (smoothly dissolves as it morphs into the Desktop Liquid Glass Clock)
            if let Some(txt) = clock_txt {
                ui.scope_builder(
                    UiBuilder::new()
                        .max_rect(center_rect)
                        .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
                    |ui| {
                        if is_islands {
                            let bg_slot = ui.painter().add(Shape::Noop);
                            let inner = Frame::NONE
                                .inner_margin(Margin::symmetric(12, 2))
                                .show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new(txt.as_str())
                                            .size(11.4)
                                            .strong()
                                            .color(multiply_alpha(text_primary, clock_vis)),
                                    );
                                });
                            let r = inner.response.rect;
                            let island_rect = Rect::from_min_max(
                                egui::pos2(r.left(), island_top + clock_slide_y),
                                egui::pos2(r.right(), island_bottom + clock_slide_y),
                            );
                            let shapes = build_themed_glass_shapes(
                                island_rect,
                                GlassSurfaceSpec {
                                    fill: multiply_alpha(bar_fill, clock_vis),
                                    border: multiply_alpha(bar_border, clock_vis),
                                    border_width: 1.0,
                                    radius: bar_rad,
                                    specular_alpha: (110.0 * clock_vis).round() as u8,
                                    glow_color: None,
                                    glow_alpha: (10.0 * clock_vis).round() as u8,
                                    glow_blur: 0.0,
                                },
                                bar_theme,
                                PerfTier::Full,
                            );
                            ui.painter().set(bg_slot, Shape::Vec(shapes));
                        } else {
                            Frame::new()
                                .inner_margin(Margin::symmetric(4, 1))
                                .show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new(txt.as_str())
                                            .size(11.4)
                                            .strong()
                                            .color(multiply_alpha(text_primary, clock_vis)),
                                    );
                                });
                        }
                    },
                );
            }

            // Right telemetry island
            if has_right {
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
                                    let p_anim = runtime.motion.press_hover(
                                        pwr_resp.id,
                                        pwr_resp.hovered(),
                                        pwr_resp.is_pointer_button_down_on(),
                                        pwr_resp.clicked(),
                                    );
                                    let draw_pwr = pwr_rect.scale_from_center(p_anim.scale);
                                    let pwr_col = if preparing_power {
                                        WARNING_AMBER
                                    } else {
                                        DANGER_RED
                                    };
                                    let pulse = if preparing_power {
                                        ((runtime.motion.elapsed_time() * 6.0).sin() * 0.5 + 0.5)
                                            as f32
                                    } else {
                                        0.0
                                    };
                                    if preparing_power {
                                        ui.painter().rect_filled(
                                            draw_pwr.expand(2.0 + 1.8 * pulse),
                                            CornerRadius::same(12),
                                            with_alpha(
                                                WARNING_AMBER,
                                                (36.0 * (1.0 - pulse * 0.4)) as u8,
                                            ),
                                        );
                                    }
                                    let bg_a = (46.0 + 50.0 * p_anim.hover + 28.0 * pulse) as u8;
                                    ui.painter().rect_filled(
                                        draw_pwr,
                                        CornerRadius::same(10),
                                        with_alpha(pwr_col, bg_a),
                                    );
                                    if !is_islands || preparing_power {
                                        ui.painter().rect_stroke(
                                            draw_pwr,
                                            CornerRadius::same(10),
                                            Stroke::new(1.0, with_alpha(pwr_col, 145)),
                                            egui::StrokeKind::Inside,
                                        );
                                    }
                                    let icon_col = if preparing_power {
                                        if light_bar {
                                            Color32::from_rgb(0x92, 0x40, 0x0e)
                                        } else {
                                            Color32::from_rgb(0xfe, 0xf3, 0xc7)
                                        }
                                    } else if light_bar {
                                        Color32::from_rgb(0xb9, 0x1c, 0x1c)
                                    } else {
                                        Color32::from_rgb(0xfe, 0xca, 0xca)
                                    };
                                    paint_icon(
                                        ui.painter(),
                                        Icon::Power,
                                        draw_pwr.center(),
                                        11.5 * (1.0 + 0.08 * p_anim.hover),
                                        icon_col,
                                    );
                                    let tip = if preparing_power {
                                        "Preparando transición de energía..."
                                    } else if cfg.confirm_power_action {
                                        "Apagar equipo (confirmación previa)"
                                    } else {
                                        "Opciones de energía"
                                    };
                                    if pwr_resp.on_hover_text(tip).clicked() {
                                        actions.power_clicked = true;
                                    }
                                }

                                if has_telemetry {
                                    let draw_telemetry =
                                        |ui: &mut egui::Ui, label: String, col: Color32| {
                                            let faded_col = multiply_alpha(col, perf_vis);
                                            let faded_body =
                                                multiply_alpha(pal.text_body, perf_vis);
                                            if is_islands {
                                                // Flat dot + metric avoids "islands inside islands" nesting.
                                                let galley = ui.painter().layout_no_wrap(
                                                    label,
                                                    egui::FontId::proportional(10.3),
                                                    faded_body,
                                                );
                                                let item_w = 6.0 + 5.0 + galley.size().x;
                                                let (item_r, _) = ui.allocate_exact_size(
                                                    Vec2::new(item_w, 19.0),
                                                    Sense::hover(),
                                                );
                                                ui.painter().circle_filled(
                                                    egui::pos2(
                                                        item_r.left() + 3.0,
                                                        item_r.center().y,
                                                    ),
                                                    2.8,
                                                    faded_col,
                                                );
                                                ui.painter().galley(
                                                    egui::pos2(
                                                        item_r.left() + 10.5,
                                                        item_r.center().y - galley.size().y * 0.5,
                                                    ),
                                                    galley,
                                                    faded_body,
                                                );
                                            } else {
                                                let galley = ui.painter().layout_no_wrap(
                                                    label,
                                                    egui::FontId::proportional(10.2),
                                                    faded_col,
                                                );
                                                let pill_w = galley.size().x + 12.0;
                                                let (pill_r, _) = ui.allocate_exact_size(
                                                    Vec2::new(pill_w, 19.0),
                                                    Sense::hover(),
                                                );
                                                let bg_a = ((if light_bar { 22.0 } else { 26.0 })
                                                    * perf_vis)
                                                    .round()
                                                    as u8;
                                                let brd_a = ((if light_bar { 72.0 } else { 84.0 })
                                                    * perf_vis)
                                                    .round()
                                                    as u8;
                                                ui.painter().rect_filled(
                                                    pill_r,
                                                    CornerRadius::same(8),
                                                    with_alpha(col, bg_a),
                                                );
                                                ui.painter().rect_stroke(
                                                    pill_r,
                                                    CornerRadius::same(8),
                                                    Stroke::new(1.0, with_alpha(col, brd_a)),
                                                    egui::StrokeKind::Inside,
                                                );
                                                ui.painter().galley(
                                                    egui::pos2(
                                                        pill_r.center().x - galley.size().x * 0.5,
                                                        pill_r.center().y - galley.size().y * 0.5,
                                                    ),
                                                    galley,
                                                    faded_col,
                                                );
                                            }
                                        };
                                    ui.spacing_mut().item_spacing.x =
                                        if is_islands { 10.0 } else { 6.0 };
                                    if cfg.show_battery
                                        && let Some(pct) = snap.battery_percent
                                    {
                                        let plug = if snap.battery_plugged == Some(true) {
                                            "+"
                                        } else {
                                            ""
                                        };
                                        let bat_col = if light_bar {
                                            Color32::from_rgb(0xb4, 0x53, 0x09)
                                        } else {
                                            Color32::from_rgb(0xfb, 0xbf, 0x24)
                                        };
                                        draw_telemetry(ui, format!("BAT {pct}%{plug}"), bat_col);
                                    }
                                    if cfg.show_network && right_rect.width() >= 250.0 {
                                        let rx_col = if light_bar {
                                            Color32::from_rgb(0x15, 0x80, 0x3d)
                                        } else {
                                            Color32::from_rgb(0x4a, 0xde, 0x80)
                                        };
                                        draw_telemetry(
                                            ui,
                                            format!("RX {}", format_rate(snap.net_rx_kbps)),
                                            rx_col,
                                        );
                                    }
                                    if cfg.show_ram {
                                        let ram_col = if light_bar {
                                            Color32::from_rgb(0x7e, 0x22, 0xce)
                                        } else {
                                            Color32::from_rgb(0xc0, 0x84, 0xfc)
                                        };
                                        draw_telemetry(
                                            ui,
                                            format!("RAM {:.0}%", snap.ram_percent),
                                            ram_col,
                                        );
                                    }
                                    if cfg.show_cpu {
                                        let cpu_col = if light_bar {
                                            Color32::from_rgb(0x03, 0x69, 0xa1)
                                        } else {
                                            Color32::from_rgb(0x38, 0xbd, 0xf8)
                                        };
                                        draw_telemetry(
                                            ui,
                                            format!("CPU {:.0}%", snap.cpu_percent),
                                            cpu_col,
                                        );
                                    }
                                }
                            });
                        });
                    },
                );
            }
        });

    runtime.motion.end_frame(ui.ctx());
    actions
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
    theme_mode: ThemeMode,
    approved_appbar_rc: Option<WinRect>,
    ppp: f32,
    runtime: &mut TopBarRuntimeState,
    preparing_power: bool,
    hidden_by_fullscreen: bool,
) -> TopBarActions {
    let mut actions = TopBarActions::default();
    let bar_ppp = runtime.last_ppp.unwrap_or(ppp).max(1.0);
    let (sw, sh) = (screen_size.0.max(480.0), screen_size.1.max(360.0));
    let h = cfg.height.clamp(28, 44) as f32;
    let margin_y = cfg.margin_y.clamp(0, 24) as f32;

    let (x, y, w, bar_h) = if let Some(rc) = approved_appbar_rc {
        let phys = compute_top_bar_rect_in_appbar(rc, cfg, bar_ppp);
        (
            phys.left as f32 / bar_ppp,
            phys.top as f32 / bar_ppp,
            ((phys.right - phys.left).max(1) as f32) / bar_ppp,
            ((phys.bottom - phys.top).max(1) as f32) / bar_ppp,
        )
    } else if cfg.style == "full_bar" {
        let pos_y = if cfg.position == "bottom" {
            sh - h
        } else {
            0.0
        };
        (0.0, pos_y, sw, h)
    } else {
        let pad_x = (cfg.margin_x.clamp(0, 64) as f32).min(sw * 0.25);
        let pos_y = if cfg.position == "bottom" {
            (sh - h - margin_y).max(0.0)
        } else {
            margin_y
        };
        (pad_x, pos_y, (sw - pad_x * 2.0).max(400.0), h)
    };

    let visible = !hidden_by_fullscreen;
    let builder = ViewportBuilder::default()
        .with_title("Winux Top Bar")
        .with_decorations(false)
        .with_transparent(true)
        .with_taskbar(false)
        .with_resizable(false)
        .with_visible(visible)
        .with_window_level(WindowLevel::AlwaysOnTop)
        .with_position([x, y])
        .with_inner_size([w, bar_h]);

    let geom = (x, y, w, bar_h);

    ctx.show_viewport_immediate(viewport_id(), builder, |ui, _class| {
        if runtime.last_visible != Some(visible) {
            ui.ctx().send_viewport_cmd(ViewportCommand::Visible(visible));
            if visible {
                ui.ctx()
                    .send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::AlwaysOnTop));
            }
            runtime.last_visible = Some(visible);
        }
        if !visible {
            return;
        }

        if let Some(native_ppp) = ui.input(|i| i.viewport().native_pixels_per_point)
            && native_ppp.is_finite()
            && native_ppp > 0.25
        {
            runtime.last_ppp = Some(native_ppp);
        }

        let geom_changed = runtime.last_geom.is_none_or(|prev| {
            (prev.0 - geom.0).abs() > 0.5
                || (prev.1 - geom.1).abs() > 0.5
                || (prev.2 - geom.2).abs() > 0.5
                || (prev.3 - geom.3).abs() > 0.5
        });
        let can_fix_drift = runtime
            .last_drift_fix
            .is_none_or(|t| t.elapsed() >= Duration::from_millis(500));
        let drifted = can_fix_drift
            && ui.input(|i| i.viewport().outer_rect).is_some_and(|r| {
                (r.min.x - x).abs() > 4.0 || (r.min.y - y).abs() > 4.0
            });
        if geom_changed || drifted {
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::OuterPosition(egui::pos2(x, y)));
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(w, bar_h)));
            runtime.last_geom = Some(geom);
            if drifted {
                runtime.last_drift_fix = Some(Instant::now());
            }
        }

        actions = render_top_bar_contents(
            ui,
            cfg,
            global_accent_hex,
            snap,
            active_title,
            workspace,
            theme_mode,
            runtime,
            preparing_power,
        );
    });

    actions
}
