#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use clap::{Parser, ValueEnum};
use eframe::egui::{self, ViewportBuilder};
use eframe::egui_wgpu::{SurfaceConfig, WgpuConfiguration, WgpuSetup};
use eframe::wgpu;
use std::sync::Arc;
use std::time::Instant;
use winux::config::WinuxConfig;
use winux::core::icon::generate_winux_icon_rgba;
use winux::effects::capture::build_simulated_desktop;
use winux::effects::cpu_fallback::CpuEffectRenderer;
use winux::effects::{AnimationKind, BlackHolePalette};
use winux::platform::create_backend;
use winux::ui::app::{LaunchMode, WinuxApp};
use winux::ui::control_center::{ControlCenterUi, Page};

#[derive(Debug, Clone, ValueEnum)]
enum PreviewChoice {
    #[value(name = "black_hole")]
    BlackHole,
    #[value(name = "systemd_linux")]
    SystemdLinux,
    #[value(name = "crt_tv")]
    CrtTv,
    #[value(name = "matrix_dissolve")]
    MatrixDissolve,
    #[value(name = "glitch_vortex")]
    GlitchVortex,
    #[value(name = "supernova")]
    Supernova,
    #[value(name = "minimal_iris")]
    MinimalIris,
    #[value(name = "retro_arcade")]
    RetroArcade,
    #[value(name = "retro_scope")]
    RetroScope,
}

impl PreviewChoice {
    fn as_key(&self) -> &'static str {
        match self {
            PreviewChoice::BlackHole => "black_hole",
            PreviewChoice::SystemdLinux => "systemd_linux",
            PreviewChoice::CrtTv => "crt_tv",
            PreviewChoice::MatrixDissolve => "matrix_dissolve",
            PreviewChoice::GlitchVortex => "glitch_vortex",
            PreviewChoice::Supernova => "supernova",
            PreviewChoice::MinimalIris => "minimal_iris",
            PreviewChoice::RetroArcade => "retro_arcade",
            PreviewChoice::RetroScope => "retro_scope",
        }
    }
}

#[derive(Debug, Parser)]
#[command(
    name = "Winux",
    version = "alpha 2.5.0",
    about = "Winux alpha 2.5.0 (Widgets estéticos + Barra Linux corregida + 9 animaciones vectoriales)"
)]
struct Cli {
    /// Reproduce directamente una animación de apagado en modo vista previa segura.
    #[arg(long, value_enum)]
    preview: Option<PreviewChoice>,

    /// Abre directamente el Menú de Energía Winux.
    #[arg(long)]
    power_menu: bool,

    /// Inicia Winux minimizado en la bandeja del sistema.
    #[arg(long)]
    minimized: bool,

    /// Indica que Winux arrancó automáticamente con Windows (reintenta conexión con GitHub).
    #[arg(long)]
    autostart: bool,

    /// Verifica en GitHub (Alx16546/winux) si existe una versión más reciente y sale.
    #[arg(long)]
    check_update: bool,

    /// Restaura la barra de tareas y efectos de ventana originales de Windows y sale.
    #[arg(long)]
    restore: bool,

    /// Fuerza el backend simulado (útil para pruebas seguras).
    #[arg(long)]
    simulate: bool,

    /// Ejecuta un benchmark de la UI alpha 2.5.0 (Modo Oscuro y Modo Claro) y del motor multicore Rust.
    #[arg(long)]
    benchmark: bool,
}

fn run_ui_benchmark_mode(theme_key: &str, font_key: &str, mode_title: &str) {
    println!("Winux alpha 2.5.0 — Benchmark UI ({mode_title}) @ 1040x680");
    let ctx = egui::Context::default();
    let mut cfg = WinuxConfig::default();
    cfg.system.theme_mode = theme_key.to_string();
    cfg.system.font_style = font_key.to_string();
    winux::ui::theme::apply_winux_fonts(&ctx, winux::ui::theme::FontStyle::from_key(font_key));
    winux::ui::theme::apply_winux_theme_for_theme(
        &ctx,
        &cfg.system.accent_color,
        winux::ui::theme::ThemeMode::from_key(theme_key),
    );
    let mut cc_ui = ControlCenterUi::default();

    let raw_input = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1040.0, 680.0),
        )),
        ..Default::default()
    };

    // Warm-up font atlas and cached backdrop texture.
    let mut warm = ctx.run_ui(raw_input(), |ui| {
        let _ = cc_ui.render(ui, &mut cfg, "Benchmark");
    });
    warm.textures_delta.clear();

    for &(page, _icon, label) in Page::ALL {
        cc_ui.set_page(page);
        let frames = 40usize;
        let t0 = Instant::now();
        let mut last_prims = 0usize;
        for _ in 0..frames {
            let mut out = ctx.run_ui(raw_input(), |ui| {
                let _ = cc_ui.render(ui, &mut cfg, "Benchmark");
            });
            out.textures_delta.clear();
            last_prims = ctx.tessellate(out.shapes, out.pixels_per_point).len();
        }
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let avg_ms = elapsed_ms / frames as f64;
        let fps = 1000.0 / avg_ms.max(0.001);
        println!(
            "  UI {:<22} : {:>6.2} ms/frame  ({:>7.1} FPS, {:>3} prims)",
            label, avg_ms, fps, last_prims
        );
    }
    println!();
}

fn run_ui_benchmark() {
    run_ui_benchmark_mode("dark", "apple", "Modo Oscuro — Flat Glass + Apple (Inter)");
    run_ui_benchmark_mode("light", "google", "Modo Claro — Flat Glass + Google (Roboto)");
}

fn run_benchmark() {
    run_ui_benchmark();

    println!("Winux alpha 2.5.0 — Benchmark CPU Multicore (Rayon) @ 640x360");
    println!("(Nota: En modo GPU WGSL nativo los efectos corren en la GPU a 60–240+ FPS)");
    let desktop = build_simulated_desktop(1280, 720);
    let mut renderer = CpuEffectRenderer::new(
        &desktop,
        BlackHolePalette::Interstellar,
        (0.5, 0.5),
        1.35,
        640,
    );
    let frames = 60usize;
    for &kind in &[
        AnimationKind::BlackHole,
        AnimationKind::Supernova,
        AnimationKind::MinimalIris,
        AnimationKind::RetroArcade,
        AnimationKind::RetroScope,
        AnimationKind::CrtTv,
        AnimationKind::MatrixDissolve,
        AnimationKind::GlitchVortex,
    ] {
        let t0 = Instant::now();
        for i in 0..frames {
            let p = i as f32 / (frames - 1) as f32;
            std::hint::black_box(renderer.render(kind, p));
        }
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let avg_ms = elapsed_ms / frames as f64;
        let fps = 1000.0 / avg_ms.max(0.001);
        println!(
            "  {:<18} : {:>6.2} ms/frame  ({:>6.1} FPS)",
            kind.as_key(),
            avg_ms,
            fps
        );
    }
}

fn main() -> eframe::Result<()> {
    #[cfg(all(target_os = "windows", not(debug_assertions)))]
    if std::env::args_os().len() > 1 {
        unsafe {
            windows_sys::Win32::System::Console::AttachConsole(
                windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS,
            );
        }
    }

    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();

    let cli = Cli::parse();
    let backend = create_backend(cli.simulate);

    if cli.restore {
        backend.restore_taskbar();
        backend.restore_window_effects();
        println!("Winux: barra de tareas y efectos de ventana restaurados.");
        return Ok(());
    }

    if cli.benchmark {
        run_benchmark();
        return Ok(());
    }

    if cli.check_update {
        use winux::core::updater::{check_github_update, UpdateStatus, CURRENT_DISPLAY_VERSION};
        match check_github_update(false) {
            UpdateStatus::UpdateAvailable(info) => {
                println!(
                    "Actualización disponible: Winux {} (instalada: {}).",
                    info.display_version, CURRENT_DISPLAY_VERSION
                );
                println!("Resumen: {}", info.notes_summary);
                println!("GitHub: {}", info.html_url);
            }
            UpdateStatus::UpToDate {
                latest_tag,
                checked_at,
            } => {
                println!(
                    "Winux está actualizado ({CURRENT_DISPLAY_VERSION}, última en GitHub: {latest_tag}, {checked_at})."
                );
            }
            UpdateStatus::Error(err) => {
                eprintln!("No se pudo verificar actualizaciones en GitHub: {err}");
            }
            _ => {
                println!("Estado de actualización indeterminado.");
            }
        }
        return Ok(());
    }

    let mode = if let Some(prev) = cli.preview {
        LaunchMode::Preview {
            animation: prev.as_key().to_string(),
        }
    } else if cli.power_menu {
        LaunchMode::PowerMenu
    } else {
        LaunchMode::Normal {
            minimized: cli.minimized,
            autostart: cli.autostart,
        }
    };

    let instance_kind = match &mode {
        LaunchMode::Normal {
            minimized,
            autostart,
        } => Some(winux::core::single_instance::InstanceKind::Normal {
            reveal: !minimized && !autostart,
        }),
        LaunchMode::PowerMenu => Some(winux::core::single_instance::InstanceKind::PowerMenu),
        LaunchMode::Preview { .. } => None,
    };
    let single_instance_guard = if let Some(kind) = instance_kind {
        match winux::core::single_instance::acquire_single_instance(kind) {
            winux::core::single_instance::AcquireOutcome::Primary(guard) => Some(guard),
            winux::core::single_instance::AcquireOutcome::AlreadyRunningSignaled => {
                return Ok(());
            }
        }
    } else {
        None
    };

    let icon_rgba = generate_winux_icon_rgba(64);
    let icon_data = eframe::egui::IconData {
        rgba: icon_rgba,
        width: 64,
        height: 64,
    };

    let start_visible = matches!(mode, LaunchMode::Normal { minimized: false, .. });
    let viewport = ViewportBuilder::default()
        .with_title(winux::ui::app::CONTROL_CENTER_TITLE)
        .with_inner_size([1040.0, 680.0])
        .with_min_inner_size([700.0, 480.0])
        .with_transparent(true)
        .with_visible(start_visible)
        .with_icon(Arc::new(icon_data));

    // HIGH_THROUGHPUT queues 2 frames so weak/integrated GPUs avoid lockstep FPS halving.
    let mut wgpu_options = WgpuConfiguration::default()
        .with_surface_config(SurfaceConfig::HIGH_THROUGHPUT);
    if let WgpuSetup::CreateNew(ref mut create_new) = wgpu_options.wgpu_setup {
        create_new.power_preference = wgpu::PowerPreference::HighPerformance;
    }

    let native_options = eframe::NativeOptions {
        viewport,
        wgpu_options,
        ..Default::default()
    };

    eframe::run_native(
        "Winux",
        native_options,
        Box::new(move |cc| {
            Ok(Box::new(WinuxApp::new(
                cc,
                Arc::clone(&backend),
                mode,
                single_instance_guard,
            )))
        }),
    )
}
