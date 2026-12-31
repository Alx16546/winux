use crate::config::{cached_presets, WinuxConfig};
use crate::core::hotkeys::parse_hotkey;
use crate::effects::{AnimationKind, BlackHolePalette};
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::motion::{EntranceAnim, MotionEngine, SpringSpec, UiQualityMode};
use crate::ui::theme::{
    hex_to_color32, lerp_color, multiply_alpha, surface_fill_for_mode, tint_glass, with_alpha,
    AmbientBackdropCache, BORDER_CONTROL, BORDER_SUBTLE, GLASS_BORDER, GLASS_BORDER_HOVER,
    GLASS_CARD_FILL, GLASS_CARD_HOVER, GLASS_CONTROL_FILL, GLASS_SIDEBAR_QUALITY, INFO_CYAN,
    PERF_CARD_FILL, PERF_CARD_HOVER, PERF_CONTROL_FILL, PERF_CONTROL_HOVER, PERF_SIDEBAR_FILL,
    SUCCESS_GREEN, TEXT_MUTED, TEXT_PRIMARY, WARNING_AMBER,
};
use crate::ui::widgets::{
    build_glass_surface_shapes, color_swatch, danger_button_icon, glass_button_icon,
    glass_confirm_modal, glass_segmented, glass_slider_f32, glass_slider_i32, glass_toast,
    page_header, paint_glass_surface, preset_card, primary_button_icon, section_label,
    setting_card, taskbar_preview, toggle_switch, GlassSurfaceSpec,
};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Margin, Rect, RichText, Sense, Shape,
    Stroke, TextureId, Ui, Vec2,
};
use std::time::Instant;

const QUICK_ACCENTS: [(&str, &str); 6] = [
    ("#7c5cff", "Violeta"),
    ("#0a84ff", "Azul"),
    ("#00d4ff", "Cian"),
    ("#30d158", "Verde"),
    ("#ff9f0a", "Ámbar"),
    ("#ff375f", "Rosa"),
];

const SB_PAD_X: i8 = 14;
const SB_PAD_Y: i8 = 16;
const CONTENT_MAX_W: f32 = 960.0;

#[derive(Debug, Default)]
pub struct ControlCenterActions {
    pub config_changed: bool,
    pub accent_changed: bool,
    pub ui_mode_changed: bool,
    pub apply_preset: Option<String>,
    pub preview_animation: Option<String>,
    pub open_power_menu: bool,
    pub toggle_rofi: bool,
    pub apply_taskbar_registry: bool,
    pub restart_explorer: bool,
    pub restore_taskbar_only: bool,
    pub restore_all_defaults: bool,
    pub create_shortcut: bool,
    pub export_profile: bool,
    pub import_profile: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    ShutdownFx,
    Taskbar,
    TopBar,
    LinuxDetails,
    System,
}

impl Page {
    pub const ALL: &'static [(Page, Icon, &'static str)] = &[
        (Page::Home, Icon::Home, "Inicio y Perfiles"),
        (Page::ShutdownFx, Icon::Effects, "Apagado FX"),
        (Page::Taskbar, Icon::Taskbar, "Barra de Tareas"),
        (Page::TopBar, Icon::TopBar, "Barra Linux"),
        (Page::LinuxDetails, Icon::Terminal, "Detalles Linux"),
        (Page::System, Icon::Settings, "Sistema y Atajos"),
    ];

    pub fn index(self) -> usize {
        match self {
            Page::Home => 0,
            Page::ShutdownFx => 1,
            Page::Taskbar => 2,
            Page::TopBar => 3,
            Page::LinuxDetails => 4,
            Page::System => 5,
        }
    }
}

pub struct ControlCenterUi {
    pub page: Page,
    prev_page_idx: usize,
    page_enter_ts: Instant,
    page_dir: f32,
    motion: MotionEngine,
    backdrop: AmbientBackdropCache,
    pub status_toast: Option<(String, Instant)>,
    pub confirm_restore_modal: bool,
}

impl Default for ControlCenterUi {
    fn default() -> Self {
        Self {
            page: Page::Home,
            prev_page_idx: 0,
            page_enter_ts: Instant::now(),
            page_dir: 1.0,
            motion: MotionEngine::new(),
            backdrop: AmbientBackdropCache::default(),
            status_toast: None,
            confirm_restore_modal: false,
        }
    }
}

impl ControlCenterUi {
    pub fn show_toast(&mut self, msg: impl Into<String>) {
        self.status_toast = Some((msg.into(), Instant::now()));
        self.motion
            .reset_spring(egui::Id::unique("winux_toast_enter"), 0.0);
    }

    pub fn motion(&self) -> &MotionEngine {
        &self.motion
    }

    pub fn motion_mut(&mut self) -> &mut MotionEngine {
        &mut self.motion
    }

    pub fn set_page(&mut self, next: Page) {
        if next != self.page {
            let next_idx = next.index();
            self.page_dir = if next_idx > self.prev_page_idx {
                1.0
            } else {
                -1.0
            };
            self.prev_page_idx = next_idx;
            self.page = next;
            self.page_enter_ts = Instant::now();
            self.motion.mark_active();
        }
    }

    /// Forces entrance animations settled for deterministic idle tests.
    pub fn advance_page_elapsed(&mut self, secs: f32) {
        self.page_enter_ts = Instant::now() - std::time::Duration::from_secs_f32(secs.max(0.0));
    }

    fn card_entrance(&mut self, idx: usize) -> EntranceAnim {
        let elapsed = self.page_enter_ts.elapsed().as_secs_f32();
        self.motion.entrance(elapsed, idx, self.page_dir)
    }

    pub fn render(
        &mut self,
        ui: &mut Ui,
        cfg: &mut WinuxConfig,
        platform_summary: &str,
    ) -> ControlCenterActions {
        let mut actions = ControlCenterActions::default();
        let accent = hex_to_color32(&cfg.system.accent_color);
        let ui_mode = UiQualityMode::from_key(&cfg.system.ui_mode);
        let is_quality = ui_mode.is_quality();
        let ctx = ui.ctx().clone();
        let win_w = ui.available_width();
        let sidebar_w = (win_w * 0.22).clamp(196.0, 232.0);
        let pad_x: i8 = if win_w < 840.0 { 16 } else { 24 };

        self.motion.set_quality_mode(ui_mode);
        self.motion.begin_frame(&ctx);

        // Paint cached Liquid Glass silk-wave backdrop (Quality) or flat fill (Performance).
        self.backdrop
            .paint_for_mode(ui, ui.max_rect(), accent, ui_mode);

        let wall_tex = if self.page == Page::Taskbar {
            Some(self.backdrop.preview_texture_id(&ctx, accent))
        } else {
            None
        };

        // Responsive frosted-glass sidebar with exact sliding active pill.
        egui::Panel::left("winux_sidebar")
            .exact_size(sidebar_w)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(surface_fill_for_mode(
                        GLASS_SIDEBAR_QUALITY,
                        PERF_SIDEBAR_FILL,
                        ui_mode,
                    ))
                    .stroke(Stroke::NONE)
                    .inner_margin(Margin::symmetric(SB_PAD_X, SB_PAD_Y)),
            )
            .show(ui, |ui| {
                let sb_rect = ui.max_rect();
                let div_x = sb_rect.right() + SB_PAD_X as f32 - 0.5;
                ui.painter().line_segment(
                    [
                        egui::pos2(div_x, sb_rect.top() - SB_PAD_Y as f32),
                        egui::pos2(div_x, sb_rect.bottom() + SB_PAD_Y as f32),
                    ],
                    Stroke::new(
                        1.0,
                        surface_fill_for_mode(GLASS_BORDER_HOVER, BORDER_SUBTLE, ui_mode),
                    ),
                );

                // Minimalist Brand header
                ui.horizontal(|ui| {
                    let (emblem_rect, _) =
                        ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                    paint_glass_surface(
                        ui.painter(),
                        emblem_rect,
                        GlassSurfaceSpec {
                            fill: with_alpha(accent, if is_quality { 46 } else { 36 }),
                            border: with_alpha(accent, if is_quality { 130 } else { 96 }),
                            border_width: 1.0,
                            radius: 11,
                            specular_alpha: 195,
                            glow_color: Some(accent),
                            glow_alpha: 34,
                            glow_blur: 8.0,
                        },
                        ui_mode,
                        self.motion.perf_tier(),
                    );
                    paint_icon(
                        ui.painter(),
                        Icon::Brand,
                        emblem_rect.center(),
                        18.0,
                        if is_quality { Color32::WHITE } else { accent },
                    );
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(
                            RichText::new("Winux")
                                .size(19.0)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.label(
                            RichText::new(if is_quality {
                                "alpha 1.3.4 • Liquid Glass"
                            } else {
                                "alpha 1.3.4 • Rendimiento"
                            })
                            .size(10.2)
                            .color(TEXT_MUTED),
                        );
                    });
                });

                ui.add_space(18.0);

                // Navigation list with Shape::Noop slot so the active pill tracks exact row_rects.
                let mut clicked_page: Option<Page> = None;
                let mut row_rects = [Rect::NOTHING; 6];
                let list_w = ui.available_width();
                let nav_h = 36.0;

                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    let pill_slot = ui.painter().add(Shape::Noop);

                    for (idx, &(p, icon, label)) in Page::ALL.iter().enumerate() {
                        let (row_rect, resp) =
                            ui.allocate_exact_size(Vec2::new(list_w, nav_h), Sense::click());
                        row_rects[idx] = row_rect;

                        let active = self.page == p;
                        let anim = self.motion.press_hover(
                            resp.id,
                            resp.hovered(),
                            resp.is_pointer_button_down_on(),
                            resp.clicked(),
                        );
                        let draw_rect = row_rect.scale_from_center(anim.scale);

                        if !active && anim.hover > 0.01 {
                            ui.painter().rect_filled(
                                draw_rect,
                                CornerRadius::same(11),
                                Color32::from_rgba_unmultiplied(
                                    255,
                                    255,
                                    255,
                                    ((if is_quality { 18.0 } else { 12.0 }) * anim.hover) as u8,
                                ),
                            );
                        }

                        let icon_col = if active {
                            accent
                        } else {
                            lerp_color(TEXT_MUTED, TEXT_PRIMARY, anim.hover * 0.85)
                        };
                        let txt_col = if active {
                            TEXT_PRIMARY
                        } else {
                            lerp_color(Color32::from_rgb(0xb2, 0xbc, 0xd0), TEXT_PRIMARY, anim.hover)
                        };

                        paint_icon(
                            ui.painter(),
                            icon,
                            egui::pos2(draw_rect.left() + 19.0, draw_rect.center().y),
                            15.0,
                            icon_col,
                        );
                        ui.painter().text(
                            egui::pos2(draw_rect.left() + 36.0, draw_rect.center().y),
                            Align2::LEFT_CENTER,
                            label,
                            FontId::proportional(12.8),
                            txt_col,
                        );

                        if resp.clicked() {
                            clicked_page = Some(p);
                        }
                    }

                    let first_top = row_rects[0].top();
                    let last_top = row_rects[Page::ALL.len() - 1].top();
                    let target_y = row_rects[self.page.index()].top();
                    let smooth_y = self
                        .motion
                        .spring_from(
                            egui::Id::unique("winux_sidebar_pill_y"),
                            target_y,
                            target_y,
                            SpringSpec::SMOOTH,
                        )
                        .clamp(first_top, last_top);

                    let pill_rect = Rect::from_min_size(
                        egui::pos2(row_rects[0].left(), smooth_y),
                        Vec2::new(list_w, nav_h),
                    );
                    let bar_rect = Rect::from_center_size(
                        egui::pos2(pill_rect.left() + 3.5, pill_rect.center().y),
                        Vec2::new(2.5, 16.0),
                    );

                    let mut pill_shapes = build_glass_surface_shapes(
                        pill_rect,
                        GlassSurfaceSpec {
                            fill: surface_fill_for_mode(
                                tint_glass(
                                    Color32::from_rgba_unmultiplied(255, 255, 255, 30),
                                    accent,
                                    0.20,
                                ),
                                tint_glass(PERF_CONTROL_HOVER, accent, 0.22),
                                ui_mode,
                            ),
                            border: surface_fill_for_mode(
                                GLASS_BORDER_HOVER,
                                with_alpha(accent, 96),
                                ui_mode,
                            ),
                            border_width: 1.0,
                            radius: 11,
                            specular_alpha: 195,
                            glow_color: Some(accent),
                            glow_alpha: 30,
                            glow_blur: 4.0,
                        },
                        ui_mode,
                        self.motion.perf_tier(),
                    );
                    pill_shapes.push(Shape::from(eframe::egui::epaint::RectShape::filled(
                        bar_rect,
                        CornerRadius::same(2),
                        accent,
                    )));
                    ui.painter().set(pill_slot, Shape::Vec(pill_shapes));
                });

                if let Some(next) = clicked_page {
                    self.set_page(next);
                }

                // Bottom Liquid Glass action dock with clickable Quality / Performance toggle pill.
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                    let (status_rect, status_resp) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 30.0),
                        Sense::click(),
                    );
                    let pill_anim = self.motion.press_hover(
                        status_resp.id,
                        status_resp.hovered(),
                        status_resp.is_pointer_button_down_on(),
                        status_resp.clicked(),
                    );
                    let draw_status = status_rect.scale_from_center(pill_anim.scale);
                    paint_glass_surface(
                        ui.painter(),
                        draw_status,
                        GlassSurfaceSpec {
                            fill: surface_fill_for_mode(
                                lerp_color(
                                    GLASS_CONTROL_FILL,
                                    Color32::from_rgba_unmultiplied(255, 255, 255, 34),
                                    pill_anim.hover,
                                ),
                                lerp_color(PERF_CONTROL_FILL, PERF_CONTROL_HOVER, pill_anim.hover),
                                ui_mode,
                            ),
                            border: surface_fill_for_mode(
                                lerp_color(GLASS_BORDER, GLASS_BORDER_HOVER, pill_anim.hover),
                                lerp_color(BORDER_SUBTLE, BORDER_CONTROL, pill_anim.hover),
                                ui_mode,
                            ),
                            border_width: 1.0,
                            radius: 10,
                            specular_alpha: (145.0 + 50.0 * pill_anim.hover).round() as u8,
                            glow_color: Some(if is_quality { INFO_CYAN } else { SUCCESS_GREEN }),
                            glow_alpha: (20.0 + 12.0 * pill_anim.hover).round() as u8,
                            glow_blur: 0.0,
                        },
                        ui_mode,
                        self.motion.perf_tier(),
                    );
                    let mode_icon = if is_quality {
                        Icon::Sparkle
                    } else {
                        Icon::Bolt
                    };
                    let mode_col = if is_quality { INFO_CYAN } else { SUCCESS_GREEN };
                    paint_icon(
                        ui.painter(),
                        mode_icon,
                        egui::pos2(draw_status.left() + 14.0, draw_status.center().y),
                        12.0,
                        mode_col,
                    );
                    let status_clip =
                        ui.painter()
                            .with_clip_rect(draw_status.shrink2(Vec2::new(26.0, 2.0)));
                    status_clip.text(
                        egui::pos2(draw_status.left() + 26.0, draw_status.center().y),
                        Align2::LEFT_CENTER,
                        ui_mode.label(),
                        FontId::proportional(10.6),
                        lerp_color(TEXT_MUTED, TEXT_PRIMARY, 0.45 + 0.55 * pill_anim.hover),
                    );
                    if self.motion.has_active_animations() {
                        let fps_lbl = format!("{:.0}", self.motion.fps_estimate());
                        ui.painter().text(
                            egui::pos2(draw_status.right() - 10.0, draw_status.center().y),
                            Align2::RIGHT_CENTER,
                            fps_lbl,
                            FontId::monospace(9.8),
                            mode_col,
                        );
                    }
                    if status_resp
                        .on_hover_text(format!(
                            "Clic para cambiar entre Modo Calidad y Modo Rendimiento\n{platform_summary}"
                        ))
                        .clicked()
                    {
                        if is_quality {
                            cfg.system.ui_mode = "performance".to_string();
                            self.show_toast("Modo Rendimiento activado (plano ligero)");
                        } else {
                            cfg.system.ui_mode = "quality".to_string();
                            self.show_toast("Modo Calidad activado (Liquid Glass + reflejos)");
                        }
                        actions.ui_mode_changed = true;
                        actions.config_changed = true;
                    }

                    ui.add_space(8.0);
                    if glass_button_icon(
                        ui,
                        &mut self.motion,
                        Icon::Power,
                        "Menú de Energía",
                        accent,
                        true,
                    )
                    .clicked()
                    {
                        actions.open_power_menu = true;
                    }
                    ui.add_space(6.0);
                    if primary_button_icon(
                        ui,
                        &mut self.motion,
                        Icon::Play,
                        "Probar Agujero Negro",
                        accent,
                        true,
                    )
                    .clicked()
                    {
                        actions.preview_animation = Some("black_hole".to_string());
                    }
                });
            });

        // Responsive centered main content area over the calm Obsidian backdrop.
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(Margin::symmetric(pad_x, 20)),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let avail = ui.available_width();
                        if avail > CONTENT_MAX_W {
                            let side = (avail - CONTENT_MAX_W) * 0.5;
                            ui.horizontal(|ui| {
                                ui.add_space(side);
                                ui.vertical(|ui| {
                                    ui.set_width(CONTENT_MAX_W);
                                    self.render_active_page(ui, cfg, accent, wall_tex, &mut actions);
                                });
                            });
                        } else {
                            self.render_active_page(ui, cfg, accent, wall_tex, &mut actions);
                        }
                    });
            });

        glass_toast(&ctx, &mut self.motion, &mut self.status_toast, accent);

        if let Some(confirmed) =
            glass_confirm_modal(&ctx, &mut self.motion, self.confirm_restore_modal, accent)
        {
            if confirmed {
                actions.restore_all_defaults = true;
            }
            self.confirm_restore_modal = false;
        }

        self.motion.end_frame(&ctx);
        actions
    }

    fn render_active_page(
        &mut self,
        ui: &mut Ui,
        cfg: &mut WinuxConfig,
        accent: Color32,
        wall_tex: Option<TextureId>,
        actions: &mut ControlCenterActions,
    ) {
        match self.page {
            Page::Home => self.render_home(ui, cfg, accent, actions),
            Page::ShutdownFx => self.render_shutdown_fx(ui, cfg, accent, actions),
            Page::Taskbar => self.render_taskbar(ui, cfg, accent, wall_tex, actions),
            Page::TopBar => self.render_topbar(ui, cfg, accent, actions),
            Page::LinuxDetails => self.render_linux(ui, cfg, accent, actions),
            Page::System => self.render_system(ui, cfg, accent, actions),
        }
    }

    fn mark_custom(cfg: &mut WinuxConfig, actions: &mut ControlCenterActions) {
        cfg.active_preset = "custom".to_string();
        actions.config_changed = true;
    }

    fn quick_status_chip(
        ui: &mut Ui,
        motion: &mut MotionEngine,
        id_salt: &str,
        title: &str,
        value: &str,
        dot_color: Color32,
        entrance: EntranceAnim,
    ) -> bool {
        let desired = Vec2::new(ui.available_width(), 54.0);
        let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
        if ui.is_rect_visible(rect) {
            let anim = motion.press_hover(
                ui.make_persistent_id(id_salt),
                resp.hovered(),
                resp.is_pointer_button_down_on(),
                resp.clicked(),
            );
            let draw_rect = rect
                .translate(Vec2::new(0.0, entrance.offset_y * 0.35))
                .scale_from_center(anim.scale * entrance.scale);
            let mode = motion.quality_mode();
            paint_glass_surface(
                ui.painter(),
                draw_rect,
                GlassSurfaceSpec {
                    fill: multiply_alpha(
                        surface_fill_for_mode(
                            lerp_color(GLASS_CARD_FILL, GLASS_CARD_HOVER, anim.hover),
                            lerp_color(PERF_CARD_FILL, PERF_CARD_HOVER, anim.hover),
                            mode,
                        ),
                        entrance.alpha,
                    ),
                    border: multiply_alpha(
                        surface_fill_for_mode(
                            lerp_color(GLASS_BORDER, GLASS_BORDER_HOVER, anim.hover),
                            lerp_color(BORDER_SUBTLE, BORDER_CONTROL, anim.hover),
                            mode,
                        ),
                        entrance.alpha,
                    ),
                    border_width: 1.0,
                    radius: 14,
                    specular_alpha: ((145.0 + 60.0 * anim.hover) * entrance.alpha).round() as u8,
                    glow_color: Some(dot_color),
                    glow_alpha: (22.0 * entrance.alpha).round() as u8,
                    glow_blur: 6.0 * entrance.alpha,
                },
                mode,
                motion.perf_tier(),
            );
            let p = ui.painter();
            let dot = egui::pos2(draw_rect.left() + 14.0, draw_rect.top() + 18.0);
            p.circle_filled(dot, 3.2, multiply_alpha(dot_color, entrance.alpha));

            let clip = p.with_clip_rect(Rect::from_min_max(
                draw_rect.left_top() + Vec2::new(0.0, 2.0),
                draw_rect.right_bottom() - Vec2::new(26.0, 2.0),
            ));
            clip.text(
                egui::pos2(draw_rect.left() + 24.0, draw_rect.top() + 18.0),
                Align2::LEFT_CENTER,
                title,
                FontId::proportional(10.6),
                multiply_alpha(TEXT_MUTED, entrance.alpha),
            );
            clip.text(
                egui::pos2(draw_rect.left() + 14.0, draw_rect.bottom() - 16.0),
                Align2::LEFT_CENTER,
                value,
                FontId::proportional(13.0),
                multiply_alpha(TEXT_PRIMARY, entrance.alpha),
            );
            paint_icon(
                p,
                Icon::ChevronRight,
                egui::pos2(draw_rect.right() - 16.0, draw_rect.center().y),
                12.0,
                multiply_alpha(lerp_color(TEXT_MUTED, dot_color, anim.hover), entrance.alpha),
            );
        }
        resp.clicked()
    }

    fn render_home(
        &mut self,
        ui: &mut Ui,
        cfg: &mut WinuxConfig,
        accent: Color32,
        actions: &mut ControlCenterActions,
    ) {
        let ui_mode = self.motion.quality_mode();
        let e0 = self.card_entrance(0);
        page_header(
            ui,
            "Bienvenido a Winux alpha 1.3.4",
            "Liquid Glassmorphism con Barra Linux adaptable, personalización total y apagado instantáneo.",
            e0,
        );

        let avail_w = ui.available_width();
        let e1 = self.card_entrance(1);
        let hero_slot = ui.painter().add(Shape::Noop);
        let hero_frame = Frame::NONE.inner_margin(Margin::symmetric(20, 18));

        let hero_resp = hero_frame.show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.set_opacity(e1.alpha);
            let stacked = avail_w < 640.0;
            if stacked {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Liquid Glass + Modo Rendimiento")
                            .size(16.5)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    ui.add_space(5.0);
                    ui.label(
                        RichText::new(
                            "Cada botón, interruptor y tarjeta luce cristal refractivo con reflejos curvos \
                             en Modo Calidad, o plano ultraligero en Modo Rendimiento. Escala 0.97 estilo Apple.",
                        )
                        .size(12.3)
                        .color(TEXT_MUTED),
                    );
                    ui.add_space(12.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                        if primary_button_icon(
                            ui,
                            &mut self.motion,
                            Icon::Play,
                            "Agujero Negro",
                            accent,
                            false,
                        )
                        .clicked()
                        {
                            actions.preview_animation = Some("black_hole".to_string());
                        }
                        if glass_button_icon(
                            ui,
                            &mut self.motion,
                            Icon::Effects,
                            "Supernova",
                            accent,
                            false,
                        )
                        .clicked()
                        {
                            actions.preview_animation = Some("supernova".to_string());
                        }
                        if glass_button_icon(
                            ui,
                            &mut self.motion,
                            Icon::Power,
                            "Energía",
                            accent,
                            false,
                        )
                        .clicked()
                        {
                            actions.open_power_menu = true;
                        }
                    });
                });
            } else {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_max_width((ui.available_width() - 224.0).max(190.0));
                        ui.label(
                            RichText::new("Liquid Glass + Modo Rendimiento")
                                .size(16.5)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.add_space(5.0);
                        ui.label(
                            RichText::new(
                                "Cristal refractivo con reflejos direccionales curvos en Modo Calidad o interfaz \
                                 plana ultraligera en Modo Rendimiento. Animaciones Apple con escala 0.97 y meta de 30+ FPS.",
                            )
                            .size(12.3)
                            .color(TEXT_MUTED),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 7.0;
                            ui.allocate_ui(Vec2::new(206.0, 35.0), |ui| {
                                if primary_button_icon(
                                    ui,
                                    &mut self.motion,
                                    Icon::Play,
                                    "Probar Agujero Negro",
                                    accent,
                                    true,
                                )
                                .clicked()
                                {
                                    actions.preview_animation = Some("black_hole".to_string());
                                }
                            });
                            ui.allocate_ui(Vec2::new(206.0, 32.0), |ui| {
                                if glass_button_icon(
                                    ui,
                                    &mut self.motion,
                                    Icon::Effects,
                                    "Probar Supernova",
                                    accent,
                                    true,
                                )
                                .clicked()
                                {
                                    actions.preview_animation = Some("supernova".to_string());
                                }
                            });
                            ui.allocate_ui(Vec2::new(206.0, 32.0), |ui| {
                                if glass_button_icon(
                                    ui,
                                    &mut self.motion,
                                    Icon::Power,
                                    "Menú de Energía",
                                    accent,
                                    true,
                                )
                                .clicked()
                                {
                                    actions.open_power_menu = true;
                                }
                            });
                        });
                    });
                });
            }
        });
        let hero_shapes = build_glass_surface_shapes(
            hero_resp.response.rect,
            GlassSurfaceSpec {
                fill: multiply_alpha(
                    surface_fill_for_mode(
                        tint_glass(GLASS_CARD_FILL, accent, 0.16),
                        tint_glass(PERF_CARD_FILL, accent, 0.12),
                        ui_mode,
                    ),
                    e1.alpha,
                ),
                border: multiply_alpha(
                    surface_fill_for_mode(GLASS_BORDER_HOVER, BORDER_CONTROL, ui_mode),
                    e1.alpha,
                ),
                border_width: 1.0,
                radius: 18,
                specular_alpha: (215.0 * e1.alpha).round() as u8,
                glow_color: Some(accent),
                glow_alpha: (34.0 * e1.alpha).round() as u8,
                glow_blur: 16.0 * e1.alpha,
            },
            ui_mode,
            self.motion.perf_tier(),
        );
        ui.painter().set(hero_slot, Shape::Vec(hero_shapes));

        // Interactive Quick-Status Glass Chips
        ui.add_space(10.0);
        let e2 = self.card_entrance(2);
        let cur_anim_lbl = AnimationKind::from_key(&cfg.shutdown_fx.animation).short_label();
        let tb_lbl = if cfg.taskbar.enabled {
            match cfg.taskbar.style.as_str() {
                "acrylic" => "Acrílica",
                "blur" => "Blur",
                "transparent" => "Transparente",
                "solid" => "Sólida",
                "hidden" => "Oculta",
                _ => "Activa",
            }
        } else {
            "Original"
        };
        let top_lbl = if cfg.top_bar.enabled {
            "Activada"
        } else {
            "Desactivada"
        };
        let tb_dot = if cfg.taskbar.enabled {
            INFO_CYAN
        } else {
            TEXT_MUTED
        };
        let top_dot = if cfg.top_bar.enabled {
            SUCCESS_GREEN
        } else {
            WARNING_AMBER
        };

        let mut jump_page: Option<Page> = None;
        if avail_w < 540.0 {
            if Self::quick_status_chip(
                ui,
                &mut self.motion,
                "chip_fx",
                "Animación activa",
                cur_anim_lbl,
                accent,
                e2,
            ) {
                jump_page = Some(Page::ShutdownFx);
            }
            ui.add_space(6.0);
            if Self::quick_status_chip(
                ui,
                &mut self.motion,
                "chip_tb",
                "Barra de tareas",
                tb_lbl,
                tb_dot,
                e2,
            ) {
                jump_page = Some(Page::Taskbar);
            }
            ui.add_space(6.0);
            if Self::quick_status_chip(
                ui,
                &mut self.motion,
                "chip_top",
                "Barra Linux",
                top_lbl,
                top_dot,
                e2,
            ) {
                jump_page = Some(Page::TopBar);
            }
        } else {
            ui.columns(3, |cols| {
                if Self::quick_status_chip(
                    &mut cols[0],
                    &mut self.motion,
                    "chip_fx",
                    "Animación activa",
                    cur_anim_lbl,
                    accent,
                    e2,
                ) {
                    jump_page = Some(Page::ShutdownFx);
                }
                if Self::quick_status_chip(
                    &mut cols[1],
                    &mut self.motion,
                    "chip_tb",
                    "Barra de tareas",
                    tb_lbl,
                    tb_dot,
                    e2,
                ) {
                    jump_page = Some(Page::Taskbar);
                }
                if Self::quick_status_chip(
                    &mut cols[2],
                    &mut self.motion,
                    "chip_top",
                    "Barra Linux",
                    top_lbl,
                    top_dot,
                    e2,
                ) {
                    jump_page = Some(Page::TopBar);
                }
            });
        }
        if let Some(p) = jump_page {
            self.set_page(p);
        }

        section_label(ui, "PERFILES LISTOS EN 1 CLIC");
        let presets = cached_presets();
        if avail_w < 540.0 {
            for (idx, meta) in presets.iter().enumerate() {
                let ent = self.card_entrance(3 + idx / 2);
                if preset_card(ui, &mut self.motion, meta, cfg.active_preset == meta.key, ent) {
                    actions.apply_preset = Some(meta.key.to_string());
                }
                ui.add_space(6.0);
            }
        } else {
            let col_gap = 10.0;
            let card_w = (ui.available_width() - col_gap) * 0.5;
            for (row_idx, pair) in presets.chunks(2).enumerate() {
                let ent = self.card_entrance(3 + row_idx);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = col_gap;
                    for meta in pair {
                        ui.allocate_ui(Vec2::new(card_w, 96.0), |ui| {
                            if preset_card(
                                ui,
                                &mut self.motion,
                                meta,
                                cfg.active_preset == meta.key,
                                ent,
                            ) {
                                actions.apply_preset = Some(meta.key.to_string());
                            }
                        });
                    }
                });
                ui.add_space(6.0);
            }
        }

        section_label(ui, "ACCIONES RÁPIDAS");
        if avail_w < 560.0 {
            if glass_button_icon(
                ui,
                &mut self.motion,
                Icon::Launcher,
                "Lanzador Rofi",
                accent,
                true,
            )
            .clicked()
            {
                actions.toggle_rofi = true;
            }
            ui.add_space(6.0);
            if glass_button_icon(
                ui,
                &mut self.motion,
                Icon::Shortcut,
                "Acceso directo",
                accent,
                true,
            )
            .clicked()
            {
                actions.create_shortcut = true;
            }
            ui.add_space(6.0);
            if danger_button_icon(
                ui,
                &mut self.motion,
                Icon::Restore,
                "Restaurar Windows",
                true,
            )
            .clicked()
            {
                self.confirm_restore_modal = true;
            }
        } else {
            ui.columns(3, |cols| {
                if glass_button_icon(
                    &mut cols[0],
                    &mut self.motion,
                    Icon::Launcher,
                    "Lanzador Rofi",
                    accent,
                    true,
                )
                .clicked()
                {
                    actions.toggle_rofi = true;
                }
                if glass_button_icon(
                    &mut cols[1],
                    &mut self.motion,
                    Icon::Shortcut,
                    "Acceso directo",
                    accent,
                    true,
                )
                .clicked()
                {
                    actions.create_shortcut = true;
                }
                if danger_button_icon(
                    &mut cols[2],
                    &mut self.motion,
                    Icon::Restore,
                    "Restaurar Windows",
                    true,
                )
                .clicked()
                {
                    self.confirm_restore_modal = true;
                }
            });
        }
    }

    fn render_shutdown_fx(
        &mut self,
        ui: &mut Ui,
        cfg: &mut WinuxConfig,
        accent: Color32,
        actions: &mut ControlCenterActions,
    ) {
        let e0 = self.card_entrance(0);
        page_header(
            ui,
            "Animaciones de Apagado",
            "Motor nativo GPU (WGSL) y fallback multicore (Rayon) para 60–240+ FPS fluidos.",
            e0,
        );

        let cur_anim = AnimationKind::from_key(&cfg.shutdown_fx.animation);
        let e1 = self.card_entrance(1);
        setting_card(
            ui,
            &mut self.motion,
            "Animación principal",
            "Efecto cinematográfico reproducido a pantalla completa.",
            accent,
            e1,
            |ui, _| {
                egui::ComboBox::from_id_salt("fx_anim")
                    .width(210.0)
                    .selected_text(cur_anim.spanish_name())
                    .show_ui(ui, |ui| {
                        for k in AnimationKind::ALL {
                            if ui
                                .selectable_value(
                                    &mut cfg.shutdown_fx.animation,
                                    k.as_key().to_string(),
                                    k.spanish_name(),
                                )
                                .changed()
                            {
                                Self::mark_custom(cfg, actions);
                            }
                        }
                    });
            },
        );

        let e2 = self.card_entrance(2);
        setting_card(
            ui,
            &mut self.motion,
            "Motor de renderizado",
            "GPU WGSL usa tu tarjeta gráfica; CPU Multicore es ideal sin GPU dedicada.",
            accent,
            e2,
            |ui, m| {
                if glass_segmented(
                    ui,
                    m,
                    "fx_render_seg",
                    &mut cfg.shutdown_fx.render_mode,
                    &[("gpu", "GPU WGSL"), ("cpu_fast", "CPU Rayon")],
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        let e3 = self.card_entrance(3);
        setting_card(
            ui,
            &mut self.motion,
            "Mostrar contador de FPS en vivo",
            "Muestra FPS, ms/frame y motor activo en la esquina superior derecha.",
            accent,
            e3,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.shutdown_fx.show_fps, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        let pal_label = match BlackHolePalette::from_key(&cfg.shutdown_fx.black_hole_palette) {
            BlackHolePalette::Interstellar => "Interstellar (Dorado)",
            BlackHolePalette::CosmicViolet => "Violeta Cósmico",
            BlackHolePalette::BlueStar => "Estrella Azul",
            BlackHolePalette::Crimson => "Carmesí",
        };
        let e4 = self.card_entrance(4);
        setting_card(
            ui,
            &mut self.motion,
            "Paleta del Agujero Negro",
            "Color del disco de acreción, plasma y chispas gravitacionales.",
            accent,
            e4,
            |ui, _| {
                egui::ComboBox::from_id_salt("fx_pal")
                    .width(200.0)
                    .selected_text(pal_label)
                    .show_ui(ui, |ui| {
                        for (k, lbl) in [
                            ("interstellar", "Interstellar (Dorado)"),
                            ("cosmic_violet", "Violeta Cósmico"),
                            ("blue_star", "Estrella Azul"),
                            ("crimson", "Carmesí"),
                        ] {
                            if ui
                                .selectable_value(
                                    &mut cfg.shutdown_fx.black_hole_palette,
                                    k.to_string(),
                                    lbl,
                                )
                                .changed()
                            {
                                Self::mark_custom(cfg, actions);
                            }
                        }
                    });
            },
        );

        let e5 = self.card_entrance(5);
        setting_card(
            ui,
            &mut self.motion,
            "Origen de la singularidad",
            "El agujero negro / supernova nace en el centro o donde tengas el ratón.",
            accent,
            e5,
            |ui, m| {
                if glass_segmented(
                    ui,
                    m,
                    "fx_orig_seg",
                    &mut cfg.shutdown_fx.origin,
                    &[("center", "Centro"), ("cursor", "Cursor")],
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        let dur_txt = format!("{:.1} s", cfg.shutdown_fx.duration_seconds);
        let e6 = self.card_entrance(6);
        setting_card(
            ui,
            &mut self.motion,
            "Duración de la animación",
            "Tiempo total antes de ejecutar la acción de energía.",
            accent,
            e6,
            |ui, m| {
                if glass_slider_f32(
                    ui,
                    m,
                    "fx_dur_slider",
                    &mut cfg.shutdown_fx.duration_seconds,
                    1.5..=6.0,
                    &dur_txt,
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        let mut int_pct = (cfg.shutdown_fx.intensity * 100.0).round() as i32;
        let int_txt = format!("{int_pct}%");
        let e7 = self.card_entrance(7);
        setting_card(
            ui,
            &mut self.motion,
            "Intensidad del remolino / explosión",
            "Controla la fuerza de succión gravitacional o distorsión.",
            accent,
            e7,
            |ui, m| {
                if glass_slider_i32(
                    ui,
                    m,
                    "fx_int_slider",
                    &mut int_pct,
                    50..=200,
                    &int_txt,
                    accent,
                ) {
                    cfg.shutdown_fx.intensity = int_pct as f32 / 100.0;
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        let e8 = self.card_entrance(8);
        setting_card(
            ui,
            &mut self.motion,
            "Sonido cinematográfico sintetizado",
            "Audio sub-grave (Agujero Negro, Supernova), Glitch o chasquido CRT.",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.shutdown_fx.play_sound, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        setting_card(
            ui,
            &mut self.motion,
            "Distribución en modo Systemd TTY",
            "Encabezado que aparece en la consola estilo Linux.",
            accent,
            e8,
            |ui, _| {
                egui::ComboBox::from_id_salt("fx_distro")
                    .width(200.0)
                    .selected_text(&cfg.shutdown_fx.systemd_distro)
                    .show_ui(ui, |ui| {
                        for d in [
                            "Arch Linux",
                            "Winux OS",
                            "Ubuntu 24.04",
                            "Fedora Workstation",
                            "Debian GNU/Linux",
                        ] {
                            if ui
                                .selectable_value(
                                    &mut cfg.shutdown_fx.systemd_distro,
                                    d.to_string(),
                                    d,
                                )
                                .changed()
                            {
                                Self::mark_custom(cfg, actions);
                            }
                        }
                    });
            },
        );

        setting_card(
            ui,
            &mut self.motion,
            "Escuchar cierre nativo de Windows (experimental)",
            "Usa Ctrl+Alt+P o el acceso directo para la experiencia completa sin interrupciones.",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(
                    ui,
                    m,
                    &mut cfg.shutdown_fx.intercept_windows_shutdown,
                    accent,
                )
                .changed()
                {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        section_label(ui, "PROBAR AHORA (SEGURO — NO APAGA TU EQUIPO)");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
            for kind in AnimationKind::ALL {
                let lbl = kind.short_label();
                if *kind == AnimationKind::BlackHole || *kind == AnimationKind::Supernova {
                    if primary_button_icon(ui, &mut self.motion, Icon::Play, lbl, accent, false)
                        .clicked()
                    {
                        actions.preview_animation = Some(kind.as_key().to_string());
                    }
                } else if glass_button_icon(ui, &mut self.motion, Icon::Play, lbl, accent, false)
                    .clicked()
                {
                    actions.preview_animation = Some(kind.as_key().to_string());
                }
            }
        });
    }

    fn render_taskbar(
        &mut self,
        ui: &mut Ui,
        cfg: &mut WinuxConfig,
        accent: Color32,
        wall_tex: Option<TextureId>,
        actions: &mut ControlCenterActions,
    ) {
        let e0 = self.card_entrance(0);
        page_header(
            ui,
            "Barra de Tareas de Windows",
            "Modifica transparencia, color, dock flotante, alineación y visibilidad con vista previa animada.",
            e0,
        );
        if let Some(tex) = wall_tex {
            taskbar_preview(ui, &mut self.motion, &cfg.taskbar, tex);
        }

        let e1 = self.card_entrance(1);
        setting_card(
            ui,
            &mut self.motion,
            "Activar personalización de barra",
            "Aplica los estilos en vivo sobre Shell_TrayWnd (Windows 10/11).",
            accent,
            e1,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.taskbar.enabled, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        let e2 = self.card_entrance(2);
        setting_card(
            ui,
            &mut self.motion,
            "Estilo de fondo",
            "Cambia el material de composición DWM.",
            accent,
            e2,
            |ui, _| {
                let cur_lbl = match cfg.taskbar.style.as_str() {
                    "acrylic" => "Acrílico",
                    "blur" => "Desenfoque (Blur)",
                    "transparent" => "Transparente",
                    "solid" => "Color sólido",
                    "hidden" => "Ocultar barra",
                    _ => "Por defecto",
                };
                egui::ComboBox::from_id_salt("tb_style")
                    .width(180.0)
                    .selected_text(cur_lbl)
                    .show_ui(ui, |ui| {
                        for (k, lbl) in [
                            ("acrylic", "Acrílico"),
                            ("blur", "Desenfoque (Blur)"),
                            ("transparent", "Transparente"),
                            ("solid", "Color sólido"),
                            ("hidden", "Ocultar barra"),
                            ("default", "Por defecto"),
                        ] {
                            if ui
                                .selectable_value(&mut cfg.taskbar.style, k.to_string(), lbl)
                                .changed()
                            {
                                Self::mark_custom(cfg, actions);
                            }
                        }
                    });
            },
        );

        let e3 = self.card_entrance(3);
        setting_card(
            ui,
            &mut self.motion,
            "Color de tinte",
            "Color base para acrílico, blur o sólido.",
            accent,
            e3,
            |ui, m| {
                if color_swatch(ui, m, "tb_color", &mut cfg.taskbar.color) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        let op_txt = format!("{}", cfg.taskbar.opacity);
        let e4 = self.card_entrance(4);
        setting_card(
            ui,
            &mut self.motion,
            "Opacidad (0–255)",
            "Intensidad del tinte aplicado.",
            accent,
            e4,
            |ui, m| {
                if glass_slider_i32(
                    ui,
                    m,
                    "tb_opacity_slider",
                    &mut cfg.taskbar.opacity,
                    0..=255,
                    &op_txt,
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        let e5 = self.card_entrance(5);
        setting_card(
            ui,
            &mut self.motion,
            "Cambio dinámico al maximizar ventana",
            "Al maximizar una ventana, expande el dock y aplica un estilo más legible.",
            accent,
            e5,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.taskbar.dynamic_on_maximize, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        let e6 = self.card_entrance(6);
        setting_card(
            ui,
            &mut self.motion,
            "Estilo cuando hay ventana maximizada",
            "",
            accent,
            e6,
            |ui, _| {
                let max_lbl = match cfg.taskbar.maximized_style.as_str() {
                    "solid" => "Sólido",
                    "acrylic" => "Acrílico",
                    "blur" => "Blur",
                    _ => "Por defecto",
                };
                egui::ComboBox::from_id_salt("tb_max")
                    .width(155.0)
                    .selected_text(max_lbl)
                    .show_ui(ui, |ui| {
                        for (k, lbl) in [
                            ("solid", "Sólido"),
                            ("acrylic", "Acrílico"),
                            ("blur", "Blur"),
                            ("default", "Por defecto"),
                        ] {
                            if ui
                                .selectable_value(
                                    &mut cfg.taskbar.maximized_style,
                                    k.to_string(),
                                    lbl,
                                )
                                .changed()
                            {
                                Self::mark_custom(cfg, actions);
                            }
                        }
                    });
            },
        );

        section_label(ui, "MODO DOCK FLOTANTE (ESTILO LINUX/MACOS)");
        let e7 = self.card_entrance(7);
        setting_card(
            ui,
            &mut self.motion,
            "Recortar como dock flotante",
            "Convierte la barra en isla flotante y limpia el espacio recortado sin recuadro negro.",
            accent,
            e7,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.taskbar.floating_dock, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let mx_txt = format!("{}%", cfg.taskbar.dock_margin_percent);
        let e8 = self.card_entrance(8);
        setting_card(
            ui,
            &mut self.motion,
            "Margen lateral del dock",
            "",
            accent,
            e8,
            |ui, m| {
                if glass_slider_i32(
                    ui,
                    m,
                    "tb_dock_margin",
                    &mut cfg.taskbar.dock_margin_percent,
                    0..=30,
                    &mx_txt,
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let rad_txt = format!("{} px", cfg.taskbar.dock_corner_radius);
        setting_card(
            ui,
            &mut self.motion,
            "Radio de esquinas",
            "",
            accent,
            e8,
            |ui, m| {
                if glass_slider_i32(
                    ui,
                    m,
                    "tb_dock_rad",
                    &mut cfg.taskbar.dock_corner_radius,
                    0..=28,
                    &rad_txt,
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        section_label(ui, "OPCIONES DEL REGISTRO DE WINDOWS 11 (REVERSIBLES)");
        setting_card(
            ui,
            &mut self.motion,
            "Alineación de iconos",
            "Guarda respaldo antes de modificar.",
            accent,
            e8,
            |ui, m| {
                if glass_segmented(
                    ui,
                    m,
                    "tb_align_seg",
                    &mut cfg.taskbar.alignment,
                    &[("center", "Centrado"), ("left", "Izquierda")],
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Tamaño de la barra",
            "",
            accent,
            e8,
            |ui, m| {
                if glass_segmented(
                    ui,
                    m,
                    "tb_size_seg",
                    &mut cfg.taskbar.size,
                    &[("small", "Pequeña"), ("normal", "Normal"), ("large", "Grande")],
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Ocultar automáticamente",
            "Se revela al acercar el cursor.",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.taskbar.auto_hide, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Ocultar búsqueda",
            "",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.taskbar.hide_search, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Ocultar vista de tareas",
            "",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.taskbar.hide_task_view, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Ocultar widgets",
            "",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.taskbar.hide_widgets, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Mostrar segundos en el reloj",
            "",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.taskbar.show_clock_seconds, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        ui.add_space(6.0);
        if ui.available_width() < 540.0 {
            if primary_button_icon(
                ui,
                &mut self.motion,
                Icon::Check,
                "Aplicar Registro",
                accent,
                true,
            )
            .clicked()
            {
                actions.apply_taskbar_registry = true;
            }
            ui.add_space(6.0);
            if glass_button_icon(
                ui,
                &mut self.motion,
                Icon::Refresh,
                "Reiniciar Explorer",
                accent,
                true,
            )
            .clicked()
            {
                actions.restart_explorer = true;
            }
            ui.add_space(6.0);
            if danger_button_icon(
                ui,
                &mut self.motion,
                Icon::Restore,
                "Restaurar barra",
                true,
            )
            .clicked()
            {
                actions.restore_taskbar_only = true;
            }
        } else {
            ui.columns(3, |cols| {
                if primary_button_icon(
                    &mut cols[0],
                    &mut self.motion,
                    Icon::Check,
                    "Aplicar Registro",
                    accent,
                    true,
                )
                .clicked()
                {
                    actions.apply_taskbar_registry = true;
                }
                if glass_button_icon(
                    &mut cols[1],
                    &mut self.motion,
                    Icon::Refresh,
                    "Reiniciar Explorer",
                    accent,
                    true,
                )
                .clicked()
                {
                    actions.restart_explorer = true;
                }
                if danger_button_icon(
                    &mut cols[2],
                    &mut self.motion,
                    Icon::Restore,
                    "Restaurar barra",
                    true,
                )
                .clicked()
                {
                    actions.restore_taskbar_only = true;
                }
            });
        }
    }

    fn render_topbar(
        &mut self,
        ui: &mut Ui,
        cfg: &mut WinuxConfig,
        accent: Color32,
        actions: &mut ControlCenterActions,
    ) {
        let e0 = self.card_entrance(0);
        page_header(
            ui,
            "Barra Linux (Waybar / Polybar)",
            "Personaliza geometría, colores, reloj, espacios de trabajo, adaptación de ventanas y energía prearmada.",
            e0,
        );

        let e1 = self.card_entrance(1);
        setting_card(
            ui,
            &mut self.motion,
            "Activar Barra Linux",
            "Muestra una barra flotante, en islas o completa con telemetría en vivo.",
            accent,
            e1,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.top_bar.enabled, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let e2 = self.card_entrance(2);
        setting_card(
            ui,
            &mut self.motion,
            "Reservar espacio de pantalla (AppBar)",
            "Registra el área reservada en Windows para que las ventanas maximizadas no tapen la barra.",
            accent,
            e2,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.top_bar.reserve_screen_space, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let e3 = self.card_entrance(3);
        setting_card(
            ui,
            &mut self.motion,
            "Adaptar ventanas abiertas automáticamente",
            "Desplaza o reajusta las ventanas que estén invadiendo el espacio de la Barra Linux.",
            accent,
            e3,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.top_bar.adapt_open_windows, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let e4 = self.card_entrance(4);
        setting_card(
            ui,
            &mut self.motion,
            "Confirmar apagado con animación precargada",
            "Al pulsar apagar en la Barra Linux, precarga el efecto y pregunta si estás seguro antes de iniciar.",
            accent,
            e4,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.top_bar.confirm_power_action, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        section_label(ui, "ESTILO Y GEOMETRÍA");
        let e5 = self.card_entrance(5);
        setting_card(
            ui,
            &mut self.motion,
            "Estilo visual",
            "",
            accent,
            e5,
            |ui, m| {
                if glass_segmented(
                    ui,
                    m,
                    "tp_style_seg",
                    &mut cfg.top_bar.style,
                    &[
                        ("floating_pill", "Píldora"),
                        ("islands", "Islas"),
                        ("full_bar", "Completa"),
                    ],
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let e6 = self.card_entrance(6);
        setting_card(ui, &mut self.motion, "Posición", "", accent, e6, |ui, m| {
            if glass_segmented(
                ui,
                m,
                "tp_pos_seg",
                &mut cfg.top_bar.position,
                &[("top", "Superior"), ("bottom", "Inferior")],
                accent,
            ) {
                Self::mark_custom(cfg, actions);
            }
        });
        let h_txt = format!("{} px", cfg.top_bar.height);
        let e7 = self.card_entrance(7);
        setting_card(
            ui,
            &mut self.motion,
            "Altura de la barra",
            "",
            accent,
            e7,
            |ui, m| {
                if glass_slider_i32(
                    ui,
                    m,
                    "tp_height_slider",
                    &mut cfg.top_bar.height,
                    28..=44,
                    &h_txt,
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let rad_txt = format!("{} px", cfg.top_bar.corner_radius);
        let e8 = self.card_entrance(8);
        setting_card(
            ui,
            &mut self.motion,
            "Radio de esquinas",
            "Se aplica en estilos Píldora e Islas.",
            accent,
            e8,
            |ui, m| {
                if glass_slider_i32(
                    ui,
                    m,
                    "tp_radius_slider",
                    &mut cfg.top_bar.corner_radius,
                    0..=22,
                    &rad_txt,
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let mx_txt = format!("{} px", cfg.top_bar.margin_x);
        setting_card(
            ui,
            &mut self.motion,
            "Margen lateral (píldora/islas)",
            "",
            accent,
            e8,
            |ui, m| {
                if glass_slider_i32(
                    ui,
                    m,
                    "tp_mx_slider",
                    &mut cfg.top_bar.margin_x,
                    0..=64,
                    &mx_txt,
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let my_txt = format!("{} px", cfg.top_bar.margin_y);
        setting_card(
            ui,
            &mut self.motion,
            "Margen vertical (píldora/islas)",
            "",
            accent,
            e8,
            |ui, m| {
                if glass_slider_i32(
                    ui,
                    m,
                    "tp_my_slider",
                    &mut cfg.top_bar.margin_y,
                    0..=24,
                    &my_txt,
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        section_label(ui, "COLORES Y TRANSPARENCIA");
        let op_txt = format!("{}", cfg.top_bar.opacity);
        setting_card(
            ui,
            &mut self.motion,
            "Opacidad de la barra",
            "",
            accent,
            e8,
            |ui, m| {
                if glass_slider_i32(
                    ui,
                    m,
                    "tp_opacity_slider",
                    &mut cfg.top_bar.opacity,
                    60..=255,
                    &op_txt,
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Color de fondo de Barra Linux",
            "",
            accent,
            e8,
            |ui, m| {
                if color_swatch(ui, m, "tp_bg_col", &mut cfg.top_bar.bg_color) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Usar acento personalizado en Barra Linux",
            "Desactivado: sigue el color de acento global.",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.top_bar.use_custom_accent, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Color de acento de Barra Linux",
            "",
            accent,
            e8,
            |ui, m| {
                if color_swatch(ui, m, "tp_acc_col", &mut cfg.top_bar.accent_color) {
                    cfg.top_bar.use_custom_accent = true;
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        section_label(ui, "LANZADOR, ESPACIOS Y RELOJ");
        setting_card(
            ui,
            &mut self.motion,
            "Mostrar botón lanzador (Rofi)",
            "",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.top_bar.show_launcher_button, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Texto del botón lanzador",
            "Máximo 18 caracteres.",
            accent,
            e8,
            |ui, _| {
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut cfg.top_bar.launcher_label)
                            .desired_width(160.0),
                    )
                    .changed()
                {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Indicador de espacios de trabajo",
            "",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.top_bar.show_workspaces, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let ws_txt = format!("{}", cfg.top_bar.workspace_count);
        setting_card(
            ui,
            &mut self.motion,
            "Cantidad de espacios de trabajo",
            "Entre 1 y 8 espacios numerados.",
            accent,
            e8,
            |ui, m| {
                if glass_slider_i32(
                    ui,
                    m,
                    "tp_ws_count",
                    &mut cfg.top_bar.workspace_count,
                    1..=8,
                    &ws_txt,
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Título de ventana activa",
            "",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.top_bar.show_active_window, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Reloj central",
            "",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.top_bar.show_clock, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Formato 24 horas",
            "Desactivado: formato 12 horas AM/PM.",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.top_bar.clock_24h, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Mostrar fecha en el reloj",
            "",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.top_bar.clock_show_date, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Mostrar segundos en el reloj Linux",
            "",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.top_bar.clock_show_seconds, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        section_label(ui, "TELEMETRÍA Y ENERGÍA");
        let toggles: [(&str, &mut bool); 5] = [
            ("Uso de CPU", &mut cfg.top_bar.show_cpu),
            ("Uso de RAM", &mut cfg.top_bar.show_ram),
            ("Velocidad de red", &mut cfg.top_bar.show_network),
            ("Batería (portátiles)", &mut cfg.top_bar.show_battery),
            ("Botón de energía Winux", &mut cfg.top_bar.show_power_button),
        ];
        let mut changed = false;
        for (lbl, flag) in toggles {
            setting_card(ui, &mut self.motion, lbl, "", accent, e8, |ui, m| {
                if toggle_switch(ui, m, flag, accent).changed() {
                    changed = true;
                }
            });
        }
        if changed {
            Self::mark_custom(cfg, actions);
        }
    }

    fn render_linux(
        &mut self,
        ui: &mut Ui,
        cfg: &mut WinuxConfig,
        accent: Color32,
        actions: &mut ControlCenterActions,
    ) {
        let e0 = self.card_entrance(0);
        page_header(
            ui,
            "Detalles Opcionales de Linux",
            "Personaliza por completo Rofi, Hyprland, Picom, Tiling con huecos y WinuxFetch — 100% reversible.",
            e0,
        );

        section_label(ui, "LANZADOR RÁPIDO (ROFI / WOFI)");
        let e1 = self.card_entrance(1);
        setting_card(
            ui,
            &mut self.motion,
            "Activar lanzador Rofi",
            "Busca apps, calcula '= 12*8', ejecuta '> cmd' o ':supernova'.",
            accent,
            e1,
            |ui, m| {
                ui.horizontal(|ui| {
                    if glass_button_icon(ui, m, Icon::Launcher, "Probar", accent, false).clicked() {
                        actions.toggle_rofi = true;
                    }
                    if toggle_switch(ui, m, &mut cfg.linux_details.rofi_enabled, accent).changed() {
                        Self::mark_custom(cfg, actions);
                    }
                });
            },
        );
        let e2 = self.card_entrance(2);
        let rofi_hk_valid = parse_hotkey(&cfg.linux_details.rofi_hotkey).is_ok();
        setting_card(
            ui,
            &mut self.motion,
            "Atajo global de Rofi",
            if rofi_hk_valid {
                "Atajo válido. Ejemplo: Alt+Space o Ctrl+Space."
            } else {
                "Atajo inválido (ejemplo válido: Alt+Space)."
            },
            accent,
            e2,
            |ui, _| {
                ui.horizontal(|ui| {
                    let badge_col = if rofi_hk_valid {
                        SUCCESS_GREEN
                    } else {
                        WARNING_AMBER
                    };
                    ui.label(
                        RichText::new(if rofi_hk_valid { "OK" } else { "!" })
                            .monospace()
                            .strong()
                            .size(11.0)
                            .color(badge_col),
                    );
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut cfg.linux_details.rofi_hotkey)
                                .desired_width(148.0),
                        )
                        .changed()
                    {
                        Self::mark_custom(cfg, actions);
                    }
                });
            },
        );
        let e3 = self.card_entrance(3);
        let rw_txt = format!("{} px", cfg.linux_details.rofi_width);
        setting_card(
            ui,
            &mut self.motion,
            "Ancho de la ventana Rofi",
            "",
            accent,
            e3,
            |ui, m| {
                if glass_slider_i32(
                    ui,
                    m,
                    "lx_rofi_w",
                    &mut cfg.linux_details.rofi_width,
                    380..=820,
                    &rw_txt,
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let e4 = self.card_entrance(4);
        let rmax_txt = format!("{}", cfg.linux_details.rofi_max_results);
        setting_card(
            ui,
            &mut self.motion,
            "Resultados máximos en Rofi",
            "",
            accent,
            e4,
            |ui, m| {
                if glass_slider_i32(
                    ui,
                    m,
                    "lx_rofi_max",
                    &mut cfg.linux_details.rofi_max_results,
                    6..=40,
                    &rmax_txt,
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let e5 = self.card_entrance(5);
        let rop_txt = format!("{}", cfg.linux_details.rofi_opacity);
        setting_card(
            ui,
            &mut self.motion,
            "Opacidad de Rofi",
            "",
            accent,
            e5,
            |ui, m| {
                if glass_slider_i32(
                    ui,
                    m,
                    "lx_rofi_op",
                    &mut cfg.linux_details.rofi_opacity,
                    120..=255,
                    &rop_txt,
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let e6 = self.card_entrance(6);
        let rrad_txt = format!("{} px", cfg.linux_details.rofi_corner_radius);
        setting_card(
            ui,
            &mut self.motion,
            "Radio de esquinas de Rofi",
            "",
            accent,
            e6,
            |ui, m| {
                if glass_slider_i32(
                    ui,
                    m,
                    "lx_rofi_rad",
                    &mut cfg.linux_details.rofi_corner_radius,
                    6..=26,
                    &rrad_txt,
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let e7 = self.card_entrance(7);
        setting_card(
            ui,
            &mut self.motion,
            "Color de fondo de Rofi",
            "",
            accent,
            e7,
            |ui, m| {
                if color_swatch(ui, m, "lx_rofi_bg", &mut cfg.linux_details.rofi_bg_color) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let e8 = self.card_entrance(8);
        setting_card(
            ui,
            &mut self.motion,
            "Usar acento personalizado en Rofi",
            "",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.linux_details.rofi_use_custom_accent, accent)
                    .changed()
                {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Color de acento de Rofi",
            "",
            accent,
            e8,
            |ui, m| {
                if color_swatch(ui, m, "lx_rofi_acc", &mut cfg.linux_details.rofi_accent_color) {
                    cfg.linux_details.rofi_use_custom_accent = true;
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Texto de ayuda (placeholder)",
            "",
            accent,
            e8,
            |ui, _| {
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut cfg.linux_details.rofi_placeholder)
                            .desired_width(210.0),
                    )
                    .changed()
                {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        section_label(ui, "BORDES, ESQUINAS Y BARRA DE TÍTULO (HYPRLAND / DWM)");
        setting_card(
            ui,
            &mut self.motion,
            "Activar bordes Hyprland",
            "Colorea ventana activa e inactivas en Windows 11.",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(
                    ui,
                    m,
                    &mut cfg.linux_details.hyprland_borders_enabled,
                    accent,
                )
                .changed()
                {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Color de borde activo",
            "",
            accent,
            e8,
            |ui, m| {
                if color_swatch(ui, m, "lx_bcol", &mut cfg.linux_details.border_color) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Color de borde inactivo",
            "",
            accent,
            e8,
            |ui, m| {
                if color_swatch(
                    ui,
                    m,
                    "lx_ibcol",
                    &mut cfg.linux_details.inactive_border_color,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Ocultar borde en ventanas inactivas",
            "Muestra el contorno de color solo en la ventana enfocada.",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(
                    ui,
                    m,
                    &mut cfg.linux_details.hyprland_hide_inactive_border,
                    accent,
                )
                .changed()
                {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Excluir ventanas maximizadas (bordes)",
            "",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(
                    ui,
                    m,
                    &mut cfg.linux_details.hyprland_exclude_maximized,
                    accent,
                )
                .changed()
                {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Estilo de esquinas de ventana",
            "",
            accent,
            e8,
            |ui, m| {
                if glass_segmented(
                    ui,
                    m,
                    "lx_corners_seg",
                    &mut cfg.linux_details.window_corners,
                    &[
                        ("default", "Default"),
                        ("round", "Redonda"),
                        ("round_small", "Suave"),
                        ("square", "Cuadrada"),
                    ],
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Colorear barra de título nativa (Win11)",
            "Aplica DWMWA_CAPTION_COLOR a las ventanas compatibles.",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(
                    ui,
                    m,
                    &mut cfg.linux_details.hyprland_titlebar_enabled,
                    accent,
                )
                .changed()
                {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Color de barra de título",
            "",
            accent,
            e8,
            |ui, m| {
                if color_swatch(
                    ui,
                    m,
                    "lx_tb_col",
                    &mut cfg.linux_details.hyprland_titlebar_color,
                ) {
                    cfg.linux_details.hyprland_titlebar_enabled = true;
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        section_label(ui, "TRANSPARENCIA DE VENTANAS (ESTILO PICOM)");
        setting_card(
            ui,
            &mut self.motion,
            "Atenuar ventanas en segundo plano",
            "Limpia automáticamente WS_EX_LAYERED al desactivar.",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.linux_details.picom_opacity_enabled, accent)
                    .changed()
                {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let p_op = format!("{}%", cfg.linux_details.inactive_window_opacity);
        setting_card(
            ui,
            &mut self.motion,
            "Opacidad de ventanas inactivas",
            "",
            accent,
            e8,
            |ui, m| {
                if glass_slider_i32(
                    ui,
                    m,
                    "lx_picom_op",
                    &mut cfg.linux_details.inactive_window_opacity,
                    70..=100,
                    &p_op,
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let pa_op = format!("{}%", cfg.linux_details.active_window_opacity);
        setting_card(
            ui,
            &mut self.motion,
            "Opacidad de ventana activa",
            "",
            accent,
            e8,
            |ui, m| {
                if glass_slider_i32(
                    ui,
                    m,
                    "lx_picom_act_op",
                    &mut cfg.linux_details.active_window_opacity,
                    85..=100,
                    &pa_op,
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Excluir ventanas maximizadas (opacidad)",
            "",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(
                    ui,
                    m,
                    &mut cfg.linux_details.picom_exclude_maximized,
                    accent,
                )
                .changed()
                {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        section_label(ui, "TILING CON HUECOS (GAPS)");
        setting_card(
            ui,
            &mut self.motion,
            "Atajos de tiling (Ctrl+Alt+Flechas)",
            "Mitad izquierda, derecha, superior o inferior respetando Barra Linux.",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.linux_details.tiling_enabled, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Activar cuadrantes (Ctrl+Alt+1..4)",
            "Acomoda ventanas en las 4 esquinas del monitor activo.",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(
                    ui,
                    m,
                    &mut cfg.linux_details.tiling_quadrants_enabled,
                    accent,
                )
                .changed()
                {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let gap_txt = format!("{} px", cfg.linux_details.tiling_gap);
        setting_card(
            ui,
            &mut self.motion,
            "Hueco (gap) interior entre ventanas",
            "",
            accent,
            e8,
            |ui, m| {
                if glass_slider_i32(
                    ui,
                    m,
                    "lx_tile_gap",
                    &mut cfg.linux_details.tiling_gap,
                    0..=28,
                    &gap_txt,
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let ogap_txt = format!("{} px", cfg.linux_details.tiling_outer_gap);
        setting_card(
            ui,
            &mut self.motion,
            "Margen (gap) exterior de pantalla",
            "",
            accent,
            e8,
            |ui, m| {
                if glass_slider_i32(
                    ui,
                    m,
                    "lx_tile_ogap",
                    &mut cfg.linux_details.tiling_outer_gap,
                    0..=40,
                    &ogap_txt,
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        section_label(ui, "HUD DE ESCRITORIO WINUXFETCH");
        setting_card(
            ui,
            &mut self.motion,
            "Mostrar WinuxFetch en el escritorio",
            "Se separa automáticamente de la Barra Linux (superior o inferior).",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.linux_details.winuxfetch_enabled, accent).changed()
                {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Posición del widget",
            "",
            accent,
            e8,
            |ui, _| {
                let lbl = match cfg.linux_details.winuxfetch_position.as_str() {
                    "top_left" => "Superior izquierda",
                    "bottom_right" => "Inferior derecha",
                    "bottom_left" => "Inferior izquierda",
                    _ => "Superior derecha",
                };
                egui::ComboBox::from_id_salt("lx_fpos")
                    .width(175.0)
                    .selected_text(lbl)
                    .show_ui(ui, |ui| {
                        for (k, l) in [
                            ("top_right", "Superior derecha"),
                            ("top_left", "Superior izquierda"),
                            ("bottom_right", "Inferior derecha"),
                            ("bottom_left", "Inferior izquierda"),
                        ] {
                            if ui
                                .selectable_value(
                                    &mut cfg.linux_details.winuxfetch_position,
                                    k.to_string(),
                                    l,
                                )
                                .changed()
                            {
                                Self::mark_custom(cfg, actions);
                            }
                        }
                    });
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Estilo de logo ASCII",
            "",
            accent,
            e8,
            |ui, _| {
                let logo_lbl = match cfg.linux_details.winuxfetch_logo_style.as_str() {
                    "arch" => "Arch Linux",
                    "tux" => "Tux",
                    "minimal" => "Minimal",
                    "none" => "Sin logo",
                    _ => "Winux",
                };
                egui::ComboBox::from_id_salt("lx_flogo")
                    .width(160.0)
                    .selected_text(logo_lbl)
                    .show_ui(ui, |ui| {
                        for (k, l) in [
                            ("winux", "Winux"),
                            ("arch", "Arch Linux"),
                            ("tux", "Tux"),
                            ("minimal", "Minimal"),
                            ("none", "Sin logo"),
                        ] {
                            if ui
                                .selectable_value(
                                    &mut cfg.linux_details.winuxfetch_logo_style,
                                    k.to_string(),
                                    l,
                                )
                                .changed()
                            {
                                Self::mark_custom(cfg, actions);
                            }
                        }
                    });
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Título personalizado (vacío = winux@host)",
            "",
            accent,
            e8,
            |ui, _| {
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut cfg.linux_details.winuxfetch_title)
                            .hint_text("winux@equipo")
                            .desired_width(180.0),
                    )
                    .changed()
                {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let f_op = format!("{}", cfg.linux_details.winuxfetch_opacity);
        setting_card(
            ui,
            &mut self.motion,
            "Opacidad de WinuxFetch",
            "",
            accent,
            e8,
            |ui, m| {
                if glass_slider_i32(
                    ui,
                    m,
                    "lx_fetch_op",
                    &mut cfg.linux_details.winuxfetch_opacity,
                    80..=255,
                    &f_op,
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Color de fondo de WinuxFetch",
            "",
            accent,
            e8,
            |ui, m| {
                if color_swatch(
                    ui,
                    m,
                    "lx_fetch_bg",
                    &mut cfg.linux_details.winuxfetch_bg_color,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Usar acento personalizado en WinuxFetch",
            "",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(
                    ui,
                    m,
                    &mut cfg.linux_details.winuxfetch_use_custom_accent,
                    accent,
                )
                .changed()
                {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Color de acento de WinuxFetch",
            "",
            accent,
            e8,
            |ui, m| {
                if color_swatch(
                    ui,
                    m,
                    "lx_fetch_acc",
                    &mut cfg.linux_details.winuxfetch_accent_color,
                ) {
                    cfg.linux_details.winuxfetch_use_custom_accent = true;
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let frad_txt = format!("{} px", cfg.linux_details.winuxfetch_corner_radius);
        setting_card(
            ui,
            &mut self.motion,
            "Radio de esquinas de WinuxFetch",
            "",
            accent,
            e8,
            |ui, m| {
                if glass_slider_i32(
                    ui,
                    m,
                    "lx_fetch_rad",
                    &mut cfg.linux_details.winuxfetch_corner_radius,
                    0..=24,
                    &frad_txt,
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let fm_txt = format!("{} px", cfg.linux_details.winuxfetch_margin);
        setting_card(
            ui,
            &mut self.motion,
            "Margen desde los bordes",
            "",
            accent,
            e8,
            |ui, m| {
                if glass_slider_i32(
                    ui,
                    m,
                    "lx_fetch_m",
                    &mut cfg.linux_details.winuxfetch_margin,
                    8..=64,
                    &fm_txt,
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Permitir clics a través (click-through)",
            "",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.linux_details.winuxfetch_click_through, accent)
                    .changed()
                {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let fetch_toggles: [(&str, &mut bool); 6] = [
            (
                "Mostrar sistema operativo (OS)",
                &mut cfg.linux_details.winuxfetch_show_os,
            ),
            (
                "Mostrar tiempo activo (Uptime)",
                &mut cfg.linux_details.winuxfetch_show_uptime,
            ),
            (
                "Mostrar perfil activo",
                &mut cfg.linux_details.winuxfetch_show_preset,
            ),
            (
                "Mostrar uso de disco",
                &mut cfg.linux_details.winuxfetch_show_disk,
            ),
            (
                "Mostrar barra de CPU",
                &mut cfg.linux_details.winuxfetch_show_cpu,
            ),
            (
                "Mostrar barra de RAM",
                &mut cfg.linux_details.winuxfetch_show_ram,
            ),
        ];
        let mut fetch_changed = false;
        for (lbl, flag) in fetch_toggles {
            setting_card(ui, &mut self.motion, lbl, "", accent, e8, |ui, m| {
                if toggle_switch(ui, m, flag, accent).changed() {
                    fetch_changed = true;
                }
            });
        }
        if fetch_changed {
            Self::mark_custom(cfg, actions);
        }
    }

    fn render_system(
        &mut self,
        ui: &mut Ui,
        cfg: &mut WinuxConfig,
        accent: Color32,
        actions: &mut ControlCenterActions,
    ) {
        let e0 = self.card_entrance(0);
        page_header(
            ui,
            "Sistema, Atajos y Perfiles",
            "Configura el modo visual, el acento del cristal, atajos globales e inicio automático.",
            e0,
        );

        let e1 = self.card_entrance(1);
        setting_card(
            ui,
            &mut self.motion,
            "Modo visual de la aplicación",
            "Calidad activa Liquid Glass, reflejos curvos y sombras suaves; Rendimiento usa diseño plano ultraligero.",
            accent,
            e1,
            |ui, m| {
                if glass_segmented(
                    ui,
                    m,
                    "sys_ui_mode",
                    &mut cfg.system.ui_mode,
                    &[("quality", "Calidad"), ("performance", "Rendimiento")],
                    accent,
                ) {
                    actions.ui_mode_changed = true;
                    actions.config_changed = true;
                }
            },
        );

        let e2 = self.card_entrance(2);
        setting_card(
            ui,
            &mut self.motion,
            "Color de acento global",
            "Actualiza el fondo ambiental de cristal, los controles, la Barra Linux y Rofi.",
            accent,
            e2,
            |ui, m| {
                if color_swatch(ui, m, "sys_accent", &mut cfg.system.accent_color) {
                    actions.accent_changed = true;
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        let e3 = self.card_entrance(3);
        setting_card(
            ui,
            &mut self.motion,
            "Paletas rápidas de acento",
            "Cambia al instante el tinte del cristal de Winux alpha 1.3.4.",
            accent,
            e3,
            |ui, m| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    for &(hex, tip) in &QUICK_ACCENTS {
                        let col = hex_to_color32(hex);
                        let is_selected = cfg.system.accent_color.eq_ignore_ascii_case(hex);
                        let (dot_rect, resp) =
                            ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                        let anim = m.press_hover(
                            resp.id,
                            resp.hovered(),
                            resp.is_pointer_button_down_on(),
                            resp.clicked(),
                        );
                        let ring_t = m.spring(
                            resp.id.with("ring"),
                            if is_selected { 1.0 } else { 0.0 },
                            SpringSpec::BOUNCY,
                        );
                        let c = dot_rect.center();
                        let r = 8.2 * anim.scale + 1.2 * anim.hover;
                        if ring_t > 0.02 {
                            ui.painter().circle_stroke(
                                c,
                                r + 3.0,
                                Stroke::new(
                                    1.6,
                                    with_alpha(Color32::WHITE, (205.0 * ring_t) as u8),
                                ),
                            );
                        }
                        ui.painter().circle_filled(c, r, col);
                        if resp.on_hover_text(tip).clicked() {
                            cfg.system.accent_color = hex.to_string();
                            actions.accent_changed = true;
                            Self::mark_custom(cfg, actions);
                        }
                    }
                });
            },
        );

        let e4 = self.card_entrance(4);
        let pwr_hk_valid = parse_hotkey(&cfg.shutdown_fx.power_menu_hotkey).is_ok();
        setting_card(
            ui,
            &mut self.motion,
            "Atajo del Menú de Energía",
            if pwr_hk_valid {
                "Atajo válido. Ejemplo: Ctrl+Alt+P"
            } else {
                "Atajo inválido (ejemplo válido: Ctrl+Alt+P)."
            },
            accent,
            e4,
            |ui, _| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(if pwr_hk_valid { "OK" } else { "!" })
                            .monospace()
                            .strong()
                            .size(11.0)
                            .color(if pwr_hk_valid {
                                SUCCESS_GREEN
                            } else {
                                WARNING_AMBER
                            }),
                    );
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut cfg.shutdown_fx.power_menu_hotkey)
                                .desired_width(148.0),
                        )
                        .changed()
                    {
                        Self::mark_custom(cfg, actions);
                    }
                });
            },
        );
        let e5 = self.card_entrance(5);
        let rofi_hk_valid = parse_hotkey(&cfg.linux_details.rofi_hotkey).is_ok();
        setting_card(
            ui,
            &mut self.motion,
            "Atajo del Lanzador Rofi",
            if rofi_hk_valid {
                "Atajo válido. Ejemplo: Alt+Space"
            } else {
                "Atajo inválido (ejemplo válido: Alt+Space)."
            },
            accent,
            e5,
            |ui, _| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(if rofi_hk_valid { "OK" } else { "!" })
                            .monospace()
                            .strong()
                            .size(11.0)
                            .color(if rofi_hk_valid {
                                SUCCESS_GREEN
                            } else {
                                WARNING_AMBER
                            }),
                    );
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut cfg.linux_details.rofi_hotkey)
                                .desired_width(148.0),
                        )
                        .changed()
                    {
                        Self::mark_custom(cfg, actions);
                    }
                });
            },
        );
        let e6 = self.card_entrance(6);
        setting_card(
            ui,
            &mut self.motion,
            "Iniciar con Windows",
            "Registra Winux en HKCU\\...\\Run.",
            accent,
            e6,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.system.start_with_windows, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let e7 = self.card_entrance(7);
        setting_card(
            ui,
            &mut self.motion,
            "Iniciar minimizado en la bandeja",
            "",
            accent,
            e7,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.system.start_minimized, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let e8 = self.card_entrance(8);
        setting_card(
            ui,
            &mut self.motion,
            "Mantener cambios al cerrar Winux",
            "Desactivado por seguridad: restaura barra/bordes al salir.",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.system.keep_changes_on_exit, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        section_label(ui, "IMPORTAR / EXPORTAR PERFIL JSON");
        if ui.available_width() < 540.0 {
            if glass_button_icon(
                ui,
                &mut self.motion,
                Icon::Export,
                "Exportar perfil...",
                accent,
                true,
            )
            .clicked()
            {
                actions.export_profile = true;
            }
            ui.add_space(6.0);
            if glass_button_icon(
                ui,
                &mut self.motion,
                Icon::Import,
                "Importar perfil...",
                accent,
                true,
            )
            .clicked()
            {
                actions.import_profile = true;
            }
            ui.add_space(6.0);
            if glass_button_icon(
                ui,
                &mut self.motion,
                Icon::Shortcut,
                "Crear acceso directo",
                accent,
                true,
            )
            .clicked()
            {
                actions.create_shortcut = true;
            }
        } else {
            ui.columns(3, |cols| {
                if glass_button_icon(
                    &mut cols[0],
                    &mut self.motion,
                    Icon::Export,
                    "Exportar perfil...",
                    accent,
                    true,
                )
                .clicked()
                {
                    actions.export_profile = true;
                }
                if glass_button_icon(
                    &mut cols[1],
                    &mut self.motion,
                    Icon::Import,
                    "Importar perfil...",
                    accent,
                    true,
                )
                .clicked()
                {
                    actions.import_profile = true;
                }
                if glass_button_icon(
                    &mut cols[2],
                    &mut self.motion,
                    Icon::Shortcut,
                    "Crear acceso directo",
                    accent,
                    true,
                )
                .clicked()
                {
                    actions.create_shortcut = true;
                }
            });
        }

        ui.add_space(16.0);
        let ui_mode = self.motion.quality_mode();
        let stacked_info = ui.available_width() < 540.0;
        let info_slot = ui.painter().add(Shape::Noop);
        let info_frame = Frame::NONE.inner_margin(Margin::symmetric(18, 14));
        let info_resp = info_frame.show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let mode_lbl = ui_mode.label();
            let tier_lbl = self.motion.perf_tier().label();
            let ms_lbl = format!("{:.1} ms/frame", self.motion.frame_ms());
            let draw_badge = |ui: &mut Ui| {
                Frame::new()
                    .fill(with_alpha(accent, if ui_mode.is_quality() { 34 } else { 28 }))
                    .stroke(Stroke::new(
                        1.0,
                        with_alpha(accent, if ui_mode.is_quality() { 118 } else { 90 }),
                    ))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(12, 6))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(
                                RichText::new(format!("{mode_lbl} • {tier_lbl}"))
                                    .size(10.5)
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            );
                            ui.label(RichText::new(&ms_lbl).monospace().size(10.0).color(INFO_CYAN));
                        });
                    });
            };

            if stacked_info {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Winux alpha 1.3.4 — Liquid Glass & Apple Motion")
                            .strong()
                            .size(14.0)
                            .color(TEXT_PRIMARY),
                    );
                    ui.add_space(3.0);
                    ui.label(
                        RichText::new(
                            "Motor Nativo Rust + egui + wgpu. Compatible con perfiles de alpha 1.0–alpha 1.3.2. \
                             Ejecuta `Winux.exe --benchmark` para medir el rendimiento.",
                        )
                        .size(12.0)
                        .color(TEXT_MUTED),
                    );
                    ui.add_space(10.0);
                    draw_badge(ui);
                });
            } else {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_max_width((ui.available_width() - 210.0).max(180.0));
                        ui.label(
                            RichText::new("Winux alpha 1.3.4 — Liquid Glass & Apple Motion")
                                .strong()
                                .size(14.0)
                                .color(TEXT_PRIMARY),
                        );
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(
                                "Motor Nativo Rust + egui + wgpu. Compatible con perfiles de alpha 1.0–alpha 1.3.2. \
                                 Ejecuta `Winux.exe --benchmark` para medir el rendimiento de la UI y los efectos.",
                            )
                            .size(12.0)
                            .color(TEXT_MUTED),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        draw_badge(ui);
                    });
                });
            }
        });
        let info_shapes = build_glass_surface_shapes(
            info_resp.response.rect,
            GlassSurfaceSpec {
                fill: surface_fill_for_mode(GLASS_CARD_FILL, PERF_CARD_FILL, ui_mode),
                border: surface_fill_for_mode(GLASS_BORDER, BORDER_SUBTLE, ui_mode),
                border_width: 1.0,
                radius: 15,
                specular_alpha: 150,
                glow_color: Some(accent),
                glow_alpha: 20,
                glow_blur: 6.0,
            },
            ui_mode,
            self.motion.perf_tier(),
        );
        ui.painter().set(info_slot, Shape::Vec(info_shapes));
    }
}
