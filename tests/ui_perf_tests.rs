use eframe::egui::{self, Color32, Id, Pos2, RawInput, Rect};
use std::sync::Mutex;
use std::time::Instant;
use winux::config::{all_presets, cached_presets, WinuxConfig};
use winux::ui::control_center::{ControlCenterUi, Page};
use winux::ui::motion::{MotionEngine, PerfTier, SpringSpec};
use winux::ui::theme::{
    apply_winux_theme, generate_ambient_backdrop_image, BACKDROP_H, BACKDROP_W,
};

static PERF_TEST_LOCK: Mutex<()> = Mutex::new(());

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
        SpringSpec::FLUID,
        SpringSpec::ELASTIC,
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
    let _perf_guard = PERF_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let ctx = egui::Context::default();
    let mut cfg = WinuxConfig::default();
    apply_winux_theme(&ctx, &cfg.system.accent_color);

    let mut ui_state = ControlCenterUi::default();
    ui_state.show_toast("Toast de prueba alpha 2.6.0");
    ui_state.confirm_restore_modal = false;

    let make_input = |time: f64| RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1040.0, 680.0))),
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
        t += 1.0 / 60.0;
        let mut warm_page = ctx.run_ui(make_input(t), |ui| {
            let _ = ui_state.render(ui, &mut cfg, "Test");
        });
        warm_page.textures_delta.clear();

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

#[test]
fn procedural_vector_icons_all_render_cleanly_within_bounds() {
    use winux::ui::icons::{paint_icon, Icon};

    assert_eq!(Icon::ALL.len(), 28);
    let ctx = egui::Context::default();
    for &sz in &[14.0f32, 20.0, 32.0] {
        for &icon in Icon::ALL {
            let raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(128.0, 128.0))),
                ..Default::default()
            };
            let center = Pos2::new(64.0, 64.0);
            let mut out = ctx.run_ui(raw, |ui| {
                paint_icon(ui.painter(), icon, center, sz, Color32::WHITE);
            });
            out.textures_delta.clear();
            let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
            assert!(
                !prims.is_empty(),
                "icon {icon:?} at size {sz} emitted no primitives"
            );
            for clipped in &prims {
                if let egui::epaint::Primitive::Mesh(mesh) = &clipped.primitive {
                    for v in &mesh.vertices {
                        assert!(
                            v.pos.x.is_finite() && v.pos.y.is_finite(),
                            "icon {icon:?} emitted non-finite vertex"
                        );
                        assert!(
                            (v.pos.x - center.x).abs() <= sz * 0.75
                                && (v.pos.y - center.y).abs() <= sz * 0.75,
                            "icon {icon:?} at size {sz} exceeded bounds: {:?}",
                            v.pos
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn control_center_responsive_across_small_medium_and_wide_screens() {
    let _perf_guard = PERF_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let ctx = egui::Context::default();
    let mut cfg = WinuxConfig::default();
    apply_winux_theme(&ctx, &cfg.system.accent_color);
    let mut ui_state = ControlCenterUi::default();

    let mut t = 0.0;
    for &(w, h) in &[(720.0f32, 500.0), (1040.0, 680.0), (1920.0, 1080.0)] {
        let make_input = |time: f64| RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(w, h))),
            time: Some(time),
            predicted_dt: 1.0 / 60.0,
            ..Default::default()
        };

        // Warm-up for this resolution
        t += 1.0 / 60.0;
        let mut warm = ctx.run_ui(make_input(t), |ui| {
            let _ = ui_state.render(ui, &mut cfg, "Responsive");
        });
        warm.textures_delta.clear();

        for &(page, _icon, label) in Page::ALL {
            ui_state.set_page(page);
            t += 1.0 / 60.0;
            let mut warm_page = ctx.run_ui(make_input(t), |ui| {
                let _ = ui_state.render(ui, &mut cfg, "Responsive");
            });
            warm_page.textures_delta.clear();

            let t0 = Instant::now();
            let frames = 6usize;
            for _ in 0..frames {
                t += 1.0 / 60.0;
                let mut out = ctx.run_ui(make_input(t), |ui| {
                    let _ = ui_state.render(ui, &mut cfg, "Responsive");
                });
                out.textures_delta.clear();
            }
            let avg_ms = t0.elapsed().as_secs_f64() * 1000.0 / frames as f64;
            assert!(
                avg_ms < 25.0,
                "page {label} at {w}x{h} exceeded 30 FPS debug budget: {avg_ms:.2} ms/frame"
            );
        }

        ui_state.advance_page_elapsed(5.0);
        for _ in 0..100 {
            t += 1.0 / 60.0;
            let mut idle = ctx.run_ui(make_input(t), |ui| {
                let _ = ui_state.render(ui, &mut cfg, "Responsive");
            });
            idle.textures_delta.clear();
        }
        assert!(
            !ui_state.motion().has_active_animations(),
            "UI failed to settle at {w}x{h}"
        );
    }
}

#[test]
fn setting_card_hover_settles_without_oscillation() {
    use winux::ui::motion::EntranceAnim;
    use winux::ui::widgets::{setting_card, toggle_switch};

    let ctx = egui::Context::default();
    let mut motion = MotionEngine::new();
    let mut enabled = true;
    let accent = Color32::from_rgb(124, 92, 255);
    let mut t = 0.0;

    for _ in 0..80 {
        t += 1.0 / 60.0;
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(640.0, 200.0))),
            time: Some(t),
            predicted_dt: 1.0 / 60.0,
            events: vec![egui::Event::PointerMoved(Pos2::new(80.0, 32.0))],
            ..Default::default()
        };
        motion.begin_frame_with_dt(1.0 / 60.0);
        let mut out = ctx.run_ui(raw, |ui| {
            setting_card(
                ui,
                &mut motion,
                "Hover test card",
                "Verifies single-step hover spring settles cleanly",
                accent,
                EntranceAnim::STATIC,
                |ui, m| {
                    let _ = toggle_switch(ui, m, &mut enabled, accent);
                },
            );
        });
        out.textures_delta.clear();
    }

    assert!(
        !motion.has_active_animations(),
        "setting_card hover spring oscillated instead of settling while hovered"
    );
}

#[test]
fn liquid_glass_surface_emits_no_nan_and_respects_mode() {
    use winux::ui::motion::UiQualityMode;
    use winux::ui::widgets::{build_glass_surface_shapes, GlassSurfaceSpec};

    let rect = Rect::from_min_size(Pos2::new(10.0, 10.0), egui::vec2(260.0, 110.0));
    let spec = GlassSurfaceSpec {
        fill: Color32::from_rgba_unmultiplied(255, 255, 255, 20),
        border: Color32::from_rgba_unmultiplied(255, 255, 255, 50),
        border_width: 1.0,
        radius: 16,
        specular_alpha: 200,
        glow_color: Some(Color32::from_rgb(0, 212, 255)),
        glow_alpha: 30,
        glow_blur: 14.0,
    };

    let perf_shapes = build_glass_surface_shapes(
        rect,
        GlassSurfaceSpec {
            fill: spec.fill,
            border: spec.border,
            border_width: spec.border_width,
            radius: spec.radius,
            specular_alpha: spec.specular_alpha,
            glow_color: spec.glow_color,
            glow_alpha: spec.glow_alpha,
            glow_blur: spec.glow_blur,
        },
        UiQualityMode::Performance,
        PerfTier::Full,
    );
    assert_eq!(
        perf_shapes.len(),
        1,
        "Performance mode must emit exactly 1 flat RectShape"
    );

    let qual_shapes = build_glass_surface_shapes(
        rect,
        spec,
        UiQualityMode::Quality,
        PerfTier::Full,
    );
    assert_eq!(
        qual_shapes.len(),
        4,
        "Quality mode should emit shadow + body + volumetric glaze + curved specular rim"
    );

    let ctx = egui::Context::default();
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(320.0, 160.0))),
        ..Default::default()
    };
    let mut out = ctx.run_ui(raw, |ui| {
        for sh in qual_shapes.iter().cloned() {
            ui.painter().add(sh);
        }
    });
    out.textures_delta.clear();
    let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
    assert!(!prims.is_empty());
    for clipped in &prims {
        if let egui::epaint::Primitive::Mesh(mesh) = &clipped.primitive {
            for v in &mesh.vertices {
                assert!(
                    v.pos.x.is_finite() && v.pos.y.is_finite(),
                    "Liquid Glass mesh emitted non-finite vertex: {:?}",
                    v.pos
                );
            }
        }
    }
}

#[test]
fn dark_and_light_themes_with_apple_and_google_fonts_render_within_budget() {
    let _perf_guard = PERF_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    use winux::ui::theme::{
        apply_winux_fonts, apply_winux_theme_for_theme, generate_ambient_backdrop_image_for_theme,
        FontStyle, ThemeMode,
    };

    let accent = Color32::from_rgb(124, 92, 255);
    let dark_bg = generate_ambient_backdrop_image_for_theme(accent, ThemeMode::Dark);
    let light_bg = generate_ambient_backdrop_image_for_theme(accent, ThemeMode::Light);
    assert_eq!(dark_bg.resolution(), [BACKDROP_W, BACKDROP_H]);
    assert_eq!(light_bg.resolution(), [BACKDROP_W, BACKDROP_H]);
    assert_ne!(
        dark_bg.pixels()[0],
        light_bg.pixels()[0],
        "Dark and Light backdrops must differ"
    );
    let dark_luma = dark_bg.pixels()[0].r() as u32
        + dark_bg.pixels()[0].g() as u32
        + dark_bg.pixels()[0].b() as u32;
    let light_luma = light_bg.pixels()[0].r() as u32
        + light_bg.pixels()[0].g() as u32
        + light_bg.pixels()[0].b() as u32;
    assert!(
        light_luma > dark_luma + 300,
        "Light backdrop ({light_luma}) must be much brighter than Dark backdrop ({dark_luma})"
    );

    let measure_combo = |theme: ThemeMode, font: FontStyle| {
        let ctx = egui::Context::default();
        let mut cfg = WinuxConfig::default();
        cfg.system.theme_mode = theme.as_key().to_string();
        cfg.system.font_style = font.as_key().to_string();
        apply_winux_fonts(&ctx, font);
        apply_winux_theme_for_theme(&ctx, &cfg.system.accent_color, theme);
        let mut ui_state = ControlCenterUi::default();

        let make_input = |time: f64| RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1040.0, 680.0))),
            time: Some(time),
            predicted_dt: 1.0 / 60.0,
            ..Default::default()
        };

        let mut t = 0.0;
        let mut warm = ctx.run_ui(make_input(t), |ui| {
            let _ = ui_state.render(ui, &mut cfg, "ThemeFontTest");
        });
        warm.textures_delta.clear();

        for &(page, _icon, label) in Page::ALL {
            ui_state.set_page(page);
            t += 1.0 / 60.0;
            let mut warm_page = ctx.run_ui(make_input(t), |ui| {
                let _ = ui_state.render(ui, &mut cfg, "ThemeFontTest");
            });
            warm_page.textures_delta.clear();

            let t0 = Instant::now();
            let frames = 8usize;
            let mut max_prims = 0usize;
            for _ in 0..frames {
                t += 1.0 / 60.0;
                let mut out = ctx.run_ui(make_input(t), |ui| {
                    let _ = ui_state.render(ui, &mut cfg, "ThemeFontTest");
                });
                out.textures_delta.clear();
                let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
                max_prims = max_prims.max(prims.len());
            }
            let avg_ms = t0.elapsed().as_secs_f64() * 1000.0 / frames as f64;
            assert!(
                avg_ms < 25.0,
                "theme {theme:?} font {font:?} page {label} exceeded 30 FPS budget: {avg_ms:.2} ms/frame"
            );
            assert!(
                max_prims < 250,
                "theme {theme:?} font {font:?} page {label} emitted too many prims: {max_prims}"
            );
        }

        ui_state.advance_page_elapsed(5.0);
        for _ in 0..120 {
            t += 1.0 / 60.0;
            let mut idle_out = ctx.run_ui(make_input(t), |ui| {
                let _ = ui_state.render(ui, &mut cfg, "ThemeFontTest");
            });
            idle_out.textures_delta.clear();
        }
        assert!(
            !ui_state.motion().has_active_animations(),
            "theme {theme:?} font {font:?} must settle to idle"
        );
    };

    measure_combo(ThemeMode::Dark, FontStyle::Apple);
    measure_combo(ThemeMode::Light, FontStyle::Google);
}

#[test]
fn update_available_banner_and_system_card_render_within_budget_and_settle() {
    let _perf_guard = PERF_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    use winux::core::updater::{ReleaseInfo, UpdateStatus};

    let ctx = egui::Context::default();
    let mut cfg = WinuxConfig::default();
    apply_winux_theme(&ctx, &cfg.system.accent_color);
    let mut ui_state = ControlCenterUi::default();
    ui_state.set_update_status(UpdateStatus::UpdateAvailable(ReleaseInfo {
        tag_name: "v2.0.1".to_string(),
        display_version: "alpha 2.0.1".to_string(),
        release_name: "Winux alpha 2.0.1".to_string(),
        html_url: "https://github.com/Alx16546/winux/releases/tag/v2.0.1".to_string(),
        asset_name: Some("Winux-v2.0.1-Windows-x64.zip".to_string()),
        download_url: Some(
            "https://github.com/Alx16546/winux/releases/download/v2.0.1/Winux-v2.0.1-Windows-x64.zip"
                .to_string(),
        ),
        asset_size_bytes: Some(8_000_000),
        notes_summary: "Mejoras de rendimiento y nuevas animaciones.".to_string(),
        published_at: "2026-12-31T18:00:00Z".to_string(),
    }));

    let make_input = |time: f64| RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1040.0, 680.0))),
        time: Some(time),
        predicted_dt: 1.0 / 60.0,
        ..Default::default()
    };

    let mut t = 0.0;
    for &(page, label) in &[(Page::Home, "Home+Banner"), (Page::System, "System+Update")] {
        ui_state.set_page(page);
        t += 1.0 / 60.0;
        let mut warm = ctx.run_ui(make_input(t), |ui| {
            let _ = ui_state.render(ui, &mut cfg, "UpdateTest");
        });
        warm.textures_delta.clear();

        let t0 = Instant::now();
        let frames = 8usize;
        let mut max_prims = 0usize;
        for _ in 0..frames {
            t += 1.0 / 60.0;
            let mut out = ctx.run_ui(make_input(t), |ui| {
                let _ = ui_state.render(ui, &mut cfg, "UpdateTest");
            });
            out.textures_delta.clear();
            let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
            max_prims = max_prims.max(prims.len());
        }
        let avg_ms = t0.elapsed().as_secs_f64() * 1000.0 / frames as f64;
        assert!(
            avg_ms < 25.0,
            "{label} exceeded 30 FPS debug budget: {avg_ms:.2} ms/frame"
        );
        assert!(
            max_prims < 250,
            "{label} emitted too many prims: {max_prims}"
        );
    }

    ui_state.advance_page_elapsed(5.0);
    for _ in 0..120 {
        t += 1.0 / 60.0;
        let mut idle = ctx.run_ui(make_input(t), |ui| {
            let _ = ui_state.render(ui, &mut cfg, "UpdateTest");
        });
        idle.textures_delta.clear();
    }
    assert!(
        !ui_state.motion().has_active_animations(),
        "UI with UpdateAvailable banner/card must settle to idle"
    );
}

#[test]
fn all_animation_and_fetch_vector_graphics_render_within_bounds() {
    use winux::effects::{AnimationKind, BlackHolePalette};
    use winux::ui::anim_graphics::{paint_animation_graphic, paint_fetch_logo_graphic};
    use winux::ui::theme::ThemeMode;

    let ctx = egui::Context::default();
    let accent = Color32::from_rgb(124, 92, 255);
    let anim_rect = Rect::from_min_size(Pos2::new(16.0, 16.0), egui::vec2(160.0, 74.0));
    let bounds = anim_rect.expand(3.0);

    for theme in [ThemeMode::Dark, ThemeMode::Light] {
        for &kind in AnimationKind::ALL {
            let raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(240.0, 140.0))),
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| {
                paint_animation_graphic(
                    ui.painter(),
                    kind,
                    anim_rect,
                    accent,
                    BlackHolePalette::Interstellar,
                    theme,
                );
            });
            out.textures_delta.clear();
            let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
            assert!(
                !prims.is_empty(),
                "animation graphic {kind:?} ({theme:?}) emitted no primitives"
            );
            for clipped in &prims {
                if let egui::epaint::Primitive::Mesh(mesh) = &clipped.primitive {
                    for v in &mesh.vertices {
                        assert!(v.pos.x.is_finite() && v.pos.y.is_finite());
                        assert!(
                            bounds.contains(v.pos),
                            "animation graphic {kind:?} ({theme:?}) vertex {:?} escaped {bounds:?}",
                            v.pos
                        );
                    }
                }
            }
        }
    }

    let logo_rect = Rect::from_min_size(Pos2::new(20.0, 20.0), egui::vec2(78.0, 78.0));
    let logo_bounds = logo_rect.expand(3.0);
    for style in ["winux", "arch", "tux", "minimal"] {
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(160.0, 160.0))),
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw, |ui| {
            paint_fetch_logo_graphic(ui.painter(), style, logo_rect, accent);
        });
        out.textures_delta.clear();
        let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
        assert!(
            !prims.is_empty(),
            "fetch logo graphic {style} emitted no primitives"
        );
        for clipped in &prims {
            if let egui::epaint::Primitive::Mesh(mesh) = &clipped.primitive {
                for v in &mesh.vertices {
                    assert!(v.pos.x.is_finite() && v.pos.y.is_finite());
                    assert!(
                        logo_bounds.contains(v.pos),
                        "fetch logo graphic {style} vertex {:?} escaped {logo_bounds:?}",
                        v.pos
                    );
                }
            }
        }
    }
}

#[test]
fn top_bar_islands_mode_renders_clean_islands_without_outer_frame() {
    use winux::config::TopBarConfig;
    use winux::core::system_stats::SystemSnapshot;
    use winux::ui::theme::ThemeMode;
    use winux::ui::top_bar::{render_top_bar_contents, TopBarRuntimeState};

    let ctx = egui::Context::default();
    let snap = SystemSnapshot {
        cpu_percent: 32.0,
        ram_percent: 58.0,
        net_rx_kbps: 250.0,
        battery_percent: Some(84),
        battery_plugged: Some(true),
        ..Default::default()
    };

    let bar_w = 1240.0f32;
    let bar_h = 34.0f32;
    let bounds = Rect::from_min_size(Pos2::ZERO, egui::vec2(bar_w, bar_h)).expand(2.0);

    for theme in [ThemeMode::Dark, ThemeMode::Light] {
        for style in ["islands", "floating_pill", "full_bar"] {
            let cfg = TopBarConfig {
                enabled: true,
                style: style.to_string(),
                ..Default::default()
            };
            let mut rt = TopBarRuntimeState::default();
            let mut ws = 1u8;
            let raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(bar_w, bar_h))),
                time: Some(0.5),
                predicted_dt: 1.0 / 60.0,
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| {
                let _ = render_top_bar_contents(
                    ui,
                    &cfg,
                    "#7c5cff",
                    &snap,
                    "Terminal",
                    &mut ws,
                    theme,
                    &mut rt,
                    false,
                );
            });
            out.textures_delta.clear();
            let mut max_shape_span = 0.0f32;
            fn collect_max_span(shape: &egui::epaint::Shape, max_span: &mut f32) {
                match shape {
                    egui::epaint::Shape::Vec(v) => {
                        for child in v {
                            collect_max_span(child, max_span);
                        }
                    }
                    egui::epaint::Shape::Rect(r) => {
                        let visible =
                            r.fill.a() > 0 || (r.stroke.width > 0.0 && r.stroke.color.a() > 0);
                        if visible {
                            *max_span = max_span.max(r.rect.width());
                        }
                    }
                    egui::epaint::Shape::Mesh(m) => {
                        if !m.vertices.iter().any(|v| v.color.a() > 0) {
                            return;
                        }
                        let mut mn = f32::INFINITY;
                        let mut mx = f32::NEG_INFINITY;
                        for v in &m.vertices {
                            mn = mn.min(v.pos.x);
                            mx = mx.max(v.pos.x);
                        }
                        if mx >= mn {
                            *max_span = max_span.max(mx - mn);
                        }
                    }
                    _ => {}
                }
            }
            for cs in &out.shapes {
                collect_max_span(&cs.shape, &mut max_shape_span);
            }
            if style == "islands" {
                assert!(
                    max_shape_span < bar_w * 0.85,
                    "islands mode ({theme:?}) emitted a full-width background shape spanning {max_shape_span:.1}/{bar_w}"
                );
            } else {
                assert!(
                    max_shape_span >= bar_w * 0.90,
                    "{style} mode ({theme:?}) should emit a full-width background shape, max span was {max_shape_span:.1}/{bar_w}"
                );
            }

            let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
            assert!(
                !prims.is_empty(),
                "top bar style {style} ({theme:?}) emitted no primitives"
            );
            for clipped in &prims {
                if let egui::epaint::Primitive::Mesh(mesh) = &clipped.primitive {
                    for v in &mesh.vertices {
                        assert!(v.pos.x.is_finite() && v.pos.y.is_finite());
                        assert!(
                            bounds.contains(v.pos),
                            "top bar style {style} ({theme:?}) vertex {:?} escaped {bounds:?}",
                            v.pos
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn all_five_aesthetic_desktop_widgets_render_within_bounds_and_budget() {
    use winux::config::DesktopWidgetsConfig;
    use winux::core::system_stats::{StaticSystemInfo, SystemSnapshot};
    use winux::ui::desktop_widgets::{
        clock_widget_size, monitor_widget_size, paint_calendar_widget, paint_clock_widget,
        paint_greeting_widget, paint_monitor_widget, paint_visualizer_widget,
    };
    use winux::ui::theme::ThemeMode;

    let ctx = egui::Context::default();
    let static_info = StaticSystemInfo {
        os_name: "Windows 11".to_string(),
        hostname: "winux-dev".to_string(),
        kernel: "10.0".to_string(),
        cpu_count: 8,
        ram_total_gb: 16.0,
    };
    let snap = SystemSnapshot {
        cpu_percent: 42.0,
        ram_percent: 61.0,
        disk_percent: 48.0,
        net_rx_kbps: 1450.0,
        net_tx_kbps: 320.0,
        battery_percent: Some(92),
        battery_plugged: Some(false),
        uptime_str: "3h 12m".to_string(),
        ..Default::default()
    };

    let check_mesh_bounds = |name: &str, size: (f32, f32), shapes: Vec<egui::epaint::ClippedShape>, ppp: f32| {
        let prims = ctx.tessellate(shapes, ppp);
        assert!(!prims.is_empty(), "widget {name} emitted no primitives");
        let bounds = Rect::from_min_size(Pos2::ZERO, egui::vec2(size.0, size.1)).expand(3.0);
        for clipped in &prims {
            if let egui::epaint::Primitive::Mesh(mesh) = &clipped.primitive {
                for v in &mesh.vertices {
                    assert!(v.pos.x.is_finite() && v.pos.y.is_finite());
                    assert!(
                        bounds.contains(v.pos),
                        "widget {name} vertex {:?} escaped {bounds:?}",
                        v.pos
                    );
                }
            }
        }
    };

    for theme in [ThemeMode::Dark, ThemeMode::Light] {
        // Clock (digital & analog)
        for style in ["digital", "analog"] {
            let cfg = DesktopWidgetsConfig {
                clock_enabled: true,
                clock_style: style.to_string(),
                clock_show_seconds: true,
                clock_show_date: true,
                ..Default::default()
            };
            let sz = clock_widget_size(&cfg);
            let rect = Rect::from_min_size(Pos2::new(1.0, 1.0), egui::vec2(sz.0 - 2.0, sz.1 - 2.0));
            let raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(sz.0, sz.1))),
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| {
                paint_clock_widget(ui, rect, &cfg, "#7c5cff", theme, 1.0);
            });
            out.textures_delta.clear();
            check_mesh_bounds(&format!("clock_{style}_{theme:?}"), sz, out.shapes, out.pixels_per_point);
        }

        // Calendar
        let cal_cfg = DesktopWidgetsConfig {
            calendar_enabled: true,
            ..Default::default()
        };
        let cal_sz = (248.0, 208.0);
        let cal_rect = Rect::from_min_size(Pos2::new(1.0, 1.0), egui::vec2(cal_sz.0 - 2.0, cal_sz.1 - 2.0));
        let mut cal_out = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(cal_sz.0, cal_sz.1))),
                ..Default::default()
            },
            |ui| paint_calendar_widget(ui, cal_rect, &cal_cfg, "#7c5cff", theme, 1.0),
        );
        cal_out.textures_delta.clear();
        check_mesh_bounds(&format!("calendar_{theme:?}"), cal_sz, cal_out.shapes, cal_out.pixels_per_point);

        // Monitor rings
        let mon_cfg = DesktopWidgetsConfig {
            monitor_enabled: true,
            monitor_show_network: true,
            ..Default::default()
        };
        let mon_sz = monitor_widget_size(&mon_cfg);
        let mon_rect = Rect::from_min_size(Pos2::new(1.0, 1.0), egui::vec2(mon_sz.0 - 2.0, mon_sz.1 - 2.0));
        let mut motion = MotionEngine::new();
        let mut mon_out = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(mon_sz.0, mon_sz.1))),
                ..Default::default()
            },
            |ui| paint_monitor_widget(ui, mon_rect, &mon_cfg, "#7c5cff", &snap, theme, &mut motion, 1.0),
        );
        mon_out.textures_delta.clear();
        check_mesh_bounds(&format!("monitor_{theme:?}"), mon_sz, mon_out.shapes, mon_out.pixels_per_point);

        // Greeting
        let grt_cfg = DesktopWidgetsConfig {
            greeting_enabled: true,
            greeting_name: "Alex".to_string(),
            greeting_note: "Modo enfoque".to_string(),
            ..Default::default()
        };
        let grt_sz = (272.0, 106.0);
        let grt_rect = Rect::from_min_size(Pos2::new(1.0, 1.0), egui::vec2(grt_sz.0 - 2.0, grt_sz.1 - 2.0));
        let mut grt_out = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(grt_sz.0, grt_sz.1))),
                ..Default::default()
            },
            |ui| paint_greeting_widget(ui, grt_rect, &grt_cfg, "#7c5cff", &static_info, &snap, theme, 1.0),
        );
        grt_out.textures_delta.clear();
        check_mesh_bounds(&format!("greeting_{theme:?}"), grt_sz, grt_out.shapes, grt_out.pixels_per_point);

        // Visualizer (all 3 styles)
        let vis_sz = (264.0, 98.0);
        let vis_rect = Rect::from_min_size(Pos2::new(1.0, 1.0), egui::vec2(vis_sz.0 - 2.0, vis_sz.1 - 2.0));
        for style in ["aurora", "bars", "orbit"] {
            let vis_cfg = DesktopWidgetsConfig {
                visualizer_enabled: true,
                visualizer_style: style.to_string(),
                ..Default::default()
            };
            let t0 = Instant::now();
            let mut vis_out = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(vis_sz.0, vis_sz.1))),
                    ..Default::default()
                },
                |ui| paint_visualizer_widget(ui, vis_rect, &vis_cfg, "#7c5cff", &snap, theme, 1.25, 1.0),
            );
            vis_out.textures_delta.clear();
            let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
            assert!(
                elapsed_ms < 25.0,
                "visualizer {style} ({theme:?}) exceeded 25ms debug frame budget: {elapsed_ms:.2}ms"
            );
            check_mesh_bounds(
                &format!("visualizer_{style}_{theme:?}"),
                vis_sz,
                vis_out.shapes,
                vis_out.pixels_per_point,
            );
        }
    }
}

#[test]
fn desktop_liquid_glass_clock_renders_all_digits_date_and_morph_cleanly() {
    use winux::config::TopBarConfig;
    use winux::ui::desktop_clock::{
        compute_desktop_clock_viewport_rect, format_desktop_date_parts,
        paint_desktop_clock_contents, render_liquid_glass_digits_image, DesktopClockRuntimeState,
    };
    use winux::ui::theme::ThemeMode;

    // Exact Spanish lockscreen date format matching photo-1.jpg ("Vie 1 de ene")
    assert_eq!(format_desktop_date_parts(4, 1, 1), "Vie 1 de ene");
    assert_eq!(format_desktop_date_parts(0, 15, 12), "Lun 15 de dic");
    assert_eq!(format_desktop_date_parts(6, 9, 3), "Dom 9 de mar");

    // Verify every digit 0-9 and ':' renders translucent glass + crisp rim in light & dark mode
    for light in [true, false] {
        let img = render_liquid_glass_digits_image("0123456789:", 96, light);
        let [w, h] = img.resolution();
        assert!(w > 200 && h > 96, "unexpected glyph sheet size {w}x{h}");
        let visible_px = img.pixels().iter().filter(|c| c.a() > 20).count();
        let translucent_px = img
            .pixels()
            .iter()
            .filter(|c| c.a() > 40 && c.a() < 245)
            .count();
        assert!(visible_px > 500, "too few visible pixels: {visible_px}");
        assert!(
            translucent_px > 300,
            "Liquid Glass digits should have translucent interior pixels, got {translucent_px}"
        );
    }

    let ctx = egui::Context::default();
    let cfg = TopBarConfig {
        enabled: true,
        show_clock: true,
        clock_show_date: true,
        desktop_clock_morph: true,
        ..Default::default()
    };
    let (_, _, vw, vh) = compute_desktop_clock_viewport_rect((1920.0, 1080.0), &cfg);
    let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(vw, vh));
    let bounds = rect.expand(4.0);
    let mut rt = DesktopClockRuntimeState::default();

    for theme in [ThemeMode::Dark, ThemeMode::Light] {
        for &morph_t in &[0.0f32, 0.35, 0.72, 1.0] {
            let raw = RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| {
                paint_desktop_clock_contents(
                    ui,
                    rect,
                    &cfg,
                    "12:00",
                    None,
                    "Vie 1 de ene",
                    theme,
                    morph_t,
                    &mut rt,
                );
            });
            out.textures_delta.clear();
            let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
            if morph_t == 0.0 {
                assert!(prims.is_empty(), "morph_t=0.0 should emit no clock primitives");
            } else {
                assert!(!prims.is_empty(), "morph_t={morph_t} emitted no primitives");
                for clipped in &prims {
                    if let egui::epaint::Primitive::Mesh(mesh) = &clipped.primitive {
                        for v in &mesh.vertices {
                            assert!(v.pos.x.is_finite() && v.pos.y.is_finite());
                            assert!(
                                bounds.contains(v.pos),
                                "clock vertex {:?} escaped {bounds:?} at morph_t={morph_t}",
                                v.pos
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn top_bar_morph_and_winuxfetch_merged_hud_render_cleanly() {
    use winux::config::{LinuxDetailsConfig, TopBarConfig};
    use winux::core::system_stats::{StaticSystemInfo, SystemSnapshot};
    use winux::ui::theme::ThemeMode;
    use winux::ui::top_bar::{render_top_bar_contents, TopBarRuntimeState};
    use winux::ui::winuxfetch::{
        compute_winuxfetch_rect, is_winuxfetch_merged_with_topbar, render_winuxfetch_contents,
        WinuxFetchRuntimeState,
    };

    let ctx = egui::Context::default();
    let static_info = StaticSystemInfo {
        os_name: "Windows 11".to_string(),
        hostname: "winux-pc".to_string(),
        kernel: "10.0".to_string(),
        cpu_count: 8,
        ram_total_gb: 16.0,
    };
    let snap = SystemSnapshot {
        cpu_percent: 28.0,
        ram_percent: 54.0,
        disk_used_gb: 180.0,
        disk_total_gb: 512.0,
        disk_percent: 35.0,
        net_rx_kbps: 820.0,
        net_tx_kbps: 140.0,
        battery_percent: Some(88),
        battery_plugged: Some(true),
        uptime_str: "2h 15m".to_string(),
        ..Default::default()
    };

    let bar_cfg = TopBarConfig {
        enabled: true,
        style: "islands".to_string(),
        ..Default::default()
    };
    let fetch_cfg = LinuxDetailsConfig {
        winuxfetch_enabled: true,
        winuxfetch_merge_topbar: true,
        ..Default::default()
    };
    assert!(is_winuxfetch_merged_with_topbar(&fetch_cfg, &bar_cfg));

    // Top bar during full desktop morph (clock & telemetry dissolved into desktop clock & WinuxFetch)
    let bar_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(1240.0, 34.0));
    for theme in [ThemeMode::Dark, ThemeMode::Light] {
        let mut tb_rt = TopBarRuntimeState::default();
        tb_rt.clock_morph_t = 1.0;
        tb_rt.perf_morph_t = 1.0;
        let mut ws = 1u8;
        let mut out = ctx.run_ui(
            RawInput {
                screen_rect: Some(bar_rect),
                time: Some(0.5),
                predicted_dt: 1.0 / 60.0,
                ..Default::default()
            },
            |ui| {
                let _ = render_top_bar_contents(
                    ui,
                    &bar_cfg,
                    "#7c5cff",
                    &snap,
                    "Escritorio",
                    &mut ws,
                    theme,
                    &mut tb_rt,
                    false,
                );
            },
        );
        out.textures_delta.clear();
        let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
        assert!(!prims.is_empty());
        for clipped in &prims {
            if let egui::epaint::Primitive::Mesh(mesh) = &clipped.primitive {
                for v in &mesh.vertices {
                    assert!(v.pos.x.is_finite() && v.pos.y.is_finite());
                    assert!(bar_rect.expand(3.0).contains(v.pos));
                }
            }
        }
    }

    // Merged WinuxFetch docks right underneath the top bar (and above bottom bar) and renders cleanly.
    let (fx, fy, fw, fh) = compute_winuxfetch_rect(&fetch_cfg, &bar_cfg, (1920.0, 1080.0), true);
    assert!(fx + fw <= 1920.0 && fx > 1400.0, "merged fetch should dock right: x={fx}, w={fw}");
    assert!(
        (40.0..=70.0).contains(&fy),
        "merged fetch should sit right below top bar: y={fy}"
    );

    let mut bot_bar = bar_cfg.clone();
    bot_bar.position = "bottom".to_string();
    let (_, by, _, bh) = compute_winuxfetch_rect(&fetch_cfg, &bot_bar, (1920.0, 1080.0), true);
    assert!(by + bh < 1080.0 - 30.0, "bottom-bar merged fetch should sit above bottom bar");

    let fetch_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(fw, fh));
    let mut fetch_rt = WinuxFetchRuntimeState::default();
    for theme in [ThemeMode::Dark, ThemeMode::Light] {
        let mut out = ctx.run_ui(
            RawInput {
                screen_rect: Some(fetch_rect),
                time: Some(0.5),
                predicted_dt: 1.0 / 60.0,
                ..Default::default()
            },
            |ui| {
                render_winuxfetch_contents(
                    ui,
                    &fetch_cfg,
                    &bar_cfg,
                    "hyprland_neon",
                    "#7c5cff",
                    &static_info,
                    &snap,
                    theme,
                    true,
                    1.0,
                    &mut fetch_rt,
                );
            },
        );
        out.textures_delta.clear();
        let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
        assert!(!prims.is_empty(), "merged WinuxFetch emitted no primitives");
        for clipped in &prims {
            if let egui::epaint::Primitive::Mesh(mesh) = &clipped.primitive {
                for v in &mesh.vertices {
                    assert!(v.pos.x.is_finite() && v.pos.y.is_finite());
                    assert!(
                        fetch_rect.expand(4.0).contains(v.pos),
                        "merged WinuxFetch vertex {:?} escaped {fetch_rect:?}",
                        v.pos
                    );
                }
            }
        }
    }
}
