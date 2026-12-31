use crate::config::{LinuxDetailsConfig, TopBarConfig};
use crate::core::system_stats::{StaticSystemInfo, SystemSnapshot};
use crate::platform::win32_types::compute_appbar_reserved_height;
use crate::ui::motion::{PerfTier, UiQualityMode};
use crate::ui::theme::{
    hex_to_color32, surface_fill_for_mode, with_alpha, BORDER_SUBTLE, GLASS_BORDER_HOVER,
    PERF_CARD_FILL, TEXT_PRIMARY,
};
use crate::ui::widgets::{build_glass_surface_shapes, GlassSurfaceSpec};
use eframe::egui::epaint::Shape;
use eframe::egui::{
    self, Color32, CornerRadius, Frame, Margin, Stroke, Vec2, ViewportBuilder, ViewportCommand,
    ViewportId, WindowLevel,
};

const WINUX_ASCII: &str = " ▄██▄  ▄██▄\n ▀██▀  ▀██▀\n ▄██▄  ▄██▄\n ▀██▀  ▀██▀\n  \\ WINUX /";
const ARCH_ASCII: &str = "     /\\\n    /  \\\n   /\\   \\\n  /  __  \\\n /__/  \\__\\";
const TUX_ASCII: &str = "   .--.\n  |o_o |\n  |:_/ |\n //   \\ \\\n(|     | )";
const MINIMAL_ASCII: &str = " ┌───┐\n │ W │\n └───┘\n  WINUX";

#[derive(Debug, Default)]
pub struct WinuxFetchRuntimeState {
    last_geom: Option<(f32, f32, f32, f32)>,
    last_passthrough: Option<bool>,
}

pub fn viewport_id() -> ViewportId {
    ViewportId::from_hash_of("winux_fetch_hud")
}

fn logo_art(style: &str) -> Option<&'static str> {
    match style {
        "arch" => Some(ARCH_ASCII),
        "tux" => Some(TUX_ASCII),
        "minimal" => Some(MINIMAL_ASCII),
        "none" => None,
        _ => Some(WINUX_ASCII),
    }
}

fn gauge_bar(ui: &mut egui::Ui, prefix: &str, percent: f32, accent: Color32) {
    let pct = (percent / 100.0).clamp(0.0, 1.0);
    let desired = Vec2::new(ui.available_width(), 14.0);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(
        rect,
        CornerRadius::same(5),
        Color32::from_rgba_unmultiplied(255, 255, 255, 24),
    );
    let fill_rect =
        egui::Rect::from_min_size(rect.min, Vec2::new(rect.width() * pct, rect.height()));
    p.rect_filled(fill_rect, CornerRadius::same(5), accent);
    p.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        format!("{prefix}{percent:.0}%"),
        egui::FontId::monospace(9.5),
        TEXT_PRIMARY,
    );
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
    ui_mode: UiQualityMode,
    runtime: &mut WinuxFetchRuntimeState,
) {
    let (sw, sh) = (screen_size.0.max(400.0), screen_size.1.max(260.0));
    let ascii = logo_art(&cfg.winuxfetch_logo_style);

    let line_count = usize::from(cfg.winuxfetch_show_os)
        + usize::from(cfg.winuxfetch_show_uptime)
        + usize::from(cfg.winuxfetch_show_preset)
        + usize::from(cfg.winuxfetch_show_disk);
    let gauge_count = usize::from(cfg.winuxfetch_show_cpu) + usize::from(cfg.winuxfetch_show_ram);
    let base_w = if ascii.is_some() { 376.0f32 } else { 256.0f32 };
    let content_h = 28.0 + 22.0 + line_count as f32 * 18.0 + gauge_count as f32 * 20.0 + 24.0;
    let min_logo_h = if ascii.is_some() { 130.0 } else { 86.0 };

    let w = base_w.min((sw - 24.0).max(220.0));
    let h = content_h.max(min_logo_h).clamp(88.0, (sh - 40.0).max(120.0));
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
    let bg_base = hex_to_color32(&cfg.winuxfetch_bg_color);
    let alpha = cfg.winuxfetch_opacity.clamp(80, 255) as u8;
    let fill = with_alpha(bg_base, alpha);
    let perf_fill = with_alpha(
        if cfg.winuxfetch_bg_color.eq_ignore_ascii_case("#101624") {
            PERF_CARD_FILL
        } else {
            bg_base
        },
        alpha.max(210),
    );
    let radius = cfg.winuxfetch_corner_radius.clamp(0, 24) as u8;
    let is_quality = ui_mode.is_quality();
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

        let frame = if is_quality {
            Frame::NONE.inner_margin(Margin::symmetric(16, 14))
        } else {
            Frame::new()
                .fill(perf_fill)
                .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(radius))
                .inner_margin(Margin::symmetric(16, 14))
        };

        egui::CentralPanel::default()
            .frame(frame)
            .show(ui, |ui| {
                if is_quality {
                    let bg_slot = ui.painter().add(Shape::Noop);
                    let shapes = build_glass_surface_shapes(
                        ui.max_rect().expand2(Vec2::new(16.0, 14.0)),
                        GlassSurfaceSpec {
                            fill,
                            border: surface_fill_for_mode(
                                GLASS_BORDER_HOVER,
                                BORDER_SUBTLE,
                                ui_mode,
                            ),
                            border_width: 1.0,
                            radius,
                            specular_alpha: 185,
                            glow_color: Some(accent),
                            glow_alpha: 26,
                            glow_blur: 0.0,
                        },
                        ui_mode,
                        PerfTier::Full,
                    );
                    ui.painter().set(bg_slot, Shape::Vec(shapes));
                }
                ui.horizontal_centered(|ui| {
                    if let Some(art) = ascii {
                        ui.label(
                            egui::RichText::new(art)
                                .monospace()
                                .strong()
                                .size(11.0)
                                .color(accent),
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
                                    .color(Color32::from_rgb(0xcb, 0xd5, 0xe1)),
                            );
                        }
                        if cfg.winuxfetch_show_uptime {
                            ui.label(
                                egui::RichText::new(format!("Uptime: {}", snap.uptime_str))
                                    .monospace()
                                    .size(10.0)
                                    .color(Color32::from_rgb(0xcb, 0xd5, 0xe1)),
                            );
                        }
                        if cfg.winuxfetch_show_preset {
                            ui.label(
                                egui::RichText::new(format!("Perfil: {active_preset}"))
                                    .monospace()
                                    .size(10.0)
                                    .color(Color32::from_rgb(0xcb, 0xd5, 0xe1)),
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
                                .color(Color32::from_rgb(0xcb, 0xd5, 0xe1)),
                            );
                        }
                        if gauge_count > 0 {
                            ui.add_space(4.0);
                        }
                        if cfg.winuxfetch_show_cpu {
                            gauge_bar(ui, "CPU ", snap.cpu_percent, accent);
                        }
                        if cfg.winuxfetch_show_ram {
                            gauge_bar(ui, "RAM ", snap.ram_percent, accent);
                        }
                    });
                });
            });
    });
}
