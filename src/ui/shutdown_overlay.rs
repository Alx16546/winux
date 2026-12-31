use crate::config::ShutdownFxConfig;
use crate::core::sound_fx::{
    generate_black_hole_wav, generate_crt_wav, generate_glitch_wav, generate_supernova_wav,
    play_wav_async, stop_sound,
};
use crate::core::system_stats::list_top_process_names;
use crate::effects::capture::capture_desktop;
use crate::effects::cpu_fallback::CpuEffectRenderer;
use crate::effects::shader::ShutdownPaintCallback;
use crate::effects::systemd::{build_systemd_lines, SystemdLine, SystemdTag};
use crate::effects::{AnimationKind, BlackHolePalette, DesktopFrame};
use crate::platform::{MonitorRect, PlatformBackend, PowerAction};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Key, Margin, Rect, Stroke, TextureHandle,
    TextureOptions, ViewportBuilder, ViewportId, WindowLevel,
};
use eframe::egui_wgpu::{self, wgpu};
use std::sync::Arc;
use std::time::Instant;

pub enum OverlayOutcome {
    Finished(PowerAction),
    Cancelled,
}

pub struct ShutdownOverlayState {
    pub fx: ShutdownFxConfig,
    pub action: PowerAction,
    pub kind: AnimationKind,
    pub palette: BlackHolePalette,
    pub origin_norm: [f32; 2],
    pub desktop: Arc<DesktopFrame>,
    pub monitors: Vec<MonitorRect>,
    pub primary: MonitorRect,
    pub start_ts: Instant,
    pub last_frame_ts: Instant,
    pub progress: f32,
    pub fps_smoothed: f32,
    pub frame_ms_smoothed: f32,
    pub systemd_lines: Vec<SystemdLine>,
    pub cpu_renderer: Option<CpuEffectRenderer>,
    pub cpu_tex: Option<TextureHandle>,
    pub completed: bool,
}

impl ShutdownOverlayState {
    pub fn start(
        fx: ShutdownFxConfig,
        action: PowerAction,
        backend: &dyn PlatformBackend,
    ) -> Self {
        let monitors = backend.get_monitors();
        let primary = monitors
            .iter()
            .copied()
            .find(|m| m.is_primary)
            .unwrap_or(MonitorRect {
                x: 0,
                y: 0,
                width: 1280,
                height: 720,
                is_primary: true,
            });

        let origin_norm = if fx.origin == "cursor" {
            if let Some((cx, cy)) = backend.get_cursor_pos() {
                [
                    ((cx - primary.x) as f32 / primary.width.max(1) as f32).clamp(0.15, 0.85),
                    ((cy - primary.y) as f32 / primary.height.max(1) as f32).clamp(0.15, 0.85),
                ]
            } else {
                [0.5, 0.5]
            }
        } else {
            [0.5, 0.5]
        };

        let kind = AnimationKind::from_key(&fx.animation);
        let palette = BlackHolePalette::from_key(&fx.black_hole_palette);
        let desktop = Arc::new(capture_desktop(
            backend,
            primary.width.max(640) as u32,
            primary.height.max(360) as u32,
        ));

        let systemd_lines = if kind == AnimationKind::SystemdLinux {
            let procs = list_top_process_names(7);
            build_systemd_lines(&fx.systemd_distro, action.spanish_label(), &procs)
        } else {
            Vec::new()
        };

        let cpu_renderer = if fx.render_mode == "cpu_fast" && kind != AnimationKind::SystemdLinux {
            Some(CpuEffectRenderer::new(
                &desktop,
                palette,
                (origin_norm[0], origin_norm[1]),
                fx.intensity,
                640,
            ))
        } else {
            None
        };

        if fx.play_sound {
            let dur = fx.duration_seconds;
            let wav = match kind {
                AnimationKind::BlackHole => Some(generate_black_hole_wav(dur)),
                AnimationKind::CrtTv => Some(generate_crt_wav(dur)),
                AnimationKind::Supernova => Some(generate_supernova_wav(dur)),
                AnimationKind::GlitchVortex => Some(generate_glitch_wav(dur)),
                _ => None,
            };
            if let Some(bytes) = wav {
                // Synthesize already completed cleanly in <15ms in Rust!
                play_wav_async(bytes);
            }
        }

        let now = Instant::now();
        Self {
            fx,
            action,
            kind,
            palette,
            origin_norm,
            desktop,
            monitors,
            primary,
            start_ts: now,
            last_frame_ts: now,
            progress: 0.0,
            fps_smoothed: 60.0,
            frame_ms_smoothed: 16.6,
            systemd_lines,
            cpu_renderer,
            cpu_tex: None,
            completed: false,
        }
    }
}

pub fn viewport_id() -> ViewportId {
    ViewportId::from_hash_of("winux_shutdown_overlay")
}

pub fn show_shutdown_overlay(
    ctx: &egui::Context,
    overlay: &mut ShutdownOverlayState,
    target_format: Option<wgpu::TextureFormat>,
) -> Option<OverlayOutcome> {
    let now = Instant::now();
    let frame_dt = now.duration_since(overlay.last_frame_ts).as_secs_f32().max(0.0001);
    overlay.last_frame_ts = now;
    let inst_fps = (1.0 / frame_dt).clamp(1.0, 1000.0);
    let inst_ms = frame_dt * 1000.0;
    overlay.fps_smoothed = overlay.fps_smoothed * 0.85 + inst_fps * 0.15;
    overlay.frame_ms_smoothed = overlay.frame_ms_smoothed * 0.85 + inst_ms * 0.15;

    let elapsed = now.duration_since(overlay.start_ts).as_secs_f32();
    let dur = overlay.fx.duration_seconds.max(0.5);
    overlay.progress = (elapsed / dur).clamp(0.0, 1.0);

    // Request continuous repaint for silky 60–240+ FPS animation
    ctx.request_repaint();

    let ppp = ctx.pixels_per_point().max(1.0);

    // Blank secondary monitors using logical coordinates (PerMonitorV2 returns physical pixels).
    for (idx, mon) in overlay.monitors.iter().enumerate() {
        if mon.is_primary {
            continue;
        }
        let sec_id = ViewportId::from_hash_of(("winux_blank_monitor", idx));
        let sec_builder = ViewportBuilder::default()
            .with_decorations(false)
            .with_taskbar(false)
            .with_resizable(false)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_position([mon.x as f32 / ppp, mon.y as f32 / ppp])
            .with_inner_size([
                (mon.width.max(64) as f32 / ppp).max(64.0),
                (mon.height.max(64) as f32 / ppp).max(64.0),
            ]);
        ctx.show_viewport_immediate(sec_id, sec_builder, |ui, _class| {
            egui::CentralPanel::default()
                .frame(Frame::new().fill(Color32::BLACK))
                .show(ui, |_ui| {});
        });
    }

    let primary_builder = ViewportBuilder::default()
        .with_title("Winux Shutdown FX")
        .with_decorations(false)
        .with_transparent(false)
        .with_taskbar(false)
        .with_resizable(false)
        .with_fullscreen(true)
        .with_window_level(WindowLevel::AlwaysOnTop)
        .with_position([overlay.primary.x as f32 / ppp, overlay.primary.y as f32 / ppp])
        .with_inner_size([
            (overlay.primary.width.max(640) as f32 / ppp).max(320.0),
            (overlay.primary.height.max(360) as f32 / ppp).max(200.0),
        ]);

    let mut cancelled = false;
    ctx.show_viewport_immediate(viewport_id(), primary_builder, |ui, _class| {
        ui.ctx().set_cursor_icon(egui::CursorIcon::None);
        if ui.input(|i| i.key_pressed(Key::Escape))
            && (overlay.action == PowerAction::Preview || elapsed <= 1.2)
        {
            cancelled = true;
            return;
        }

        egui::CentralPanel::default()
            .frame(Frame::new().fill(Color32::BLACK))
            .show(ui, |ui| {
                let rect = ui.max_rect();

                let mut used_gpu = false;
                if overlay.kind == AnimationKind::SystemdLinux {
                    paint_systemd_tty(ui, rect, &overlay.systemd_lines, overlay.progress);
                } else if overlay.fx.render_mode == "gpu"
                    && let (Some(effect_id), Some(fmt)) =
                        (overlay.kind.shader_effect_id(), target_format)
                {
                    let cb = egui_wgpu::Callback::new_paint_callback(
                        rect,
                        ShutdownPaintCallback {
                            desktop: Arc::clone(&overlay.desktop),
                            origin_norm: overlay.origin_norm,
                            progress: overlay.progress,
                            intensity: overlay.fx.intensity,
                            effect_id,
                            time_sec: elapsed,
                            palette: overlay.palette,
                            target_format: fmt,
                        },
                    );
                    ui.painter().add(cb);
                    used_gpu = true;
                } else {
                    // Multi-threaded rayon CPU fallback renderer
                    if overlay.cpu_renderer.is_none() {
                        overlay.cpu_renderer = Some(CpuEffectRenderer::new(
                            &overlay.desktop,
                            overlay.palette,
                            (overlay.origin_norm[0], overlay.origin_norm[1]),
                            overlay.fx.intensity,
                            640,
                        ));
                    }
                    if let Some(renderer) = overlay.cpu_renderer.as_mut() {
                        let bw = renderer.bw;
                        let bh = renderer.bh;
                        let rgba = renderer.render(overlay.kind, overlay.progress);
                        let img = egui::ColorImage::from_rgba_unmultiplied([bw, bh], rgba);
                        if let Some(tex) = overlay.cpu_tex.as_mut() {
                            tex.set(img, TextureOptions::LINEAR);
                        } else {
                            overlay.cpu_tex = Some(ui.ctx().load_texture(
                                "winux_cpu_fx_frame",
                                img,
                                TextureOptions::LINEAR,
                            ));
                        }
                        if let Some(tex) = &overlay.cpu_tex {
                            ui.painter().image(
                                tex.id(),
                                rect,
                                Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        }
                    }
                }

                // Live FPS & ms/frame HUD badge (new in v1.1)
                if overlay.fx.show_fps {
                    let engine_label = if overlay.kind == AnimationKind::SystemdLinux {
                        "TTY Nativo"
                    } else if used_gpu {
                        "GPU WGSL"
                    } else {
                        "CPU Rayon"
                    };
                    let badge_text = format!(
                        "{:.0} FPS  •  {:.1} ms  •  {}",
                        overlay.fps_smoothed, overlay.frame_ms_smoothed, engine_label
                    );
                    let badge_rect = Rect::from_min_size(
                        egui::pos2(rect.right() - 238.0, rect.top() + 18.0),
                        egui::Vec2::new(220.0, 30.0),
                    );
                    let painter = ui.painter();
                    painter.rect_filled(
                        badge_rect,
                        CornerRadius::same(10),
                        Color32::from_rgba_unmultiplied(10, 14, 24, 200),
                    );
                    painter.rect_stroke(
                        badge_rect,
                        CornerRadius::same(10),
                        Stroke::new(1.0, Color32::from_rgba_unmultiplied(0, 212, 255, 160)),
                        egui::StrokeKind::Inside,
                    );
                    painter.text(
                        badge_rect.center(),
                        Align2::CENTER_CENTER,
                        badge_text,
                        FontId::monospace(11.5),
                        Color32::from_rgb(0x67, 0xe8, 0xf9),
                    );
                }

                // Subtle bottom cancel hint during preview or grace window
                if overlay.progress < 0.88 && (overlay.action == PowerAction::Preview || elapsed <= 1.2)
                {
                    let hint = if overlay.action == PowerAction::Preview {
                        format!(
                            "Vista previa: {}  •  Pulsa ESC para salir",
                            overlay.kind.short_label()
                        )
                    } else {
                        format!(
                            "{}  •  Pulsa ESC para cancelar",
                            overlay.action.spanish_label()
                        )
                    };
                    ui.painter().text(
                        egui::pos2(rect.center().x, rect.bottom() - 26.0),
                        Align2::CENTER_CENTER,
                        hint,
                        FontId::proportional(13.0),
                        Color32::from_rgba_unmultiplied(241, 245, 249, 185),
                    );
                }

                // Keep margins clean
                let _ = Margin::ZERO;
            });
    });

    if cancelled {
        stop_sound();
        return Some(OverlayOutcome::Cancelled);
    }
    if overlay.progress >= 1.0 && !overlay.completed {
        overlay.completed = true;
        return Some(OverlayOutcome::Finished(overlay.action));
    }
    None
}

fn paint_systemd_tty(
    ui: &egui::Ui,
    rect: Rect,
    lines: &[SystemdLine],
    progress: f32,
) {
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(4, 6, 8));
    if progress >= 0.99 {
        p.rect_filled(rect, CornerRadius::ZERO, Color32::BLACK);
        return;
    }

    let font_sz = (rect.height() / 44.0).clamp(13.0, 18.0);
    let line_h = font_sz + 8.0;
    let margin_x = 32.0;
    let margin_y = 32.0;

    let visible_frac = (progress / 0.86).min(1.0);
    let count = ((lines.len() as f32 * visible_frac) as usize).max(1).min(lines.len());
    let max_rows = ((rect.height() - margin_y * 2.0) / line_h).floor().max(4.0) as usize;
    let start_idx = count.saturating_sub(max_rows);
    let mut y = rect.top() + margin_y;
    let font = FontId::monospace(font_sz);

    for line in &lines[start_idx..count] {
        let x = rect.left() + margin_x;
        match line.tag {
            SystemdTag::Info => {
                p.text(
                    egui::pos2(x, y),
                    Align2::LEFT_TOP,
                    &line.text,
                    font.clone(),
                    Color32::from_rgb(0x60, 0xa5, 0xfa),
                );
            }
            SystemdTag::Ok => {
                p.text(
                    egui::pos2(x, y),
                    Align2::LEFT_TOP,
                    "[",
                    font.clone(),
                    Color32::from_rgb(0xd1, 0xd5, 0xdb),
                );
                p.text(
                    egui::pos2(x + font_sz * 0.95, y),
                    Align2::LEFT_TOP,
                    "  OK  ",
                    font.clone(),
                    Color32::from_rgb(0x22, 0xc5, 0x5e),
                );
                p.text(
                    egui::pos2(x + font_sz * 4.8, y),
                    Align2::LEFT_TOP,
                    format!("] {}", line.text),
                    font.clone(),
                    Color32::from_rgb(0xd1, 0xd5, 0xdb),
                );
            }
            SystemdTag::Stop => {
                p.text(
                    egui::pos2(x, y),
                    Align2::LEFT_TOP,
                    format!("         {}", line.text),
                    font.clone(),
                    Color32::from_rgb(0xf5, 0x9e, 0x0b),
                );
            }
            SystemdTag::Final => {
                p.text(
                    egui::pos2(x, y),
                    Align2::LEFT_TOP,
                    &line.text,
                    font.clone(),
                    Color32::from_rgb(0xf8, 0xfa, 0xfc),
                );
            }
        }
        y += line_h;
    }

    // Blinking TTY block cursor
    if ((progress * 14.0) as i32) % 2 == 0 && progress < 0.92 {
        let cur = Rect::from_min_size(
            egui::pos2(rect.left() + margin_x, y + 2.0),
            egui::Vec2::new((font_sz * 0.58).max(8.0), font_sz),
        );
        p.rect_filled(cur, CornerRadius::ZERO, Color32::from_rgb(0xe5, 0xe7, 0xeb));
    }

    if progress > 0.90 {
        let alpha = (((progress - 0.90) / 0.10) * 255.0).clamp(0.0, 255.0) as u8;
        p.rect_filled(
            rect,
            CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(0, 0, 0, alpha),
        );
    }
}
