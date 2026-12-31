use crate::config::LinuxDetailsConfig;
use crate::core::system_stats::{StaticSystemInfo, SystemSnapshot};
use crate::ui::theme::{hex_to_color32, TEXT_PRIMARY};
use eframe::egui::{
    self, Color32, CornerRadius, Frame, Margin, Stroke, ViewportBuilder, ViewportId, WindowLevel,
};

const WINUX_ASCII: &str = " ▄██▄  ▄██▄\n ▀██▀  ▀██▀\n ▄██▄  ▄██▄\n ▀██▀  ▀██▀\n  \\ WINUX /";

pub fn viewport_id() -> ViewportId {
    ViewportId::from_hash_of("winux_fetch_hud")
}

fn gauge_bar(ui: &mut egui::Ui, prefix: &str, percent: f32, accent: Color32) {
    let pct = (percent / 100.0).clamp(0.0, 1.0);
    let desired = egui::Vec2::new(ui.available_width(), 14.0);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(
        rect,
        CornerRadius::same(5),
        Color32::from_rgba_unmultiplied(255, 255, 255, 24),
    );
    let fill_rect = egui::Rect::from_min_size(rect.min, egui::Vec2::new(rect.width() * pct, rect.height()));
    p.rect_filled(fill_rect, CornerRadius::same(5), accent);
    p.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        format!("{prefix}{percent:.0}%"),
        egui::FontId::monospace(9.5),
        TEXT_PRIMARY,
    );
}

pub fn show_winuxfetch(
    ctx: &egui::Context,
    cfg: &LinuxDetailsConfig,
    active_preset: &str,
    accent_hex: &str,
    static_info: &StaticSystemInfo,
    snap: &SystemSnapshot,
    screen_size: (f32, f32),
) {
    let (sw, sh) = (screen_size.0.max(400.0), screen_size.1.max(260.0));
    let w = 368.0f32.min((sw - 24.0).max(260.0));
    let h = 198.0f32.min((sh - 40.0).max(150.0));
    let pad = 20.0f32;
    let top_off = 46.0f32;

    let (x, y) = match cfg.winuxfetch_position.as_str() {
        "top_left" => (pad, top_off.min((sh - h - pad).max(12.0))),
        "bottom_left" => (pad, (sh - h - pad).max(12.0)),
        "bottom_right" => ((sw - w - pad).max(12.0), (sh - h - pad).max(12.0)),
        _ => (
            (sw - w - pad).max(12.0),
            top_off.min((sh - h - pad).max(12.0)),
        ),
    };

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

    let accent = hex_to_color32(accent_hex);
    let alpha = cfg.winuxfetch_opacity.clamp(80, 255) as u8;

    ctx.show_viewport_immediate(viewport_id(), builder, |ui, _class| {
        let frame = Frame::new()
            .fill(Color32::from_rgba_unmultiplied(13, 15, 22, alpha))
            .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 34)))
            .corner_radius(CornerRadius::same(13))
            .inner_margin(Margin::symmetric(16, 14));

        egui::CentralPanel::default()
            .frame(frame)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(
                        egui::RichText::new(WINUX_ASCII)
                            .monospace()
                            .strong()
                            .size(11.0)
                            .color(accent),
                    );
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.label(
                            egui::RichText::new(format!("winux@{}", static_info.hostname))
                                .monospace()
                                .strong()
                                .size(11.5)
                                .color(accent),
                        );
                        ui.label(
                            egui::RichText::new(format!("OS:     {}", static_info.os_name))
                                .monospace()
                                .size(10.0)
                                .color(Color32::from_rgb(0xcb, 0xd5, 0xe1)),
                        );
                        ui.label(
                            egui::RichText::new(format!("Uptime: {}", snap.uptime_str))
                                .monospace()
                                .size(10.0)
                                .color(Color32::from_rgb(0xcb, 0xd5, 0xe1)),
                        );
                        ui.label(
                            egui::RichText::new(format!("Perfil: {active_preset}"))
                                .monospace()
                                .size(10.0)
                                .color(Color32::from_rgb(0xcb, 0xd5, 0xe1)),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "Disco:  {:.0}/{:.0} GB ({:.0}%)",
                                snap.disk_used_gb, snap.disk_total_gb, snap.disk_percent
                            ))
                            .monospace()
                            .size(10.0)
                            .color(Color32::from_rgb(0xcb, 0xd5, 0xe1)),
                        );
                        ui.add_space(4.0);
                        gauge_bar(ui, "CPU ", snap.cpu_percent, accent);
                        gauge_bar(ui, "RAM ", snap.ram_percent, accent);
                    });
                });
            });
    });
}
