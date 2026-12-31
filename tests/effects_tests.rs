use std::time::Instant;
use winux::core::icon::generate_winux_icon_rgba;
use winux::core::sound_fx::{
    generate_black_hole_wav, generate_crt_wav, generate_glitch_wav, generate_minimal_iris_wav,
    generate_retro_arcade_wav, generate_retro_scope_wav, generate_supernova_wav,
};
use winux::effects::capture::{build_simulated_desktop, is_nearly_blank};
use winux::effects::cpu_fallback::CpuEffectRenderer;
use winux::effects::shader::{ShutdownUniforms, SHUTDOWN_FX_WGSL};
use winux::effects::systemd::{build_systemd_lines, distro_header};
use winux::effects::{AnimationKind, BlackHolePalette};

fn mean_rgb(rgba: &[u8]) -> f64 {
    let mut sum = 0u64;
    let pixels = rgba.len() / 4;
    for chunk in rgba.as_chunks::<4>().0 {
        sum += chunk[0] as u64 + chunk[1] as u64 + chunk[2] as u64;
    }
    sum as f64 / (pixels.max(1) * 3) as f64
}

#[test]
fn wgsl_shader_parses_and_validates_with_naga() {
    let module = naga::front::wgsl::parse_str(SHUTDOWN_FX_WGSL)
        .expect("WGSL shader must parse cleanly");
    let mut validator = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    );
    validator
        .validate(&module)
        .expect("WGSL shader must pass full naga semantic validation");
    assert_eq!(std::mem::size_of::<ShutdownUniforms>(), 128);
}

#[test]
fn black_hole_all_palettes_evolve_and_end_black() {
    let desktop = build_simulated_desktop(1280, 720);
    assert!(!is_nearly_blank(&desktop));

    for pal in [
        BlackHolePalette::Interstellar,
        BlackHolePalette::CosmicViolet,
        BlackHolePalette::BlueStar,
        BlackHolePalette::Crimson,
    ] {
        let mut renderer = CpuEffectRenderer::new(&desktop, pal, (0.5, 0.5), 1.35, 480);
        let t0 = Instant::now();
        let f0 = renderer.render(AnimationKind::BlackHole, 0.0).to_vec();
        let f2 = renderer.render(AnimationKind::BlackHole, 0.55).to_vec();
        let f3 = renderer.render(AnimationKind::BlackHole, 0.80).to_vec();
        let f_end = renderer.render(AnimationKind::BlackHole, 1.0).to_vec();
        let avg_ms = t0.elapsed().as_secs_f64() * 1000.0 / 4.0;

        assert_ne!(f0, f2, "frame must evolve for {:?}", pal);
        assert_ne!(f2, f3, "frame must evolve late for {:?}", pal);
        assert!(mean_rgb(&f_end) < 1.0, "must end pitch black for {:?}", pal);
        assert!(avg_ms < 250.0, "renderer unexpectedly slow in debug: {avg_ms:.1} ms");
    }
}

#[test]
fn all_other_shutdown_effects_evolve_and_end_black() {
    let desktop = build_simulated_desktop(640, 360);
    let mut renderer =
        CpuEffectRenderer::new(&desktop, BlackHolePalette::Interstellar, (0.5, 0.5), 1.25, 480);

    for kind in [
        AnimationKind::Supernova,
        AnimationKind::MinimalIris,
        AnimationKind::RetroArcade,
        AnimationKind::RetroScope,
        AnimationKind::CrtTv,
        AnimationKind::MatrixDissolve,
        AnimationKind::GlitchVortex,
        AnimationKind::SystemdLinux,
    ] {
        let early = renderer.render(kind, 0.2).to_vec();
        let mid = renderer.render(kind, 0.55).to_vec();
        let end = renderer.render(kind, 1.0).to_vec();

        assert_ne!(early, mid, "{kind:?} should evolve between 0.2 and 0.55");
        assert!(
            mean_rgb(&end) < 2.0,
            "{kind:?} should finish black, got {}",
            mean_rgb(&end)
        );
    }
}

#[test]
fn procedural_wav_headers_and_audio_content_valid() {
    let wavs = [
        ("black_hole", generate_black_hole_wav(2.0)),
        ("crt", generate_crt_wav(1.5)),
        ("supernova", generate_supernova_wav(2.2)),
        ("glitch", generate_glitch_wav(1.5)),
        ("minimal_iris", generate_minimal_iris_wav(2.0)),
        ("retro_arcade", generate_retro_arcade_wav(2.0)),
        ("retro_scope", generate_retro_scope_wav(2.0)),
    ];
    for (name, bytes) in wavs {
        assert!(bytes.len() > 44 + 40_000, "{name} wav too small");
        assert_eq!(&bytes[0..4], b"RIFF", "{name} missing RIFF");
        assert_eq!(&bytes[8..12], b"WAVE", "{name} missing WAVE");
        assert_eq!(&bytes[12..16], b"fmt ", "{name} missing fmt");
        let channels = u16::from_le_bytes([bytes[22], bytes[23]]);
        let sample_rate = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]);
        let bits = u16::from_le_bytes([bytes[34], bytes[35]]);
        assert_eq!(channels, 1, "{name} channels");
        assert_eq!(sample_rate, 44_100, "{name} sample rate");
        assert_eq!(bits, 16, "{name} bits per sample");

        // Ensure non-silent audio
        let non_zero = bytes[44..]
            .as_chunks::<2>()
            .0
            .iter()
            .any(|&c| i16::from_le_bytes(c) != 0);
        assert!(non_zero, "{name} audio is silent");
    }
}

#[test]
fn icon_and_systemd_builders() {
    let rgba = generate_winux_icon_rgba(64);
    assert_eq!(rgba.len(), 64 * 64 * 4);
    // Center pixel is pitch-black event horizon and opaque
    let ci = ((32 * 64 + 32) * 4) as usize;
    assert_eq!(rgba[ci + 3], 255);
    assert!(rgba[ci] < 20);

    assert!(distro_header("Winux OS").contains("2.0"));
    let lines = build_systemd_lines("Arch Linux", "Apagar sistema", &["explorer.exe".to_string()]);
    assert!(lines.len() >= 15);
    assert!(lines.iter().any(|l| l.text.contains("explorer.exe")));
}

#[test]
fn async_prearmed_shutdown_overlay_lifecycle() {
    use std::sync::Arc;
    use std::time::Duration;
    use winux::config::ShutdownFxConfig;
    use winux::platform::simulated_backend::SimulatedBackend;
    use winux::platform::PowerAction;
    use winux::ui::shutdown_overlay::{OverlayPhase, ShutdownOverlayState};
    use winux::ui::theme::ThemeMode;

    let backend = Arc::new(SimulatedBackend::new());
    let fx = ShutdownFxConfig {
        animation: "black_hole".to_string(),
        render_mode: "cpu_fast".to_string(),
        play_sound: true,
        duration_seconds: 1.5,
        ..Default::default()
    };

    let t0 = Instant::now();
    let mut state = ShutdownOverlayState::start_async(
        fx,
        PowerAction::Shutdown,
        backend,
        true,
        "#7c5cff".to_string(),
        ThemeMode::Dark,
    );
    let spawn_ms = t0.elapsed().as_secs_f64() * 1000.0;
    assert!(
        spawn_ms < 50.0,
        "start_async must return immediately without blocking UI, took {spawn_ms:.2} ms"
    );
    assert_eq!(state.phase, OverlayPhase::Preparing);
    assert!(!state.is_fullscreen_visible());

    let deadline = Instant::now() + Duration::from_secs(5);
    while !state.poll_prepared(None) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }

    assert_eq!(state.phase, OverlayPhase::ArmedConfirm);
    assert!(state.is_fullscreen_visible());
    assert!(state.desktop.is_some());
    assert!(state.cpu_renderer.is_some());
    assert!(state.prepared_wav.is_some());

    state.set_action(PowerAction::Restart);
    assert_eq!(state.action, PowerAction::Restart);

    state.confirm_and_play();
    assert_eq!(state.phase, OverlayPhase::Playing);
    assert!(state.prepared_wav.is_none(), "pre-synthesized WAV must be consumed on confirm");
    state.cancel_and_cleanup();
}

#[test]
fn continuous_blackout_holds_and_dispatches_power_action_once() {
    use std::sync::Arc;
    use std::time::Duration;
    use winux::config::ShutdownFxConfig;
    use winux::platform::simulated_backend::SimulatedBackend;
    use winux::platform::PowerAction;
    use winux::ui::shutdown_overlay::{OverlayPhase, ShutdownOverlayState};
    use winux::ui::theme::ThemeMode;

    let backend = Arc::new(SimulatedBackend::new());
    let fx = ShutdownFxConfig {
        animation: "minimal_iris".to_string(),
        render_mode: "cpu_fast".to_string(),
        play_sound: false,
        duration_seconds: 1.5,
        ..Default::default()
    };

    let mut state = ShutdownOverlayState::start_async(
        fx,
        PowerAction::Shutdown,
        Arc::clone(&backend) as Arc<dyn winux::platform::PlatformBackend>,
        false,
        "#7c5cff".to_string(),
        ThemeMode::Dark,
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    while !state.poll_prepared(None) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(state.phase, OverlayPhase::Playing);

    state.enter_blackout();
    assert!(state.is_holding_blackout());
    assert!(state.is_fullscreen_visible());
    assert!(state.is_power_shutdown_active());
    assert!(!state.was_power_dispatched());

    // First blackout frame presents black without spawning power command yet.
    assert!(!state.tick_blackout(false));
    assert!(!state.was_power_dispatched());
    assert!(backend.snapshot().power_actions.is_empty());

    // Second blackout frame spawns shutdown once and keeps holding until >= 0.45s.
    assert!(!state.tick_blackout(false));
    assert!(state.was_power_dispatched());

    let release_deadline = Instant::now() + Duration::from_secs(2);
    let mut released = false;
    while Instant::now() < release_deadline {
        if state.tick_blackout(false) {
            released = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(released, "simulated blackout must release once dispatched and elapsed >= 0.45s");
    assert!(state.was_power_dispatched());
    assert_eq!(backend.snapshot().power_actions, vec![PowerAction::Shutdown]);
}
