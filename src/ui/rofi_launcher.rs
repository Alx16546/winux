use crate::config::LinuxDetailsConfig;
use crate::core::math_eval::safe_eval_math;
use crate::platform::{AppEntry, PlatformBackend};
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::motion::{ease_out_expo, MotionEngine, PerfTier, SpringSpec};
use crate::ui::theme::{
    contrast_text_on, hex_to_color32, is_light_color, multiply_alpha, with_alpha, ThemeMode,
    ThemePalette,
};
use crate::ui::widgets::{build_themed_glass_shapes, GlassSurfaceSpec};
use eframe::egui::epaint::{RectShape, Shape};
use eframe::egui::{
    self, Color32, CornerRadius, Frame, Key, Margin, Rect, Sense, Stroke, StrokeKind, Vec2,
    ViewportBuilder, ViewportCommand, ViewportId, WindowLevel,
};
use std::process::Command;
use std::time::Instant;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LauncherItemKind {
    App,
    Command,
    Calc,
    Shell,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LauncherItem {
    pub kind: LauncherItemKind,
    pub label: String,
    pub sub: String,
    pub payload: String,
}

pub const BUILTIN_COMMANDS: &[(&str, &str, &str)] = &[
    (":agujero", "Probar animación Agujero Negro", "preview:black_hole"),
    (":supernova", "Probar animación Supernova Cósmica", "preview:supernova"),
    (":iris", "Probar animación Iris Minimalista", "preview:minimal_iris"),
    (":arcade", "Probar animación Retro Arcade Vector", "preview:retro_arcade"),
    (":osciloscopio", "Probar animación Osciloscopio Vectorial", "preview:retro_scope"),
    (":systemd", "Probar apagado Systemd Linux", "preview:systemd_linux"),
    (":crt", "Probar apagado TV CRT Retro", "preview:crt_tv"),
    (":matrix", "Probar animación Matrix", "preview:matrix_dissolve"),
    (":glitch", "Probar animación Glitch Cyber", "preview:glitch_vortex"),
    (":apagar", "Abrir menú de apagado Winux", "power_menu"),
    (":reiniciar", "Reiniciar con animación", "power:restart"),
    (":bloquear", "Bloquear sesión", "power:lock"),
    (":config", "Abrir Centro de Control Winux", "open_config"),
    (":barra", "Alternar Barra Linux superior", "toggle_topbar"),
    (":widgets", "Alternar widgets estéticos de escritorio", "toggle_widgets"),
    (":restaurar", "Restaurar barra original de Windows", "restore_taskbar"),
];

pub fn fuzzy_match(query: &str, text: &str) -> bool {
    let q = query.to_ascii_lowercase();
    let t = text.to_ascii_lowercase();
    if t.contains(&q) {
        return true;
    }
    let mut chars = t.chars();
    for qc in q.chars() {
        if !chars.any(|tc| tc == qc) {
            return false;
        }
    }
    true
}

pub fn query_items(text: &str, apps: &[AppEntry]) -> Vec<LauncherItem> {
    query_items_limited(text, apps, 28)
}

pub fn query_items_limited(text: &str, apps: &[AppEntry], max_results: usize) -> Vec<LauncherItem> {
    let raw = text.trim();
    let mut items = Vec::new();
    let limit = max_results.clamp(1, 100);

    if let Some(expr_raw) = raw.strip_prefix('=') {
        let expr = expr_raw.trim();
        if let Some(result) = safe_eval_math(expr) {
            items.push(LauncherItem {
                kind: LauncherItemKind::Calc,
                label: format!("= {result}"),
                sub: format!("Resultado de {expr} (Enter para copiar)"),
                payload: result,
            });
        } else {
            items.push(LauncherItem {
                kind: LauncherItemKind::Calc,
                label: "Calculadora rápida".to_string(),
                sub: "Escribe una operación como = 12 * 8".to_string(),
                payload: String::new(),
            });
        }
        return items;
    }

    if let Some(cmd_raw) = raw.strip_prefix('>') {
        let cmd = cmd_raw.trim();
        if !cmd.is_empty() {
            items.push(LauncherItem {
                kind: LauncherItemKind::Shell,
                label: format!("Ejecutar: {cmd}"),
                sub: "Lanzar comando en consola".to_string(),
                payload: cmd.to_string(),
            });
        } else {
            items.push(LauncherItem {
                kind: LauncherItemKind::Shell,
                label: "Ejecutar comando".to_string(),
                sub: "Ejemplo: > ping 1.1.1.1".to_string(),
                payload: String::new(),
            });
        }
        return items;
    }

    if raw.is_empty() || raw.starts_with(':') {
        let ql = raw.to_ascii_lowercase();
        let ql_trimmed = ql.trim_start_matches(':');
        for &(cmd, desc, payload) in BUILTIN_COMMANDS {
            if raw.is_empty()
                || cmd.to_ascii_lowercase().contains(&ql)
                || desc.to_ascii_lowercase().contains(ql_trimmed)
            {
                items.push(LauncherItem {
                    kind: LauncherItemKind::Command,
                    label: format!("{cmd}   —   {desc}"),
                    sub: "Comando Winux".to_string(),
                    payload: payload.to_string(),
                });
            }
        }
        if raw.starts_with(':') {
            items.truncate(limit);
            return items;
        }
    }

    for app in apps {
        if raw.is_empty() || fuzzy_match(raw, &format!("{} {}", app.name, app.category)) {
            items.push(LauncherItem {
                kind: LauncherItemKind::App,
                label: app.name.clone(),
                sub: app.category.clone(),
                payload: app.target.clone(),
            });
        }
    }

    items.truncate(limit);
    items
}

pub fn viewport_id() -> ViewportId {
    ViewportId::from_hash_of("winux_rofi_launcher")
}

#[derive(Default)]
pub struct RofiState {
    pub visible: bool,
    pub query: String,
    pub selected: usize,
    pub request_focus: bool,
    had_focus: bool,
    pub apps: Vec<AppEntry>,
    last_query: Option<String>,
    last_max_results: usize,
    cached_items: Vec<LauncherItem>,
    last_geom: Option<(f32, f32, f32, f32)>,
    keyboard_nav: bool,
    opened_at: Option<Instant>,
    motion: MotionEngine,
}

impl RofiState {
    pub fn open(&mut self, backend: &dyn PlatformBackend) {
        self.apps = backend.list_installed_apps();
        self.query.clear();
        self.last_query = None;
        self.cached_items.clear();
        self.selected = 0;
        self.visible = true;
        self.request_focus = true;
        self.had_focus = false;
        self.keyboard_nav = false;
        self.opened_at = Some(Instant::now());
        self.motion.reset_spring(egui::Id::unique("winux_rofi_sel_y"), 0.0);
        self.motion.mark_active();
    }

    pub fn close(&mut self) {
        self.visible = false;
        self.had_focus = false;
        self.keyboard_nav = false;
        self.opened_at = None;
    }

    fn items(&mut self, max_results: usize) -> &[LauncherItem] {
        let clamped = max_results.clamp(6, 40);
        if self.last_query.as_deref() != Some(self.query.as_str())
            || self.last_max_results != clamped
        {
            self.cached_items = query_items_limited(&self.query, &self.apps, clamped);
            self.last_query = Some(self.query.clone());
            self.last_max_results = clamped;
        }
        &self.cached_items
    }
}

#[allow(clippy::too_many_arguments)]
pub fn show_rofi(
    ctx: &egui::Context,
    state: &mut RofiState,
    cfg: &LinuxDetailsConfig,
    backend: &dyn PlatformBackend,
    global_accent_hex: &str,
    screen_size: (f32, f32),
    theme_mode: ThemeMode,
) -> Option<String> {
    if !state.visible {
        return None;
    }
    if state.opened_at.is_none() {
        state.opened_at = Some(Instant::now());
    }
    let elapsed = state
        .opened_at
        .map(|ts| ts.elapsed().as_secs_f32())
        .unwrap_or(1.0);
    let pop_t = ease_out_expo((elapsed / 0.22).clamp(0.0, 1.0));

    let desired_w = cfg.rofi_width.clamp(380, 820) as f32;
    let w = (screen_size.0 - 48.0).clamp(340.0, desired_w);
    let h = (screen_size.1 - 80.0).clamp(260.0, 440.0);
    let x = ((screen_size.0.max(w) - w) * 0.5).max(0.0);
    let y = (screen_size.1.max(h) * 0.20).max(20.0);
    let geom = (x, y, w, h);

    let builder = ViewportBuilder::default()
        .with_title("Winux Rofi")
        .with_decorations(false)
        .with_transparent(true)
        .with_taskbar(false)
        .with_resizable(false)
        .with_window_level(WindowLevel::AlwaysOnTop)
        .with_position([x, y])
        .with_inner_size([w, h]);

    let accent_hex = if cfg.rofi_use_custom_accent {
        cfg.rofi_accent_color.as_str()
    } else {
        global_accent_hex
    };
    let accent = hex_to_color32(accent_hex);
    let bg_base = if theme_mode.is_light() && cfg.rofi_bg_color.eq_ignore_ascii_case("#101522") {
        Color32::from_rgb(0xf6, 0xf8, 0xfd)
    } else {
        hex_to_color32(&cfg.rofi_bg_color)
    };
    let light_rofi = is_light_color(bg_base);
    let eff_theme = if light_rofi {
        ThemeMode::Light
    } else {
        ThemeMode::Dark
    };
    let pal = ThemePalette::for_mode(eff_theme);
    let alpha = cfg.rofi_opacity.clamp(120, 255) as u8;
    let modal_fill = multiply_alpha(with_alpha(bg_base, alpha), pop_t);
    let radius = cfg.rofi_corner_radius.clamp(6, 26) as u8;
    let max_results = cfg.rofi_max_results.clamp(6, 40) as usize;
    let mut triggered_cmd: Option<String> = None;
    let mut activate_entry: Option<LauncherItem> = None;
    let mut close_now = false;

    ctx.show_viewport_immediate(viewport_id(), builder, |ui, _class| {
        let geom_changed = state.last_geom.is_none_or(|prev| {
            (prev.0 - geom.0).abs() > 0.5
                || (prev.1 - geom.1).abs() > 0.5
                || (prev.2 - geom.2).abs() > 0.5
                || (prev.3 - geom.3).abs() > 0.5
        });
        if geom_changed {
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::OuterPosition(egui::pos2(x, y)));
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(w, h)));
            state.last_geom = Some(geom);
        }

        if ui.input(|i| i.key_pressed(Key::Escape)) {
            close_now = true;
            return;
        }

        let is_focused = ui.input(|i| i.viewport().focused);
        if is_focused == Some(true) {
            state.had_focus = true;
        } else if state.had_focus && elapsed > 0.25 && is_focused == Some(false) {
            close_now = true;
            return;
        }

        state.motion.set_theme_mode(eff_theme);
        state.motion.begin_frame(ui.ctx());
        if elapsed < 0.24 {
            state.motion.mark_active();
        }

        let item_count = state.items(max_results).len();
        if item_count > 0 && state.selected >= item_count {
            state.selected = item_count - 1;
        }

        if ui.input(|i| i.key_pressed(Key::ArrowDown)) && state.selected + 1 < item_count {
            state.selected += 1;
            state.keyboard_nav = true;
        }
        if ui.input(|i| i.key_pressed(Key::ArrowUp)) && state.selected > 0 {
            state.selected -= 1;
            state.keyboard_nav = true;
        }
        let pointer_moved = ui.input(|i| i.pointer.delta().length_sq() > 0.1);
        let selected = state.selected;
        if ui.input(|i| i.key_pressed(Key::Enter))
            && let Some(item) = state.items(max_results).get(selected)
            && !item.payload.is_empty()
        {
            activate_entry = Some(item.clone());
        }

        let outer = Frame::NONE.inner_margin(Margin::same(16));
        egui::CentralPanel::default()
            .frame(outer)
            .show(ui, |ui| {
                ui.set_opacity(pop_t);
                let pop_scale = 0.94 + 0.06 * pop_t;
                let pop_y = (1.0 - pop_t) * -10.0;
                let bg_slot = ui.painter().add(Shape::Noop);
                let shapes = build_themed_glass_shapes(
                    ui.max_rect()
                        .expand(16.0)
                        .translate(Vec2::new(0.0, pop_y))
                        .scale_from_center(pop_scale),
                    GlassSurfaceSpec {
                        fill: modal_fill,
                        border: multiply_alpha(pal.border_hover, pop_t),
                        border_width: 1.0,
                        radius,
                        specular_alpha: (125.0 * pop_t).round() as u8,
                        glow_color: None,
                        glow_alpha: (14.0 * pop_t).round() as u8,
                        glow_blur: 0.0,
                    },
                    eff_theme,
                    PerfTier::Full,
                );
                ui.painter().set(bg_slot, Shape::Vec(shapes));

                let input_slot = ui.painter().add(Shape::Noop);
                let input_frame = Frame::NONE.inner_margin(Margin::symmetric(12, 8));
                let input_resp = input_frame.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (icon_box, _) =
                            ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                        paint_icon(
                            ui.painter(),
                            Icon::Launcher,
                            icon_box.center(),
                            14.5,
                            pal.text_muted,
                        );
                        let te = egui::TextEdit::singleline(&mut state.query)
                            .hint_text(&cfg.rofi_placeholder)
                            .text_color(pal.text_primary)
                            .frame(egui::Frame::NONE)
                            .font(egui::FontId::proportional(14.0))
                            .desired_width(f32::INFINITY);
                        let resp = ui.add(te);
                        if state.request_focus {
                            ui.ctx().send_viewport_cmd(ViewportCommand::Focus);
                            resp.request_focus();
                            state.request_focus = false;
                        }
                        if resp.changed() {
                            state.selected = 0;
                            state.keyboard_nav = true;
                        }
                    });
                });
                let input_shapes = build_themed_glass_shapes(
                    input_resp.response.rect,
                    GlassSurfaceSpec {
                        fill: pal.control_fill,
                        border: pal.border,
                        border_width: 1.0,
                        radius: (radius.saturating_sub(5)).max(11),
                        specular_alpha: 90,
                        glow_color: None,
                        glow_alpha: 10,
                        glow_blur: 0.0,
                    },
                    eff_theme,
                    PerfTier::Full,
                );
                ui.painter().set(input_slot, Shape::Vec(input_shapes));

                ui.add_space(10.0);

                let _ = state.items(max_results);
                let selected_idx = state.selected;
                let scroll_selected = state.keyboard_nav;
                let mut new_selected: Option<usize> = None;
                let sel_fg = contrast_text_on(accent);
                let sel_sub_fg = multiply_alpha(sel_fg, 0.80);

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let sel_slot = ui.painter().add(Shape::Noop);
                        let mut sel_rect: Option<Rect> = None;

                        for (idx, item) in state.cached_items.iter().enumerate() {
                            let icon = match item.kind {
                                LauncherItemKind::App => Icon::AppGrid,
                                LauncherItemKind::Command => Icon::Effects,
                                LauncherItemKind::Calc => Icon::Calc,
                                LauncherItemKind::Shell => Icon::Terminal,
                            };
                            let selected = idx == selected_idx;
                            let row_frame = Frame::NONE.inner_margin(Margin::symmetric(10, 8));
                            let inner_resp = row_frame.show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    let (icon_box, _) = ui.allocate_exact_size(
                                        Vec2::splat(18.0),
                                        Sense::hover(),
                                    );
                                    paint_icon(
                                        ui.painter(),
                                        icon,
                                        icon_box.center(),
                                        14.0,
                                        if selected { sel_fg } else { accent },
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(&item.label).size(13.0).color(
                                                if selected {
                                                    sel_fg
                                                } else {
                                                    pal.text_primary
                                                },
                                            ),
                                        )
                                        .truncate(),
                                    );
                                    ui.label(
                                        egui::RichText::new(format!("({})", item.sub))
                                            .size(11.0)
                                            .color(if selected {
                                                sel_sub_fg
                                            } else {
                                                pal.text_muted
                                            }),
                                    );
                                });
                            });
                            let row_rect = inner_resp.response.rect;
                            if selected {
                                sel_rect = Some(row_rect);
                            }
                            let resp = inner_resp.response.interact(Sense::click());
                            if selected && scroll_selected {
                                resp.scroll_to_me(Some(egui::Align::Center));
                            }
                            if resp.clicked() && !item.payload.is_empty() {
                                activate_entry = Some(item.clone());
                            } else if resp.hovered() && pointer_moved {
                                new_selected = Some(idx);
                            }
                        }

                        if let Some(target) = sel_rect {
                            let smooth_y = state.motion.spring_from(
                                egui::Id::unique("winux_rofi_sel_y"),
                                target.top(),
                                target.top(),
                                SpringSpec::FLUID,
                            );
                            let glide_rect = Rect::from_min_size(
                                egui::pos2(target.left(), smooth_y),
                                target.size(),
                            );
                            let sel_fill = if light_rofi {
                                with_alpha(accent, 232)
                            } else {
                                with_alpha(accent, 210)
                            };
                            ui.painter().set(
                                sel_slot,
                                Shape::from(RectShape::new(
                                    glide_rect,
                                    CornerRadius::same(12),
                                    sel_fill,
                                    Stroke::new(
                                        1.0,
                                        with_alpha(
                                            Color32::WHITE,
                                            if light_rofi { 70 } else { 58 },
                                        ),
                                    ),
                                    StrokeKind::Inside,
                                )),
                            );
                        }
                    });

                state.keyboard_nav = false;
                if let Some(idx) = new_selected {
                    state.selected = idx;
                }
            });

        state.motion.end_frame(ui.ctx());
    });

    if close_now {
        state.close();
        return None;
    }

    if let Some(entry) = activate_entry {
        state.close();
        match entry.kind {
            LauncherItemKind::App => {
                backend.launch_app(&entry.payload);
            }
            LauncherItemKind::Command => {
                triggered_cmd = Some(entry.payload);
            }
            LauncherItemKind::Calc => {
                if let Ok(mut cb) = arboard::Clipboard::new() {
                    let _ = cb.set_text(entry.payload);
                }
            }
            LauncherItemKind::Shell => {
                #[cfg(target_os = "windows")]
                let _ = Command::new("cmd").args(["/C", &entry.payload]).spawn();
                #[cfg(not(target_os = "windows"))]
                let _ = Command::new("sh").args(["-c", &entry.payload]).spawn();
            }
        }
    }

    triggered_cmd
}
