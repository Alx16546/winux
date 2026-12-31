use crate::config::{cached_presets, WinuxConfig};
use crate::effects::{AnimationKind, BlackHolePalette};
use crate::ui::motion::{EntranceAnim, MotionEngine, SpringSpec};
use crate::ui::theme::{
    hex_to_color32, lerp_color, multiply_alpha, tint_glass, with_alpha, AmbientBackdropCache,
    GLASS_BORDER, GLASS_BORDER_HOVER, GLASS_CARD_FILL, GLASS_CARD_HOVER, GLASS_CONTROL_FILL,
    GLASS_SIDEBAR_FILL, GLASS_SPECULAR_TOP, INFO_CYAN, SUCCESS_GREEN, TEXT_MUTED, TEXT_PRIMARY,
    WARNING_AMBER,
};
use crate::ui::widgets::{
    apple_button, color_swatch, danger_button, glass_button, glass_confirm_modal, glass_segmented,
    glass_slider_f32, glass_slider_i32, glass_toast, page_header, paint_glass_surface,
    preset_card, primary_button, primary_button_full, section_label, setting_card, taskbar_preview,
    toggle_switch, ButtonSpec, ButtonTone, GlassSurfaceSpec,
};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Margin, Rect, RichText, Sense, Stroke, Ui,
    Vec2,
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

#[derive(Debug, Default)]
pub struct ControlCenterActions {
    pub config_changed: bool,
    pub accent_changed: bool,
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
    pub const ALL: &'static [(Page, &'static str, &'static str)] = &[
        (Page::Home, "✦", "Inicio y Perfiles"),
        (Page::ShutdownFx, "◐", "Apagado FX"),
        (Page::Taskbar, "▬", "Barra de Tareas"),
        (Page::TopBar, "▀", "Barra Linux"),
        (Page::LinuxDetails, "⌘", "Detalles Linux"),
        (Page::System, "⚙", "Sistema y Atajos"),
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
        let ctx = ui.ctx().clone();

        self.motion.begin_frame(&ctx);

        // Paint cached 192x128 ambient glass backdrop once (1 quad, 2 triangles) across window.
        self.backdrop.paint(ui, ui.max_rect(), accent);

        // Frosted Glass Sidebar with sliding macOS selection pill.
        egui::Panel::left("winux_sidebar")
            .exact_size(244.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(GLASS_SIDEBAR_FILL)
                    .stroke(Stroke::NONE)
                    .inner_margin(Margin::symmetric(16, 18)),
            )
            .show(ui, |ui| {
                let sb_rect = ui.max_rect();
                // Crisp vertical glass divider on right edge of sidebar.
                ui.painter().line_segment(
                    [
                        egui::pos2(sb_rect.right() + 15.0, sb_rect.top() - 18.0),
                        egui::pos2(sb_rect.right() + 15.0, sb_rect.bottom() + 18.0),
                    ],
                    Stroke::new(1.0, GLASS_BORDER),
                );

                // Brand header with flat-glass emblem tile
                ui.horizontal(|ui| {
                    let (emblem_rect, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                    paint_glass_surface(
                        ui.painter(),
                        emblem_rect,
                        GlassSurfaceSpec {
                            fill: tint_glass(
                                Color32::from_rgba_unmultiplied(36, 42, 68, 220),
                                accent,
                                0.36,
                            ),
                            border: with_alpha(lerp_color(Color32::WHITE, accent, 0.4), 130),
                            border_width: 1.0,
                            radius: 11,
                            specular_alpha: 78,
                            glow_color: Some(accent),
                            glow_alpha: 32,
                            glow_blur: 12.0,
                        },
                        self.motion.perf_tier(),
                    );
                    ui.painter().text(
                        emblem_rect.center(),
                        Align2::CENTER_CENTER,
                        "❖",
                        FontId::proportional(19.0),
                        Color32::WHITE,
                    );
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(
                            RichText::new("Winux")
                                .size(20.0)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.label(
                            RichText::new("v1.3 • Flat Glass")
                                .size(11.0)
                                .strong()
                                .color(accent),
                        );
                    });
                });

                ui.add_space(18.0);

                // Sliding active glass pill behind sidebar navigation buttons.
                let nav_h = 38.0;
                let nav_gap = 4.0;
                let nav_step = nav_h + nav_gap;
                let list_top = ui.cursor().top();
                let list_w = ui.available_width();
                let target_slot = self.page.index() as f32;
                let smooth_slot = self.motion.spring(
                    egui::Id::unique("winux_sidebar_pill_slot"),
                    target_slot,
                    SpringSpec::SMOOTH,
                );
                let pill_y = list_top + smooth_slot * nav_step;
                let pill_rect =
                    Rect::from_min_size(egui::pos2(ui.cursor().left(), pill_y), Vec2::new(list_w, nav_h));
                paint_glass_surface(
                    ui.painter(),
                    pill_rect,
                    GlassSurfaceSpec {
                        fill: tint_glass(
                            Color32::from_rgba_unmultiplied(46, 54, 82, 185),
                            accent,
                            0.24,
                        ),
                        border: with_alpha(lerp_color(Color32::WHITE, accent, 0.55), 110),
                        border_width: 1.0,
                        radius: 11,
                        specular_alpha: 64,
                        glow_color: Some(accent),
                        glow_alpha: 26,
                        glow_blur: 10.0,
                    },
                    self.motion.perf_tier(),
                );
                // Crisp 3px left glowing indicator pill
                let bar_rect = Rect::from_center_size(
                    egui::pos2(pill_rect.left() + 4.0, pill_rect.center().y),
                    Vec2::new(3.0, 18.0),
                );
                ui.painter().rect_filled(bar_rect, CornerRadius::same(2), accent);

                let mut clicked_page: Option<Page> = None;
                for &(p, icon, label) in Page::ALL {
                    let (row_rect, resp) =
                        ui.allocate_exact_size(Vec2::new(list_w, nav_h), Sense::click());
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
                                (14.0 * anim.hover) as u8,
                            ),
                        );
                    }

                    let icon_col = if active {
                        accent
                    } else {
                        lerp_color(TEXT_MUTED, TEXT_PRIMARY, anim.hover * 0.8)
                    };
                    let txt_col = if active {
                        Color32::WHITE
                    } else {
                        lerp_color(Color32::from_rgb(0xad, 0xb8, 0xd8), TEXT_PRIMARY, anim.hover)
                    };

                    ui.painter().text(
                        egui::pos2(draw_rect.left() + 20.0, draw_rect.center().y),
                        Align2::CENTER_CENTER,
                        icon,
                        FontId::proportional(13.5),
                        icon_col,
                    );
                    ui.painter().text(
                        egui::pos2(draw_rect.left() + 36.0, draw_rect.center().y),
                        Align2::LEFT_CENTER,
                        label,
                        FontId::proportional(13.0),
                        txt_col,
                    );

                    if resp.clicked() {
                        clicked_page = Some(p);
                    }
                    ui.add_space(nav_gap);
                }

                if let Some(next) = clicked_page {
                    self.set_page(next);
                }

                // Bottom frosted action dock
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                    let tier_label = self.motion.perf_tier().label();
                    let status_rect =
                        ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::hover()).0;
                    paint_glass_surface(
                        ui.painter(),
                        status_rect,
                        GlassSurfaceSpec {
                            fill: GLASS_CONTROL_FILL,
                            border: with_alpha(accent, 95),
                            border_width: 1.0,
                            radius: 10,
                            specular_alpha: 28,
                            glow_color: None,
                            glow_alpha: 0,
                            glow_blur: 0.0,
                        },
                        self.motion.perf_tier(),
                    );
                    ui.painter().circle_filled(
                        egui::pos2(status_rect.left() + 13.0, status_rect.center().y),
                        3.5,
                        SUCCESS_GREEN,
                    );
                    ui.painter().text(
                        egui::pos2(status_rect.left() + 23.0, status_rect.center().y),
                        Align2::LEFT_CENTER,
                        if self.motion.has_active_animations() {
                            tier_label
                        } else {
                            platform_summary
                        },
                        FontId::proportional(10.8),
                        TEXT_PRIMARY,
                    );
                    if self.motion.has_active_animations() {
                        let fps_lbl = format!("{:.0} FPS", self.motion.fps_estimate());
                        ui.painter().text(
                            egui::pos2(status_rect.right() - 10.0, status_rect.center().y),
                            Align2::RIGHT_CENTER,
                            fps_lbl,
                            FontId::monospace(10.0),
                            INFO_CYAN,
                        );
                    }

                    ui.add_space(8.0);
                    if glass_button(
                        ui,
                        &mut self.motion,
                        "⏻  Menú de Energía",
                        accent,
                        true,
                    )
                    .clicked()
                    {
                        actions.open_power_menu = true;
                    }
                    ui.add_space(6.0);
                    if primary_button_full(
                        ui,
                        &mut self.motion,
                        "▶  Probar Agujero Negro",
                        accent,
                    )
                    .clicked()
                    {
                        actions.preview_animation = Some("black_hole".to_string());
                    }
                });
            });

        // Transparent main content area showing the ambient glass backdrop behind cards.
        egui::CentralPanel::default()
            .frame(Frame::new().fill(Color32::TRANSPARENT).inner_margin(Margin::symmetric(26, 20)))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.page {
                        Page::Home => self.render_home(ui, cfg, accent, &mut actions),
                        Page::ShutdownFx => self.render_shutdown_fx(ui, cfg, accent, &mut actions),
                        Page::Taskbar => self.render_taskbar(ui, cfg, accent, &mut actions),
                        Page::TopBar => self.render_topbar(ui, cfg, accent, &mut actions),
                        Page::LinuxDetails => self.render_linux(ui, cfg, accent, &mut actions),
                        Page::System => self.render_system(ui, cfg, accent, &mut actions),
                    });
            });

        // Floating Dynamic-Island Toast (never shifts layout).
        glass_toast(&ctx, &mut self.motion, &mut self.status_toast, accent);

        // Frosted Glass Confirmation Modal.
        if let Some(confirmed) =
            glass_confirm_modal(&ctx, &mut self.motion, self.confirm_restore_modal, accent)
        {
            if confirmed {
                actions.restore_all_defaults = true;
            }
            self.confirm_restore_modal = false;
        }

        // Only request continuous repaint when an animation is actually in flight!
        self.motion.end_frame(&ctx);

        actions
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
            paint_glass_surface(
                ui.painter(),
                draw_rect,
                GlassSurfaceSpec {
                    fill: multiply_alpha(
                        lerp_color(GLASS_CARD_FILL, GLASS_CARD_HOVER, anim.hover),
                        entrance.alpha,
                    ),
                    border: multiply_alpha(
                        lerp_color(GLASS_BORDER, with_alpha(dot_color, 155), anim.hover),
                        entrance.alpha,
                    ),
                    border_width: 1.0,
                    radius: 12,
                    specular_alpha: ((32.0 + 36.0 * anim.hover) * entrance.alpha) as u8,
                    glow_color: Some(dot_color),
                    glow_alpha: ((18.0 * anim.hover) * entrance.alpha) as u8,
                    glow_blur: 10.0,
                },
                motion.perf_tier(),
            );
            let p = ui.painter();
            let dot = egui::pos2(draw_rect.left() + 14.0, draw_rect.top() + 18.0);
            p.circle_filled(dot, 3.6, multiply_alpha(dot_color, entrance.alpha));
            p.text(
                egui::pos2(draw_rect.left() + 24.0, draw_rect.top() + 18.0),
                Align2::LEFT_CENTER,
                title,
                FontId::proportional(10.8),
                multiply_alpha(TEXT_MUTED, entrance.alpha),
            );
            p.text(
                egui::pos2(draw_rect.left() + 14.0, draw_rect.bottom() - 16.0),
                Align2::LEFT_CENTER,
                value,
                FontId::proportional(13.0),
                multiply_alpha(TEXT_PRIMARY, entrance.alpha),
            );
            p.text(
                egui::pos2(draw_rect.right() - 14.0, draw_rect.center().y),
                Align2::RIGHT_CENTER,
                "›",
                FontId::proportional(18.0),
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
        let e0 = self.card_entrance(0);
        page_header(
            ui,
            "Bienvenido a Winux v1.3",
            "Interfaz Flat Glassmorphic con física de resortes estilo Apple y optimización adaptativa 30+ FPS.",
            e0,
        );

        // Glass Hero Banner
        let e1 = self.card_entrance(1);
        let hero_frame = Frame::new()
            .fill(multiply_alpha(
                tint_glass(Color32::from_rgba_unmultiplied(24, 29, 48, 196), accent, 0.16),
                e1.alpha,
            ))
            .stroke(Stroke::new(
                1.0,
                multiply_alpha(with_alpha(lerp_color(Color32::WHITE, accent, 0.55), 115), e1.alpha),
            ))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::symmetric(22, 18));

        let hero_resp = hero_frame.show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.set_opacity(e1.alpha);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_max_width((ui.available_width() - 228.0).max(190.0));
                    ui.label(
                        RichText::new("Diseño Cristal Plano + Animaciones Apple")
                            .size(17.0)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    ui.add_space(5.0);
                    ui.label(
                        RichText::new(
                            "Cada botón, interruptor y tarjeta responde con escala elástica 0.97 al pulsar \
                             y físicas de resorte fluidas. Optimizado para mantener 30+ FPS en cualquier PC \
                             sin alterar tus transformaciones de Windows.",
                        )
                        .size(12.5)
                        .color(Color32::from_rgb(0xc8, 0xd2, 0xe8)),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 7.0;
                        let mut b1 = ButtonSpec::new("▶  Probar Agujero Negro", ButtonTone::Primary, accent);
                        b1.min_height = 35.0;
                        b1.full_width = false;
                        ui.allocate_ui(Vec2::new(206.0, 35.0), |ui| {
                            b1.full_width = true;
                            if apple_button(ui, &mut self.motion, b1).clicked() {
                                actions.preview_animation = Some("black_hole".to_string());
                            }
                        });
                        ui.allocate_ui(Vec2::new(206.0, 32.0), |ui| {
                            if glass_button(ui, &mut self.motion, "✦  Probar Supernova", accent, true).clicked()
                            {
                                actions.preview_animation = Some("supernova".to_string());
                            }
                        });
                        ui.allocate_ui(Vec2::new(206.0, 32.0), |ui| {
                            if glass_button(ui, &mut self.motion, "⏻  Menú de Energía", accent, true).clicked() {
                                actions.open_power_menu = true;
                            }
                        });
                    });
                });
            });
        });
        if ui.is_rect_visible(hero_resp.response.rect) {
            let r = hero_resp.response.rect;
            ui.painter().line_segment(
                [egui::pos2(r.left() + 16.0, r.top() + 1.0), egui::pos2(r.right() - 16.0, r.top() + 1.0)],
                Stroke::new(1.0, multiply_alpha(GLASS_SPECULAR_TOP, e1.alpha)),
            );
        }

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
        let mut jump_page: Option<Page> = None;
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
                if cfg.taskbar.enabled {
                    INFO_CYAN
                } else {
                    TEXT_MUTED
                },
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
                if cfg.top_bar.enabled {
                    SUCCESS_GREEN
                } else {
                    WARNING_AMBER
                },
                e2,
            ) {
                jump_page = Some(Page::TopBar);
            }
        });
        if let Some(p) = jump_page {
            self.set_page(p);
        }

        section_label(ui, "PERFILES LISTOS EN 1 CLIC");
        let presets = cached_presets();
        let col_gap = 10.0;
        let card_w = (ui.available_width() - col_gap) * 0.5;
        for (row_idx, pair) in presets.chunks(2).enumerate() {
            let ent = self.card_entrance(3 + row_idx);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = col_gap;
                for meta in pair {
                    ui.allocate_ui(Vec2::new(card_w, 92.0), |ui| {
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

        section_label(ui, "ACCIONES RÁPIDAS");
        ui.columns(3, |cols| {
            if glass_button(&mut cols[0], &mut self.motion, "⌘  Lanzador Rofi", accent, true).clicked()
            {
                actions.toggle_rofi = true;
            }
            if glass_button(
                &mut cols[1],
                &mut self.motion,
                "★  Acceso directo Escritorio",
                accent,
                true,
            )
            .clicked()
            {
                actions.create_shortcut = true;
            }
            if danger_button(&mut cols[2], &mut self.motion, "↺  Restaurar Windows", true).clicked() {
                self.confirm_restore_modal = true;
            }
        });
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
                    .width(220.0)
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
                    .width(205.0)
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
                if glass_slider_i32(ui, m, "fx_int_slider", &mut int_pct, 50..=200, &int_txt, accent)
                {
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
                    .width(205.0)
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
                if toggle_switch(ui, m, &mut cfg.shutdown_fx.intercept_windows_shutdown, accent)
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
                let lbl = format!("▶ {}", kind.short_label());
                if *kind == AnimationKind::BlackHole || *kind == AnimationKind::Supernova {
                    if primary_button(ui, &mut self.motion, &lbl, accent).clicked() {
                        actions.preview_animation = Some(kind.as_key().to_string());
                    }
                } else if glass_button(ui, &mut self.motion, &lbl, accent, false).clicked() {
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
        actions: &mut ControlCenterActions,
    ) {
        let e0 = self.card_entrance(0);
        page_header(
            ui,
            "Barra de Tareas de Windows",
            "Modifica transparencia, color, dock flotante, alineación y visibilidad con vista previa animada.",
            e0,
        );
        taskbar_preview(ui, &mut self.motion, &cfg.taskbar);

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
                    .width(185.0)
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
            "Al maximizar una ventana, cambia a un estilo más legible.",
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
                egui::ComboBox::from_id_salt("tb_max")
                    .width(155.0)
                    .selected_text(&cfg.taskbar.maximized_style)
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
            "Convierte la barra de Windows en una isla flotante redondeada.",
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
        setting_card(ui, &mut self.motion, "Margen lateral del dock", "", accent, e8, |ui, m| {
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
        });
        let rad_txt = format!("{} px", cfg.taskbar.dock_corner_radius);
        setting_card(ui, &mut self.motion, "Radio de esquinas", "", accent, e8, |ui, m| {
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
        });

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
        setting_card(ui, &mut self.motion, "Tamaño de la barra", "", accent, e8, |ui, m| {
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
        });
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
        setting_card(ui, &mut self.motion, "Ocultar búsqueda", "", accent, e8, |ui, m| {
            if toggle_switch(ui, m, &mut cfg.taskbar.hide_search, accent).changed() {
                Self::mark_custom(cfg, actions);
            }
        });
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
        setting_card(ui, &mut self.motion, "Ocultar widgets", "", accent, e8, |ui, m| {
            if toggle_switch(ui, m, &mut cfg.taskbar.hide_widgets, accent).changed() {
                Self::mark_custom(cfg, actions);
            }
        });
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
        ui.columns(3, |cols| {
            if primary_button_full(&mut cols[0], &mut self.motion, "Aplicar Registro", accent)
                .clicked()
            {
                actions.apply_taskbar_registry = true;
            }
            if glass_button(&mut cols[1], &mut self.motion, "Reiniciar Explorer", accent, true)
                .clicked()
            {
                actions.restart_explorer = true;
            }
            if danger_button(&mut cols[2], &mut self.motion, "Restaurar barra", true).clicked() {
                actions.restore_taskbar_only = true;
            }
        });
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
            "Detalle opcional: añade una barra superior o inferior flotante con CPU, RAM, red, espacios y botón de apagado.",
            e0,
        );

        let e1 = self.card_entrance(1);
        setting_card(
            ui,
            &mut self.motion,
            "Activar Barra Linux",
            "Totalmente opcional.",
            accent,
            e1,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.top_bar.enabled, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let e2 = self.card_entrance(2);
        setting_card(ui, &mut self.motion, "Estilo visual", "", accent, e2, |ui, m| {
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
        });
        let e3 = self.card_entrance(3);
        setting_card(ui, &mut self.motion, "Posición", "", accent, e3, |ui, m| {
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
        let e4 = self.card_entrance(4);
        setting_card(ui, &mut self.motion, "Altura de la barra", "", accent, e4, |ui, m| {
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
        });
        let op_txt = format!("{}", cfg.top_bar.opacity);
        let e5 = self.card_entrance(5);
        setting_card(ui, &mut self.motion, "Opacidad de la barra", "", accent, e5, |ui, m| {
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
        });
        let e6 = self.card_entrance(6);
        setting_card(
            ui,
            &mut self.motion,
            "Reservar espacio de pantalla (AppBar)",
            "Evita que las ventanas maximizadas queden debajo de la barra en Windows.",
            accent,
            e6,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.top_bar.reserve_screen_space, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        section_label(ui, "MÓDULOS VISIBLES");
        let e7 = self.card_entrance(7);
        let toggles: [(&str, &mut bool); 8] = [
            (
                "Indicador de espacios de trabajo (1–4)",
                &mut cfg.top_bar.show_workspaces,
            ),
            (
                "Título de ventana activa",
                &mut cfg.top_bar.show_active_window,
            ),
            ("Reloj central", &mut cfg.top_bar.show_clock),
            ("Uso de CPU", &mut cfg.top_bar.show_cpu),
            ("Uso de RAM", &mut cfg.top_bar.show_ram),
            ("Velocidad de red", &mut cfg.top_bar.show_network),
            ("Batería (portátiles)", &mut cfg.top_bar.show_battery),
            ("Botón de energía Winux (⏻)", &mut cfg.top_bar.show_power_button),
        ];
        let mut changed = false;
        for (lbl, flag) in toggles {
            setting_card(ui, &mut self.motion, lbl, "", accent, e7, |ui, m| {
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
            "Inspirado en Hyprland, Rofi, Picom y Fastfetch — todos nativos y 100% reversibles.",
            e0,
        );

        section_label(ui, "LANZADOR RÁPIDO (ROFI / WOFI)");
        let e1 = self.card_entrance(1);
        setting_card(
            ui,
            &mut self.motion,
            "Activar lanzador Rofi (Alt+Space)",
            "Busca apps, calcula '= 12*8', ejecuta '> cmd' o ':supernova'.",
            accent,
            e1,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.linux_details.rofi_enabled, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        section_label(ui, "BORDES Y ESQUINAS ESTILO HYPRLAND (DWM WIN11)");
        let e2 = self.card_entrance(2);
        setting_card(
            ui,
            &mut self.motion,
            "Activar bordes Hyprland",
            "Colorea ventana activa e inactivas.",
            accent,
            e2,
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
        let e3 = self.card_entrance(3);
        setting_card(
            ui,
            &mut self.motion,
            "Color de borde activo",
            "",
            accent,
            e3,
            |ui, m| {
                if color_swatch(ui, m, "lx_bcol", &mut cfg.linux_details.border_color) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let e4 = self.card_entrance(4);
        setting_card(
            ui,
            &mut self.motion,
            "Color de borde inactivo",
            "",
            accent,
            e4,
            |ui, m| {
                if color_swatch(ui, m, "lx_ibcol", &mut cfg.linux_details.inactive_border_color) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let e5 = self.card_entrance(5);
        setting_card(
            ui,
            &mut self.motion,
            "Estilo de esquinas de ventana",
            "",
            accent,
            e5,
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

        section_label(ui, "TRANSPARENCIA DE INACTIVAS (ESTILO PICOM)");
        let e6 = self.card_entrance(6);
        setting_card(
            ui,
            &mut self.motion,
            "Atenuar ventanas en segundo plano",
            "",
            accent,
            e6,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.linux_details.picom_opacity_enabled, accent)
                    .changed()
                {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let p_op = format!("{}%", cfg.linux_details.inactive_window_opacity);
        let e7 = self.card_entrance(7);
        setting_card(
            ui,
            &mut self.motion,
            "Opacidad de ventanas inactivas",
            "",
            accent,
            e7,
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

        section_label(ui, "TILING CON HUECOS (GAPS)");
        let e8 = self.card_entrance(8);
        setting_card(
            ui,
            &mut self.motion,
            "Atajos de tiling (Ctrl+Alt+Flechas)",
            "Acomoda ventanas a izquierda, derecha, arriba o abajo respetando huecos.",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.linux_details.tiling_enabled, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let gap_txt = format!("{} px", cfg.linux_details.tiling_gap);
        setting_card(
            ui,
            &mut self.motion,
            "Hueco (gap) entre ventanas",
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

        section_label(ui, "HUD DE ESCRITORIO WINUXFETCH");
        setting_card(
            ui,
            &mut self.motion,
            "Mostrar WinuxFetch en el escritorio",
            "Especificaciones, uptime, CPU y RAM en vivo.",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.linux_details.winuxfetch_enabled, accent).changed()
                {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(ui, &mut self.motion, "Posición del widget", "", accent, e8, |ui, _| {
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
        });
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
            "Configura el acento del cristal, atajos globales, inicio automático y perfiles JSON.",
            e0,
        );

        let e1 = self.card_entrance(1);
        setting_card(
            ui,
            &mut self.motion,
            "Color de acento global",
            "Actualiza el fondo ambiental de cristal, los controles, la Barra Linux y Rofi.",
            accent,
            e1,
            |ui, m| {
                if color_swatch(ui, m, "sys_accent", &mut cfg.system.accent_color) {
                    actions.accent_changed = true;
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        // One-click Apple / Cosmic Accent Quick-Dots with 0.97 press feedback
        let e2 = self.card_entrance(2);
        setting_card(
            ui,
            &mut self.motion,
            "Paletas rápidas de acento",
            "Cambia al instante el tinte del cristal de Winux v1.3.",
            accent,
            e2,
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
                        let r = 8.5 * anim.scale + 1.5 * anim.hover;
                        if ring_t > 0.02 {
                            ui.painter().circle_stroke(
                                c,
                                r + 3.2,
                                Stroke::new(1.8, with_alpha(Color32::WHITE, (210.0 * ring_t) as u8)),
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

        let e3 = self.card_entrance(3);
        setting_card(
            ui,
            &mut self.motion,
            "Atajo del Menú de Energía",
            "Ejemplo: Ctrl+Alt+P",
            accent,
            e3,
            |ui, _| {
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut cfg.shutdown_fx.power_menu_hotkey)
                            .desired_width(170.0),
                    )
                    .lost_focus()
                {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let e4 = self.card_entrance(4);
        setting_card(
            ui,
            &mut self.motion,
            "Atajo del Lanzador Rofi",
            "Ejemplo: Alt+Space",
            accent,
            e4,
            |ui, _| {
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut cfg.linux_details.rofi_hotkey)
                            .desired_width(170.0),
                    )
                    .lost_focus()
                {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let e5 = self.card_entrance(5);
        setting_card(
            ui,
            &mut self.motion,
            "Iniciar con Windows",
            "Registra Winux en HKCU\\...\\Run.",
            accent,
            e5,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.system.start_with_windows, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let e6 = self.card_entrance(6);
        setting_card(
            ui,
            &mut self.motion,
            "Iniciar minimizado en la bandeja",
            "",
            accent,
            e6,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.system.start_minimized, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let e7 = self.card_entrance(7);
        setting_card(
            ui,
            &mut self.motion,
            "Mantener cambios al cerrar Winux",
            "Desactivado por seguridad: restaura barra/bordes al salir.",
            accent,
            e7,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.system.keep_changes_on_exit, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        section_label(ui, "IMPORTAR / EXPORTAR PERFIL JSON");
        ui.columns(3, |cols| {
            if glass_button(&mut cols[0], &mut self.motion, "Exportar perfil...", accent, true)
                .clicked()
            {
                actions.export_profile = true;
            }
            if glass_button(&mut cols[1], &mut self.motion, "Importar perfil...", accent, true)
                .clicked()
            {
                actions.import_profile = true;
            }
            if glass_button(&mut cols[2], &mut self.motion, "Crear acceso directo", accent, true)
                .clicked()
            {
                actions.create_shortcut = true;
            }
        });

        ui.add_space(16.0);
        let info_frame = Frame::new()
            .fill(GLASS_CARD_FILL)
            .stroke(Stroke::new(1.0, GLASS_BORDER_HOVER))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::symmetric(18, 14));
        let info_resp = info_frame.show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Winux v1.3.0 — Flat Glass & Apple Motion")
                            .strong()
                            .size(14.5)
                            .color(TEXT_PRIMARY),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(
                            "Motor Nativo Rust + egui + wgpu. Compatible con perfiles de v1.0 / v1.1. \
                             Ejecuta `Winux.exe --benchmark` para medir el rendimiento de la UI y los efectos.",
                        )
                        .size(12.0)
                        .color(TEXT_MUTED),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let badge = Frame::new()
                        .fill(with_alpha(accent, 42))
                        .stroke(Stroke::new(1.0, with_alpha(accent, 130)))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(12, 6));
                    badge.show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(
                                RichText::new(self.motion.perf_tier().label())
                                    .size(11.0)
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            );
                            ui.label(
                                RichText::new(format!("{:.1} ms/frame", self.motion.frame_ms()))
                                    .monospace()
                                    .size(10.0)
                                    .color(INFO_CYAN),
                            );
                        });
                    });
                });
            });
        });
        if ui.is_rect_visible(info_resp.response.rect) {
            let r = info_resp.response.rect;
            ui.painter().line_segment(
                [egui::pos2(r.left() + 14.0, r.top() + 1.0), egui::pos2(r.right() - 14.0, r.top() + 1.0)],
                Stroke::new(1.0, GLASS_SPECULAR_TOP),
            );
        }
    }
}
