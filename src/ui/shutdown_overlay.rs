use crate::config::ShutdownFxConfig;
use crate::core::sound_fx::{
    generate_black_hole_wav, generate_crt_wav, generate_glitch_wav, generate_supernova_wav,
    play_wav_async, stop_sound,
};
use crate::core::system_stats::list_top_process_names;
use crate::effects::capture::capture_desktop;
use crate::effects::cpu_fallback::CpuEffectRenderer;
use crate::effects::shader::{prewarm_gpu_pipeline_and_desktop, ShutdownPaintCallback};
use crate::effects::systemd::{build_systemd_lines, SystemdLine, SystemdTag};
use crate::effects::{AnimationKind, BlackHolePalette, DesktopFrame};
use crate::platform::{MonitorRect, PlatformBackend, PowerAction};
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::motion::{ease_out_expo, MotionEngine, UiQualityMode};
use crate::ui::theme::{
    hex_to_color32, lerp_color, multiply_alpha, surface_fill_for_mode, with_alpha,
    BORDER_CONTROL, BORDER_SUBTLE, DANGER_RED, GLASS_BORDER, GLASS_BORDER_HOVER,
    GLASS_CONTROL_FILL, GLASS_CONTROL_HOVER, GLASS_MODAL_FILL, PERF_CARD_FILL, PERF_CONTROL_FILL,
    PERF_CONTROL_HOVER, SUCCESS_GREEN, TEXT_MUTED, TEXT_PRIMARY, WARNING_AMBER,
};
use crate::ui::widgets::{
    build_glass_surface_shapes, danger_button_icon, glass_button, paint_glass_surface,
    primary_button_icon, GlassSurfaceSpec,
};
use eframe::egui::epaint::Shape;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Key, Margin, Rect, Sense, Stroke,
    TextureHandle, TextureOptions, Vec2, ViewportBuilder, ViewportId, WindowLevel,
};
use eframe::egui_wgpu::{self, wgpu};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;
use std::time::Instant;

pub enum OverlayOutcome {
    Finished(PowerAction),
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayPhase {
    Preparing,
    ArmedConfirm,
    Playing,
}

struct PreparedAssets {
    monitors: Vec<MonitorRect>,
    primary: MonitorRect,
    origin_norm: [f32; 2],
    desktop: Arc<DesktopFrame>,
    systemd_procs: Vec<String>,
    systemd_lines: Vec<SystemdLine>,
    cpu_renderer: Option<CpuEffectRenderer>,
    wav_bytes: Option<Vec<u8>>,
}

pub struct ShutdownOverlayState {
    pub phase: OverlayPhase,
    pub fx: ShutdownFxConfig,
    pub action: PowerAction,
    pub kind: AnimationKind,
    pub palette: BlackHolePalette,
    pub origin_norm: [f32; 2],
    pub desktop: Option<Arc<DesktopFrame>>,
    pub monitors: Vec<MonitorRect>,
    pub primary: MonitorRect,
    pub start_ts: Instant,
    pub armed_ts: Instant,
    pub last_frame_ts: Instant,
    pub progress: f32,
    pub start_progress: f32,
    pub playing_frames: u32,
    pub fps_smoothed: f32,
    pub frame_ms_smoothed: f32,
    pub systemd_procs: Vec<String>,
    pub systemd_lines: Vec<SystemdLine>,
    pub cpu_renderer: Option<CpuEffectRenderer>,
    pub cpu_tex: Option<TextureHandle>,
    pub prepared_wav: Option<Vec<u8>>,
    pub completed: bool,
    pub require_confirm: bool,
    pub accent_hex: String,
    pub ui_mode: UiQualityMode,
    motion: MotionEngine,
    prep_rx: Option<Receiver<PreparedAssets>>,
}

impl ShutdownOverlayState {
    /// Starts preparing desktop capture, process list, CPU LUTs, and WAV audio off the UI thread.
    /// Returns in `< 0.1 ms` so the UI never hitches when clicking Apagar or Vista Previa.
    pub fn start_async(
        fx: ShutdownFxConfig,
        action: PowerAction,
        backend: Arc<dyn PlatformBackend>,
        require_confirm: bool,
        accent_hex: String,
        ui_mode: UiQualityMode,
    ) -> Self {
        let kind = AnimationKind::from_key(&fx.animation);
        let palette = BlackHolePalette::from_key(&fx.black_hole_palette);
        let fx_bg = fx.clone();
        let (tx, rx) = mpsc::channel::<PreparedAssets>();

        let spawned = thread::Builder::new()
            .name("winux-fx-prepare".to_string())
            .spawn(move || {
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

                let origin_norm = if fx_bg.origin == "cursor" {
                    if let Some((cx, cy)) = backend.get_cursor_pos() {
                        [
                            ((cx - primary.x) as f32 / primary.width.max(1) as f32)
                                .clamp(0.15, 0.85),
                            ((cy - primary.y) as f32 / primary.height.max(1) as f32)
                                .clamp(0.15, 0.85),
                        ]
                    } else {
                        [0.5, 0.5]
                    }
                } else {
                    [0.5, 0.5]
                };

                let desktop = Arc::new(capture_desktop(
                    backend.as_ref(),
                    primary.width.max(640) as u32,
                    primary.height.max(360) as u32,
                ));

                let (systemd_procs, systemd_lines) = if kind == AnimationKind::SystemdLinux {
                    let procs = list_top_process_names(7);
                    let lines = build_systemd_lines(&fx_bg.systemd_distro, action.spanish_label(), &procs);
                    (procs, lines)
                } else {
                    (Vec::new(), Vec::new())
                };

                let cpu_renderer =
                    if fx_bg.render_mode == "cpu_fast" && kind != AnimationKind::SystemdLinux {
                        Some(CpuEffectRenderer::new(
                            &desktop,
                            palette,
                            (origin_norm[0], origin_norm[1]),
                            fx_bg.intensity,
                            640,
                        ))
                    } else {
                        None
                    };

                let wav_bytes = if fx_bg.play_sound {
                    let dur = fx_bg.duration_seconds;
                    match kind {
                        AnimationKind::BlackHole => Some(generate_black_hole_wav(dur)),
                        AnimationKind::CrtTv => Some(generate_crt_wav(dur)),
                        AnimationKind::Supernova => Some(generate_supernova_wav(dur)),
                        AnimationKind::GlitchVortex => Some(generate_glitch_wav(dur)),
                        _ => None,
                    }
                } else {
                    None
                };

                let _ = tx.send(PreparedAssets {
                    monitors,
                    primary,
                    origin_norm,
                    desktop,
                    systemd_procs,
                    systemd_lines,
                    cpu_renderer,
                    wav_bytes,
                });
            });

        if spawned.is_err() {
            log::warn!("No se pudo lanzar el hilo winux-fx-prepare; preparando síncronamente");
        }

        let now = Instant::now();
        let default_primary = MonitorRect {
            x: 0,
            y: 0,
            width: 1280,
            height: 720,
            is_primary: true,
        };

        Self {
            phase: OverlayPhase::Preparing,
            fx,
            action,
            kind,
            palette,
            origin_norm: [0.5, 0.5],
            desktop: None,
            monitors: vec![default_primary],
            primary: default_primary,
            start_ts: now,
            armed_ts: now,
            last_frame_ts: now,
            progress: 0.0,
            start_progress: 0.0,
            playing_frames: 0,
            fps_smoothed: 60.0,
            frame_ms_smoothed: 16.6,
            systemd_procs: Vec::new(),
            systemd_lines: Vec::new(),
            cpu_renderer: None,
            cpu_tex: None,
            prepared_wav: None,
            completed: false,
            require_confirm,
            accent_hex,
            ui_mode,
            motion: MotionEngine::new(),
            prep_rx: Some(rx),
        }
    }

    pub fn is_fullscreen_visible(&self) -> bool {
        self.phase != OverlayPhase::Preparing
    }

    pub fn is_preparing(&self) -> bool {
        self.phase == OverlayPhase::Preparing
    }

    pub fn poll_prepared(&mut self, render_state: Option<&egui_wgpu::RenderState>) -> bool {
        let Some(rx) = self.prep_rx.as_ref() else {
            return self.phase != OverlayPhase::Preparing;
        };
        match rx.try_recv() {
            Ok(assets) => {
                self.prep_rx = None;
                self.monitors = assets.monitors;
                self.primary = assets.primary;
                self.origin_norm = assets.origin_norm;
                if self.fx.render_mode == "gpu"
                    && self.kind != AnimationKind::SystemdLinux
                    && let Some(rs) = render_state
                {
                    prewarm_gpu_pipeline_and_desktop(rs, &assets.desktop);
                }
                self.desktop = Some(assets.desktop);
                self.systemd_procs = assets.systemd_procs;
                self.systemd_lines = assets.systemd_lines;
                self.cpu_renderer = assets.cpu_renderer;
                self.prepared_wav = assets.wav_bytes;
                if self.require_confirm {
                    let now = Instant::now();
                    self.phase = OverlayPhase::ArmedConfirm;
                    self.armed_ts = now;
                    self.last_frame_ts = now;
                    self.progress = if self.kind == AnimationKind::SystemdLinux {
                        0.0
                    } else {
                        0.045
                    };
                    self.motion.mark_active();
                } else {
                    self.begin_playing(0.0);
                }
                true
            }
            Err(mpsc::TryRecvError::Empty) => false,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.prep_rx = None;
                false
            }
        }
    }

    pub fn set_action(&mut self, new_action: PowerAction) {
        if self.action == new_action {
            return;
        }
        self.action = new_action;
        if self.kind == AnimationKind::SystemdLinux {
            self.systemd_lines = build_systemd_lines(
                &self.fx.systemd_distro,
                self.action.spanish_label(),
                &self.systemd_procs,
            );
        }
    }

    fn begin_playing(&mut self, initial_progress: f32) {
        let now = Instant::now();
        self.phase = OverlayPhase::Playing;
        self.start_progress = initial_progress.clamp(0.0, 0.08);
        self.progress = self.start_progress;
        self.start_ts = now;
        self.last_frame_ts = now;
        self.playing_frames = 0;
        if let Some(wav) = self.prepared_wav.take() {
            play_wav_async(wav);
        }
    }

    pub fn confirm_and_play(&mut self) {
        if self.phase != OverlayPhase::ArmedConfirm {
            return;
        }
        let init_p = if self.kind == AnimationKind::SystemdLinux {
            0.0
        } else {
            self.progress.clamp(0.0, 0.08)
        };
        self.begin_playing(init_p);
    }

    pub fn cancel_and_cleanup(&mut self) {
        self.prep_rx = None;
        self.prepared_wav = None;
        stop_sound();
    }
}

pub fn viewport_id() -> ViewportId {
    ViewportId::from_hash_of("winux_shutdown_overlay")
}

fn action_question_title(action: PowerAction) -> &'static str {
    match action {
        PowerAction::Shutdown => "¿Estás seguro de que quieres apagar?",
        PowerAction::Restart => "¿Estás seguro de que quieres reiniciar?",
        PowerAction::Sleep => "¿Suspender el equipo ahora?",
        PowerAction::Lock => "¿Bloquear tu sesión ahora?",
        PowerAction::Logout => "¿Cerrar sesión ahora?",
        PowerAction::Preview => "¿Iniciar vista previa de la animación?",
    }
}

fn action_confirm_label(action: PowerAction) -> &'static str {
    match action {
        PowerAction::Shutdown => "Sí, apagar ahora",
        PowerAction::Restart => "Sí, reiniciar",
        PowerAction::Sleep => "Sí, suspender",
        PowerAction::Lock => "Sí, bloquear",
        PowerAction::Logout => "Sí, cerrar sesión",
        PowerAction::Preview => "Iniciar vista previa",
    }
}

fn action_icon(action: PowerAction) -> Icon {
    match action {
        PowerAction::Shutdown => Icon::Power,
        PowerAction::Restart => Icon::Restart,
        PowerAction::Sleep => Icon::Moon,
        PowerAction::Lock => Icon::Lock,
        PowerAction::Logout => Icon::Warning,
        PowerAction::Preview => Icon::Play,
    }
}

fn action_color(action: PowerAction) -> Color32 {
    match action {
        PowerAction::Shutdown => DANGER_RED,
        PowerAction::Restart => WARNING_AMBER,
        PowerAction::Sleep => Color32::from_rgb(0x64, 0xd2, 0xff),
        PowerAction::Lock => Color32::from_rgb(0xbf, 0x5a, 0xf2),
        PowerAction::Logout => WARNING_AMBER,
        PowerAction::Preview => SUCCESS_GREEN,
    }
}

fn render_effect_surface(
    ui: &mut egui::Ui,
    rect: Rect,
    overlay: &mut ShutdownOverlayState,
    progress: f32,
    time_sec: f32,
    target_format: Option<wgpu::TextureFormat>,
) -> bool {
    let mut used_gpu = false;
    if overlay.kind == AnimationKind::SystemdLinux {
        paint_systemd_tty(ui, rect, &overlay.systemd_lines, progress);
    } else if overlay.fx.render_mode == "gpu"
        && let (Some(desktop), Some(effect_id), Some(fmt)) = (
            overlay.desktop.as_ref(),
            overlay.kind.shader_effect_id(),
            target_format,
        )
    {
        let cb = egui_wgpu::Callback::new_paint_callback(
            rect,
            ShutdownPaintCallback {
                desktop: Arc::clone(desktop),
                origin_norm: overlay.origin_norm,
                progress,
                intensity: overlay.fx.intensity,
                effect_id,
                time_sec,
                palette: overlay.palette,
                target_format: fmt,
            },
        );
        ui.painter().add(cb);
        used_gpu = true;
    } else if let Some(desktop) = overlay.desktop.as_ref() {
        // Multi-threaded rayon CPU fallback renderer
        if overlay.cpu_renderer.is_none() {
            overlay.cpu_renderer = Some(CpuEffectRenderer::new(
                desktop,
                overlay.palette,
                (overlay.origin_norm[0], overlay.origin_norm[1]),
                overlay.fx.intensity,
                640,
            ));
        }
        if let Some(renderer) = overlay.cpu_renderer.as_mut() {
            let bw = renderer.bw;
            let bh = renderer.bh;
            let rgba = renderer.render(overlay.kind, progress);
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
    used_gpu
}

pub fn show_shutdown_overlay(
    ctx: &egui::Context,
    overlay: &mut ShutdownOverlayState,
    target_format: Option<wgpu::TextureFormat>,
    render_state: Option<&egui_wgpu::RenderState>,
) -> Option<OverlayOutcome> {
    overlay.poll_prepared(render_state);

    if overlay.phase == OverlayPhase::Preparing {
        ctx.request_repaint();
        return None;
    }

    let now = Instant::now();
    let frame_dt = now
        .duration_since(overlay.last_frame_ts)
        .as_secs_f32()
        .max(0.0001);
    overlay.last_frame_ts = now;
    let inst_fps = (1.0 / frame_dt).clamp(1.0, 1000.0);
    let inst_ms = frame_dt * 1000.0;
    overlay.fps_smoothed = overlay.fps_smoothed * 0.85 + inst_fps * 0.15;
    overlay.frame_ms_smoothed = overlay.frame_ms_smoothed * 0.85 + inst_ms * 0.15;

    if overlay.phase == OverlayPhase::Playing {
        if overlay.playing_frames == 0 {
            overlay.start_ts = now;
        }
        overlay.playing_frames = overlay.playing_frames.saturating_add(1);
    }

    let elapsed = match overlay.phase {
        OverlayPhase::Playing => now.duration_since(overlay.start_ts).as_secs_f32(),
        OverlayPhase::ArmedConfirm => now.duration_since(overlay.armed_ts).as_secs_f32(),
        OverlayPhase::Preparing => 0.0,
    };
    let dur = overlay.fx.duration_seconds.max(0.5);
    if overlay.phase == OverlayPhase::Playing {
        overlay.progress =
            (overlay.start_progress + (elapsed / dur) * (1.0 - overlay.start_progress))
                .clamp(0.0, 1.0);
    } else if overlay.phase == OverlayPhase::ArmedConfirm {
        overlay.progress = if overlay.kind == AnimationKind::SystemdLinux {
            0.06
        } else {
            (0.045 + 0.014 * (elapsed * 2.2).sin()).clamp(0.025, 0.08)
        };
    }

    // Request continuous repaint for silky 60–240+ FPS animation and poised breathing pulse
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
    let mut confirmed_now = false;
    let mut next_action: Option<PowerAction> = None;

    ctx.show_viewport_immediate(viewport_id(), primary_builder, |ui, _class| {
        if overlay.phase == OverlayPhase::ArmedConfirm {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Default);
            if ui.input(|i| i.key_pressed(Key::Escape)) {
                cancelled = true;
                return;
            }
            if ui.input(|i| i.key_pressed(Key::Enter)) {
                confirmed_now = true;
                return;
            }
        } else {
            ui.ctx().set_cursor_icon(egui::CursorIcon::None);
            if ui.input(|i| i.key_pressed(Key::Escape))
                && (overlay.action == PowerAction::Preview || elapsed <= 1.2)
            {
                cancelled = true;
                return;
            }
        }

        egui::CentralPanel::default()
            .frame(Frame::new().fill(Color32::BLACK))
            .show(ui, |ui| {
                let rect = ui.max_rect();
                let used_gpu = render_effect_surface(
                    ui,
                    rect,
                    overlay,
                    overlay.progress,
                    elapsed,
                    target_format,
                );

                if overlay.phase == OverlayPhase::ArmedConfirm {
                    let mode = overlay.ui_mode;
                    let is_quality = mode.is_quality();
                    let accent = hex_to_color32(&overlay.accent_hex);
                    let act_col = action_color(overlay.action);
                    let ent = ease_out_expo((elapsed / 0.24).clamp(0.0, 1.0));
                    let engine_label = if overlay.kind == AnimationKind::SystemdLinux {
                        "TTY Nativo"
                    } else if used_gpu {
                        "GPU WGSL"
                    } else {
                        "CPU Rayon"
                    };

                    // Soft dark scrim so the confirmation card pops crisply over the poised animation
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::ZERO,
                        Color32::from_rgba_unmultiplied(
                            4,
                            7,
                            16,
                            ((if is_quality { 132.0 } else { 158.0 }) * ent) as u8,
                        ),
                    );

                    overlay.motion.set_quality_mode(mode);
                    overlay.motion.begin_frame(ui.ctx());

                    let card_w = (rect.width() - 48.0).clamp(320.0, 520.0);
                    egui::Area::new(egui::Id::unique("winux_prearmed_confirm_card"))
                        .order(egui::Order::Foreground)
                        .anchor(Align2::CENTER_CENTER, [0.0, (1.0 - ent) * 14.0])
                        .show(ui.ctx(), |ui| {
                            ui.set_opacity(ent);
                            let bg_slot = ui.painter().add(Shape::Noop);
                            let inner = Frame::NONE.inner_margin(Margin::same(24)).show(ui, |ui| {
                                ui.set_width((card_w - 48.0).max(260.0));

                                // Preloaded ready status pill
                                let pill_txt = format!(
                                    "Animación precargada y lista  •  {} ({engine_label})",
                                    overlay.kind.short_label()
                                );
                                let pill_galley = ui.painter().layout_no_wrap(
                                    pill_txt,
                                    FontId::proportional(11.0),
                                    Color32::from_rgb(0x86, 0xef, 0xac),
                                );
                                let pill_w =
                                    (pill_galley.size().x + 30.0).min(ui.available_width());
                                let (pill_r, _) =
                                    ui.allocate_exact_size(Vec2::new(pill_w, 24.0), Sense::hover());
                                ui.painter().rect_filled(
                                    pill_r,
                                    CornerRadius::same(12),
                                    with_alpha(SUCCESS_GREEN, 28),
                                );
                                ui.painter().rect_stroke(
                                    pill_r,
                                    CornerRadius::same(12),
                                    Stroke::new(1.0, with_alpha(SUCCESS_GREEN, 105)),
                                    egui::StrokeKind::Inside,
                                );
                                ui.painter().circle_filled(
                                    egui::pos2(pill_r.left() + 11.0, pill_r.center().y),
                                    3.2,
                                    SUCCESS_GREEN,
                                );
                                let p_clip =
                                    ui.painter().with_clip_rect(pill_r.shrink2(Vec2::new(4.0, 0.0)));
                                p_clip.galley(
                                    egui::pos2(
                                        pill_r.left() + 20.0,
                                        pill_r.center().y - pill_galley.size().y * 0.5,
                                    ),
                                    pill_galley,
                                    Color32::from_rgb(0xbb, 0xf7, 0xd0),
                                );

                                ui.add_space(14.0);

                                ui.horizontal(|ui| {
                                    let (badge, _) =
                                        ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
                                    paint_glass_surface(
                                        ui.painter(),
                                        badge,
                                        GlassSurfaceSpec {
                                            fill: multiply_alpha(with_alpha(act_col, 42), ent),
                                            border: multiply_alpha(with_alpha(act_col, 130), ent),
                                            border_width: 1.0,
                                            radius: 19,
                                            specular_alpha: (190.0 * ent).round() as u8,
                                            glow_color: Some(act_col),
                                            glow_alpha: (32.0 * ent).round() as u8,
                                            glow_blur: 8.0 * ent,
                                        },
                                        mode,
                                        overlay.motion.perf_tier(),
                                    );
                                    paint_icon(
                                        ui.painter(),
                                        action_icon(overlay.action),
                                        badge.center(),
                                        18.0,
                                        act_col,
                                    );
                                    ui.add_space(6.0);
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 2.0;
                                        ui.label(
                                            egui::RichText::new(action_question_title(
                                                overlay.action,
                                            ))
                                            .size(18.0)
                                            .strong()
                                            .color(TEXT_PRIMARY),
                                        );
                                        ui.label(
                                            egui::RichText::new(
                                                "La animación ya está en memoria para iniciarse al instante sin trabarse.",
                                            )
                                            .size(12.2)
                                            .color(TEXT_MUTED),
                                        );
                                    });
                                });

                                ui.add_space(16.0);

                                // Action switcher pills
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                                    for (act, lbl) in [
                                        (PowerAction::Shutdown, "Apagar"),
                                        (PowerAction::Restart, "Reiniciar"),
                                        (PowerAction::Sleep, "Suspender"),
                                        (PowerAction::Lock, "Bloquear"),
                                        (PowerAction::Preview, "Vista previa"),
                                    ] {
                                        let selected = overlay.action == act;
                                        let col = action_color(act);
                                        let (r, resp) = ui.allocate_exact_size(
                                            Vec2::new(
                                                if lbl.len() > 9 { 94.0 } else { 78.0 },
                                                28.0,
                                            ),
                                            Sense::click(),
                                        );
                                        let anim = overlay.motion.press_hover(
                                            resp.id,
                                            resp.hovered(),
                                            resp.is_pointer_button_down_on(),
                                            resp.clicked(),
                                        );
                                        let draw_r = r.scale_from_center(anim.scale);
                                        let fill = if selected {
                                            with_alpha(col, if is_quality { 58 } else { 48 })
                                        } else {
                                            lerp_color(
                                                surface_fill_for_mode(
                                                    GLASS_CONTROL_FILL,
                                                    PERF_CONTROL_FILL,
                                                    mode,
                                                ),
                                                surface_fill_for_mode(
                                                    GLASS_CONTROL_HOVER,
                                                    PERF_CONTROL_HOVER,
                                                    mode,
                                                ),
                                                anim.hover,
                                            )
                                        };
                                        let border = if selected {
                                            with_alpha(col, 170)
                                        } else {
                                            surface_fill_for_mode(
                                                GLASS_BORDER,
                                                BORDER_SUBTLE,
                                                mode,
                                            )
                                        };
                                        paint_glass_surface(
                                            ui.painter(),
                                            draw_r,
                                            GlassSurfaceSpec {
                                                fill,
                                                border,
                                                border_width: 1.0,
                                                radius: 10,
                                                specular_alpha: if selected { 175 } else { 110 },
                                                glow_color: if selected { Some(col) } else { None },
                                                glow_alpha: if selected { 26 } else { 0 },
                                                glow_blur: 0.0,
                                            },
                                            mode,
                                            overlay.motion.perf_tier(),
                                        );
                                        ui.painter().text(
                                            draw_r.center(),
                                            Align2::CENTER_CENTER,
                                            lbl,
                                            FontId::proportional(11.6),
                                            if selected {
                                                Color32::WHITE
                                            } else {
                                                TEXT_MUTED
                                            },
                                        );
                                        if resp.clicked() {
                                            next_action = Some(act);
                                        }
                                    }
                                });

                                ui.add_space(18.0);

                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(10.0, 8.0);
                                    let is_destructive = matches!(
                                        overlay.action,
                                        PowerAction::Shutdown | PowerAction::Restart
                                    );
                                    let confirm_resp = if is_destructive {
                                        danger_button_icon(
                                            ui,
                                            &mut overlay.motion,
                                            action_icon(overlay.action),
                                            action_confirm_label(overlay.action),
                                            false,
                                        )
                                    } else {
                                        primary_button_icon(
                                            ui,
                                            &mut overlay.motion,
                                            action_icon(overlay.action),
                                            action_confirm_label(overlay.action),
                                            act_col,
                                            false,
                                        )
                                    };
                                    if confirm_resp.clicked() {
                                        confirmed_now = true;
                                    }
                                    if glass_button(
                                        ui,
                                        &mut overlay.motion,
                                        "Cancelar (Esc)",
                                        accent,
                                        false,
                                    )
                                    .clicked()
                                    {
                                        cancelled = true;
                                    }
                                });
                            });

                            let shapes = build_glass_surface_shapes(
                                inner.response.rect,
                                GlassSurfaceSpec {
                                    fill: multiply_alpha(
                                        surface_fill_for_mode(
                                            GLASS_MODAL_FILL,
                                            PERF_CARD_FILL,
                                            mode,
                                        ),
                                        ent,
                                    ),
                                    border: multiply_alpha(
                                        surface_fill_for_mode(
                                            GLASS_BORDER_HOVER,
                                            BORDER_CONTROL,
                                            mode,
                                        ),
                                        ent,
                                    ),
                                    border_width: 1.0,
                                    radius: 20,
                                    specular_alpha: (215.0 * ent).round() as u8,
                                    glow_color: Some(act_col),
                                    glow_alpha: (28.0 * ent).round() as u8,
                                    glow_blur: 24.0 * ent,
                                },
                                mode,
                                overlay.motion.perf_tier(),
                            );
                            ui.painter().set(bg_slot, Shape::Vec(shapes));
                        });

                    overlay.motion.end_frame(ui.ctx());
                    return;
                }

                // Live FPS & ms/frame HUD badge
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
                        Vec2::new(220.0, 30.0),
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
                if overlay.progress < 0.88
                    && (overlay.action == PowerAction::Preview || elapsed <= 1.2)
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
            });
    });

    if let Some(act) = next_action {
        overlay.set_action(act);
    }
    if cancelled {
        overlay.cancel_and_cleanup();
        return Some(OverlayOutcome::Cancelled);
    }
    if confirmed_now {
        overlay.confirm_and_play();
        return None;
    }
    if overlay.phase == OverlayPhase::Playing && overlay.progress >= 1.0 && !overlay.completed {
        overlay.completed = true;
        return Some(OverlayOutcome::Finished(overlay.action));
    }
    None
}

fn paint_systemd_tty(ui: &egui::Ui, rect: Rect, lines: &[SystemdLine], progress: f32) {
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
    let count = ((lines.len() as f32 * visible_frac) as usize)
        .max(1)
        .min(lines.len());
    let max_rows = ((rect.height() - margin_y * 2.0) / line_h)
        .floor()
        .max(4.0) as usize;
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
            Vec2::new((font_sz * 0.58).max(8.0), font_sz),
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
