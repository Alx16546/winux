use eframe::egui::{self, Color32, Id, Pos2, RawInput, Rect};
use std::time::Instant;
use winux::config::{all_presets, cached_presets, WinuxConfig};
use winux::ui::control_center::{ControlCenterUi, Page};
use winux::ui::motion::{MotionEngine, PerfTier, SpringSpec};
use winux::ui::theme::{
    apply_winux_theme, generate_ambient_backdrop_image, BACKDROP_H, BACKDROP_W,
};

#[test]
fn apple_press_scale_reaches_097_and_rebounds_cleanly() {
    let mut motion = MotionEngine::new();
    let id = Id::unique("test_apple_btn");

    // Hold pressed + hovered until settled at exact 0.97 scale.
    let mut last = motion.press_hover(id, true, true, false);
    for _ in 0..80 {
        motion.begin_frame_with_dt(1.0 / 60.0);
        last = motion.press_hover(id, true, true, false);
    }
    assert!(
        (last.scale - 0.97).abs() < 0.005,
        "expected pressed scale ~0.97, got {}",
        last.scale
    );

    // Release while still unhovered and confirm elastic rebound back to 1.0 + idle settle.
    for _ in 0..100 {
        motion.begin_frame_with_dt(1.0 / 60.0);
        last = motion.press_hover(id, false, false, false);
    }
    assert!(
        (last.scale - 1.0).abs() < 0.005,
        "expected released scale ~1.0, got {}",
        last.scale
    );
    assert!(
        !motion.has_active_animations(),
        "motion engine should settle to idle with zero repaint requests"
    );
}

#[test]
fn spring_physics_stable_at_30fps_and_15fps_without_divergence() {
    let specs = [
        SpringSpec::PRESS,
        SpringSpec::SNAPPY,
        SpringSpec::SMOOTH,
        SpringSpec::BOUNCY,
        SpringSpec::GENTLE,
    ];
    for dt in [1.0 / 30.0, 1.0 / 15.0] {
        for (idx, spec) in specs.iter().enumerate() {
            let mut motion = MotionEngine::new();
            let id = Id::unique(("spring_stability", idx));
            let mut val = 0.0;
            for _ in 0..120 {
                motion.begin_frame_with_dt(dt);
                val = motion.spring_from(id, 1.0, 0.0, *spec);
                assert!(val.is_finite(), "spring produced non-finite value");
                assert!(
                    (-0.5..=1.5).contains(&val),
                    "spring diverged: {val} (dt={dt}, spec={spec:?})"
                );
            }
            assert!(
                (val - 1.0).abs() < 0.01,
                "spring failed to converge: {val} (dt={dt}, spec={spec:?})"
            );
        }
    }
}

#[test]
fn perf_tier_hysteresis_switches_safely() {
    let mut motion = MotionEngine::new();
    assert_eq!(motion.perf_tier(), PerfTier::Full);

    // Feed 30ms frames -> should transition to Balanced.
    for _ in 0..40 {
        motion.begin_frame_with_dt(0.030);
    }
    assert_eq!(motion.perf_tier(), PerfTier::Balanced);

    // Feed 10ms frames -> should return to Full.
    for _ in 0..40 {
        motion.begin_frame_with_dt(0.010);
    }
    assert_eq!(motion.perf_tier(), PerfTier::Full);
}

#[test]
fn ambient_backdrop_generates_192x128_and_reacts_to_accent() {
    let violet = generate_ambient_backdrop_image(Color32::from_rgb(124, 92, 255));
    let amber = generate_ambient_backdrop_image(Color32::from_rgb(255, 159, 10));

    assert_eq!(violet.resolution(), [BACKDROP_W, BACKDROP_H]);
    assert_eq!(amber.resolution(), [BACKDROP_W, BACKDROP_H]);
    assert_eq!(violet.pixels().len(), BACKDROP_W * BACKDROP_H);

    // Ensure pixels are non-black and distinct between accents.
    assert!(violet.pixels().iter().any(|p| p.r() > 20 || p.b() > 25));
    assert_ne!(violet.pixels()[0], amber.pixels()[0]);
}

#[test]
fn control_center_all_pages_render_within_30fps_budget_and_settle() {
    let ctx = egui::Context::default();
    let mut cfg = WinuxConfig::default();
    apply_winux_theme(&ctx, &cfg.system.accent_color);

    let mut ui_state = ControlCenterUi::default();
    ui_state.show_toast("Toast de prueba v1.3");
    ui_state.confirm_restore_modal = false;

    let make_input = |time: f64| RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1120.0, 740.0))),
        time: Some(time),
        predicted_dt: 1.0 / 60.0,
        ..Default::default()
    };

    // Warm-up font atlas & cached backdrop.
    let mut t = 0.0;
    let mut warm = ctx.run_ui(make_input(t), |ui| {
        let _ = ui_state.render(ui, &mut cfg, "Test");
    });
    warm.textures_delta.clear();

    for &(page, _icon, label) in Page::ALL {
        ui_state.set_page(page);
        let t0 = Instant::now();
        let frames = 10usize;
        let mut max_prims = 0usize;
        for _ in 0..frames {
            t += 1.0 / 60.0;
            let mut out = ctx.run_ui(make_input(t), |ui| {
                let _ = ui_state.render(ui, &mut cfg, "Test");
            });
            out.textures_delta.clear();
            let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
            max_prims = max_prims.max(prims.len());
        }
        let avg_ms = t0.elapsed().as_secs_f64() * 1000.0 / frames as f64;
        assert!(
            avg_ms < 25.0,
            "page {label} exceeded 30 FPS budget in debug mode: {avg_ms:.2} ms/frame"
        );
        assert!(
            max_prims < 250,
            "page {label} produced too many tessellated primitives: {max_prims}"
        );
    }

    // Exercise confirmation modal render as well.
    ui_state.confirm_restore_modal = true;
    t += 1.0 / 60.0;
    let mut modal_out = ctx.run_ui(make_input(t), |ui| {
        let _ = ui_state.render(ui, &mut cfg, "Test");
    });
    modal_out.textures_delta.clear();
    ui_state.confirm_restore_modal = false;
    ui_state.status_toast = None;

    // Fast-forward entrance timers and run idle frames until everything settles.
    ui_state.advance_page_elapsed(5.0);
    for _ in 0..120 {
        t += 1.0 / 60.0;
        let mut idle_out = ctx.run_ui(make_input(t), |ui| {
            let _ = ui_state.render(ui, &mut cfg, "Test");
        });
        idle_out.textures_delta.clear();
    }
    assert!(
        !ui_state.motion().has_active_animations(),
        "ControlCenterUi must stop requesting repaints once all animations settle"
    );
}

#[test]
fn cached_presets_matches_all_presets_and_reuses_slice() {
    let a = cached_presets();
    let b = cached_presets();
    assert_eq!(a.as_ptr(), b.as_ptr());
    let fresh = all_presets();
    assert_eq!(a.len(), fresh.len());
    for (p1, p2) in a.iter().zip(fresh.iter()) {
        assert_eq!(p1.key, p2.key);
        assert_eq!(p1.config, p2.config);
    }
}
