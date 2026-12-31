use crate::config::LinuxDetailsConfig;
use crate::core::math_eval::safe_eval_math;
use crate::platform::{AppEntry, PlatformBackend};
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::motion::{PerfTier, UiQualityMode};
use crate::ui::theme::{
    hex_to_color32, surface_fill_for_mode, with_alpha, BORDER_CONTROL, BORDER_SUBTLE,
    GLASS_BORDER, GLASS_BORDER_HOVER, GLASS_CONTROL_FILL, PERF_CARD_FILL, PERF_CONTROL_FILL,
    TEXT_MUTED, TEXT_PRIMARY,
};
use crate::ui::widgets::{build_glass_surface_shapes, GlassSurfaceSpec};
use eframe::egui::epaint::Shape;
use eframe::egui::{
    self, Color32, CornerRadius, Frame, Key, Margin, Sense, Stroke, Vec2, ViewportBuilder,
    ViewportCommand, ViewportId, WindowLevel,
};
use std::process::Command;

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
    (":supernova", "Probar animación Supernova Cósmica (v1.1)", "preview:supernova"),
    (":systemd", "Probar apagado Systemd Linux", "preview:systemd_linux"),
    (":crt", "Probar apagado TV CRT Retro", "preview:crt_tv"),
    (":matrix", "Probar animación Matrix", "preview:matrix_dissolve"),
    (":glitch", "Probar animación Glitch Cyber", "preview:glitch_vortex"),
    (":apagar", "Abrir menú de apagado Winux", "power_menu"),
    (":reiniciar", "Reiniciar con animación", "power:restart"),
    (":bloquear", "Bloquear sesión", "power:lock"),
    (":config", "Abrir Centro de Control Winux", "open_config"),
    (":barra", "Alternar Barra Linux superior", "toggle_topbar"),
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
    pub apps: Vec<AppEntry>,
    last_query: Option<String>,
    last_max_results: usize,
    cached_items: Vec<LauncherItem>,
    last_geom: Option<(f32, f32, f32, f32)>,
    keyboard_nav: bool,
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
        self.keyboard_nav = false;
    }

    pub fn close(&mut self) {
        self.visible = false;
        self.keyboard_nav = false;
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
    ui_mode: UiQualityMode,
) -> Option<String> {
    if !state.visible {
        return None;
    }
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
    let bg_base = hex_to_color32(&cfg.rofi_bg_color);
    let alpha = cfg.rofi_opacity.clamp(120, 255) as u8;
    let modal_fill = with_alpha(bg_base, alpha);
    let perf_fill = with_alpha(
        if cfg.rofi_bg_color.eq_ignore_ascii_case("#101522") {
            PERF_CARD_FILL
        } else {
            bg_base
        },
        alpha.max(220),
    );
    let radius = cfg.rofi_corner_radius.clamp(6, 26) as u8;
    let max_results = cfg.rofi_max_results.clamp(6, 40) as usize;
    let is_quality = ui_mode.is_quality();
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

        let outer = if is_quality {
            Frame::NONE.inner_margin(Margin::same(16))
        } else {
            Frame::new()
                .fill(perf_fill)
                .stroke(Stroke::new(1.0, BORDER_CONTROL))
                .corner_radius(CornerRadius::same(radius))
                .inner_margin(Margin::same(16))
        };

        egui::CentralPanel::default()
            .frame(outer)
            .show(ui, |ui| {
                if is_quality {
                    let bg_slot = ui.painter().add(Shape::Noop);
                    let shapes = build_glass_surface_shapes(
                        ui.max_rect().expand(16.0),
                        GlassSurfaceSpec {
                            fill: modal_fill,
                            border: GLASS_BORDER_HOVER,
                            border_width: 1.0,
                            radius,
                            specular_alpha: 205,
                            glow_color: Some(accent),
                            glow_alpha: 28,
                            glow_blur: 0.0,
                        },
                        ui_mode,
                        PerfTier::Full,
                    );
                    ui.painter().set(bg_slot, Shape::Vec(shapes));
                }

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
                            TEXT_MUTED,
                        );
                        let te = egui::TextEdit::singleline(&mut state.query)
                            .hint_text(&cfg.rofi_placeholder)
                            .frame(egui::Frame::NONE)
                            .font(egui::FontId::proportional(14.0))
                            .desired_width(f32::INFINITY);
                        let resp = ui.add(te);
                        if state.request_focus {
                            resp.request_focus();
                            state.request_focus = false;
                        }
                        if resp.changed() {
                            state.selected = 0;
                            state.keyboard_nav = true;
                        }
                    });
                });
                let input_shapes = build_glass_surface_shapes(
                    input_resp.response.rect,
                    GlassSurfaceSpec {
                        fill: surface_fill_for_mode(GLASS_CONTROL_FILL, PERF_CONTROL_FILL, ui_mode),
                        border: surface_fill_for_mode(GLASS_BORDER, BORDER_SUBTLE, ui_mode),
                        border_width: 1.0,
                        radius: (radius.saturating_sub(6)).max(6),
                        specular_alpha: 145,
                        glow_color: None,
                        glow_alpha: 18,
                        glow_blur: 0.0,
                    },
                    ui_mode,
                    PerfTier::Full,
                );
                ui.painter().set(input_slot, Shape::Vec(input_shapes));

                ui.add_space(10.0);

                // Ensure cache matches any query edit from TextEdit above
                let _ = state.items(max_results);
                let selected_idx = state.selected;
                let scroll_selected = state.keyboard_nav;
                let mut new_selected: Option<usize> = None;

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (idx, item) in state.cached_items.iter().enumerate() {
                            let icon = match item.kind {
                                LauncherItemKind::App => Icon::AppGrid,
                                LauncherItemKind::Command => Icon::Effects,
                                LauncherItemKind::Calc => Icon::Calc,
                                LauncherItemKind::Shell => Icon::Terminal,
                            };
                            let selected = idx == selected_idx;
                            let row_frame = Frame::new()
                                .fill(if selected {
                                    with_alpha(accent, 96)
                                } else {
                                    Color32::TRANSPARENT
                                })
                                .corner_radius(CornerRadius::same(9))
                                .inner_margin(Margin::symmetric(10, 8));
                            let resp = row_frame
                                .show(ui, |ui| {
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
                                            if selected { Color32::WHITE } else { accent },
                                        );
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(&item.label).size(13.0).color(
                                                    if selected {
                                                        Color32::WHITE
                                                    } else {
                                                        TEXT_PRIMARY
                                                    },
                                                ),
                                            )
                                            .truncate(),
                                        );
                                        ui.label(
                                            egui::RichText::new(format!("({})", item.sub))
                                                .size(11.0)
                                                .color(if selected {
                                                    Color32::from_rgb(0xe2, 0xe8, 0xf0)
                                                } else {
                                                    TEXT_MUTED
                                                }),
                                        );
                                    });
                                })
                                .response
                                .interact(Sense::click());
                            if selected && scroll_selected {
                                resp.scroll_to_me(Some(egui::Align::Center));
                            }
                            if resp.clicked() && !item.payload.is_empty() {
                                activate_entry = Some(item.clone());
                            } else if resp.hovered() && pointer_moved {
                                new_selected = Some(idx);
                            }
                        }
                    });

                state.keyboard_nav = false;
                if let Some(idx) = new_selected {
                    state.selected = idx;
                }
            });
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
