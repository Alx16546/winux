use crate::config::{LinuxDetailsConfig, TopBarConfig};
use crate::core::system_stats::{StaticSystemInfo, SystemSnapshot};
use crate::platform::win32_types::compute_appbar_reserved_height;
use crate::ui::anim_graphics::paint_fetch_logo_graphic;
use crate::ui::motion::{ease_out_expo, MotionEngine, PerfTier, SpringSpec};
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

#[derive(Default)]
pub struct WinuxFetchRuntimeState {
    last_geom: Option<(f32, f32, f32, f32)>,
    last_passthrough: Option<bool>,
    opened_at: Option<Instant>,
    motion: MotionEngine,
}

pub fn viewport_id() -> ViewportId {
    ViewportId::from_hash_of("winux_fetch_hud")
}

fn gauge_bar(
    ui: &mut egui::Ui,
    motion: &mut MotionEngine,
    id_salt: &str,
    prefix: &str,
    percent: f32,
    accent: Color32,
    light_bg: bool,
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
    p.rect_filled(
        rect,
        CornerRadius::same(7),
        if light_bg {
            Color32::from_rgba_unmultiplied(15, 23, 42, 20)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 20)
        },
    );
    p.rect_stroke(
        rect,
        CornerRadius::same(7),
        Stroke::new(1.0, pal.border),
        StrokeKind::Inside,
    );
    let fill_rect =
        egui::Rect::from_min_size(rect.min, Vec2::new(rect.width() * pct, rect.height()));
    if fill_rect.width() >= 2.0 {
        p.rect_filled(fill_rect, CornerRadius::same(7), accent);
    }
    p.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        format!("{prefix}{percent:.0}%"),
        egui::FontId::monospace(9.5),
        if pct > 0.45 {
            contrast_text_on(accent)
        } else {
            pal.text_primary
        },
    );
}

/// Logical size (w, h) of the WinuxFetch HUD for the given config and screen.
pub fn winuxfetch_size(cfg: &LinuxDetailsConfig, screen_size: (f32, f32)) -> (f32, f32) {
    let (sw, sh) = (screen_size.0.max(400.0), screen_size.1.max(260.0));
    let show_logo = cfg.winuxfetch_logo_style != "none";
    let line_count = usize::from(cfg.winuxfetch_show_os)
        + usize::from(cfg.winuxfetch_show_uptime)
        + usize::from(cfg.winuxfetch_show_preset)
        + usize::from(cfg.winuxfetch_show_disk);
    let gauge_count = usize::from(cfg.winuxfetch_show_cpu) + usize::from(cfg.winuxfetch_show_ram);
    let base_w = if show_logo { 376.0f32 } else { 256.0f32 };
    let content_h = 28.0 + 22.0 + line_count as f32 * 18.0 + gauge_count as f32 * 20.0 + 24.0;
    let min_logo_h = if show_logo { 130.0 } else { 86.0 };
    let w = base_w.min((sw - 24.0).max(220.0));
    let h = content_h.max(min_logo_h).clamp(88.0, (sh - 40.0).max(120.0));
    (w, h)
}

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
    runtime: &mut WinuxFetchRuntimeState,
) {
    if runtime.opened_at.is_none() {
        runtime.opened_at = Some(Instant::now());
    }
    let elapsed = runtime
        .opened_at
        .map(|ts| ts.elapsed().as_secs_f32())
        .unwrap_or(1.0);
    let enter_t = ease_out_expo((elapsed / 0.34).clamp(0.0, 1.0));

    let (sw, sh) = (screen_size.0.max(400.0), screen_size.1.max(260.0));
    let show_logo = cfg.winuxfetch_logo_style != "none";
    let gauge_count = usize::from(cfg.winuxfetch_show_cpu) + usize::from(cfg.winuxfetch_show_ram);
    let (w, h) = winuxfetch_size(cfg, screen_size);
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
    let geom = (x, y, w, h);

    let builder = ViewportBuilder::default()
        .with_title("WinuxFetch HUD")
        .with_decorations(false)
        .with_transparent(true)
        .with_taskbar(false)
        .with_resizable(false)
        .with_mouse_passthrough(cfg.winuxfetch_click_through)
        .with_window_level(WindowLevel::AlwaysOnBottom)
        .with_position([x, y])
        .with_inner_size([w, h]);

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
    let fill = multiply_alpha(with_alpha(bg_base, alpha), enter_t);
    let radius = cfg.winuxfetch_corner_radius.clamp(0, 24) as u8;
    let header_text = if cfg.winuxfetch_title.trim().is_empty() {
        format!("winux@{}", static_info.hostname)
    } else {
        cfg.winuxfetch_title.trim().to_string()
    };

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
        if runtime.last_passthrough != Some(cfg.winuxfetch_click_through) {
            ui.ctx().send_viewport_cmd(ViewportCommand::MousePassthrough(
                cfg.winuxfetch_click_through,
            ));
            runtime.last_passthrough = Some(cfg.winuxfetch_click_through);
        }

        runtime.motion.set_theme_mode(eff_theme);
        runtime.motion.begin_frame(ui.ctx());
        if elapsed < 0.36 {
            runtime.motion.mark_active();
        }

        let frame = Frame::NONE.inner_margin(Margin::symmetric(16, 14));
        egui::CentralPanel::default()
            .frame(frame)
            .show(ui, |ui| {
                ui.set_opacity(enter_t);
                let bg_slot = ui.painter().add(Shape::Noop);
                let shapes = build_themed_glass_shapes(
                    ui.max_rect()
                        .expand2(Vec2::new(16.0, 14.0))
                        .translate(Vec2::new(0.0, (1.0 - enter_t) * 10.0)),
                    GlassSurfaceSpec {
                        fill,
                        border: multiply_alpha(pal.border_hover, enter_t),
                        border_width: 1.0,
                        radius,
                        specular_alpha: (120.0 * enter_t).round() as u8,
                        glow_color: None,
                        glow_alpha: (12.0 * enter_t).round() as u8,
                        glow_blur: 0.0,
                    },
                    eff_theme,
                    PerfTier::Full,
                );
                ui.painter().set(bg_slot, Shape::Vec(shapes));

                ui.horizontal_centered(|ui| {
                    if show_logo {
                        let (logo_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(78.0), egui::Sense::hover());
                        paint_fetch_logo_graphic(
                            ui.painter(),
                            &cfg.winuxfetch_logo_style,
                            logo_rect,
                            accent,
                        );
                        ui.add_space(12.0);
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.label(
                            egui::RichText::new(header_text.as_str())
                                .monospace()
                                .strong()
                                .size(11.5)
                                .color(accent),
                        );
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
                            );
                        }
                    });
                });
            });

        runtime.motion.end_frame(ui.ctx());
    });
}
