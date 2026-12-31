use crate::effects::AnimationKind;
use crate::platform::PowerAction;
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::motion::{ease_out_expo, MotionEngine, UiQualityMode};
use crate::ui::theme::{
    hex_to_color32, lerp_color, multiply_alpha, surface_fill_for_mode, with_alpha, BORDER_CONTROL,
    BORDER_SUBTLE, GLASS_BORDER, GLASS_CARD_FILL, GLASS_CARD_HOVER, PERF_CARD_FILL,
    PERF_CARD_HOVER, TEXT_MUTED, TEXT_PRIMARY,
};
use crate::ui::widgets::{paint_glass_surface, GlassSurfaceSpec};
use eframe::egui::{
    self, Color32, Frame, Key, Rect, Sense, Vec2, ViewportBuilder, ViewportId, WindowLevel,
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
    ui_mode: UiQualityMode,
) -> Option<(PowerAction, String)> {
    if !state.visible {
        return None;
    }
    if state.opened_at.is_none() {
        state.opened_at = Some(Instant::now());
    }

    let vp_w = screen_size.0.max(480.0);
    let vp_h = screen_size.1.max(360.0);
    let builder = ViewportBuilder::default()
        .with_title("Winux Power Menu")
        .with_decorations(false)
        .with_transparent(true)
        .with_taskbar(false)
        .with_resizable(false)
        .with_window_level(WindowLevel::AlwaysOnTop)
        .with_position([0.0, 0.0])
        .with_inner_size([vp_w, vp_h]);

    let mut chosen: Option<PowerAction> = None;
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

        state.motion.set_quality_mode(ui_mode);
        state.motion.begin_frame(ui.ctx());
        let bg_t = ease_out_expo((elapsed / 0.28).clamp(0.0, 1.0));
        if elapsed < 0.30 {
            state.motion.mark_active();
        }

        let frame = Frame::new().fill(Color32::from_rgba_unmultiplied(
            6,
            10,
            20,
            ((if ui_mode.is_quality() { 196.0 } else { 222.0 }) * bg_t) as u8,
        ));
        egui::CentralPanel::default()
            .frame(frame)
            .show(ui, |ui| {
                let avail_w = (ui.available_width() - 48.0).max(280.0);
                let avail_h = ui.available_height();
                let spacing = 14.0f32;
                let single_row = avail_w >= 720.0;

                let (card_w, card_h, content_h) = if single_row {
                    let cw = ((avail_w - 4.0 * spacing) / 5.0).clamp(124.0, 148.0);
                    let ch = cw;
                    (cw, ch, 84.0 + ch + 84.0)
                } else {
                    let cw = ((avail_w - 2.0 * spacing) / 3.0).clamp(112.0, 148.0);
                    let ch = (cw * 0.94).clamp(112.0, 140.0);
                    (cw, ch, 76.0 + ch * 2.0 + spacing + 80.0)
                };

                let top_pad = ((avail_h - content_h) * 0.46).max(24.0);
                let mut interactive_rects: Vec<Rect> = Vec::with_capacity(6);

                let specs: [(Icon, &str, &str, &str, PowerAction); 5] = [
                    (
                        Icon::Power,
                        "Apagar",
                        "Animación + Apagar",
                        "#ff453a",
                        PowerAction::Shutdown,
                    ),
                    (
                        Icon::Restart,
                        "Reiniciar",
                        "Animación + Reinicio",
                        "#ff9f0a",
                        PowerAction::Restart,
                    ),
                    (
                        Icon::Moon,
                        "Suspender",
                        "Bajo consumo",
                        "#64d2ff",
                        PowerAction::Sleep,
                    ),
                    (
                        Icon::Lock,
                        "Bloquear",
                        "Bloquea tu sesión",
                        "#bf5af2",
                        PowerAction::Lock,
                    ),
                    (
                        Icon::Preview,
                        "Vista Previa",
                        "Sin apagar el PC",
                        "#30d158",
                        PowerAction::Preview,
                    ),
                ];

                let render_card = |ui: &mut egui::Ui,
                                   motion: &mut MotionEngine,
                                   idx: usize,
                                   spec: (Icon, &str, &str, &str, PowerAction),
                                   chosen_ref: &mut Option<PowerAction>,
                                   rects: &mut Vec<Rect>| {
                    let (icon, label, hint, color_hex, action) = spec;
                    let col = hex_to_color32(color_hex);
                    let ent = motion.entrance(elapsed, idx + 1, 1.0);
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
                    rects.push(rect);
                    let anim = motion.press_hover(
                        resp.id,
                        resp.hovered(),
                        resp.is_pointer_button_down_on(),
                        resp.clicked(),
                    );

                    // Staggered rise-in + subtle hover lift + exact 0.97 press feedback.
                    let lift_scale =
                        (1.0 + 0.025 * anim.hover - 0.055 * anim.press).clamp(0.955, 1.032);
                    let draw_rect = rect
                        .translate(Vec2::new(0.0, ent.offset_y * 1.1 - 2.5 * anim.hover))
                        .scale_from_center(lift_scale * (0.93 + 0.07 * ent.alpha));

                    let mode = motion.quality_mode();
                    let is_quality = mode.is_quality();
                    let fill = multiply_alpha(
                        surface_fill_for_mode(
                            lerp_color(GLASS_CARD_FILL, GLASS_CARD_HOVER, anim.hover),
                            lerp_color(PERF_CARD_FILL, PERF_CARD_HOVER, anim.hover),
                            mode,
                        ),
                        ent.alpha,
                    );
                    let border = multiply_alpha(
                        lerp_color(
                            surface_fill_for_mode(GLASS_BORDER, BORDER_SUBTLE, mode),
                            with_alpha(col, if is_quality { 175 } else { 155 }),
                            anim.hover,
                        ),
                        ent.alpha,
                    );

                    paint_glass_surface(
                        ui.painter(),
                        draw_rect,
                        GlassSurfaceSpec {
                            fill,
                            border,
                            border_width: 1.0,
                            radius: 18,
                            specular_alpha: ((175.0 + 60.0 * anim.hover) * ent.alpha).round() as u8,
                            glow_color: Some(col),
                            glow_alpha: ((28.0 + 14.0 * anim.hover) * ent.alpha).round() as u8,
                            glow_blur: (14.0 + 6.0 * anim.hover) * ent.alpha,
                        },
                        mode,
                        motion.perf_tier(),
                    );

                    let p = ui.painter();
                    let badge_center = draw_rect.center() + Vec2::new(0.0, -card_h * 0.19);
                    let badge_r = (card_h * 0.155).clamp(18.0, 22.0);
                    let badge_rect = Rect::from_center_size(badge_center, Vec2::splat(badge_r * 2.0));
                    paint_glass_surface(
                        p,
                        badge_rect,
                        GlassSurfaceSpec {
                            fill: multiply_alpha(
                                with_alpha(col, if is_quality { 36 } else { 26 }),
                                ent.alpha,
                            ),
                            border: multiply_alpha(
                                surface_fill_for_mode(
                                    with_alpha(col, 98),
                                    BORDER_CONTROL,
                                    mode,
                                ),
                                ent.alpha,
                            ),
                            border_width: 1.0,
                            radius: badge_r.round() as u8,
                            specular_alpha: (190.0 * ent.alpha).round() as u8,
                            glow_color: Some(col),
                            glow_alpha: (30.0 * ent.alpha).round() as u8,
                            glow_blur: 0.0,
                        },
                        mode,
                        motion.perf_tier(),
                    );
                    paint_icon(
                        p,
                        icon,
                        badge_center,
                        (badge_r * 0.92).clamp(16.0, 20.0),
                        multiply_alpha(col, ent.alpha),
                    );

                    p.text(
                        draw_rect.center() + Vec2::new(0.0, card_h * 0.12),
                        egui::Align2::CENTER_CENTER,
                        label,
                        egui::FontId::proportional((card_w * 0.105).clamp(13.0, 15.0)),
                        multiply_alpha(TEXT_PRIMARY, ent.alpha),
                    );
                    p.text(
                        draw_rect.center() + Vec2::new(0.0, card_h * 0.29),
                        egui::Align2::CENTER_CENTER,
                        hint,
                        egui::FontId::proportional((card_w * 0.074).clamp(9.8, 11.0)),
                        multiply_alpha(TEXT_MUTED, ent.alpha),
                    );

                    if resp.clicked() {
                        *chosen_ref = Some(action);
                    }
                };

                let popup_was_open = egui::Popup::is_any_open(ui.ctx());
                ui.vertical_centered(|ui| {
                    ui.add_space(top_pad);

                    let head_ent = state.motion.entrance(elapsed, 0, 1.0);
                    ui.scope(|ui| {
                        ui.set_opacity(head_ent.alpha);
                        ui.add_space(head_ent.offset_y.max(0.0));
                        ui.label(
                            egui::RichText::new("Menú de Energía Winux")
                                .size((avail_w * 0.036).clamp(22.0, 30.0))
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new("Elige una acción para lanzar tu animación GPU")
                                .size((avail_w * 0.017).clamp(12.0, 14.0))
                                .color(TEXT_MUTED),
                        );
                    });
                    ui.add_space(24.0);

                    if single_row {
                        let total_w = 5.0 * card_w + 4.0 * spacing;
                        ui.allocate_ui_with_layout(
                            Vec2::new(total_w, card_h + 10.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = spacing;
                                for (idx, spec) in specs.into_iter().enumerate() {
                                    render_card(
                                        ui,
                                        &mut state.motion,
                                        idx,
                                        spec,
                                        &mut chosen,
                                        &mut interactive_rects,
                                    );
                                }
                            },
                        );
                    } else {
                        let top_w = 3.0 * card_w + 2.0 * spacing;
                        ui.allocate_ui_with_layout(
                            Vec2::new(top_w, card_h + 4.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = spacing;
                                for (idx, spec) in specs[..3].iter().copied().enumerate() {
                                    render_card(
                                        ui,
                                        &mut state.motion,
                                        idx,
                                        spec,
                                        &mut chosen,
                                        &mut interactive_rects,
                                    );
                                }
                            },
                        );
                        ui.add_space(spacing);
                        let bot_w = 2.0 * card_w + spacing;
                        ui.allocate_ui_with_layout(
                            Vec2::new(bot_w, card_h + 4.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = spacing;
                                for (offset, spec) in specs[3..].iter().copied().enumerate() {
                                    render_card(
                                        ui,
                                        &mut state.motion,
                                        3 + offset,
                                        spec,
                                        &mut chosen,
                                        &mut interactive_rects,
                                    );
                                }
                            },
                        );
                    }

                    ui.add_space(22.0);
                    let foot_ent = state.motion.entrance(elapsed, 6, 1.0);
                    let current = AnimationKind::from_key(&state.selected_anim);
                    ui.scope(|ui| {
                        ui.set_opacity(foot_ent.alpha);
                        let combo_total_w = (avail_w).clamp(240.0, 330.0);
                        let combo_box_w = (combo_total_w - 102.0).clamp(130.0, 224.0);
                        let left_pad = ((ui.available_width() - combo_total_w) * 0.5).max(0.0);
                        let foot_resp = ui.horizontal(|ui| {
                            ui.add_space(left_pad);
                            ui.label(
                                egui::RichText::new("Efecto visual:")
                                    .size(13.0)
                                    .color(TEXT_MUTED),
                            );
                            egui::ComboBox::from_id_salt("power_menu_anim_combo")
                                .width(combo_box_w)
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
                        interactive_rects.push(foot_resp.response.rect);

                        ui.add_space(14.0);
                        ui.label(
                            egui::RichText::new("Pulsa ESC o haz clic fuera para cancelar")
                                .size(11.6)
                                .color(with_alpha(TEXT_MUTED, 195)),
                        );
                    });
                });

                // Dismiss when clicking the dimmed backdrop outside cards and selector.
                let click_pos = ui.input(|i| {
                    if i.pointer.primary_clicked() {
                        i.pointer.interact_pos()
                    } else {
                        None
                    }
                });
                if chosen.is_none()
                    && !ui.ctx().egui_is_using_pointer()
                    && let Some(pos) = click_pos
                    && !popup_was_open
                    && !egui::Popup::is_any_open(ui.ctx())
                    && !interactive_rects.iter().any(|r| r.contains(pos))
                {
                    close_now = true;
                }
            });

        state.motion.end_frame(ui.ctx());
    });

    let result = chosen.map(|action| (action, state.selected_anim.clone()));
    if close_now || result.is_some() {
        state.close();
    }
    result
}
