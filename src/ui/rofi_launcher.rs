use crate::core::math_eval::safe_eval_math;
use crate::platform::{AppEntry, PlatformBackend};
use crate::ui::theme::{hex_to_color32, with_alpha, TEXT_MUTED, TEXT_PRIMARY};
use eframe::egui::{
    self, Color32, CornerRadius, Frame, Key, Margin, Stroke, ViewportBuilder, ViewportId,
    WindowLevel,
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
    let raw = text.trim();
    let mut items = Vec::new();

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

    items.truncate(28);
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
}

impl RofiState {
    pub fn open(&mut self, backend: &dyn PlatformBackend) {
        self.apps = backend.list_installed_apps();
        self.query.clear();
        self.selected = 0;
        self.visible = true;
        self.request_focus = true;
    }

    pub fn close(&mut self) {
        self.visible = false;
    }
}

pub fn show_rofi(
    ctx: &egui::Context,
    state: &mut RofiState,
    backend: &dyn PlatformBackend,
    accent_hex: &str,
    screen_size: (f32, f32),
) -> Option<String> {
    if !state.visible {
        return None;
    }
    let w = 640.0;
    let h = 420.0;
    let x = ((screen_size.0.max(640.0) - w) * 0.5).max(0.0);
    let y = (screen_size.1.max(480.0) * 0.22).max(20.0);

    let builder = ViewportBuilder::default()
        .with_title("Winux Rofi")
        .with_decorations(false)
        .with_transparent(true)
        .with_taskbar(false)
        .with_resizable(false)
        .with_window_level(WindowLevel::AlwaysOnTop)
        .with_position([x, y])
        .with_inner_size([w, h]);

    let accent = hex_to_color32(accent_hex);
    let mut triggered_cmd: Option<String> = None;
    let mut activate_entry: Option<LauncherItem> = None;
    let mut close_now = false;

    ctx.show_viewport_immediate(viewport_id(), builder, |ui, _class| {
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            close_now = true;
            return;
        }

        let items = query_items(&state.query, &state.apps);
        if !items.is_empty() && state.selected >= items.len() {
            state.selected = items.len() - 1;
        }

        if ui.input(|i| i.key_pressed(Key::ArrowDown)) && state.selected + 1 < items.len() {
            state.selected += 1;
        }
        if ui.input(|i| i.key_pressed(Key::ArrowUp)) && state.selected > 0 {
            state.selected -= 1;
        }
        if ui.input(|i| i.key_pressed(Key::Enter))
            && let Some(item) = items.get(state.selected)
            && !item.payload.is_empty()
        {
            activate_entry = Some(item.clone());
        }

        let outer = Frame::new()
            .fill(Color32::from_rgba_unmultiplied(13, 16, 27, 244))
            .stroke(Stroke::new(1.8, with_alpha(accent, 180)))
            .corner_radius(CornerRadius::same(18))
            .inner_margin(Margin::same(18));

        egui::CentralPanel::default()
            .frame(outer)
            .show(ui, |ui| {
                let input_frame = Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(24, 28, 46, 245))
                    .stroke(Stroke::new(1.5, with_alpha(accent, 175)))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::symmetric(12, 8));
                input_frame.show(ui, |ui| {
                    let te = egui::TextEdit::singleline(&mut state.query)
                        .hint_text("Buscar app, '= 24*7' calculadora, '> cmd' o ':supernova'...")
                        .frame(egui::Frame::NONE)
                        .font(egui::FontId::proportional(15.0))
                        .desired_width(f32::INFINITY);
                    let resp = ui.add(te);
                    if state.request_focus {
                        resp.request_focus();
                        state.request_focus = false;
                    }
                    if resp.changed() {
                        state.selected = 0;
                    }
                });

                ui.add_space(10.0);

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (idx, item) in items.iter().enumerate() {
                            let tag = match item.kind {
                                LauncherItemKind::App => "▣",
                                LauncherItemKind::Command => "✦",
                                LauncherItemKind::Calc => "∑",
                                LauncherItemKind::Shell => "❯",
                            };
                            let selected = idx == state.selected;
                            let row_frame = Frame::new()
                                .fill(if selected {
                                    with_alpha(accent, 118)
                                } else {
                                    Color32::TRANSPARENT
                                })
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(Margin::symmetric(12, 9));
                            let resp = row_frame
                                .show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new(tag)
                                                .size(13.0)
                                                .color(if selected { Color32::WHITE } else { accent }),
                                        );
                                        ui.label(
                                            egui::RichText::new(&item.label)
                                                .size(13.5)
                                                .color(if selected {
                                                    Color32::WHITE
                                                } else {
                                                    TEXT_PRIMARY
                                                }),
                                        );
                                        ui.label(
                                            egui::RichText::new(format!("({})", item.sub))
                                                .size(11.5)
                                                .color(if selected {
                                                    Color32::from_rgb(0xe2, 0xe8, 0xf0)
                                                } else {
                                                    TEXT_MUTED
                                                }),
                                        );
                                    });
                                })
                                .response
                                .interact(egui::Sense::click());
                            if resp.clicked() && !item.payload.is_empty() {
                                activate_entry = Some(item.clone());
                            } else if resp.hovered() {
                                state.selected = idx;
                            }
                        }
                    });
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
