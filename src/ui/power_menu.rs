use crate::effects::{AnimationKind, BlackHolePalette};
use crate::platform::PowerAction;
use crate::ui::anim_graphics::paint_animation_graphic;
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::motion::{ease_out_expo, MotionEngine, SpringSpec};
use crate::ui::theme::{
    hex_to_color32, lerp_color, multiply_alpha, with_alpha, ThemeMode,
};
use crate::ui::widgets::{build_themed_glass_shapes, paint_themed_glass_surface, GlassSurfaceSpec};
use eframe::egui::epaint::Shape;
use eframe::egui::{
    self, Color32, Frame, Key, Margin, Rect, Sense, Vec2, ViewportBuilder, ViewportCommand,
    ViewportId, WindowLevel,
};
use std::time::Instant;

pub fn viewport_id() -> ViewportId {
    ViewportId::from_hash_of("winux_power_menu")
}

pub struct PowerMenuState {
    pub visible: bool,
    pub selected_anim: String,
    request_focus: bool,
    opened_at: Option<Instant>,
    motion: MotionEngine,
}

impl Default for PowerMenuState {
    fn default() -> Self {
        Self {
            visible: false,
            selected_anim: "black_hole".to_string(),
            request_focus: false,
            opened_at: None,
            motion: MotionEngine::new(),
        }
    }
}

impl PowerMenuState {
    pub fn open(&mut self, anim: impl Into<String>) {
        self.selected_anim = anim.into();
        self.visible = true;
        self.request_focus = true;
        self.opened_at = Some(Instant::now());
        self.motion.mark_active();
    }

    pub fn close(&mut self) {
        self.visible = false;
        self.request_focus = false;
        self.opened_at = None;
    }
}

pub fn show_power_menu(
    ctx: &egui::Context,
    state: &mut PowerMenuState,
    screen_size: (f32, f32),
    theme_mode: ThemeMode,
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
        if state.request_focus {
            ui.ctx().send_viewport_cmd(ViewportCommand::Focus);
            state.request_focus = false;
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            close_now = true;
            return;
        }

        state.motion.set_theme_mode(theme_mode);
        state.motion.begin_frame(ui.ctx());
        let pal = state.motion.palette();
        let is_light = theme_mode.is_light();
        let bg_t = ease_out_expo((elapsed / 0.30).clamp(0.0, 1.0));
        if elapsed < 0.32 {
            state.motion.mark_active();
        }

        let scrim = if is_light {
            Color32::from_rgba_unmultiplied(245, 246, 248, (216.0 * bg_t) as u8)
        } else {
            Color32::from_rgba_unmultiplied(10, 12, 16, (206.0 * bg_t) as u8)
        };
        let frame = Frame::new().fill(scrim);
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
                        "Efecto y apagado",
                        "#ff453a",
                        PowerAction::Shutdown,
                    ),
                    (
                        Icon::Restart,
                        "Reiniciar",
                        "Efecto y reinicio",
                        "#ff9f0a",
                        PowerAction::Restart,
                    ),
                    (
                        Icon::Moon,
                        "Suspender",
                        "Modo de bajo consumo",
                        "#32ade6",
                        PowerAction::Sleep,
                    ),
                    (
                        Icon::Lock,
                        "Bloquear",
                        "Bloquear sesión actual",
                        "#5e5ce6",
                        PowerAction::Lock,
                    ),
                    (
                        Icon::Preview,
                        "Vista previa",
                        "Sin afectar el equipo",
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
                    // Radial center-outward stagger wave
                    let radial_idx = (idx as i32 - 2).unsigned_abs() as usize;
                    let ent = motion.entrance(elapsed, radial_idx + 1, 1.0);
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
                    rects.push(rect);
                    let anim = motion.press_hover(
                        resp.id,
                        resp.hovered(),
                        resp.is_pointer_button_down_on(),
                        resp.clicked(),
                    );
                    let badge_pop = motion.spring(
                        resp.id.with("bpop"),
                        if resp.hovered() { 1.0 } else { 0.0 },
                        SpringSpec::ELASTIC,
                    );

                    // Radial spring rise-in + hover lift + exact 0.97 press feedback.
                    let lift_scale =
                        (1.0 + 0.025 * anim.hover - 0.055 * anim.press).clamp(0.955, 1.032);
                    let draw_rect = rect
                        .translate(Vec2::new(0.0, ent.offset_y * 1.15 - 3.0 * anim.hover))
                        .scale_from_center(lift_scale * (0.91 + 0.09 * ent.alpha));

                    let fill = multiply_alpha(
                        lerp_color(pal.card_fill, pal.card_hover, anim.hover),
                        ent.alpha,
                    );
                    let border = multiply_alpha(
                        lerp_color(pal.border, with_alpha(col, 130), anim.hover),
                        ent.alpha,
                    );

                    paint_themed_glass_surface(
                        ui.painter(),
                        draw_rect,
                        GlassSurfaceSpec {
                            fill,
                            border,
                            border_width: 1.0,
                            radius: 18,
                            specular_alpha: ((95.0 + 35.0 * anim.hover) * ent.alpha).round() as u8,
                            glow_color: None,
                            glow_alpha: ((12.0 + 8.0 * anim.hover) * ent.alpha).round() as u8,
                            glow_blur: (6.0 + 4.0 * anim.hover) * ent.alpha,
                        },
                        theme_mode,
                        motion.perf_tier(),
                    );

                    let p = ui.painter();
                    let badge_center = draw_rect.center()
                        + Vec2::new(0.0, -card_h * 0.19 - 2.0 * badge_pop.max(0.0));
                    let badge_r = ((card_h * 0.155).clamp(18.0, 22.0))
                        * (1.0 + 0.08 * badge_pop.clamp(0.0, 1.15));
                    let badge_rect = Rect::from_center_size(badge_center, Vec2::splat(badge_r * 2.0));
                    paint_themed_glass_surface(
                        p,
                        badge_rect,
                        GlassSurfaceSpec {
                            fill: multiply_alpha(
                                with_alpha(col, if is_light { 24 } else { 30 }),
                                ent.alpha,
                            ),
                            border: multiply_alpha(with_alpha(col, 88), ent.alpha),
                            border_width: 1.0,
                            radius: badge_r.round() as u8,
                            specular_alpha: (90.0 * ent.alpha).round() as u8,
                            glow_color: None,
                            glow_alpha: 0,
                            glow_blur: 0.0,
                        },
                        theme_mode,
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
                        multiply_alpha(pal.text_primary, ent.alpha),
                    );
                    p.text(
                        draw_rect.center() + Vec2::new(0.0, card_h * 0.29),
                        egui::Align2::CENTER_CENTER,
                        hint,
                        egui::FontId::proportional((card_w * 0.074).clamp(9.8, 11.0)),
                        multiply_alpha(pal.text_muted, ent.alpha),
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
                            egui::RichText::new("Opciones de energía")
                                .size((avail_w * 0.036).clamp(22.0, 28.0))
                                .strong()
                                .color(pal.text_primary),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new("Selecciona la acción del sistema que deseas ejecutar.")
                                .size((avail_w * 0.017).clamp(12.0, 14.0))
                                .color(pal.text_muted),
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
                    let foot_ent = state.motion.entrance(elapsed, 4, 1.0);
                    let current = AnimationKind::from_key(&state.selected_anim);
                    ui.scope(|ui| {
                        ui.set_opacity(foot_ent.alpha);
                        let cap_w = avail_w.clamp(280.0, 416.0);
                        let combo_box_w = (cap_w - 196.0).clamp(120.0, 212.0);
                        let left_pad = ((ui.available_width() - cap_w) * 0.5).max(0.0);
                        ui.horizontal(|ui| {
                            ui.add_space(left_pad);
                            let cap_slot = ui.painter().add(Shape::Noop);
                            let cap_inner = Frame::NONE
                                .inner_margin(Margin::symmetric(14, 8))
                                .show(ui, |ui| {
                                    ui.set_width((cap_w - 28.0).max(220.0));
                                    ui.horizontal(|ui| {
                                        let (mini_rect, _) = ui.allocate_exact_size(
                                            Vec2::new(54.0, 32.0),
                                            Sense::hover(),
                                        );
                                        paint_animation_graphic(
                                            ui.painter(),
                                            current,
                                            mini_rect,
                                            hex_to_color32("#7c5cff"),
                                            BlackHolePalette::Interstellar,
                                            theme_mode,
                                        );
                                        ui.add_space(4.0);
                                        ui.label(
                                            egui::RichText::new("Efecto visual:")
                                                .size(12.6)
                                                .color(pal.text_muted),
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
                                });
                            let cap_rect = cap_inner.response.rect;
                            let cap_shapes = build_themed_glass_shapes(
                                cap_rect,
                                GlassSurfaceSpec {
                                    fill: multiply_alpha(pal.card_fill, foot_ent.alpha),
                                    border: multiply_alpha(pal.border_hover, foot_ent.alpha),
                                    border_width: 1.0,
                                    radius: 14,
                                    specular_alpha: (95.0 * foot_ent.alpha).round() as u8,
                                    glow_color: None,
                                    glow_alpha: (12.0 * foot_ent.alpha).round() as u8,
                                    glow_blur: 6.0 * foot_ent.alpha,
                                },
                                theme_mode,
                                state.motion.perf_tier(),
                            );
                            ui.painter().set(cap_slot, Shape::Vec(cap_shapes));
                            interactive_rects.push(cap_rect);
                        });

                        ui.add_space(14.0);
                        ui.label(
                            egui::RichText::new("Pulsa ESC o haz clic fuera para cancelar")
                                .size(11.6)
                                .color(with_alpha(pal.text_muted, 195)),
                        );
                    });
                });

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
