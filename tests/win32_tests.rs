use std::mem::size_of;
use winux::config::TaskbarConfig;
use winux::core::hotkeys::{parse_hotkey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT};
use winux::core::math_eval::safe_eval_math;
use winux::platform::simulated_backend::SimulatedBackend;
use winux::platform::win32_types::{
    hex_to_colorref, rgba_to_abgr_u32, AccentPolicy, AppBarData, WinRect,
    WindowCompositionAttribData,
};
use winux::platform::{PlatformBackend, PowerAction};
use winux::ui::rofi_launcher::query_items;

#[test]
fn win32_struct_layouts_and_color_encoding() {
    assert_eq!(size_of::<AccentPolicy>(), 16);
    assert_eq!(size_of::<WinRect>(), 16);
    assert!(size_of::<WindowCompositionAttribData>() >= 16);
    assert!(size_of::<AppBarData>() >= 32);

    assert_eq!(rgba_to_abgr_u32("#FF0080", 0xAA).unwrap(), 0xAA80_00FF);
    assert_eq!(rgba_to_abgr_u32("#112233", 0).unwrap(), 0x0033_2211);
    assert_eq!(rgba_to_abgr_u32("#112233", 255).unwrap(), 0xFF33_2211);
    assert_eq!(hex_to_colorref("#7c5cff").unwrap(), 0x00FF_5C7C);
    assert_eq!(hex_to_colorref("#00FF00").unwrap(), 0x0000_FF00);
    assert!(hex_to_colorref("bad").is_err());
}

#[test]
fn hotkey_parser_cases() {
    let (mods, vk) = parse_hotkey("Ctrl+Alt+P").expect("Ctrl+Alt+P");
    assert_eq!(mods, MOD_NOREPEAT | MOD_CONTROL | MOD_ALT);
    assert_eq!(vk, b'P' as u32);

    let (mods2, vk2) = parse_hotkey("Alt+Space").expect("Alt+Space");
    assert_eq!(mods2, MOD_NOREPEAT | MOD_ALT);
    assert_eq!(vk2, 0x20);

    assert!(parse_hotkey("Ctrl+Alt").is_err());
    assert!(parse_hotkey("Ctrl+UnknownKey").is_err());
    assert!(parse_hotkey("").is_err());
}

#[test]
fn rofi_safe_calculator_and_queries() {
    assert_eq!(safe_eval_math("6 * 7").as_deref(), Some("42"));
    assert_eq!(safe_eval_math("(10 + 5) / 3").as_deref(), Some("5"));
    assert_eq!(safe_eval_math("2 ** 8").as_deref(), Some("256"));
    assert_eq!(safe_eval_math("2 ^ 5").as_deref(), Some("32"));
    assert_eq!(safe_eval_math("__import__('os').system('ls')"), None);
    assert_eq!(safe_eval_math("2 ** 999999"), None);
    assert_eq!(safe_eval_math("1 / 0"), None);

    let backend = SimulatedBackend::new();
    let apps = backend.list_installed_apps();

    let calc = query_items("= 12 * 4", &apps);
    assert!(!calc.is_empty() && calc[0].label.contains("48"));

    let bh = query_items(":agujero", &apps);
    assert!(!bh.is_empty() && bh[0].payload == "preview:black_hole");

    let sn = query_items(":supernova", &apps);
    assert!(!sn.is_empty() && sn[0].payload == "preview:supernova");

    let term = query_items("term", &apps);
    assert!(term.iter().any(|a| a.label.contains("Terminal")));
}

#[test]
fn simulated_backend_lifecycle() {
    let backend = SimulatedBackend::new();
    assert!(!backend.is_windows());

    backend.apply_taskbar_style(&TaskbarConfig::default(), false);
    assert!(backend.snapshot().last_taskbar_config.is_some());

    let keys = backend.apply_taskbar_registry(&TaskbarConfig::default());
    assert!(keys.iter().any(|k| k == "TaskbarAl"));

    backend.apply_hyprland_borders(true, "#7c5cff", "#2a2f45", "round");
    assert!(backend.snapshot().borders_enabled);

    backend.apply_picom_opacity(true, 88);
    assert!(backend.snapshot().picom_enabled);
    assert_eq!(backend.snapshot().inactive_opacity_percent, 88);

    assert!(backend.tile_foreground_window("left", 12, 34));
    assert_eq!(backend.snapshot().last_tiled_direction, "left");

    backend.execute_power_action(PowerAction::Preview);
    assert_eq!(backend.snapshot().power_actions, vec![PowerAction::Preview]);

    backend.restore_taskbar();
    backend.restore_window_effects();
    let snap = backend.snapshot();
    assert_eq!(snap.restored_taskbar_count, 1);
    assert_eq!(snap.restored_effects_count, 1);
    assert!(!snap.borders_enabled);
    assert!(!snap.picom_enabled);
}

#[test]
fn floating_dock_constants_and_dynamic_expand_predicate() {
    use winux::platform::win32_types::{
        should_apply_floating_dock, DWMNCRP_DISABLED, DWMWA_NCRENDERING_POLICY, SWP_FRAMECHANGED,
    };

    assert_eq!(DWMWA_NCRENDERING_POLICY, 2);
    assert_eq!(DWMNCRP_DISABLED, 1);
    assert_eq!(SWP_FRAMECHANGED, 0x0020);

    let mut cfg = TaskbarConfig {
        enabled: true,
        floating_dock: true,
        dynamic_on_maximize: true,
        dock_margin_percent: 12,
        dock_corner_radius: 12,
        ..Default::default()
    };

    assert!(should_apply_floating_dock(&cfg, false));
    assert!(!should_apply_floating_dock(&cfg, true));

    cfg.dynamic_on_maximize = false;
    assert!(should_apply_floating_dock(&cfg, true));

    cfg.floating_dock = false;
    assert!(!should_apply_floating_dock(&cfg, false));

    cfg.floating_dock = true;
    cfg.enabled = false;
    assert!(!should_apply_floating_dock(&cfg, false));

    cfg.enabled = true;
    cfg.dock_margin_percent = 0;
    cfg.dock_corner_radius = 0;
    assert!(!should_apply_floating_dock(&cfg, false));
}
