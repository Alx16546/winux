use crate::effects::AnimationKind;
use crate::platform::PowerAction;
use crate::ui::theme::{hex_to_color32, with_alpha, TEXT_MUTED, TEXT_PRIMARY};
use eframe::egui::{
    self, Color32, CornerRadius, Frame, Key, Sense, Stroke, StrokeKind, Vec2,
    ViewportBuilder, ViewportId, WindowLevel,
};

pub fn viewport_id() -> ViewportId {
    ViewportId::from_hash_of("winux_power_menu")
}

pub struct PowerMenuState {
    pub visible: bool,
    pub selected_anim: String,
}

impl Default for PowerMenuState {
    fn default() -> Self {
        Self {
            visible: false,
            selected_anim: "black_hole".to_string(),
        }
    }
}

pub fn show_power_menu(
    ctx: &egui::Context,
    state: &mut PowerMenuState,
    screen_size: (f32, f32),
) -> Option<(PowerAction, String)> {
    if !state.visible {
        return None;
    }

    let builder = ViewportBuilder::default()
        .with_title("Winux Power Menu")
        .with_decorations(false)
        .with_transparent(true)
        .with_taskbar(false)
        .with_resizable(false)
        .with_window_level(WindowLevel::AlwaysOnTop)
        .with_position([0.0, 0.0])
        .with_inner_size([screen_size.0.max(1024.0), screen_size.1.max(600.0)]);

    let mut chosen: Option<(PowerAction, String)> = None;
    let mut close_now = false;

    ctx.show_viewport_immediate(viewport_id(), builder, |ui, _class| {
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            close_now = true;
            return;
        }

        let frame = Frame::new().fill(Color32::from_rgba_unmultiplied(6, 8, 16, 212));
        egui::CentralPanel::default()
            .frame(frame)
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    let top_pad = (ui.available_height() * 0.24).max(40.0);
                    ui.add_space(top_pad);

                    ui.label(
                        egui::RichText::new("Menú de Energía Winux")
                            .size(30.0)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new("Elige una acción para lanzar tu animación GPU")
                            .size(14.5)
                            .color(Color32::from_rgb(0xa5, 0xb4, 0xfc)),
                    );
                    ui.add_space(26.0);

                    let specs: [(&str, &str, &str, &str, PowerAction); 5] = [
                        ("⏻", "Apagar", "Animación + Apagar", "#ef4444", PowerAction::Shutdown),
                        ("↻", "Reiniciar", "Animación + Reinicio", "#f59e0b", PowerAction::Restart),
                        ("☾", "Suspender", "Bajo consumo", "#38bdf8", PowerAction::Sleep),
                        ("🔒", "Bloquear", "Bloquea tu sesión", "#a855f7", PowerAction::Lock),
                        ("✦", "Vista Previa", "Sin apagar el PC", "#22c55e", PowerAction::Preview),
                    ];

                    let card_w = 142.0;
                    let card_h = 140.0;
                    let spacing = 14.0;
                    let total_w = specs.len() as f32 * card_w + (specs.len() - 1) as f32 * spacing;
                    ui.allocate_ui_with_layout(
                        Vec2::new(total_w, card_h),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = spacing;
                            for (icon, label, hint, color_hex, action) in specs {
                                let col = hex_to_color32(color_hex);
                                let (rect, resp) =
                                    ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
                                let bg = if resp.hovered() {
                                    Color32::from_rgba_unmultiplied(28, 33, 54, 248)
                                } else {
                                    Color32::from_rgba_unmultiplied(20, 24, 38, 228)
                                };
                                let border = if resp.hovered() {
                                    col
                                } else {
                                    Color32::from_rgba_unmultiplied(255, 255, 255, 38)
                                };
                                let p = ui.painter();
                                p.rect_filled(rect, CornerRadius::same(16), bg);
                                p.rect_stroke(
                                    rect,
                                    CornerRadius::same(16),
                                    Stroke::new(if resp.hovered() { 2.0 } else { 1.3 }, border),
                                    StrokeKind::Inside,
                                );
                                p.text(
                                    rect.center() + Vec2::new(0.0, -28.0),
                                    egui::Align2::CENTER_CENTER,
                                    icon,
                                    egui::FontId::proportional(34.0),
                                    col,
                                );
                                p.text(
                                    rect.center() + Vec2::new(0.0, 14.0),
                                    egui::Align2::CENTER_CENTER,
                                    label,
                                    egui::FontId::proportional(14.5),
                                    TEXT_PRIMARY,
                                );
                                p.text(
                                    rect.center() + Vec2::new(0.0, 38.0),
                                    egui::Align2::CENTER_CENTER,
                                    hint,
                                    egui::FontId::proportional(11.0),
                                    TEXT_MUTED,
                                );
                                if resp.clicked() {
                                    chosen = Some((action, state.selected_anim.clone()));
                                }
                            }
                        },
                    );

                    ui.add_space(24.0);
                    let current = AnimationKind::from_key(&state.selected_anim);
                    ui.horizontal(|ui| {
                        let combo_w = 340.0;
                        let left_pad = ((ui.available_width() - combo_w) * 0.5).max(0.0);
                        ui.add_space(left_pad);
                        ui.label(
                            egui::RichText::new("Efecto visual:")
                                .size(13.5)
                                .color(Color32::from_rgb(0xcb, 0xd5, 0xe1)),
                        );
                        egui::ComboBox::from_id_salt("power_menu_anim_combo")
                            .width(230.0)
                            .selected_text(current.spanish_name())
                            .show_ui(ui, |ui| {
                                for kind in AnimationKind::ALL {
                                    ui.selectable_value(
                                        &mut state.selected_anim,
                                        kind.as_key().to_string(),
                                        kind.spanish_name(),
                                    );
                                }
                            });
                    });

                    ui.add_space(18.0);
                    ui.label(
                        egui::RichText::new("Pulsa ESC para cancelar")
                            .size(12.0)
                            .color(with_alpha(TEXT_MUTED, 210)),
                    );
                });
            });
    });

    if close_now || chosen.is_some() {
        state.visible = false;
    }
    chosen
}
