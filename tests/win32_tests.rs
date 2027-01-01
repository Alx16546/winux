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

    let iris = query_items(":iris", &apps);
    assert!(!iris.is_empty() && iris[0].payload == "preview:minimal_iris");

    let arcade = query_items(":arcade", &apps);
    assert!(!arcade.is_empty() && arcade[0].payload == "preview:retro_arcade");

    let scope = query_items(":osciloscopio", &apps);
    assert!(!scope.is_empty() && scope[0].payload == "preview:retro_scope");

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

#[test]
fn appbar_workarea_adaptation_and_tiling_geometry() {
    use winux::config::TopBarConfig;
    use winux::platform::win32_types::{
        adapt_window_rect_for_workarea, clamp_appbar_rect_after_query,
        compute_appbar_reserved_height, compute_tile_rect,
    };

    let mut bar = TopBarConfig {
        style: "floating_pill".to_string(),
        height: 34,
        margin_y: 6,
        ..Default::default()
    };
    assert_eq!(compute_appbar_reserved_height(&bar, 1.0), 44);
    assert_eq!(compute_appbar_reserved_height(&bar, 1.5), 66);
    bar.style = "full_bar".to_string();
    assert_eq!(compute_appbar_reserved_height(&bar, 1.0), 34);

    // ABM_QUERYPOS -> ABM_SETPOS re-clamp preserves exact requested thickness.
    let top_q = WinRect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1032,
    };
    let top_final = clamp_appbar_rect_after_query(top_q, "top", 44);
    assert_eq!(top_final.top, 0);
    assert_eq!(top_final.bottom, 44);

    let bot_q = WinRect {
        left: 0,
        top: 100,
        right: 1920,
        bottom: 1040,
    };
    let bot_final = clamp_appbar_rect_after_query(bot_q, "bottom", 44);
    assert_eq!(bot_final.bottom, 1040);
    assert_eq!(bot_final.top, 996);

    // Normal window adaptation only moves overlapping windows.
    let work = WinRect {
        left: 0,
        top: 44,
        right: 1920,
        bottom: 1032,
    };
    let ok_win = WinRect {
        left: 100,
        top: 80,
        right: 900,
        bottom: 700,
    };
    assert_eq!(
        adapt_window_rect_for_workarea(ok_win, work, "top", 240, 160),
        None
    );

    let overlap_top = WinRect {
        left: 100,
        top: 10,
        right: 900,
        bottom: 610,
    };
    let adapted_top =
        adapt_window_rect_for_workarea(overlap_top, work, "top", 240, 160).expect("must shift");
    assert_eq!(adapted_top.top, 44);
    assert_eq!(adapted_top.bottom, 644);
    assert_eq!(adapted_top.left, 100);
    assert_eq!(adapted_top.right, 900);

    let taller = WinRect {
        left: 0,
        top: 0,
        right: 800,
        bottom: 1100,
    };
    let adapted_tall =
        adapt_window_rect_for_workarea(taller, work, "top", 240, 160).expect("must shrink");
    assert_eq!(adapted_tall.top, 44);
    assert_eq!(adapted_tall.bottom, 1032);

    let overlap_bot = WinRect {
        left: 50,
        top: 600,
        right: 850,
        bottom: 1070,
    };
    let adapted_bot =
        adapt_window_rect_for_workarea(overlap_bot, work, "bottom", 240, 160).expect("must lift");
    assert_eq!(adapted_bot.bottom, 1032);
    assert_eq!(adapted_bot.top, 562);

    // Tiling respects both top and bottom bar insets + inner/outer gaps + top half fix.
    let raw_work = WinRect {
        left: 0,
        top: 0,
        right: 1200,
        bottom: 800,
    };
    let up_top = compute_tile_rect(raw_work, "up", 10, 16, "top", 40).expect("up tile");
    assert_eq!(up_top.top, 56);
    assert!(up_top.bottom < 450, "up should tile top half, not full height");

    let down_bot = compute_tile_rect(raw_work, "down", 10, 16, "bottom", 40).expect("down tile");
    assert_eq!(down_bot.bottom, 744);

    let q4 = compute_tile_rect(raw_work, "q4", 10, 16, "top", 40).expect("q4 tile");
    assert!(q4.left > 550 && q4.top > 380 && q4.right == 1184 && q4.bottom == 784);
}

#[test]
fn math_eval_zero_rofi_limit_and_extended_simulated_backend() {
    use winux::platform::{HyprlandStyleOptions, PicomStyleOptions};
    use winux::ui::rofi_launcher::query_items_limited;

    assert_eq!(safe_eval_math("-0.0000001").as_deref(), Some("0"));
    assert_eq!(safe_eval_math("-1e-9").as_deref(), None); // scientific notation not tokenized

    let backend = SimulatedBackend::new();
    let apps = backend.list_installed_apps();
    assert!(query_items_limited("", &apps, 6).len() <= 6);

    backend.apply_hyprland_style(&HyprlandStyleOptions {
        enabled: true,
        active_color: "#00f0ff",
        inactive_color: "#11111b",
        corners: "round_small",
        hide_inactive_border: true,
        exclude_maximized: true,
        titlebar_enabled: true,
        titlebar_color: "#0c1020",
    });
    backend.apply_picom_style(&PicomStyleOptions {
        enabled: true,
        inactive_opacity_percent: 84,
        active_opacity_percent: 96,
        exclude_maximized: true,
    });
    backend.adapt_windows_to_workarea("top", 44);
    assert!(backend.tile_foreground_window_ex("q2", 10, 18, "bottom", 38));

    let snap = backend.snapshot();
    assert!(snap.hide_inactive_border);
    assert!(snap.titlebar_enabled);
    assert_eq!(snap.active_opacity_percent, 96);
    assert_eq!(snap.last_adapted_workarea, Some(("top".to_string(), 44)));
    assert_eq!(snap.last_tile_outer_gap, 18);
    assert_eq!(snap.last_tile_bar_edge, "bottom");
}

#[test]
fn top_bar_rect_stays_strictly_inside_appbar_and_pins_simulated() {
    use winux::config::TopBarConfig;
    use winux::platform::win32_types::compute_top_bar_rect_in_appbar;

    let top_appbar = WinRect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 44,
    };
    let bot_appbar = WinRect {
        left: 0,
        top: 1036,
        right: 1920,
        bottom: 1080,
    };

    for &ppp in &[1.0f32, 1.5] {
        // full_bar always occupies the exact approved appbar strip on both edges.
        let full_top = TopBarConfig {
            style: "full_bar".to_string(),
            position: "top".to_string(),
            height: 34,
            margin_x: 12,
            margin_y: 6,
            ..Default::default()
        };
        assert_eq!(compute_top_bar_rect_in_appbar(top_appbar, &full_top, ppp), top_appbar);

        let full_bot = TopBarConfig {
            position: "bottom".to_string(),
            ..full_top.clone()
        };
        assert_eq!(compute_top_bar_rect_in_appbar(bot_appbar, &full_bot, ppp), bot_appbar);

        // floating_pill stays strictly inside the reserved appbar rect at 100% and 150% DPI.
        let pill_top = TopBarConfig {
            style: "floating_pill".to_string(),
            position: "top".to_string(),
            height: 34,
            margin_x: 12,
            margin_y: 6,
            ..Default::default()
        };
        let rect_top = compute_top_bar_rect_in_appbar(top_appbar, &pill_top, ppp);
        assert!(rect_top.left >= top_appbar.left && rect_top.right <= top_appbar.right);
        assert!(rect_top.top >= top_appbar.top && rect_top.bottom <= top_appbar.bottom);
        assert!(rect_top.right > rect_top.left && rect_top.bottom > rect_top.top);

        let pill_bot = TopBarConfig {
            position: "bottom".to_string(),
            ..pill_top.clone()
        };
        let rect_bot = compute_top_bar_rect_in_appbar(bot_appbar, &pill_bot, ppp);
        assert!(rect_bot.left >= bot_appbar.left && rect_bot.right <= bot_appbar.right);
        assert!(rect_bot.top >= bot_appbar.top && rect_bot.bottom <= bot_appbar.bottom);
        assert!(rect_bot.right > rect_bot.left && rect_bot.bottom > rect_bot.top);
    }

    // Simulated backend returns clamped appbar rect and records pinned window coordinates.
    let backend = SimulatedBackend::new();
    let approved = backend
        .register_appbar_ex(42, "top", 44)
        .expect("register_appbar_ex must return approved rect");
    assert_eq!(
        approved,
        WinRect {
            left: 0,
            top: 0,
            right: 1280,
            bottom: 44,
        }
    );
    let pill = TopBarConfig {
        style: "floating_pill".to_string(),
        position: "top".to_string(),
        height: 34,
        margin_x: 10,
        margin_y: 5,
        ..Default::default()
    };
    let bar_rc = compute_top_bar_rect_in_appbar(approved, &pill, 1.0);
    assert!(backend.pin_window_rect(42, bar_rc));
    let snap = backend.snapshot();
    assert_eq!(snap.pinned_window_rects, vec![(42, bar_rc)]);
}

#[test]
fn shell_skip_and_active_overlay_class_filters() {
    use winux::platform::win32_types::{is_active_shell_overlay_class, is_shell_skip_class};

    for cls in [
        "#32768",
        "NotifyIconOverflowWindow",
        "TopLevelWindowForOverflowXamlIsland",
        "XamlExplorerHostIslandWindow_WASDK",
        "Xaml_WindowedPopupClass",
        "tray_icon_app",
        "ApplicationManager_DesktopShellWindow",
        "Shell_TrayWnd",
        "Shell_SecondaryTrayWnd",
        "Windows.UI.Core.CoreWindow",
        "Shell_InputSwitchTopLevelWindow",
        "PopupHost",
        "MenuSite",
    ] {
        assert!(is_shell_skip_class(cls), "expected skip class for {cls}");
        assert!(
            is_active_shell_overlay_class(cls),
            "expected active overlay class for {cls}"
        );
    }

    for desktop_cls in [
        "Progman",
        "WorkerW",
        "DV2ControlHost",
        "MultitaskingViewFrame",
        "TaskListThumbnailWnd",
        "ForegroundStaging",
    ] {
        assert!(
            is_shell_skip_class(desktop_cls),
            "expected skip class for {desktop_cls}"
        );
        assert!(
            !is_active_shell_overlay_class(desktop_cls),
            "desktop/background class {desktop_cls} must not pause enforcement"
        );
    }

    for app_cls in ["Chrome_WidgetWin_1", "Notepad", "CabinetWClass", ""] {
        assert!(
            !is_shell_skip_class(app_cls),
            "normal app class {app_cls} must not be skipped"
        );
        assert!(
            !is_active_shell_overlay_class(app_cls),
            "normal app class {app_cls} must not pause enforcement"
        );
    }
}

#[test]
fn winux_window_title_filter_and_frameless_chrome_simulated() {
    use winux::platform::win32_types::is_winux_window_title;

    for t in [
        "Winux Top Bar",
        "Winux Desktop Clock",
        "WinuxFetch HUD",
        "Winux Rofi",
        "Winux Power Menu",
        "Winux Shutdown FX",
        "Winux Widget: Clock",
        "Winux Widget: Visualizer",
        "Winux alpha 2.6.0 — Centro de Control",
    ] {
        assert!(is_winux_window_title(t), "expected Winux title match for {t}");
    }
    for other in ["Notepad", "Visual Studio Code", "Winux Helper Ext", ""] {
        assert!(
            !is_winux_window_title(other),
            "non-Winux title {other:?} must not be filtered"
        );
    }

    let backend = SimulatedBackend::new();
    assert!(!backend.strip_frameless_window_chrome(0));
    assert!(backend.strip_frameless_window_chrome(101));
    assert!(backend.strip_frameless_window_chrome(101));
    assert!(backend.strip_frameless_window_chrome(202));
    assert_eq!(backend.snapshot().stripped_chrome_hwnds, vec![101, 202]);
}

#[test]
fn desktop_widget_layout_all_anchors_clearance_and_stacking() {
    use winux::config::VALID_WIDGET_POSITIONS;
    use winux::ui::desktop_widgets::compute_widget_rect;

    let screen = (1280.0, 720.0);
    let size = (240.0, 110.0);
    for &pos in VALID_WIDGET_POSITIONS {
        let (x, y, w, h) = compute_widget_rect(pos, size, screen, 18.0, 48.0, 54.0, 0.0);
        assert_eq!((w, h), size);
        assert!(x >= 8.0 && x + w <= screen.0 - 7.9, "x out of bounds for {pos}: {x}");
        assert!(y >= 8.0 && y + h <= screen.1 - 7.9, "y out of bounds for {pos}: {y}");
        if pos.starts_with("top_") {
            assert!(y >= 48.0, "{pos} must respect top bar clearance, got {y}");
        }
        if pos.starts_with("bottom_") {
            assert!(
                y + h <= screen.1 - 54.0 + 0.5,
                "{pos} must respect bottom clearance, got {}",
                y + h
            );
        }
    }

    // Stacking at top_right pushes second widget downward without overlap.
    let first_tr = compute_widget_rect("top_right", size, screen, 18.0, 48.0, 54.0, 0.0);
    let second_tr =
        compute_widget_rect("top_right", size, screen, 18.0, 48.0, 54.0, first_tr.3 + 12.0);
    assert!(second_tr.1 >= first_tr.1 + first_tr.3 + 11.9);

    // Stacking at bottom_right pushes second widget upward without overlap.
    let first_br = compute_widget_rect("bottom_right", size, screen, 18.0, 48.0, 54.0, 0.0);
    let second_br =
        compute_widget_rect("bottom_right", size, screen, 18.0, 48.0, 54.0, first_br.3 + 12.0);
    assert!(second_br.1 + second_br.3 <= first_br.1 - 11.9);
}

#[test]
fn fullscreen_detector_and_desktop_shell_state_simulated() {
    use winux::platform::win32_types::{is_window_fullscreen_on_monitor, DesktopShellState};

    let mon = WinRect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };

    // Borderless fullscreen game or video (unzoomed, full monitor) -> true
    assert!(is_window_fullscreen_on_monitor(mon, mon, false, false));
    assert!(is_window_fullscreen_on_monitor(mon, mon, false, true));

    // F11 browser / player (zoomed, caption stripped, full monitor) -> true
    assert!(is_window_fullscreen_on_monitor(mon, mon, true, false));

    // Normal maximized desktop window with caption (even if taskbar hidden) -> false
    assert!(!is_window_fullscreen_on_monitor(mon, mon, true, true));

    // Normal maximized window respecting AppBar & taskbar -> false
    let work_max = WinRect {
        left: 0,
        top: 44,
        right: 1920,
        bottom: 1032,
    };
    assert!(!is_window_fullscreen_on_monitor(work_max, mon, true, true));
    assert!(!is_window_fullscreen_on_monitor(work_max, mon, false, false));

    // Normal floating window -> false
    let floating = WinRect {
        left: 120,
        top: 90,
        right: 1120,
        bottom: 790,
    };
    assert!(!is_window_fullscreen_on_monitor(floating, mon, false, true));

    // SimulatedBackend shell state and visibility/topmost tracking
    let backend = SimulatedBackend::new();
    assert_eq!(backend.query_desktop_shell_state(), DesktopShellState::default());

    let empty = DesktopShellState {
        is_desktop_empty: true,
        has_fullscreen_app: false,
    };
    backend.set_desktop_shell_state(empty);
    assert_eq!(backend.query_desktop_shell_state(), empty);

    assert!(backend.set_window_visible(42, false));
    assert!(backend.set_window_visible(42, true));
    assert!(backend.ensure_window_topmost(42));
    assert!(backend.raise_window_non_activating(99));

    let snap = backend.snapshot();
    assert_eq!(snap.window_visibility_log, vec![(42, false), (42, true)]);
    assert_eq!(snap.topmost_enforced_hwnds, vec![42]);
    assert_eq!(snap.raised_hwnds, vec![99]);
}
