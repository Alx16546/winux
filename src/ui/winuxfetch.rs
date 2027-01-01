use crate::config::{LinuxDetailsConfig, TopBarConfig};
use crate::core::system_stats::{format_rate, StaticSystemInfo, SystemSnapshot};
use crate::platform::win32_types::compute_appbar_reserved_height;
use crate::ui::anim_graphics::paint_fetch_logo_graphic;
use crate::ui::motion::{ease_in_out_cubic, ease_out_expo, MotionEngine, PerfTier, SpringSpec};
use crate::ui::theme::{
    contrast_text_on, hex_to_color32, is_light_color, multiply_alpha, with_alpha, ThemeMode,
    ThemePalette,
};
use crate::ui::widgets::{build_themed_glass_shapes, GlassSurfaceSpec};
use eframe::egui::epaint::Shape;
use eframe::egui::{
    self, Color32, CornerRadius, Frame, Margin, Stroke, StrokeKind, Vec2, ViewportBuilder,
    ViewportCommand, ViewportId, WindowLevel,
};
use std::time::Instant;

pub const WINUXFETCH_TITLE: &str = "WinuxFetch HUD";

#[derive(Default)]
pub struct WinuxFetchRuntimeState {
    last_geom: Option<(f32, f32, f32, f32)>,
    last_passthrough: Option<bool>,
    last_visible: Option<bool>,
    last_merged: Option<bool>,
    opened_at: Option<Instant>,
    pub motion: MotionEngine,
}

impl WinuxFetchRuntimeState {
    pub fn reset(&mut self) {
        self.last_geom = None;
        self.last_passthrough = None;
        self.last_visible = None;
        self.last_merged = None;
        self.opened_at = None;
    }
}

pub fn viewport_id() -> ViewportId {
    ViewportId::from_hash_of("winux_fetch_hud")
}

/// Returns true when WinuxFetch should merge with and replace the Linux Top Bar's
/// performance strip on the empty desktop.
pub fn is_winuxfetch_merged_with_topbar(
    cfg: &LinuxDetailsConfig,
    top_bar_cfg: &TopBarConfig,
) -> bool {
    cfg.winuxfetch_enabled && top_bar_cfg.enabled && cfg.winuxfetch_merge_topbar
}

#[allow(clippy::too_many_arguments)]
fn gauge_bar(
    ui: &mut egui::Ui,
    motion: &mut MotionEngine,
    id_salt: &str,
    prefix: &str,
    percent: f32,
    accent: Color32,
    light_bg: bool,
    opacity: f32,
) {
    let target = (percent / 100.0).clamp(0.0, 1.0);
    let pct = motion
        .spring_from(egui::Id::unique(id_salt), target, target, SpringSpec::SMOOTH)
        .clamp(0.0, 1.0);
    let pal = ThemePalette::for_mode(if light_bg {
        ThemeMode::Light
    } else {
        ThemeMode::Dark
    });
    let desired = Vec2::new(ui.available_width(), 14.0);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let p = ui.painter();
    let track_bg = if light_bg {
        Color32::from_rgba_unmultiplied(15, 23, 42, (20.0 * opacity).round() as u8)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, (20.0 * opacity).round() as u8)
    };
    p.rect_filled(rect, CornerRadius::same(7), track_bg);
    p.rect_stroke(
        rect,
        CornerRadius::same(7),
        Stroke::new(1.0, multiply_alpha(pal.border, opacity)),
        StrokeKind::Inside,
    );
    let fill_rect =
        egui::Rect::from_min_size(rect.min, Vec2::new(rect.width() * pct, rect.height()));
    if fill_rect.width() >= 2.0 {
        p.rect_filled(
            fill_rect,
            CornerRadius::same(7),
            multiply_alpha(accent, opacity),
        );
    }
    let text_col = if pct > 0.45 {
        contrast_text_on(accent)
    } else {
        pal.text_primary
    };
    p.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        format!("{prefix}{percent:.0}%"),
        egui::FontId::monospace(9.5),
        multiply_alpha(text_col, opacity),
    );
}

/// Logical size (w, h) of the standalone WinuxFetch HUD for the given config and screen.
pub fn winuxfetch_size(cfg: &LinuxDetailsConfig, screen_size: (f32, f32)) -> (f32, f32) {
    winuxfetch_size_ex(cfg, &TopBarConfig::default(), screen_size, false)
}

/// Logical size (w, h) of WinuxFetch HUD, expanding cleanly when merged with the
/// Linux Bar performance telemetry strip.
pub fn winuxfetch_size_ex(
    cfg: &LinuxDetailsConfig,
    top_bar_cfg: &TopBarConfig,
    screen_size: (f32, f32),
    merged: bool,
) -> (f32, f32) {
    let (sw, sh) = (screen_size.0.max(400.0), screen_size.1.max(260.0));
    let show_logo = cfg.winuxfetch_logo_style != "none";
    let line_count = usize::from(cfg.winuxfetch_show_os)
        + usize::from(cfg.winuxfetch_show_uptime)
        + usize::from(cfg.winuxfetch_show_preset)
        + usize::from(cfg.winuxfetch_show_disk);
    let gauge_count = usize::from(cfg.winuxfetch_show_cpu) + usize::from(cfg.winuxfetch_show_ram);
    let has_perf_strip = merged
        && (top_bar_cfg.show_network
            || top_bar_cfg.show_battery
            || (!cfg.winuxfetch_show_cpu && top_bar_cfg.show_cpu)
            || (!cfg.winuxfetch_show_ram && top_bar_cfg.show_ram));

    let base_w = if merged {
        if show_logo {
            396.0f32
        } else {
            284.0f32
        }
    } else if show_logo {
        376.0f32
    } else {
        256.0f32
    };
    let strip_h = if has_perf_strip { 30.0 } else { 0.0 };
    let content_h =
        28.0 + 22.0 + line_count as f32 * 18.0 + gauge_count as f32 * 20.0 + strip_h + 24.0;
    let min_logo_h = if show_logo {
        130.0 + strip_h
    } else {
        86.0 + strip_h
    };
    let w = base_w.min((sw - 24.0).max(220.0));
    let h = content_h.max(min_logo_h).clamp(88.0, (sh - 40.0).max(120.0));
    (w, h)
}

/// Computes the exact logical `(x, y, w, h)` rect for WinuxFetch.
/// In merged mode, docks directly onto the right performance edge of the Linux Top Bar.
pub fn compute_winuxfetch_rect(
    cfg: &LinuxDetailsConfig,
    top_bar_cfg: &TopBarConfig,
    screen_size: (f32, f32),
    merged: bool,
) -> (f32, f32, f32, f32) {
    let (sw, sh) = (screen_size.0.max(400.0), screen_size.1.max(260.0));
    let (w, h) = winuxfetch_size_ex(cfg, top_bar_cfg, screen_size, merged);

    if merged {
        let right_pad = if top_bar_cfg.style == "full_bar" {
            12.0
        } else {
            (top_bar_cfg.margin_x.clamp(0, 64) as f32).min(sw * 0.25)
        };
        let bar_h = top_bar_cfg.height.clamp(28, 44) as f32;
        let bar_my = if top_bar_cfg.style == "full_bar" {
            0.0
        } else {
            top_bar_cfg.margin_y.clamp(0, 24) as f32
        };
        let x = (sw - w - right_pad).max(12.0);
        let y = if top_bar_cfg.position == "bottom" {
            (sh - bar_h - bar_my - h - 8.0).max(12.0)
        } else {
            (bar_my + bar_h + 8.0).min((sh - h - 12.0).max(12.0))
        };
        return (x, y, w, h);
    }

    let pad = cfg.winuxfetch_margin.clamp(8, 64) as f32;
    let bar_clearance = if top_bar_cfg.enabled {
        compute_appbar_reserved_height(top_bar_cfg, 1.0) as f32 + 6.0
    } else {
        0.0
    };
    let top_off = if top_bar_cfg.enabled && top_bar_cfg.position != "bottom" {
        pad.max(bar_clearance)
    } else {
        pad
    };
    let bot_off = if top_bar_cfg.enabled && top_bar_cfg.position == "bottom" {
        pad.max(bar_clearance)
    } else {
        pad
    };

    let (x, y) = match cfg.winuxfetch_position.as_str() {
        "top_left" => (pad, top_off.min((sh - h - 12.0).max(12.0))),
        "bottom_left" => (pad, (sh - h - bot_off).max(12.0)),
        "bottom_right" => ((sw - w - pad).max(12.0), (sh - h - bot_off).max(12.0)),
        _ => (
            (sw - w - pad).max(12.0),
            top_off.min((sh - h - 12.0).max(12.0)),
        ),
    };
    (x, y, w, h)
}

/// Renders WinuxFetch HUD contents directly into `ui`.
/// Extracted so both standalone and Top-Bar-merged modes can be deterministically unit-tested.
#[allow(clippy::too_many_arguments)]
pub fn render_winuxfetch_contents(
    ui: &mut egui::Ui,
    cfg: &LinuxDetailsConfig,
    top_bar_cfg: &TopBarConfig,
    active_preset: &str,
    global_accent_hex: &str,
    static_info: &StaticSystemInfo,
    snap: &SystemSnapshot,
    theme_mode: ThemeMode,
    merged: bool,
    enter_t: f32,
    runtime: &mut WinuxFetchRuntimeState,
) {
    let eff_t = enter_t.clamp(0.0, 1.0);
    if eff_t <= 0.004 {
        return;
    }

    let show_logo = cfg.winuxfetch_logo_style != "none";
    let gauge_count = usize::from(cfg.winuxfetch_show_cpu) + usize::from(cfg.winuxfetch_show_ram);

    let accent_hex = if cfg.winuxfetch_use_custom_accent {
        cfg.winuxfetch_accent_color.as_str()
    } else {
        global_accent_hex
    };
    let accent = hex_to_color32(accent_hex);
    let bg_base = if theme_mode.is_light() && cfg.winuxfetch_bg_color.eq_ignore_ascii_case("#101624")
    {
        Color32::from_rgb(0xf4, 0xf7, 0xfc)
    } else {
        hex_to_color32(&cfg.winuxfetch_bg_color)
    };
    let light_bg = is_light_color(bg_base);
    let eff_theme = if light_bg {
        ThemeMode::Light
    } else {
        ThemeMode::Dark
    };
    let pal = ThemePalette::for_mode(eff_theme);
    let alpha = cfg.winuxfetch_opacity.clamp(80, 255) as u8;
    let fill = multiply_alpha(with_alpha(bg_base, alpha), eff_t);
    let radius = cfg.winuxfetch_corner_radius.clamp(0, 24) as u8;
    let header_text = if cfg.winuxfetch_title.trim().is_empty() {
        format!("winux@{}", static_info.hostname)
    } else {
        cfg.winuxfetch_title.trim().to_string()
    };

    runtime.motion.set_theme_mode(eff_theme);
    runtime.motion.begin_frame(ui.ctx());

    let slide_y = if merged {
        let dir = if top_bar_cfg.position == "bottom" {
            16.0
        } else {
            -16.0
        };
        (1.0 - eff_t) * dir
    } else {
        (1.0 - eff_t) * 10.0
    };

    let frame = Frame::NONE.inner_margin(Margin::symmetric(16, 14));
    egui::CentralPanel::default()
        .frame(frame)
        .show(ui, |ui| {
            ui.set_opacity(eff_t);
            let bg_slot = ui.painter().add(Shape::Noop);
            let card_rect = ui
                .max_rect()
                .expand2(Vec2::new(16.0, 14.0))
                .translate(Vec2::new(0.0, slide_y));
            let shapes = build_themed_glass_shapes(
                card_rect,
                GlassSurfaceSpec {
                    fill,
                    border: multiply_alpha(pal.border_hover, eff_t),
                    border_width: 1.0,
                    radius,
                    specular_alpha: (120.0 * eff_t).round() as u8,
                    glow_color: merged.then_some(accent),
                    glow_alpha: (if merged { 18.0 } else { 12.0 } * eff_t).round() as u8,
                    glow_blur: 0.0,
                },
                eff_theme,
                PerfTier::Full,
            );
            ui.painter().set(bg_slot, Shape::Vec(shapes));

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.horizontal_centered(|ui| {
                    if show_logo {
                        let (logo_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(78.0), egui::Sense::hover());
                        paint_fetch_logo_graphic(
                            ui.painter(),
                            &cfg.winuxfetch_logo_style,
                            logo_rect,
                            multiply_alpha(accent, eff_t),
                        );
                        ui.add_space(12.0);
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(header_text.as_str())
                                    .monospace()
                                    .strong()
                                    .size(11.5)
                                    .color(accent),
                            );
                            if merged {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let badge = "HUD";
                                        let g = ui.painter().layout_no_wrap(
                                            badge.to_string(),
                                            egui::FontId::monospace(8.5),
                                            accent,
                                        );
                                        let (br, _) = ui.allocate_exact_size(
                                            Vec2::new(g.size().x + 10.0, 14.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().rect_filled(
                                            br,
                                            CornerRadius::same(6),
                                            with_alpha(accent, if light_bg { 24 } else { 32 }),
                                        );
                                        ui.painter().galley(
                                            egui::pos2(
                                                br.center().x - g.size().x * 0.5,
                                                br.center().y - g.size().y * 0.5,
                                            ),
                                            g,
                                            accent,
                                        );
                                    },
                                );
                            }
                        });
                        if cfg.winuxfetch_show_os {
                            ui.label(
                                egui::RichText::new(format!("OS:     {}", static_info.os_name))
                                    .monospace()
                                    .size(10.0)
                                    .color(pal.text_body),
                            );
                        }
                        if cfg.winuxfetch_show_uptime {
                            ui.label(
                                egui::RichText::new(format!("Uptime: {}", snap.uptime_str))
                                    .monospace()
                                    .size(10.0)
                                    .color(pal.text_body),
                            );
                        }
                        if cfg.winuxfetch_show_preset {
                            ui.label(
                                egui::RichText::new(format!("Perfil: {active_preset}"))
                                    .monospace()
                                    .size(10.0)
                                    .color(pal.text_body),
                            );
                        }
                        if cfg.winuxfetch_show_disk {
                            ui.label(
                                egui::RichText::new(format!(
                                    "Disco:  {:.0}/{:.0} GB ({:.0}%)",
                                    snap.disk_used_gb, snap.disk_total_gb, snap.disk_percent
                                ))
                                .monospace()
                                .size(10.0)
                                .color(pal.text_body),
                            );
                        }
                        if gauge_count > 0 {
                            ui.add_space(4.0);
                        }
                        if cfg.winuxfetch_show_cpu {
                            gauge_bar(
                                ui,
                                &mut runtime.motion,
                                "winuxfetch_cpu_bar",
                                "CPU ",
                                snap.cpu_percent,
                                accent,
                                light_bg,
                                eff_t,
                            );
                        }
                        if cfg.winuxfetch_show_ram {
                            gauge_bar(
                                ui,
                                &mut runtime.motion,
                                "winuxfetch_ram_bar",
                                "RAM ",
                                snap.ram_percent,
                                accent,
                                light_bg,
                                eff_t,
                            );
                        }
                    });
                });

                // Unified Linux Bar performance strip (merged smoothly into WinuxFetch on desktop)
                if merged {
                    let mut chips: Vec<(String, Color32)> = Vec::with_capacity(4);
                    if !cfg.winuxfetch_show_cpu && top_bar_cfg.show_cpu {
                        let col = if light_bg {
                            Color32::from_rgb(0x03, 0x69, 0xa1)
                        } else {
                            Color32::from_rgb(0x38, 0xbd, 0xf8)
                        };
                        chips.push((format!("CPU {:.0}%", snap.cpu_percent), col));
                    }
                    if !cfg.winuxfetch_show_ram && top_bar_cfg.show_ram {
                        let col = if light_bg {
                            Color32::from_rgb(0x7e, 0x22, 0xce)
                        } else {
                            Color32::from_rgb(0xc0, 0x84, 0xfc)
                        };
                        chips.push((format!("RAM {:.0}%", snap.ram_percent), col));
                    }
                    if top_bar_cfg.show_network {
                        let rx_col = if light_bg {
                            Color32::from_rgb(0x15, 0x80, 0x3d)
                        } else {
                            Color32::from_rgb(0x4a, 0xde, 0x80)
                        };
                        let tx_col = if light_bg {
                            Color32::from_rgb(0x0f, 0x76, 0x6e)
                        } else {
                            Color32::from_rgb(0x2d, 0xd4, 0xbf)
                        };
                        chips.push((format!("RX {}", format_rate(snap.net_rx_kbps)), rx_col));
                        chips.push((format!("TX {}", format_rate(snap.net_tx_kbps)), tx_col));
                    }
                    if top_bar_cfg.show_battery
                        && let Some(pct) = snap.battery_percent
                    {
                        let plug = if snap.battery_plugged == Some(true) {
                            "+"
                        } else {
                            ""
                        };
                        let bat_col = if light_bg {
                            Color32::from_rgb(0xb4, 0x53, 0x09)
                        } else {
                            Color32::from_rgb(0xfb, 0xbf, 0x24)
                        };
                        chips.push((format!("BAT {pct}%{plug}"), bat_col));
                    }

                    if !chips.is_empty() {
                        let (div_r, _) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 1.0),
                            egui::Sense::hover(),
                        );
                        ui.painter().line_segment(
                            [div_r.left_center(), div_r.right_center()],
                            Stroke::new(1.0, multiply_alpha(pal.border, eff_t)),
                        );
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            for (label, col) in chips {
                                let galley = ui.painter().layout_no_wrap(
                                    label,
                                    egui::FontId::monospace(9.8),
                                    pal.text_body,
                                );
                                let item_w = 6.0 + 5.0 + galley.size().x;
                                let (item_r, _) = ui.allocate_exact_size(
                                    Vec2::new(item_w, 16.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter().circle_filled(
                                    egui::pos2(item_r.left() + 3.0, item_r.center().y),
                                    2.7,
                                    multiply_alpha(col, eff_t),
                                );
                                ui.painter().galley(
                                    egui::pos2(
                                        item_r.left() + 10.5,
                                        item_r.center().y - galley.size().y * 0.5,
                                    ),
                                    galley,
                                    multiply_alpha(pal.text_body, eff_t),
                                );
                            }
                        });
                    }
                }
            });
        });

    runtime.motion.end_frame(ui.ctx());
}

/// Renders the WinuxFetch HUD viewport.
/// Returns `true` when the viewport is currently visible (for chrome stripping / z-order).
#[allow(clippy::too_many_arguments)]
pub fn show_winuxfetch(
    ctx: &egui::Context,
    cfg: &LinuxDetailsConfig,
    top_bar_cfg: &TopBarConfig,
    active_preset: &str,
    global_accent_hex: &str,
    static_info: &StaticSystemInfo,
    snap: &SystemSnapshot,
    screen_size: (f32, f32),
    theme_mode: ThemeMode,
    merged: bool,
    merged_morph_t: f32,
    runtime: &mut WinuxFetchRuntimeState,
) -> bool {
    let visible = if merged {
        merged_morph_t > 0.004
    } else {
        true
    };
    if !visible && runtime.last_visible != Some(true) {
        return false;
    }

    let enter_t = if merged {
        ease_in_out_cubic(merged_morph_t.clamp(0.0, 1.0))
    } else {
        if runtime.opened_at.is_none() {
            runtime.opened_at = Some(Instant::now());
        }
        let elapsed = runtime
            .opened_at
            .map(|ts| ts.elapsed().as_secs_f32())
            .unwrap_or(1.0);
        if elapsed < 0.36 {
            runtime.motion.mark_active();
        }
        ease_out_expo((elapsed / 0.34).clamp(0.0, 1.0))
    };

    let geom = compute_winuxfetch_rect(cfg, top_bar_cfg, screen_size, merged);
    let (x, y, w, h) = geom;

    let window_level = if merged {
        WindowLevel::Normal
    } else {
        WindowLevel::AlwaysOnBottom
    };

    let builder = ViewportBuilder::default()
        .with_title(WINUXFETCH_TITLE)
        .with_decorations(false)
        .with_transparent(true)
        .with_taskbar(false)
        .with_resizable(false)
        .with_visible(visible)
        .with_mouse_passthrough(cfg.winuxfetch_click_through)
        .with_window_level(window_level)
        .with_position([x, y])
        .with_inner_size([w, h]);

    ctx.show_viewport_immediate(viewport_id(), builder, |ui, _class| {
        if runtime.last_visible != Some(visible) {
            ui.ctx().send_viewport_cmd(ViewportCommand::Visible(visible));
            runtime.last_visible = Some(visible);
        }
        if runtime.last_merged != Some(merged) {
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::WindowLevel(window_level));
            runtime.last_merged = Some(merged);
        }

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
        if runtime.last_passthrough != Some(cfg.winuxfetch_click_through) {
            ui.ctx().send_viewport_cmd(ViewportCommand::MousePassthrough(
                cfg.winuxfetch_click_through,
            ));
            runtime.last_passthrough = Some(cfg.winuxfetch_click_through);
        }

        if visible {
            render_winuxfetch_contents(
                ui,
                cfg,
                top_bar_cfg,
                active_preset,
                global_accent_hex,
                static_info,
                snap,
                theme_mode,
                merged,
                enter_t,
                runtime,
            );
        }
    });

    visible
}
