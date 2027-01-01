use crate::config::{cached_presets, WinuxConfig};
use crate::core::hotkeys::parse_hotkey;
use crate::core::updater::{UpdateStatus, CURRENT_DISPLAY_VERSION, GITHUB_RELEASES_WEB_URL};
use crate::effects::{AnimationKind, BlackHolePalette};
use crate::ui::anim_graphics::paint_animation_graphic;
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::motion::{EntranceAnim, MotionEngine, SpringSpec};
use crate::ui::theme::{
    hex_to_color32, lerp_color, multiply_alpha, tint_glass, with_alpha, AmbientBackdropCache,
    FontStyle, INFO_CYAN, SUCCESS_GREEN, ThemeMode, WARNING_AMBER,
};
use crate::ui::widgets::{
    build_themed_glass_shapes, color_swatch, danger_button_icon, glass_button_icon,
    glass_confirm_modal, glass_segmented, glass_slider_f32, glass_slider_i32, glass_toast,
    page_header, paint_themed_glass_surface, preset_card, primary_button_icon, section_label,
    setting_card, taskbar_preview, toggle_switch, GlassSurfaceSpec,
};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Margin, Rect, RichText, Sense, Shape,
    Stroke, TextureId, Ui, Vec2,
};
use std::time::Instant;

const QUICK_ACCENTS: [(&str, &str); 6] = [
    ("#0a84ff", "Azul"),
    ("#5e5ce6", "Índigo"),
    ("#32ade6", "Celeste"),
    ("#30d158", "Verde"),
    ("#ff9f0a", "Ámbar"),
    ("#ff375f", "Carmín"),
];

const SB_PAD_X: i8 = 14;
const SB_PAD_Y: i8 = 16;
const CONTENT_MAX_W: f32 = 960.0;

#[derive(Debug, Default)]
pub struct ControlCenterActions {
    pub config_changed: bool,
    pub accent_changed: bool,
    pub theme_changed: bool,
    pub font_changed: bool,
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
    pub check_updates_now: bool,
    pub install_update: bool,
    pub open_update_url: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    ShutdownFx,
    Taskbar,
    TopBar,
    Widgets,
    LinuxDetails,
    System,
}

impl Page {
    pub const ALL: &'static [(Page, Icon, &'static str)] = &[
        (Page::Home, Icon::Home, "Resumen"),
        (Page::ShutdownFx, Icon::Effects, "Efectos de energía"),
        (Page::Taskbar, Icon::Taskbar, "Barra de tareas"),
        (Page::TopBar, Icon::TopBar, "Barra superior"),
        (Page::Widgets, Icon::Widgets, "Widgets"),
        (Page::LinuxDetails, Icon::Terminal, "Entorno de escritorio"),
        (Page::System, Icon::Settings, "Sistema"),
    ];

    pub fn index(self) -> usize {
        match self {
            Page::Home => 0,
            Page::ShutdownFx => 1,
            Page::Taskbar => 2,
            Page::TopBar => 3,
            Page::Widgets => 4,
            Page::LinuxDetails => 5,
            Page::System => 6,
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
    last_theme: Option<ThemeMode>,
    pub status_toast: Option<(String, Instant)>,
    pub confirm_restore_modal: bool,
    pub update_status: UpdateStatus,
    pub update_banner_dismissed: bool,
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
            last_theme: None,
            status_toast: None,
            confirm_restore_modal: false,
            update_status: UpdateStatus::Idle,
            update_banner_dismissed: false,
        }
    }
}

impl ControlCenterUi {
    pub fn set_update_status(&mut self, status: UpdateStatus) {
        if matches!(status, UpdateStatus::UpdateAvailable(_)) {
            self.update_banner_dismissed = false;
        }
        self.update_status = status;
    }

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
        let theme_mode = ThemeMode::from_key(&cfg.system.theme_mode);
        let is_light = theme_mode.is_light();
        let ctx = ui.ctx().clone();
        let win_w = ui.available_width();
        let sidebar_w = (win_w * 0.22).clamp(198.0, 236.0);
        let pad_x: i8 = if win_w < 840.0 { 16 } else { 24 };

        self.motion.set_theme_mode(theme_mode);
        self.motion.begin_frame(&ctx);
        let pal = self.motion.palette();

        // Smooth crossfade veil when toggling between Modo Oscuro and Modo Claro.
        if let Some(prev) = self.last_theme
            && prev != theme_mode
        {
            self.motion.trigger_flash(egui::Id::unique("winux_theme_veil"));
        }
        self.last_theme = Some(theme_mode);

        // Paint cached Liquid Glass silk-wave backdrop for the active Light/Dark theme.
        self.backdrop
            .paint_for_theme(ui, ui.max_rect(), accent, theme_mode);

        let wall_tex = if self.page == Page::Taskbar {
            Some(self.backdrop.preview_texture_id(&ctx, accent))
        } else {
            None
        };

        // Responsive frosted-glass sidebar with liquid velocity-stretching active pill.
        egui::Panel::left("winux_sidebar")
            .exact_size(sidebar_w)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(pal.sidebar_fill)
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
                    Stroke::new(1.0, pal.border_hover),
                );

                // Minimalist Brand header
                ui.horizontal(|ui| {
                    let (emblem_rect, _) =
                        ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
                    paint_themed_glass_surface(
                        ui.painter(),
                        emblem_rect,
                        GlassSurfaceSpec {
                            fill: with_alpha(accent, if is_light { 24 } else { 32 }),
                            border: with_alpha(accent, 96),
                            border_width: 1.0,
                            radius: 12,
                            specular_alpha: 100,
                            glow_color: None,
                            glow_alpha: 0,
                            glow_blur: 0.0,
                        },
                        theme_mode,
                        self.motion.perf_tier(),
                    );
                    paint_icon(
                        ui.painter(),
                        Icon::Brand,
                        emblem_rect.center(),
                        17.0,
                        if is_light { accent } else { Color32::WHITE },
                    );
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(
                            RichText::new("Winux")
                                .size(17.5)
                                .strong()
                                .color(pal.text_primary),
                        );
                        ui.label(
                            RichText::new(CURRENT_DISPLAY_VERSION)
                                .size(10.2)
                                .color(pal.text_muted),
                        );
                    });
                });

                ui.add_space(18.0);

                let mut clicked_page: Option<Page> = None;
                let mut row_rects = [Rect::NOTHING; Page::ALL.len()];
                let list_w = ui.available_width();
                let nav_h = 34.0;

                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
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
                        let icon_pop = self.motion.spring(
                            resp.id.with("ipop"),
                            if active || resp.hovered() { 1.0 } else { 0.0 },
                            SpringSpec::ELASTIC,
                        );
                        let draw_rect = row_rect.scale_from_center(anim.scale);

                        if !active && anim.hover > 0.01 {
                            ui.painter().rect_filled(
                                draw_rect,
                                CornerRadius::same(12),
                                multiply_alpha(pal.hover_tint, anim.hover),
                            );
                        }

                        let icon_col = if active {
                            accent
                        } else {
                            lerp_color(pal.text_muted, pal.text_primary, anim.hover * 0.85)
                        };
                        let txt_col = if active {
                            pal.text_primary
                        } else {
                            lerp_color(pal.text_nav_inactive, pal.text_primary, anim.hover)
                        };

                        let icon_sz = 14.5 * (1.0 + 0.08 * icon_pop.clamp(0.0, 1.15));
                        paint_icon(
                            ui.painter(),
                            icon,
                            egui::pos2(draw_rect.left() + 18.0, draw_rect.center().y),
                            icon_sz,
                            icon_col,
                        );
                        ui.painter().text(
                            egui::pos2(draw_rect.left() + 36.0, draw_rect.center().y),
                            Align2::LEFT_CENTER,
                            label,
                            FontId::proportional(12.6),
                            txt_col,
                        );

                        if p == Page::System
                            && matches!(self.update_status, UpdateStatus::UpdateAvailable(_))
                        {
                            let dot_c = egui::pos2(draw_rect.right() - 14.0, draw_rect.center().y);
                            ui.painter().circle_filled(dot_c, 3.8, SUCCESS_GREEN);
                            ui.painter().circle_stroke(
                                dot_c,
                                5.2,
                                Stroke::new(1.0, with_alpha(SUCCESS_GREEN, 100)),
                            );
                        }

                        if resp.clicked() {
                            clicked_page = Some(p);
                        }
                    }

                    let first_top = row_rects[0].top();
                    let last_top = row_rects[Page::ALL.len() - 1].top();
                    let target_y = row_rects[self.page.index()].top();
                    let pill_id = egui::Id::unique("winux_sidebar_pill_y");
                    let smooth_y = self
                        .motion
                        .spring_from(pill_id, target_y, target_y, SpringSpec::FLUID)
                        .clamp(first_top, last_top);
                    let pill_vel = self.motion.spring_velocity(pill_id).abs();
                    let stretch_y = (pill_vel * 0.018).clamp(0.0, 11.0);

                    let pill_rect = Rect::from_min_size(
                        egui::pos2(row_rects[0].left(), smooth_y - stretch_y * 0.5),
                        Vec2::new(list_w, nav_h + stretch_y),
                    )
                    .intersect(Rect::from_min_max(
                        egui::pos2(row_rects[0].left(), first_top),
                        egui::pos2(row_rects[0].right(), last_top + nav_h),
                    ));
                    let bar_rect = Rect::from_center_size(
                        egui::pos2(pill_rect.left() + 3.5, pill_rect.center().y),
                        Vec2::new(2.5, (16.0 + stretch_y * 0.5).min(pill_rect.height() - 8.0)),
                    );

                    let pill_fill = if is_light {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 236)
                    } else {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 22)
                    };
                    let mut pill_shapes = build_themed_glass_shapes(
                        pill_rect,
                        GlassSurfaceSpec {
                            fill: pill_fill,
                            border: pal.border_hover,
                            border_width: 1.0,
                            radius: 12,
                            specular_alpha: 95,
                            glow_color: None,
                            glow_alpha: 0,
                            glow_blur: 0.0,
                        },
                        theme_mode,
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

                // Bottom utility dock: Theme switcher + Power menu.
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                    let (status_rect, status_resp) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 32.0),
                        Sense::click(),
                    );
                    let pill_anim = self.motion.press_hover(
                        status_resp.id,
                        status_resp.hovered(),
                        status_resp.is_pointer_button_down_on(),
                        status_resp.clicked(),
                    );
                    let draw_status = status_rect.scale_from_center(pill_anim.scale);
                    let mode_col = if is_light {
                        WARNING_AMBER
                    } else {
                        INFO_CYAN
                    };
                    paint_themed_glass_surface(
                        ui.painter(),
                        draw_status,
                        GlassSurfaceSpec {
                            fill: lerp_color(pal.control_fill, pal.control_hover, pill_anim.hover),
                            border: lerp_color(pal.border, pal.border_hover, pill_anim.hover),
                            border_width: 1.0,
                            radius: 12,
                            specular_alpha: (80.0 + 30.0 * pill_anim.hover).round() as u8,
                            glow_color: None,
                            glow_alpha: 0,
                            glow_blur: 0.0,
                        },
                        theme_mode,
                        self.motion.perf_tier(),
                    );
                    let mode_icon = if is_light { Icon::Sun } else { Icon::Moon };
                    paint_icon(
                        ui.painter(),
                        mode_icon,
                        egui::pos2(draw_status.left() + 15.0, draw_status.center().y),
                        13.0 * (1.0 + 0.06 * pill_anim.hover),
                        mode_col,
                    );
                    let status_clip =
                        ui.painter()
                            .with_clip_rect(draw_status.shrink2(Vec2::new(28.0, 2.0)));
                    status_clip.text(
                        egui::pos2(draw_status.left() + 28.0, draw_status.center().y),
                        Align2::LEFT_CENTER,
                        theme_mode.label(),
                        FontId::proportional(11.4),
                        lerp_color(pal.text_muted, pal.text_primary, 0.55 + 0.45 * pill_anim.hover),
                    );
                    if status_resp
                        .on_hover_text(format!(
                            "Cambiar apariencia entre Modo Oscuro y Modo Claro\n{platform_summary}"
                        ))
                        .clicked()
                    {
                        if is_light {
                            cfg.system.theme_mode = "dark".to_string();
                            self.show_toast("Modo Oscuro activado");
                        } else {
                            cfg.system.theme_mode = "light".to_string();
                            self.show_toast("Modo Claro activado");
                        }
                        actions.theme_changed = true;
                        actions.config_changed = true;
                    }

                    ui.add_space(6.0);
                    if glass_button_icon(
                        ui,
                        &mut self.motion,
                        Icon::Power,
                        "Menú de energía",
                        accent,
                        true,
                    )
                    .clicked()
                    {
                        actions.open_power_menu = true;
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

        // Smooth fading veil when switching between Modo Oscuro and Modo Claro.
        let veil_t = self.motion.flash_value(egui::Id::unique("winux_theme_veil"));
        if veil_t > 0.01 {
            let screen = ctx.content_rect();
            let veil_col = with_alpha(pal.theme_veil, (veil_t * 110.0).round() as u8);
            ctx.layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                egui::Id::unique("winux_theme_veil_layer"),
            ))
            .rect_filled(screen, CornerRadius::ZERO, veil_col);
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
            Page::Widgets => self.render_widgets(ui, cfg, accent, actions),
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
                .translate(Vec2::new(0.0, entrance.offset_y * 0.35 - 1.5 * anim.hover))
                .scale_from_center(anim.scale * entrance.scale);
            let theme = motion.theme_mode();
            let pal = motion.palette();
            paint_themed_glass_surface(
                ui.painter(),
                draw_rect,
                GlassSurfaceSpec {
                    fill: multiply_alpha(lerp_color(pal.card_fill, pal.card_hover, anim.hover), entrance.alpha),
                    border: multiply_alpha(lerp_color(pal.border, pal.border_hover, anim.hover), entrance.alpha),
                    border_width: 1.0,
                    radius: 15,
                    specular_alpha: ((72.0 + 36.0 * anim.hover) * entrance.alpha).round() as u8,
                    glow_color: None,
                    glow_alpha: (10.0 * entrance.alpha).round() as u8,
                    glow_blur: (3.0 + 2.0 * anim.hover) * entrance.alpha,
                },
                theme,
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
                multiply_alpha(pal.text_muted, entrance.alpha),
            );
            clip.text(
                egui::pos2(draw_rect.left() + 14.0, draw_rect.bottom() - 16.0),
                Align2::LEFT_CENTER,
                value,
                FontId::proportional(13.0),
                multiply_alpha(pal.text_primary, entrance.alpha),
            );
            paint_icon(
                p,
                Icon::ChevronRight,
                egui::pos2(draw_rect.right() - 16.0 + 2.0 * anim.hover, draw_rect.center().y),
                12.0,
                multiply_alpha(lerp_color(pal.text_muted, dot_color, anim.hover), entrance.alpha),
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
        let theme = self.motion.theme_mode();
        let pal = self.motion.palette();
        let is_light = theme.is_light();
        let e0 = self.card_entrance(0);
        page_header(
            ui,
            "Resumen",
            "Panel de administración del entorno de escritorio, perfiles y estado del sistema.",
            e0,
        );

        let show_update_banner = matches!(
            &self.update_status,
            UpdateStatus::UpdateAvailable(_) if !self.update_banner_dismissed
        ) || matches!(&self.update_status, UpdateStatus::Installing { .. });
        if show_update_banner {
            let banner_slot = ui.painter().add(Shape::Noop);
            let banner_frame = Frame::NONE.inner_margin(Margin::symmetric(16, 12));
            let mut dismiss_clicked = false;
            let status_snapshot = self.update_status.clone();
            let banner_resp = banner_frame.show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                match &status_snapshot {
                    UpdateStatus::UpdateAvailable(info) => {
                        let stacked = ui.available_width() < 560.0;
                        let mut draw_buttons = |ui: &mut Ui, actions: &mut ControlCenterActions, dismiss: &mut bool| {
                            if primary_button_icon(
                                ui,
                                &mut self.motion,
                                Icon::Import,
                                "Instalar actualización",
                                SUCCESS_GREEN,
                                false,
                            )
                            .clicked()
                            {
                                actions.install_update = true;
                            }
                            if glass_button_icon(
                                ui,
                                &mut self.motion,
                                Icon::Refresh,
                                "Ver en GitHub",
                                accent,
                                false,
                            )
                            .clicked()
                            {
                                actions.open_update_url = Some(info.html_url.clone());
                            }
                            if glass_button_icon(
                                ui,
                                &mut self.motion,
                                Icon::ChevronRight,
                                "Ocultar",
                                accent,
                                false,
                            )
                            .clicked()
                            {
                                *dismiss = true;
                            }
                        };
                        if stacked {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "Actualización disponible: Winux {}",
                                        info.display_version
                                    ))
                                    .size(13.6)
                                    .strong()
                                    .color(pal.text_primary),
                                );
                                ui.label(
                                    RichText::new(&info.notes_summary)
                                        .size(11.6)
                                        .color(pal.text_muted),
                                );
                                ui.add_space(8.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                                    draw_buttons(ui, actions, &mut dismiss_clicked);
                                });
                            });
                        } else {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.set_max_width((ui.available_width() - 360.0).max(160.0));
                                    ui.label(
                                        RichText::new(format!(
                                            "Actualización disponible: Winux {}",
                                            info.display_version
                                        ))
                                        .size(13.6)
                                        .strong()
                                        .color(pal.text_primary),
                                    );
                                    ui.label(
                                        RichText::new(&info.notes_summary)
                                            .size(11.6)
                                            .color(pal.text_muted),
                                    );
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        draw_buttons(ui, actions, &mut dismiss_clicked);
                                    },
                                );
                            });
                        }
                    }
                    UpdateStatus::Installing { version, stage } => {
                        ui.horizontal(|ui| {
                            paint_icon(
                                ui.painter(),
                                Icon::Refresh,
                                egui::pos2(ui.cursor().left() + 8.0, ui.cursor().top() + 14.0),
                                15.0,
                                INFO_CYAN,
                            );
                            ui.add_space(22.0);
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(format!("Instalando Winux {version}…"))
                                        .size(13.4)
                                        .strong()
                                        .color(pal.text_primary),
                                );
                                ui.label(
                                    RichText::new(stage).size(11.6).color(pal.text_muted),
                                );
                            });
                        });
                    }
                    _ => {}
                }
            });
            if dismiss_clicked {
                self.update_banner_dismissed = true;
            }
            let banner_accent = if matches!(status_snapshot, UpdateStatus::Installing { .. }) {
                INFO_CYAN
            } else {
                SUCCESS_GREEN
            };
            let banner_shapes = build_themed_glass_shapes(
                banner_resp.response.rect,
                GlassSurfaceSpec {
                    fill: tint_glass(pal.card_active, banner_accent, if is_light { 0.08 } else { 0.11 }),
                    border: with_alpha(banner_accent, if is_light { 120 } else { 130 }),
                    border_width: 1.0,
                    radius: 16,
                    specular_alpha: 95,
                    glow_color: None,
                    glow_alpha: 12,
                    glow_blur: 4.0,
                },
                theme,
                self.motion.perf_tier(),
            );
            ui.painter().set(banner_slot, Shape::Vec(banner_shapes));
            ui.add_space(10.0);
        }

        let avail_w = ui.available_width();
        let e1 = self.card_entrance(1);
        let hero_slot = ui.painter().add(Shape::Noop);
        let hero_frame = Frame::NONE.inner_margin(Margin::symmetric(20, 18));
        let active_anim = cfg.shutdown_fx.animation.clone();

        let hero_resp = hero_frame.show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.set_opacity(e1.alpha);
            let stacked = avail_w < 640.0;
            if stacked {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Entorno de escritorio Winux")
                            .size(16.0)
                            .strong()
                            .color(pal.text_primary),
                    );
                    ui.add_space(5.0);
                    ui.label(
                        RichText::new(
                            "Administra la apariencia, barra de tareas, barra superior y transiciones de energía desde un panel unificado con restauración segura.",
                        )
                        .size(12.3)
                        .color(pal.text_muted),
                    );
                    ui.add_space(12.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                        if primary_button_icon(
                            ui,
                            &mut self.motion,
                            Icon::Play,
                            "Vista previa de apagado",
                            accent,
                            false,
                        )
                        .clicked()
                        {
                            actions.preview_animation = Some(active_anim.clone());
                        }
                        if glass_button_icon(
                            ui,
                            &mut self.motion,
                            Icon::Power,
                            "Menú de energía",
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
                        ui.set_max_width((ui.available_width() - 228.0).max(190.0));
                        ui.label(
                            RichText::new("Entorno de escritorio Winux")
                                .size(16.0)
                                .strong()
                                .color(pal.text_primary),
                        );
                        ui.add_space(5.0);
                        ui.label(
                            RichText::new(
                                "Administra la apariencia, barra de tareas, barra superior y transiciones de energía desde un panel unificado. Todos los ajustes de Windows son reversibles en un clic.",
                            )
                            .size(12.3)
                            .color(pal.text_muted),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 7.0;
                            ui.allocate_ui(Vec2::new(210.0, 34.0), |ui| {
                                if primary_button_icon(
                                    ui,
                                    &mut self.motion,
                                    Icon::Play,
                                    "Vista previa de apagado",
                                    accent,
                                    true,
                                )
                                .clicked()
                                {
                                    actions.preview_animation = Some(active_anim.clone());
                                }
                            });
                            ui.allocate_ui(Vec2::new(210.0, 32.0), |ui| {
                                if glass_button_icon(
                                    ui,
                                    &mut self.motion,
                                    Icon::Power,
                                    "Menú de energía",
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
        let hero_shapes = build_themed_glass_shapes(
            hero_resp.response.rect,
            GlassSurfaceSpec {
                fill: multiply_alpha(pal.card_active, e1.alpha),
                border: multiply_alpha(pal.border_hover, e1.alpha),
                border_width: 1.0,
                radius: 18,
                specular_alpha: (110.0 * e1.alpha).round() as u8,
                glow_color: None,
                glow_alpha: (14.0 * e1.alpha).round() as u8,
                glow_blur: 8.0 * e1.alpha,
            },
            theme,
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
            pal.text_muted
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
                "Transición activa",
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
                "Barra superior",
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
                    "Transición activa",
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
                    "Barra superior",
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

        section_label(ui, "PERFILES PRECONFIGURADOS");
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

        section_label(ui, "HERRAMIENTAS Y RESTAURACIÓN");
        if avail_w < 560.0 {
            if glass_button_icon(
                ui,
                &mut self.motion,
                Icon::Launcher,
                "Lanzador rápido",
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
                "Acceso directo de energía",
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
                "Restaurar configuración original",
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
                    "Lanzador rápido",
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
                    "Acceso directo de energía",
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
                    "Restaurar configuración original",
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
        let theme = self.motion.theme_mode();
        let pal = self.motion.palette();
        let is_light = theme.is_light();
        let e0 = self.card_entrance(0);
        page_header(
            ui,
            "Efectos de energía",
            "Elige entre 9 animaciones vectoriales definidas y configura el motor y audio para apagado continuo.",
            e0,
        );

        let cur_anim = AnimationKind::from_key(&cfg.shutdown_fx.animation);
        let cur_pal = BlackHolePalette::from_key(&cfg.shutdown_fx.black_hole_palette);

        section_label(ui, "GALERÍA DE ANIMACIONES VECTORIALES (9 ESTILOS)");
        let avail_w = ui.available_width().max(260.0);
        let cols = if avail_w >= 620.0 { 3usize } else { 2usize };
        let gap = 10.0f32;
        let card_w = ((avail_w - gap * (cols - 1) as f32) / cols as f32).max(120.0);
        let card_h = 128.0f32;
        let total_items = AnimationKind::ALL.len();
        let rows = total_items.div_ceil(cols);

        for row in 0..rows {
            let start = row * cols;
            let end = (start + cols).min(total_items);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (col_off, &kind) in AnimationKind::ALL[start..end].iter().enumerate() {
                    let idx = start + col_off;
                    let selected = cur_anim == kind;
                    let (card_rect, card_resp) =
                        ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());

                    let test_rect = Rect::from_min_size(
                        egui::pos2(card_rect.right() - 68.0, card_rect.bottom() - 28.0),
                        Vec2::new(58.0, 20.0),
                    );
                    let test_resp = ui.interact(
                        test_rect,
                        ui.make_persistent_id(("fx_gallery_test", idx)),
                        Sense::click(),
                    );
                    let hovered = card_resp.hovered() || test_resp.hovered();
                    let anim = self.motion.press_hover(
                        ui.make_persistent_id(("fx_gallery_card", idx)),
                        hovered,
                        card_resp.is_pointer_button_down_on(),
                        card_resp.clicked(),
                    );
                    let draw_rect = card_rect
                        .translate(Vec2::new(0.0, -1.2 * anim.hover))
                        .scale_from_center(anim.scale);

                    if ui.is_rect_visible(draw_rect) {
                        let base_fill = lerp_color(pal.card_fill, pal.card_hover, anim.hover);
                        let fill = if selected {
                            tint_glass(pal.card_active, accent, if is_light { 0.08 } else { 0.12 })
                        } else {
                            base_fill
                        };
                        let border = if selected {
                            with_alpha(accent, if is_light { 195 } else { 205 })
                        } else {
                            lerp_color(pal.border, pal.border_hover, anim.hover)
                        };
                        paint_themed_glass_surface(
                            ui.painter(),
                            draw_rect,
                            GlassSurfaceSpec {
                                fill,
                                border,
                                border_width: if selected { 1.4 } else { 1.0 },
                                radius: 16,
                                specular_alpha: (82.0 + 36.0 * anim.hover.max(u8::from(selected) as f32))
                                    .round() as u8,
                                glow_color: if selected { Some(accent) } else { None },
                                glow_alpha: if selected { 14 } else { 0 },
                                glow_blur: if selected { 6.0 } else { 3.0 },
                            },
                            theme,
                            self.motion.perf_tier(),
                        );

                        let p = ui.painter();
                        let preview_rect = Rect::from_min_max(
                            draw_rect.left_top() + Vec2::new(6.0, 6.0),
                            egui::pos2(draw_rect.right() - 6.0, draw_rect.top() + 78.0),
                        );
                        paint_animation_graphic(p, kind, preview_rect, accent, cur_pal, theme);

                        if selected {
                            let badge_r = Rect::from_min_size(
                                egui::pos2(preview_rect.right() - 24.0, preview_rect.top() + 8.0),
                                Vec2::splat(16.0),
                            );
                            p.rect_filled(badge_r, CornerRadius::same(8), accent);
                            paint_icon(
                                p,
                                Icon::Check,
                                badge_r.center(),
                                9.5,
                                crate::ui::theme::contrast_text_on(accent),
                            );
                        }

                        // Card title (bottom-left top line)
                        p.text(
                            egui::pos2(draw_rect.left() + 10.0, draw_rect.bottom() - 37.0),
                            Align2::LEFT_CENTER,
                            kind.short_label(),
                            FontId::proportional(11.8),
                            pal.text_primary,
                        );

                        // Category tag pill (bottom-left)
                        let tag = kind.category_tag();
                        let tag_galley = p.layout_no_wrap(
                            tag.to_string(),
                            FontId::proportional(9.4),
                            if selected { accent } else { pal.text_muted },
                        );
                        let tag_w = (tag_galley.size().x + 12.0).min(draw_rect.width() - 80.0);
                        let tag_rect = Rect::from_min_size(
                            egui::pos2(draw_rect.left() + 10.0, draw_rect.bottom() - 26.0),
                            Vec2::new(tag_w.max(38.0), 17.0),
                        );
                        p.rect_filled(
                            tag_rect,
                            CornerRadius::same(7),
                            if selected {
                                with_alpha(accent, if is_light { 24 } else { 32 })
                            } else {
                                pal.control_fill
                            },
                        );
                        p.rect_stroke(
                            tag_rect,
                            CornerRadius::same(7),
                            Stroke::new(
                                1.0,
                                if selected {
                                    with_alpha(accent, 110)
                                } else {
                                    pal.border
                                },
                            ),
                            eframe::egui::StrokeKind::Inside,
                        );
                        p.galley(
                            egui::pos2(
                                tag_rect.center().x - tag_galley.size().x * 0.5,
                                tag_rect.center().y - tag_galley.size().y * 0.5,
                            ),
                            tag_galley,
                            if selected { accent } else { pal.text_muted },
                        );

                        // Compact "Probar" pill button (bottom-right)
                        let t_fill = if test_resp.hovered() {
                            with_alpha(accent, 225)
                        } else {
                            pal.control_hover
                        };
                        let t_border = if test_resp.hovered() {
                            accent
                        } else {
                            pal.border_hover
                        };
                        let t_fg = if test_resp.hovered() {
                            Color32::WHITE
                        } else {
                            pal.text_primary
                        };
                        let draw_test = test_rect.translate(Vec2::new(0.0, -1.2 * anim.hover));
                        p.rect_filled(draw_test, CornerRadius::same(8), t_fill);
                        p.rect_stroke(
                            draw_test,
                            CornerRadius::same(8),
                            Stroke::new(1.0, t_border),
                            eframe::egui::StrokeKind::Inside,
                        );
                        paint_icon(
                            p,
                            Icon::Play,
                            egui::pos2(draw_test.left() + 10.0, draw_test.center().y),
                            8.5,
                            t_fg,
                        );
                        p.text(
                            egui::pos2(draw_test.left() + 19.0, draw_test.center().y),
                            Align2::LEFT_CENTER,
                            "Probar",
                            FontId::proportional(9.8),
                            t_fg,
                        );
                    }

                    if test_resp.clicked() {
                        actions.preview_animation = Some(kind.as_key().to_string());
                    } else if card_resp.clicked() && cfg.shutdown_fx.animation != kind.as_key() {
                        cfg.shutdown_fx.animation = kind.as_key().to_string();
                        Self::mark_custom(cfg, actions);
                    }
                }
            });
            ui.add_space(8.0);
        }

        ui.add_space(4.0);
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

        let pal_label = match cur_pal {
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
            "Tiempo total antes de mantener negro continuo y ejecutar la acción de energía.",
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
            "Audio sintetizado para Agujero Negro, Supernova, Iris Minimalista, Retro Arcade, Osciloscopio, CRT y Glitch.",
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

        section_label(ui, "ACCIONES RÁPIDAS (SEGURO — NO APAGA TU EQUIPO)");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
            if primary_button_icon(
                ui,
                &mut self.motion,
                Icon::Play,
                "Probar animación activa",
                accent,
                false,
            )
            .clicked()
            {
                actions.preview_animation = Some(cur_anim.as_key().to_string());
            }
            if glass_button_icon(
                ui,
                &mut self.motion,
                Icon::Power,
                "Abrir Menú de Energía",
                accent,
                false,
            )
            .clicked()
            {
                actions.open_power_menu = true;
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
            "Barra de tareas",
            "Configura transparencia, material DWM, modo dock flotante, alineación y visibilidad de iconos.",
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
            "Barra superior",
            "Configura geometría, transparencia, reloj, espacios de trabajo, reserva de pantalla y telemetría.",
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
        setting_card(
            ui,
            &mut self.motion,
            "Siempre visible (ocultar en pantalla completa)",
            "Mantiene la Barra Linux siempre visible sobre tus ventanas y la oculta automáticamente ante apps o juegos en pantalla completa.",
            accent,
            e4,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.top_bar.hide_on_fullscreen, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Reloj Liquid Glass al ir al escritorio",
            "Cuando no hay ventanas abiertas en el escritorio, el reloj central de la barra se transforma suavemente en el reloj grande estilo cristal.",
            accent,
            e4,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.top_bar.desktop_clock_morph, accent).changed() {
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
            "Entorno de escritorio",
            "Configura lanzador rápido, bordes y esquinas de ventana, opacidad, tiling y monitor de sistema.",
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
            "Integrar con la barra de rendimiento al ir al escritorio",
            "Al estar en el escritorio sin ventanas, WinuxFetch reemplaza y fusiona CPU, RAM, red y batería de la Barra Linux.",
            accent,
            e8,
            |ui, m| {
                if toggle_switch(
                    ui,
                    m,
                    &mut cfg.linux_details.winuxfetch_merge_topbar,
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

    fn widget_position_combo(
        ui: &mut Ui,
        id_salt: &str,
        pos: &mut String,
    ) -> bool {
        let label = match pos.as_str() {
            "top_left" => "Sup. izquierda",
            "top_center" => "Sup. centro",
            "top_right" => "Sup. derecha",
            "center_left" => "Centro izquierda",
            "center" => "Centro",
            "center_right" => "Centro derecha",
            "bottom_left" => "Inf. izquierda",
            "bottom_center" => "Inf. centro",
            _ => "Inf. derecha",
        };
        let mut changed = false;
        egui::ComboBox::from_id_salt(id_salt)
            .width(150.0)
            .selected_text(label)
            .show_ui(ui, |ui| {
                for (k, l) in [
                    ("top_left", "Sup. izquierda"),
                    ("top_center", "Sup. centro"),
                    ("top_right", "Sup. derecha"),
                    ("center_left", "Centro izquierda"),
                    ("center", "Centro"),
                    ("center_right", "Centro derecha"),
                    ("bottom_left", "Inf. izquierda"),
                    ("bottom_center", "Inf. centro"),
                    ("bottom_right", "Inf. derecha"),
                ] {
                    if ui.selectable_value(pos, k.to_string(), l).changed() {
                        changed = true;
                    }
                }
            });
        changed
    }

    fn render_widgets(
        &mut self,
        ui: &mut Ui,
        cfg: &mut WinuxConfig,
        accent: Color32,
        actions: &mut ControlCenterActions,
    ) {
        let e0 = self.card_entrance(0);
        page_header(
            ui,
            "Widgets estéticos",
            "Reloj, calendario, anillos de sistema, saludo y visualizador Liquid Glass para tu escritorio.",
            e0,
        );

        let e1 = self.card_entrance(1);
        setting_card(
            ui,
            &mut self.motion,
            "Acciones rápidas",
            "Activa el trío clásico (reloj, calendario y anillos) o apaga todos los widgets.",
            accent,
            e1,
            |ui, m| {
                ui.horizontal(|ui| {
                    if primary_button_icon(
                        ui,
                        m,
                        Icon::Widgets,
                        "Activar colección estética",
                        accent,
                        false,
                    )
                    .clicked()
                    {
                        cfg.widgets.clock_enabled = true;
                        cfg.widgets.calendar_enabled = true;
                        cfg.widgets.monitor_enabled = true;
                        Self::mark_custom(cfg, actions);
                    }
                    if glass_button_icon(
                        ui,
                        m,
                        Icon::Restore,
                        "Desactivar todos",
                        accent,
                        false,
                    )
                    .clicked()
                    {
                        cfg.widgets.clock_enabled = false;
                        cfg.widgets.calendar_enabled = false;
                        cfg.widgets.monitor_enabled = false;
                        cfg.widgets.greeting_enabled = false;
                        cfg.widgets.visualizer_enabled = false;
                        Self::mark_custom(cfg, actions);
                    }
                });
            },
        );

        section_label(ui, "WIDGETS DISPONIBLES");
        let e2 = self.card_entrance(2);
        setting_card(
            ui,
            &mut self.motion,
            "Reloj estético",
            "Digital editorial o analógico vectorial con barra de minutos.",
            accent,
            e2,
            |ui, m| {
                ui.horizontal(|ui| {
                    if Self::widget_position_combo(ui, "ww_clk_pos", &mut cfg.widgets.clock_position) {
                        Self::mark_custom(cfg, actions);
                    }
                    if toggle_switch(ui, m, &mut cfg.widgets.clock_enabled, accent).changed() {
                        Self::mark_custom(cfg, actions);
                    }
                });
            },
        );
        let e3 = self.card_entrance(3);
        setting_card(
            ui,
            &mut self.motion,
            "Estilo del reloj",
            "",
            accent,
            e3,
            |ui, m| {
                ui.horizontal(|ui| {
                    if glass_segmented(
                        ui,
                        m,
                        "ww_clk_style",
                        &mut cfg.widgets.clock_style,
                        &[("digital", "Digital"), ("analog", "Analógico")],
                        accent,
                    ) {
                        Self::mark_custom(cfg, actions);
                    }
                    if ui
                        .checkbox(&mut cfg.widgets.clock_show_date, "Fecha")
                        .changed()
                    {
                        Self::mark_custom(cfg, actions);
                    }
                    if ui
                        .checkbox(&mut cfg.widgets.clock_show_seconds, "Seg.")
                        .changed()
                    {
                        Self::mark_custom(cfg, actions);
                    }
                });
            },
        );

        let e4 = self.card_entrance(4);
        setting_card(
            ui,
            &mut self.motion,
            "Calendario minimalista",
            "Cuadrícula mensual en español con el día actual resaltado.",
            accent,
            e4,
            |ui, m| {
                ui.horizontal(|ui| {
                    if Self::widget_position_combo(ui, "ww_cal_pos", &mut cfg.widgets.calendar_position)
                    {
                        Self::mark_custom(cfg, actions);
                    }
                    if toggle_switch(ui, m, &mut cfg.widgets.calendar_enabled, accent).changed() {
                        Self::mark_custom(cfg, actions);
                    }
                });
            },
        );

        let e5 = self.card_entrance(5);
        setting_card(
            ui,
            &mut self.motion,
            "Anillos de sistema",
            "CPU, RAM y disco con arcos animados y velocidad de red.",
            accent,
            e5,
            |ui, m| {
                ui.horizontal(|ui| {
                    if ui
                        .checkbox(&mut cfg.widgets.monitor_show_network, "Red")
                        .changed()
                    {
                        Self::mark_custom(cfg, actions);
                    }
                    if Self::widget_position_combo(ui, "ww_mon_pos", &mut cfg.widgets.monitor_position)
                    {
                        Self::mark_custom(cfg, actions);
                    }
                    if toggle_switch(ui, m, &mut cfg.widgets.monitor_enabled, accent).changed() {
                        Self::mark_custom(cfg, actions);
                    }
                });
            },
        );

        let e6 = self.card_entrance(6);
        setting_card(
            ui,
            &mut self.motion,
            "Saludo y nota",
            "Buenos días / tardes / noches con emblema solar o lunar y nota personal.",
            accent,
            e6,
            |ui, m| {
                ui.horizontal(|ui| {
                    if Self::widget_position_combo(ui, "ww_grt_pos", &mut cfg.widgets.greeting_position)
                    {
                        Self::mark_custom(cfg, actions);
                    }
                    if toggle_switch(ui, m, &mut cfg.widgets.greeting_enabled, accent).changed() {
                        Self::mark_custom(cfg, actions);
                    }
                });
            },
        );
        let e7 = self.card_entrance(7);
        setting_card(
            ui,
            &mut self.motion,
            "Nombre y nota del saludo",
            "Vacío en nombre usa el equipo; nota máxima 64 caracteres.",
            accent,
            e7,
            |ui, _| {
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut cfg.widgets.greeting_name)
                                .hint_text("Tu nombre")
                                .desired_width(110.0),
                        )
                        .changed()
                    {
                        Self::mark_custom(cfg, actions);
                    }
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut cfg.widgets.greeting_note)
                                .hint_text("Nota aesthetic")
                                .desired_width(160.0),
                        )
                        .changed()
                    {
                        Self::mark_custom(cfg, actions);
                    }
                });
            },
        );

        let e8 = self.card_entrance(8);
        setting_card(
            ui,
            &mut self.motion,
            "Visualizador ambiental",
            "Onda aurora, barras reactivas o anillos orbitales guiados por CPU.",
            accent,
            e8,
            |ui, m| {
                ui.horizontal(|ui| {
                    if Self::widget_position_combo(
                        ui,
                        "ww_vis_pos",
                        &mut cfg.widgets.visualizer_position,
                    ) {
                        Self::mark_custom(cfg, actions);
                    }
                    if toggle_switch(ui, m, &mut cfg.widgets.visualizer_enabled, accent).changed() {
                        Self::mark_custom(cfg, actions);
                    }
                });
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Estilo del visualizador",
            "",
            accent,
            e8,
            |ui, m| {
                if glass_segmented(
                    ui,
                    m,
                    "ww_vis_style",
                    &mut cfg.widgets.visualizer_style,
                    &[
                        ("aurora", "Aurora"),
                        ("bars", "Barras"),
                        ("orbit", "Órbita"),
                    ],
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        section_label(ui, "ESTILO GLOBAL DE WIDGETS");
        let w_op_txt = format!("{}", cfg.widgets.opacity);
        setting_card(
            ui,
            &mut self.motion,
            "Opacidad de cristal",
            "",
            accent,
            e8,
            |ui, m| {
                if glass_slider_i32(
                    ui,
                    m,
                    "ww_opacity",
                    &mut cfg.widgets.opacity,
                    60..=255,
                    &w_op_txt,
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let w_rad_txt = format!("{} px", cfg.widgets.corner_radius);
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
                    "ww_radius",
                    &mut cfg.widgets.corner_radius,
                    0..=28,
                    &w_rad_txt,
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let w_m_txt = format!("{} px", cfg.widgets.margin);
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
                    "ww_margin",
                    &mut cfg.widgets.margin,
                    8..=64,
                    &w_m_txt,
                    accent,
                ) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Colores y acento",
            "Fondo de cristal y acento opcional exclusivo para widgets.",
            accent,
            e8,
            |ui, m| {
                ui.horizontal(|ui| {
                    if color_swatch(ui, m, "ww_bg_col", &mut cfg.widgets.bg_color) {
                        Self::mark_custom(cfg, actions);
                    }
                    if toggle_switch(ui, m, &mut cfg.widgets.use_custom_accent, accent).changed() {
                        Self::mark_custom(cfg, actions);
                    }
                    if color_swatch(ui, m, "ww_acc_col", &mut cfg.widgets.accent_color) {
                        cfg.widgets.use_custom_accent = true;
                        Self::mark_custom(cfg, actions);
                    }
                });
            },
        );
        setting_card(
            ui,
            &mut self.motion,
            "Brillo ambiental y clics a través",
            "Resplandor sutil del acento y modo click-through para no molestar en el escritorio.",
            accent,
            e8,
            |ui, m| {
                ui.horizontal(|ui| {
                    if ui
                        .checkbox(&mut cfg.widgets.accent_glow, "Brillo")
                        .changed()
                    {
                        Self::mark_custom(cfg, actions);
                    }
                    if toggle_switch(ui, m, &mut cfg.widgets.click_through, accent).changed() {
                        Self::mark_custom(cfg, actions);
                    }
                });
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
            "Sistema",
            "Ajustes de apariencia, tipografía, color de acento, atajos globales, inicio automático y actualizaciones.",
            e0,
        );

        let e1 = self.card_entrance(1);
        setting_card(
            ui,
            &mut self.motion,
            "Tema de la aplicación",
            "Alterna entre Modo Oscuro y Modo Claro.",
            accent,
            e1,
            |ui, m| {
                if glass_segmented(
                    ui,
                    m,
                    "sys_theme_mode",
                    &mut cfg.system.theme_mode,
                    &[("dark", "Modo Oscuro"), ("light", "Modo Claro")],
                    accent,
                ) {
                    actions.theme_changed = true;
                    actions.config_changed = true;
                }
            },
        );

        let e2 = self.card_entrance(2);
        setting_card(
            ui,
            &mut self.motion,
            "Tipografía de la interfaz",
            "Apple usa SF Pro (o Inter integrado) y Google usa Google Sans (o Roboto integrado).",
            accent,
            e2,
            |ui, m| {
                if glass_segmented(
                    ui,
                    m,
                    "sys_font_style",
                    &mut cfg.system.font_style,
                    &[("apple", "Apple (SF / Inter)"), ("google", "Google (Roboto)")],
                    accent,
                ) {
                    actions.font_changed = true;
                    actions.config_changed = true;
                }
            },
        );

        let e3 = self.card_entrance(3);
        setting_card(
            ui,
            &mut self.motion,
            "Color de acento global",
            "Aplica el acento a los controles, navegación, barra superior y lanzador rápido.",
            accent,
            e3,
            |ui, m| {
                if color_swatch(ui, m, "sys_accent", &mut cfg.system.accent_color) {
                    actions.accent_changed = true;
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        let e4 = self.card_entrance(4);
        setting_card(
            ui,
            &mut self.motion,
            "Paletas rápidas de acento",
            "Selecciona un color de acento predefinido para toda la interfaz.",
            accent,
            e4,
            |ui, m| {
                let ring_base = m.palette().subtle_ring;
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
                                Stroke::new(1.6, multiply_alpha(ring_base, ring_t)),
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
            "Arranca Winux automáticamente al iniciar Windows (HKCU\\...\\Run).",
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
            "Oculta la ventana al iniciar; se mostrará si hay una actualización disponible.",
            accent,
            e7,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.system.start_minimized, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let e_upd_tog = self.card_entrance(8);
        setting_card(
            ui,
            &mut self.motion,
            "Verificar actualizaciones en GitHub al iniciar",
            "Consulta Alx16546/winux automáticamente al abrir Winux o arrancar Windows.",
            accent,
            e_upd_tog,
            |ui, m| {
                if toggle_switch(ui, m, &mut cfg.system.check_updates_on_startup, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        let e_upd_card = self.card_entrance(9);
        let upd_desc = match &self.update_status {
            UpdateStatus::Idle => format!(
                "Versión instalada: {CURRENT_DISPLAY_VERSION}. Pulsa Buscar ahora para comprobar releases."
            ),
            UpdateStatus::Checking => {
                "Consultando github.com/Alx16546/winux en segundo plano…".to_string()
            }
            UpdateStatus::UpToDate {
                latest_tag,
                checked_at,
            } => format!(
                "Actualizado ({CURRENT_DISPLAY_VERSION} • última en GitHub: {latest_tag} • {checked_at})."
            ),
            UpdateStatus::UpdateAvailable(info) => format!(
                "Nueva versión disponible: Winux {} — {}",
                info.display_version, info.notes_summary
            ),
            UpdateStatus::Installing { version, stage } => {
                format!("Instalando Winux {version}: {stage}")
            }
            UpdateStatus::Error(err) => {
                format!("No se pudo consultar GitHub: {err}")
            }
        };
        let status_clone = self.update_status.clone();
        setting_card(
            ui,
            &mut self.motion,
            "Actualizaciones de GitHub (Alx16546/winux)",
            &upd_desc,
            accent,
            e_upd_card,
            |ui, m| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                    match &status_clone {
                        UpdateStatus::UpdateAvailable(info) => {
                            if primary_button_icon(
                                ui,
                                m,
                                Icon::Import,
                                "Instalar",
                                SUCCESS_GREEN,
                                false,
                            )
                            .clicked()
                            {
                                actions.install_update = true;
                            }
                            if glass_button_icon(ui, m, Icon::Refresh, "GitHub", accent, false)
                                .clicked()
                            {
                                actions.open_update_url = Some(info.html_url.clone());
                            }
                        }
                        UpdateStatus::Installing { .. } => {
                            ui.label(
                                RichText::new("Instalando…")
                                    .size(11.5)
                                    .strong()
                                    .color(INFO_CYAN),
                            );
                        }
                        UpdateStatus::Checking => {
                            ui.label(
                                RichText::new("Comprobando…")
                                    .size(11.5)
                                    .color(m.palette().text_muted),
                            );
                        }
                        _ => {
                            if glass_button_icon(
                                ui,
                                m,
                                Icon::Refresh,
                                "Buscar ahora",
                                accent,
                                false,
                            )
                            .clicked()
                            {
                                actions.check_updates_now = true;
                            }
                            if matches!(status_clone, UpdateStatus::Error(_))
                                && glass_button_icon(ui, m, Icon::ChevronRight, "GitHub", accent, false)
                                    .clicked()
                            {
                                actions.open_update_url =
                                    Some(GITHUB_RELEASES_WEB_URL.to_string());
                            }
                        }
                    }
                });
            },
        );
        let e8 = self.card_entrance(10);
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
        let theme = self.motion.theme_mode();
        let pal = self.motion.palette();
        let font_style = FontStyle::from_key(&cfg.system.font_style);
        let stacked_info = ui.available_width() < 540.0;
        let info_slot = ui.painter().add(Shape::Noop);
        let info_frame = Frame::NONE.inner_margin(Margin::symmetric(18, 14));
        let info_resp = info_frame.show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let theme_lbl = theme.label();
            let font_lbl = font_style.label();
            let draw_badge = |ui: &mut Ui| {
                Frame::new()
                    .fill(pal.control_fill)
                    .stroke(Stroke::new(1.0, pal.border))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::symmetric(12, 6))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(
                                RichText::new(format!("Winux {CURRENT_DISPLAY_VERSION}"))
                                    .size(11.0)
                                    .strong()
                                    .color(pal.text_primary),
                            );
                            ui.label(
                                RichText::new(format!("{theme_lbl} • {font_lbl}"))
                                    .size(10.2)
                                    .color(pal.text_muted),
                            );
                        });
                    });
            };

            if stacked_info {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Acerca de Winux")
                            .strong()
                            .size(13.8)
                            .color(pal.text_primary),
                    );
                    ui.add_space(3.0);
                    ui.label(
                        RichText::new(
                            "Utilidad nativa de personalización para Windows 10 y Windows 11 con perfiles reversibles, inicio automático y actualizaciones desde GitHub.",
                        )
                        .size(12.0)
                        .color(pal.text_muted),
                    );
                    ui.add_space(10.0);
                    draw_badge(ui);
                });
            } else {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_max_width((ui.available_width() - 250.0).max(180.0));
                        ui.label(
                            RichText::new("Acerca de Winux")
                                .strong()
                                .size(13.8)
                                .color(pal.text_primary),
                        );
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(
                                "Utilidad nativa de personalización para Windows 10 y Windows 11 con perfiles reversibles, inicio automático y actualizaciones desde GitHub.",
                            )
                            .size(12.0)
                            .color(pal.text_muted),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        draw_badge(ui);
                    });
                });
            }
        });
        let info_shapes = build_themed_glass_shapes(
            info_resp.response.rect,
            GlassSurfaceSpec {
                fill: pal.card_fill,
                border: pal.border,
                border_width: 1.0,
                radius: 16,
                specular_alpha: 75,
                glow_color: None,
                glow_alpha: 10,
                glow_blur: 3.0,
            },
            theme,
            self.motion.perf_tier(),
        );
        ui.painter().set(info_slot, Shape::Vec(info_shapes));
    }
}
