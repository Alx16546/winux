use crate::effects::AnimationKind;
use crate::platform::PowerAction;
use crate::ui::motion::{ease_out_expo, MotionEngine};
use crate::ui::theme::{
    hex_to_color32, lerp_color, multiply_alpha, with_alpha, GLASS_BORDER, GLASS_CARD_FILL,
    GLASS_CARD_HOVER, TEXT_MUTED, TEXT_PRIMARY,
};
use crate::ui::widgets::{paint_glass_surface, GlassSurfaceSpec};
use eframe::egui::{
    self, Color32, Frame, Key, Sense, Vec2, ViewportBuilder, ViewportId, WindowLevel,
};
use std::time::Instant;

pub fn viewport_id() -> ViewportId {
    ViewportId::from_hash_of("winux_power_menu")
}

pub struct PowerMenuState {
    pub visible: bool,
    pub selected_anim: String,
    opened_at: Option<Instant>,
    motion: MotionEngine,
}

impl Default for PowerMenuState {
    fn default() -> Self {
        Self {
            visible: false,
            selected_anim: "black_hole".to_string(),
            opened_at: None,
            motion: MotionEngine::new(),
        }
    }
}

impl PowerMenuState {
    pub fn open(&mut self, anim: impl Into<String>) {
        self.selected_anim = anim.into();
        self.visible = true;
        self.opened_at = Some(Instant::now());
        self.motion.mark_active();
    }

    pub fn close(&mut self) {
        self.visible = false;
        self.opened_at = None;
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
    if state.opened_at.is_none() {
        state.opened_at = Some(Instant::now());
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
    let elapsed = state
        .opened_at
        .map(|ts| ts.elapsed().as_secs_f32())
        .unwrap_or(1.0);

    ctx.show_viewport_immediate(viewport_id(), builder, |ui, _class| {
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            close_now = true;
            return;
        }

        state.motion.begin_frame(ui.ctx());
        let bg_t = ease_out_expo((elapsed / 0.28).clamp(0.0, 1.0));
        if elapsed < 0.30 {
            state.motion.mark_active();
        }

        let frame = Frame::new().fill(Color32::from_rgba_unmultiplied(
            6,
            8,
            16,
            (214.0 * bg_t) as u8,
        ));
        egui::CentralPanel::default()
            .frame(frame)
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    let top_pad = (ui.available_height() * 0.23).max(40.0);
                    ui.add_space(top_pad);

                    let head_ent = state.motion.entrance(elapsed, 0, 1.0);
                    ui.scope(|ui| {
                        ui.set_opacity(head_ent.alpha);
                        ui.add_space(head_ent.offset_y.max(0.0));
                        ui.label(
                            egui::RichText::new("Menú de Energía Winux")
                                .size(31.0)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new("Elige una acción para lanzar tu animación GPU")
                                .size(14.5)
                                .color(Color32::from_rgb(0xa5, 0xb4, 0xfc)),
                        );
                    });
                    ui.add_space(28.0);

                    let specs: [(&str, &str, &str, &str, PowerAction); 5] = [
                        ("⏻", "Apagar", "Animación + Apagar", "#ff453a", PowerAction::Shutdown),
                        ("↻", "Reiniciar", "Animación + Reinicio", "#ff9f0a", PowerAction::Restart),
                        ("☾", "Suspender", "Bajo consumo", "#64d2ff", PowerAction::Sleep),
                        ("🔒", "Bloquear", "Bloquea tu sesión", "#bf5af2", PowerAction::Lock),
                        ("✦", "Vista Previa", "Sin apagar el PC", "#30d158", PowerAction::Preview),
                    ];

                    let card_w = 148.0;
                    let card_h = 148.0;
                    let spacing = 16.0;
                    let total_w = specs.len() as f32 * card_w + (specs.len() - 1) as f32 * spacing;
                    ui.allocate_ui_with_layout(
                        Vec2::new(total_w, card_h + 18.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = spacing;
                            for (idx, (icon, label, hint, color_hex, action)) in
                                specs.into_iter().enumerate()
                            {
                                let col = hex_to_color32(color_hex);
                                let ent = state.motion.entrance(elapsed, idx + 1, 1.0);
                                let (rect, resp) =
                                    ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
                                let anim = state.motion.press_hover(
                                    resp.id,
                                    resp.hovered(),
                                    resp.is_pointer_button_down_on(),
                                    resp.clicked(),
                                );

                                // Staggered rise-in + hover lift (1.03) + exact 0.97 press feedback.
                                let lift_scale = (1.0 + 0.03 * anim.hover - 0.06 * anim.press)
                                    .clamp(0.955, 1.04);
                                let draw_rect = rect
                                    .translate(Vec2::new(0.0, ent.offset_y * 1.15 - 3.0 * anim.hover))
                                    .scale_from_center(lift_scale * (0.92 + 0.08 * ent.alpha));

                                let fill = multiply_alpha(
                                    lerp_color(GLASS_CARD_FILL, GLASS_CARD_HOVER, anim.hover),
                                    ent.alpha,
                                );
                                let border = multiply_alpha(
                                    lerp_color(GLASS_BORDER, with_alpha(col, 210), anim.hover),
                                    ent.alpha,
                                );

                                paint_glass_surface(
                                    ui.painter(),
                                    draw_rect,
                                    GlassSurfaceSpec {
                                        fill,
                                        border,
                                        border_width: if anim.hover > 0.2 { 1.6 } else { 1.0 },
                                        radius: 18,
                                        specular_alpha: ((40.0 + 52.0 * anim.hover) * ent.alpha) as u8,
                                        glow_color: Some(col),
                                        glow_alpha: ((42.0 * anim.hover) * ent.alpha) as u8,
                                        glow_blur: 16.0,
                                    },
                                    state.motion.perf_tier(),
                                );

                                let p = ui.painter();
                                p.text(
                                    draw_rect.center() + Vec2::new(0.0, -30.0),
                                    egui::Align2::CENTER_CENTER,
                                    icon,
                                    egui::FontId::proportional(36.0),
                                    multiply_alpha(col, ent.alpha),
                                );
                                p.text(
                                    draw_rect.center() + Vec2::new(0.0, 14.0),
                                    egui::Align2::CENTER_CENTER,
                                    label,
                                    egui::FontId::proportional(15.0),
                                    multiply_alpha(TEXT_PRIMARY, ent.alpha),
                                );
                                p.text(
                                    draw_rect.center() + Vec2::new(0.0, 39.0),
                                    egui::Align2::CENTER_CENTER,
                                    hint,
                                    egui::FontId::proportional(11.0),
                                    multiply_alpha(TEXT_MUTED, ent.alpha),
                                );

                                if resp.clicked() {
                                    chosen = Some((action, state.selected_anim.clone()));
                                }
                            }
                        },
                    );

                    ui.add_space(22.0);
                    let foot_ent = state.motion.entrance(elapsed, 6, 1.0);
                    let current = AnimationKind::from_key(&state.selected_anim);
                    ui.scope(|ui| {
                        ui.set_opacity(foot_ent.alpha);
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

        state.motion.end_frame(ui.ctx());
    });

    if close_now || chosen.is_some() {
        state.close();
    }
    chosen
}
