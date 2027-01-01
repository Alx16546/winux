use serde_json::json;
use tempfile::tempdir;
use winux::config::{
    all_presets, export_profile, get_preset_config, import_profile, load_config, save_config,
    WinuxConfig,
};

#[test]
fn default_config_round_trip() {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("config.json");

    let mut cfg = WinuxConfig::default();
    cfg.shutdown_fx.black_hole_palette = "cosmic_violet".to_string();
    cfg.shutdown_fx.render_mode = "cpu_fast".to_string();
    cfg.shutdown_fx.show_fps = true;
    cfg.taskbar.floating_dock = true;
    cfg.taskbar.dock_margin_percent = 18;
    cfg.top_bar.enabled = true;
    cfg.linux_details.winuxfetch_enabled = true;

    save_config(&cfg, Some(&path)).expect("save config");
    let loaded = load_config(Some(&path));
    assert_eq!(loaded, cfg);
}

#[test]
fn backwards_compatible_with_v1_0_json() {
    let v1_json = json!({
        "active_preset": "cosmic_black_hole",
        "shutdown_fx": {
            "animation": "black_hole",
            "black_hole_palette": "interstellar",
            "duration_seconds": 3.4,
            "intensity": 1.35,
            "origin": "center",
            "play_sound": true,
            "systemd_distro": "Arch Linux",
            "intercept_windows_shutdown": false,
            "power_menu_hotkey": "Ctrl+Alt+P"
        },
        "taskbar": {
            "enabled": true,
            "style": "acrylic",
            "opacity": 175
        }
    });
    let cfg = WinuxConfig::from_json_value(&v1_json);
    assert_eq!(cfg.active_preset, "cosmic_black_hole");
    assert_eq!(cfg.shutdown_fx.render_mode, "gpu");
    assert!(!cfg.shutdown_fx.show_fps);
    assert!((cfg.shutdown_fx.duration_seconds - 3.4).abs() < 1e-4);
    assert_eq!(cfg.taskbar.opacity, 175);
}

#[test]
fn clamping_and_invalid_values() {
    let dirty = json!({
        "active_preset": "",
        "shutdown_fx": {
            "animation": "unknown_fx",
            "black_hole_palette": "neon_banana",
            "duration_seconds": 99.0,
            "intensity": -2.0,
            "origin": "mars",
            "play_sound": "no",
            "render_mode": "quantum_magic",
            "show_fps": "si"
        },
        "taskbar": {
            "style": "invisible_magic",
            "color": "not-a-color",
            "opacity": 999,
            "dock_margin_percent": -10,
            "dock_corner_radius": 999
        },
        "top_bar": {"height": 5, "opacity": 12},
        "linux_details": {"inactive_window_opacity": 15, "tiling_gap": 100}
    });
    let cfg = WinuxConfig::from_json_value(&dirty);
    assert_eq!(cfg.active_preset, "custom");
    assert_eq!(cfg.shutdown_fx.animation, "black_hole");
    assert_eq!(cfg.shutdown_fx.black_hole_palette, "interstellar");
    assert_eq!(cfg.shutdown_fx.duration_seconds, 6.0);
    assert_eq!(cfg.shutdown_fx.intensity, 0.5);
    assert_eq!(cfg.shutdown_fx.origin, "center");
    assert!(!cfg.shutdown_fx.play_sound);
    assert_eq!(cfg.shutdown_fx.render_mode, "gpu");
    assert!(cfg.shutdown_fx.show_fps);
    assert_eq!(cfg.taskbar.style, "acrylic");
    assert_eq!(cfg.taskbar.color, "#11111b");
    assert_eq!(cfg.taskbar.opacity, 255);
    assert_eq!(cfg.taskbar.dock_margin_percent, 0);
    assert_eq!(cfg.taskbar.dock_corner_radius, 28);
    assert_eq!(cfg.top_bar.height, 28);
    assert_eq!(cfg.top_bar.opacity, 60);
    assert_eq!(cfg.linux_details.inactive_window_opacity, 70);
    assert_eq!(cfg.linux_details.tiling_gap, 28);
}

#[test]
fn all_eight_presets_and_nine_animations_valid_and_isolated() {
    let expected = [
        "windows_classic",
        "cosmic_black_hole",
        "supernova_ultra",
        "minimal_studio",
        "retro_arcade_80s",
        "hyprland_neon",
        "arch_minimal",
        "retro_crt",
    ];
    let presets = all_presets();
    assert_eq!(presets.len(), expected.len());
    for key in expected {
        let mut cfg = get_preset_config(key).expect("preset exists");
        assert_eq!(cfg.active_preset, key);
        let serialized = serde_json::to_value(&cfg).expect("serialize");
        let reparsed = WinuxConfig::from_json_value(&serialized);
        assert_eq!(cfg, reparsed);
        cfg.taskbar.opacity = 1;
        let fresh = get_preset_config(key).expect("fresh preset");
        assert_ne!(fresh.taskbar.opacity, 1);
    }
    let sn = get_preset_config("supernova_ultra").unwrap();
    assert_eq!(sn.shutdown_fx.animation, "supernova");
    assert_eq!(sn.shutdown_fx.render_mode, "gpu");
    assert!(sn.shutdown_fx.show_fps);

    let ms = get_preset_config("minimal_studio").unwrap();
    assert_eq!(ms.shutdown_fx.animation, "minimal_iris");
    let ra = get_preset_config("retro_arcade_80s").unwrap();
    assert_eq!(ra.shutdown_fx.animation, "retro_arcade");

    assert_eq!(winux::effects::AnimationKind::ALL.len(), 9);
    for &kind in winux::effects::AnimationKind::ALL {
        let k = kind.as_key();
        let val = json!({ "shutdown_fx": { "animation": k } });
        let parsed = WinuxConfig::from_json_value(&val);
        assert_eq!(
            parsed.shutdown_fx.animation, k,
            "animation key {k} must round-trip without fallback"
        );
    }
}

#[test]
fn export_import_and_reject_non_object() {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("profile.json");
    let cfg = get_preset_config("hyprland_neon").unwrap();
    export_profile(&cfg, &path).expect("export");
    let imported = import_profile(&path).expect("import");
    assert_eq!(imported.active_preset, "hyprland_neon");
    assert!(imported.linux_details.hyprland_borders_enabled);
    assert_eq!(imported.top_bar.style, "islands");

    let bad = dir.path().join("bad.json");
    std::fs::write(&bad, "[1, 2, 3]").expect("write bad json");
    assert!(import_profile(&bad).is_err());
}

#[test]
fn missing_or_corrupt_returns_default() {
    let dir = tempdir().expect("tempdir");
    let missing = dir.path().join("nope.json");
    assert_eq!(load_config(Some(&missing)).shutdown_fx.animation, "black_hole");

    let corrupt = dir.path().join("corrupt.json");
    std::fs::write(&corrupt, "{broken json").expect("write corrupt");
    assert_eq!(load_config(Some(&corrupt)).shutdown_fx.animation, "black_hole");
}

#[test]
fn ui_mode_config_roundtrip_and_invalid_fallback() {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("ui_mode.json");

    let mut cfg = WinuxConfig::default();
    assert_eq!(cfg.system.ui_mode, "quality");

    cfg.system.ui_mode = "performance".to_string();
    save_config(&cfg, Some(&path)).expect("save config");
    assert_eq!(load_config(Some(&path)).system.ui_mode, "performance");

    let invalid = json!({
        "system": {
            "accent_color": "#00d4ff",
            "ui_mode": "ultra_raytrace"
        }
    });
    assert_eq!(WinuxConfig::from_json_value(&invalid).system.ui_mode, "quality");

    let legacy = json!({
        "system": {
            "accent_color": "#7c5cff"
        }
    });
    assert_eq!(WinuxConfig::from_json_value(&legacy).system.ui_mode, "quality");
}

#[test]
fn linux_and_topbar_full_customization_roundtrip_and_clamping() {
    let def = WinuxConfig::default();
    assert!(def.top_bar.reserve_screen_space);
    assert!(def.top_bar.adapt_open_windows);
    assert!(def.top_bar.confirm_power_action);
    assert_eq!(def.top_bar.workspace_count, 4);
    assert_eq!(def.linux_details.rofi_width, 620);
    assert_eq!(def.linux_details.winuxfetch_logo_style, "winux");
    assert!(def.linux_details.picom_exclude_maximized);

    // Legacy JSON omitting all alpha 1.3.4 fields must inherit safe defaults.
    let legacy = json!({
        "top_bar": { "enabled": true },
        "linux_details": { "winuxfetch_enabled": true }
    });
    let parsed_legacy = WinuxConfig::from_json_value(&legacy);
    assert!(parsed_legacy.top_bar.reserve_screen_space);
    assert!(parsed_legacy.top_bar.adapt_open_windows);
    assert!(parsed_legacy.top_bar.confirm_power_action);
    assert!(parsed_legacy.top_bar.show_launcher_button);
    assert_eq!(parsed_legacy.top_bar.launcher_label, "Winux");
    assert!(parsed_legacy.top_bar.clock_24h);
    assert!(parsed_legacy.linux_details.winuxfetch_show_os);
    assert_eq!(parsed_legacy.linux_details.active_window_opacity, 100);
    assert_eq!(parsed_legacy.linux_details.tiling_outer_gap, 12);

    // Dirty values clamp cleanly and empty winuxfetch_title remains valid.
    let dirty = json!({
        "top_bar": {
            "bg_color": "nope",
            "accent_color": "123",
            "corner_radius": 99,
            "margin_x": -5,
            "margin_y": 99,
            "workspace_count": 50,
            "launcher_label": "  SuperLargoNombreDeLanzadorWinux  "
        },
        "linux_details": {
            "rofi_width": 100,
            "rofi_max_results": 999,
            "rofi_opacity": 10,
            "rofi_corner_radius": 99,
            "rofi_bg_color": "invalid",
            "rofi_placeholder": "   ",
            "active_window_opacity": 10,
            "tiling_outer_gap": 120,
            "winuxfetch_logo_style": "mystery_distro",
            "winuxfetch_title": "",
            "winuxfetch_corner_radius": -10,
            "winuxfetch_margin": 999
        }
    });
    let c = WinuxConfig::from_json_value(&dirty);
    assert_eq!(c.top_bar.bg_color, "#101624");
    assert_eq!(c.top_bar.accent_color, "#7c5cff");
    assert_eq!(c.top_bar.corner_radius, 22);
    assert_eq!(c.top_bar.margin_x, 0);
    assert_eq!(c.top_bar.margin_y, 24);
    assert_eq!(c.top_bar.workspace_count, 8);
    assert_eq!(c.top_bar.launcher_label.chars().count(), 18);

    assert_eq!(c.linux_details.rofi_width, 380);
    assert_eq!(c.linux_details.rofi_max_results, 40);
    assert_eq!(c.linux_details.rofi_opacity, 120);
    assert_eq!(c.linux_details.rofi_corner_radius, 26);
    assert_eq!(c.linux_details.rofi_bg_color, "#101522");
    assert!(!c.linux_details.rofi_placeholder.is_empty());
    assert_eq!(c.linux_details.active_window_opacity, 85);
    assert_eq!(c.linux_details.tiling_outer_gap, 40);
    assert_eq!(c.linux_details.winuxfetch_logo_style, "winux");
    assert_eq!(c.linux_details.winuxfetch_title, "");
    assert_eq!(c.linux_details.winuxfetch_corner_radius, 0);
    assert_eq!(c.linux_details.winuxfetch_margin, 64);

    // Round-trip save/load preserves customized fields.
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("custom_linux.json");
    let mut custom = WinuxConfig::default();
    custom.top_bar.bg_color = "#080c14".to_string();
    custom.top_bar.use_custom_accent = true;
    custom.top_bar.accent_color = "#00f0ff".to_string();
    custom.top_bar.workspace_count = 6;
    custom.top_bar.clock_24h = false;
    custom.top_bar.clock_show_seconds = true;
    custom.linux_details.rofi_width = 740;
    custom.linux_details.rofi_max_results = 15;
    custom.linux_details.hyprland_titlebar_enabled = true;
    custom.linux_details.hyprland_hide_inactive_border = true;
    custom.linux_details.tiling_quadrants_enabled = true;
    custom.linux_details.tiling_outer_gap = 22;
    custom.linux_details.winuxfetch_logo_style = "tux".to_string();
    custom.linux_details.winuxfetch_title = "dev@winux".to_string();
    custom.linux_details.winuxfetch_show_disk = false;
    save_config(&custom, Some(&path)).expect("save");
    assert_eq!(load_config(Some(&path)), custom);
}

#[test]
fn theme_mode_and_font_style_validation_and_round_trip() {
    // Legacy JSON without theme_mode / font_style falls back cleanly to dark + apple.
    let legacy = json!({
        "system": {
            "ui_mode": "performance"
        }
    });
    let parsed_legacy = WinuxConfig::from_json_value(&legacy);
    assert_eq!(parsed_legacy.system.theme_mode, "dark");
    assert_eq!(parsed_legacy.system.font_style, "apple");
    assert_eq!(parsed_legacy.system.ui_mode, "performance");

    // Invalid values fall back to defaults.
    let invalid = json!({
        "system": {
            "theme_mode": "neon_sepia",
            "font_style": "comic_sans"
        }
    });
    let parsed_invalid = WinuxConfig::from_json_value(&invalid);
    assert_eq!(parsed_invalid.system.theme_mode, "dark");
    assert_eq!(parsed_invalid.system.font_style, "apple");

    // Round-trip save/load preserves light + google selections.
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("theme_font.json");
    let mut cfg = WinuxConfig::default();
    cfg.system.theme_mode = "light".to_string();
    cfg.system.font_style = "google".to_string();
    save_config(&cfg, Some(&path)).expect("save");
    let loaded = load_config(Some(&path));
    assert_eq!(loaded.system.theme_mode, "light");
    assert_eq!(loaded.system.font_style, "google");
    assert_eq!(loaded, cfg);
}

#[test]
fn autostart_and_github_update_defaults_migration_and_roundtrip() {
    let def = WinuxConfig::default();
    assert!(def.system.start_with_windows);
    assert!(def.system.check_updates_on_startup);
    assert!(def.system.autostart_migrated);

    // Pre-1.3.6 JSON lacking autostart_migrated upgrades start_with_windows once to true.
    let pre_136 = json!({
        "system": {
            "start_with_windows": false,
            "start_minimized": true
        }
    });
    let migrated = WinuxConfig::from_json_value(&pre_136);
    assert!(migrated.system.start_with_windows);
    assert!(migrated.system.start_minimized);
    assert!(migrated.system.check_updates_on_startup);
    assert!(migrated.system.autostart_migrated);

    // Post-1.3.6 JSON with autostart_migrated=true respects user turning autostart/updates OFF.
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("autostart_off.json");
    let mut custom = WinuxConfig::default();
    custom.system.start_with_windows = false;
    custom.system.check_updates_on_startup = false;
    custom.system.autostart_migrated = true;
    save_config(&custom, Some(&path)).expect("save");
    let loaded = load_config(Some(&path));
    assert!(!loaded.system.start_with_windows);
    assert!(!loaded.system.check_updates_on_startup);
    assert!(loaded.system.autostart_migrated);
    assert_eq!(loaded, custom);
}

#[test]
fn desktop_widgets_config_defaults_clamping_dirty_json_and_roundtrip() {
    let def = WinuxConfig::default();
    assert!(!def.widgets.any_enabled());
    assert_eq!(def.widgets.clock_style, "digital");
    assert_eq!(def.widgets.visualizer_style, "aurora");
    assert!(def.widgets.click_through);
    assert!(def.widgets.accent_glow);

    // Legacy JSON without "widgets" inherits safe defaults.
    let legacy = json!({
        "active_preset": "cosmic_black_hole"
    });
    let parsed_legacy = WinuxConfig::from_json_value(&legacy);
    assert!(!parsed_legacy.widgets.any_enabled());
    assert_eq!(parsed_legacy.widgets.clock_position, "top_center");

    // One corrupt field must not discard other valid widget fields.
    let dirty = json!({
        "widgets": {
            "clock_enabled": true,
            "clock_style": "hologram_bad",
            "clock_position": "mars",
            "calendar_enabled": "si",
            "calendar_position": "top_left",
            "visualizer_style": "orbit",
            "opacity": 12,
            "corner_radius": 999,
            "margin": 1,
            "bg_color": "invalid",
            "accent_color": "#00f0ff",
            "greeting_name": "  SuperNombreDemasiadoLargoParaElSaludoWinux  ",
            "greeting_note": "Enfocado"
        }
    });
    let c = WinuxConfig::from_json_value(&dirty);
    assert!(c.widgets.clock_enabled);
    assert_eq!(c.widgets.clock_style, "digital");
    assert_eq!(c.widgets.clock_position, "top_center");
    assert!(c.widgets.calendar_enabled);
    assert_eq!(c.widgets.calendar_position, "top_left");
    assert_eq!(c.widgets.visualizer_style, "orbit");
    assert_eq!(c.widgets.opacity, 60);
    assert_eq!(c.widgets.corner_radius, 28);
    assert_eq!(c.widgets.margin, 8);
    assert_eq!(c.widgets.bg_color, "#101624");
    assert_eq!(c.widgets.accent_color, "#00f0ff");
    assert_eq!(c.widgets.greeting_name.chars().count(), 24);
    assert_eq!(c.widgets.greeting_note, "Enfocado");

    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("widgets.json");
    let mut custom = WinuxConfig::default();
    custom.widgets.clock_enabled = true;
    custom.widgets.clock_style = "analog".to_string();
    custom.widgets.clock_show_seconds = true;
    custom.widgets.monitor_enabled = true;
    custom.widgets.greeting_enabled = true;
    custom.widgets.greeting_name = "Alex".to_string();
    custom.widgets.visualizer_enabled = true;
    custom.widgets.visualizer_style = "bars".to_string();
    custom.widgets.accent_glow = false;
    assert!(custom.widgets.any_enabled());
    save_config(&custom, Some(&path)).expect("save widgets");
    let loaded = load_config(Some(&path));
    assert_eq!(loaded, custom);
}

#[test]
fn v2_6_desktop_morph_fullscreen_and_winuxfetch_merge_defaults_and_roundtrip() {
    let def = WinuxConfig::default();
    assert!(def.top_bar.hide_on_fullscreen);
    assert!(def.top_bar.desktop_clock_morph);
    assert!(def.linux_details.winuxfetch_merge_topbar);

    // Pre-2.6 JSON missing the new fields inherits true defaults cleanly.
    let pre_26 = json!({
        "top_bar": { "enabled": true, "style": "islands" },
        "linux_details": { "winuxfetch_enabled": true }
    });
    let parsed = WinuxConfig::from_json_value(&pre_26);
    assert!(parsed.top_bar.hide_on_fullscreen);
    assert!(parsed.top_bar.desktop_clock_morph);
    assert!(parsed.linux_details.winuxfetch_merge_topbar);

    // Explicit false values persist across save/load roundtrip.
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("v26_flags.json");
    let mut custom = WinuxConfig::default();
    custom.top_bar.hide_on_fullscreen = false;
    custom.top_bar.desktop_clock_morph = false;
    custom.linux_details.winuxfetch_merge_topbar = false;
    save_config(&custom, Some(&path)).expect("save");
    let loaded = load_config(Some(&path));
    assert!(!loaded.top_bar.hide_on_fullscreen);
    assert!(!loaded.top_bar.desktop_clock_morph);
    assert!(!loaded.linux_details.winuxfetch_merge_topbar);
    assert_eq!(loaded, custom);
}
