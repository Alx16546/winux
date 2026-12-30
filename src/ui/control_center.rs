use crate::config::{all_presets, WinuxConfig};
use crate::effects::{AnimationKind, BlackHolePalette};
use crate::ui::theme::{
    hex_to_color32, with_alpha, BG_ROOT, BG_SIDEBAR, BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY,
};
use crate::ui::widgets::{
    color_swatch, danger_button, page_header, preset_card, primary_button, section_label,
    setting_card, taskbar_preview, toggle_switch,
};
use eframe::egui::{
    self, Color32, CornerRadius, Frame, Margin, RichText, Stroke, Ui, Vec2,
};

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
    pub const ALL: &'static [(Page, &'static str)] = &[
        (Page::Home, "✦  Inicio y Perfiles"),
        (Page::ShutdownFx, "◐  Apagado FX"),
        (Page::Taskbar, "▬  Barra de Tareas"),
        (Page::TopBar, "▀  Barra Linux"),
        (Page::LinuxDetails, "⌨  Detalles Linux"),
        (Page::System, "⚙  Sistema y Atajos"),
    ];
}

pub struct ControlCenterUi {
    pub page: Page,
    pub status_toast: Option<(String, std::time::Instant)>,
    pub confirm_restore_modal: bool,
}

impl Default for ControlCenterUi {
    fn default() -> Self {
        Self {
            page: Page::Home,
            status_toast: None,
            confirm_restore_modal: false,
        }
    }
}

impl ControlCenterUi {
    pub fn show_toast(&mut self, msg: impl Into<String>) {
        self.status_toast = Some((msg.into(), std::time::Instant::now()));
    }

    pub fn render(
        &mut self,
        ui: &mut Ui,
        cfg: &mut WinuxConfig,
        platform_summary: &str,
    ) -> ControlCenterActions {
        let mut actions = ControlCenterActions::default();
        let accent = hex_to_color32(&cfg.system.accent_color);

        // Sidebar
        egui::Panel::left("winux_sidebar")
            .exact_size(236.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(BG_SIDEBAR)
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(16, 20)),
            )
            .show(ui, |ui| {
                ui.label(RichText::new("❖ Winux").size(22.0).strong().color(TEXT_PRIMARY));
                ui.label(
                    RichText::new("v1.1 • Rust + GPU WGSL")
                        .size(11.5)
                        .color(accent),
                );
                ui.add_space(16.0);

                for &(p, label) in Page::ALL {
                    let active = self.page == p;
                    let btn = egui::Button::new(
                        RichText::new(label)
                            .size(13.0)
                            .color(if active {
                                Color32::WHITE
                            } else {
                                Color32::from_rgb(0xa8, 0xb3, 0xd6)
                            }),
                    )
                    .fill(if active {
                        with_alpha(accent, 48)
                    } else {
                        Color32::TRANSPARENT
                    })
                    .stroke(if active {
                        Stroke::new(1.0, with_alpha(accent, 130))
                    } else {
                        Stroke::NONE
                    })
                    .corner_radius(CornerRadius::same(10))
                    .min_size(Vec2::new(ui.available_width(), 36.0));
                    if ui.add(btn).clicked() {
                        self.page = p;
                    }
                    ui.add_space(3.0);
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                    let pill = Frame::new()
                        .fill(with_alpha(accent, 38))
                        .stroke(Stroke::new(1.0, with_alpha(accent, 125)))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::symmetric(10, 5));
                    pill.show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new(platform_summary)
                                    .size(11.0)
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            );
                        });
                    });
                    ui.add_space(8.0);
                    let pwr_btn = egui::Button::new("⏻  Menú de Energía")
                        .min_size(Vec2::new(ui.available_width(), 34.0))
                        .corner_radius(CornerRadius::same(9));
                    if ui.add(pwr_btn).clicked() {
                        actions.open_power_menu = true;
                    }
                    ui.add_space(6.0);
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("▶  Probar Agujero Negro")
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .fill(accent)
                            .corner_radius(CornerRadius::same(9))
                            .min_size(Vec2::new(ui.available_width(), 36.0)),
                        )
                        .clicked()
                    {
                        actions.preview_animation = Some("black_hole".to_string());
                    }
                });
            });

        // Main content area
        egui::CentralPanel::default()
            .frame(Frame::new().fill(BG_ROOT).inner_margin(Margin::symmetric(24, 20)))
            .show(ui, |ui| {
                // Status toast bar if active
                if let Some((msg, ts)) = &self.status_toast {
                    if ts.elapsed().as_secs_f32() < 4.5 {
                        Frame::new()
                            .fill(with_alpha(accent, 42))
                            .stroke(Stroke::new(1.0, with_alpha(accent, 150)))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(14, 8))
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.label(RichText::new(msg).size(12.5).color(TEXT_PRIMARY));
                            });
                        ui.add_space(10.0);
                    } else {
                        self.status_toast = None;
                    }
                }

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

        // Confirmation dialog for Restore All
        if self.confirm_restore_modal {
            egui::Window::new("Restaurar Windows original")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ui.ctx(), |ui| {
                    ui.label(
                        "¿Restaurar la barra de tareas, bordes de ventana y desactivar los extras de Linux?",
                    );
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if danger_button(ui, "Sí, restaurar todo").clicked() {
                            actions.restore_all_defaults = true;
                            self.confirm_restore_modal = false;
                        }
                        if ui.button("Cancelar").clicked() {
                            self.confirm_restore_modal = false;
                        }
                    });
                });
        }

        actions
    }

    fn mark_custom(cfg: &mut WinuxConfig, actions: &mut ControlCenterActions) {
        cfg.active_preset = "custom".to_string();
        actions.config_changed = true;
    }

    fn render_home(
        &mut self,
        ui: &mut Ui,
        cfg: &mut WinuxConfig,
        accent: Color32,
        actions: &mut ControlCenterActions,
    ) {
        page_header(
            ui,
            "Bienvenido a Winux v1.1",
            "Reescrito en Rust nativo con shaders GPU (WGSL) a 60–240+ FPS, cero Python y detalles opcionales de Linux.",
        );

        let hero = Frame::new()
            .fill(Color32::from_rgb(0x18, 0x1c, 0x32))
            .stroke(Stroke::new(1.2, with_alpha(accent, 125)))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::symmetric(20, 18));
        hero.show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_max_width((ui.available_width() - 230.0).max(200.0));
                    ui.label(
                        RichText::new("Motor GPU WGSL + Supernova Cósmica")
                            .size(16.5)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "Las animaciones ahora corren en tu tarjeta gráfica mediante WGSL a resolución nativa (adiós 15 FPS). \
                             Prueba el nuevo efecto Supernova Cósmica o el clásico Gargantúa mejorado.",
                        )
                        .size(12.5)
                        .color(Color32::from_rgb(0xcb, 0xd5, 0xe1)),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 6.0;
                        if primary_button(ui, "▶  Probar Agujero Negro", accent).clicked() {
                            actions.preview_animation = Some("black_hole".to_string());
                        }
                        if ui
                            .add(
                                egui::Button::new("✦  Probar Supernova (Nuevo)")
                                    .min_size(Vec2::new(200.0, 32.0))
                                    .corner_radius(CornerRadius::same(9)),
                            )
                            .clicked()
                        {
                            actions.preview_animation = Some("supernova".to_string());
                        }
                        if ui
                            .add(
                                egui::Button::new("⏻  Abrir Menú de Energía")
                                    .min_size(Vec2::new(200.0, 32.0))
                                    .corner_radius(CornerRadius::same(9)),
                            )
                            .clicked()
                        {
                            actions.open_power_menu = true;
                        }
                    });
                });
            });
        });

        section_label(ui, "Perfiles listos en 1 clic");
        let presets = all_presets();
        let col_gap = 10.0;
        let card_w = (ui.available_width() - col_gap) * 0.5;
        for pair in presets.chunks(2) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = col_gap;
                for meta in pair {
                    ui.allocate_ui(Vec2::new(card_w, 88.0), |ui| {
                        if preset_card(ui, meta, cfg.active_preset == meta.key) {
                            actions.apply_preset = Some(meta.key.to_string());
                        }
                    });
                }
            });
            ui.add_space(6.0);
        }

        section_label(ui, "Acciones rápidas");
        ui.columns(3, |cols| {
            if cols[0]
                .add(
                    egui::Button::new("⌘  Lanzador Rofi")
                        .min_size(Vec2::new(cols[0].available_width(), 36.0)),
                )
                .clicked()
            {
                actions.toggle_rofi = true;
            }
            if cols[1]
                .add(
                    egui::Button::new("★  Acceso directo Escritorio")
                        .min_size(Vec2::new(cols[1].available_width(), 36.0)),
                )
                .clicked()
            {
                actions.create_shortcut = true;
            }
            if danger_button(&mut cols[2], "↺  Restaurar Windows").clicked() {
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
        page_header(
            ui,
            "Animaciones de Apagado",
            "Motor nativo GPU (WGSL) y fallback multicore (Rayon) para 60–240+ FPS fluidos.",
        );

        let cur_anim = AnimationKind::from_key(&cfg.shutdown_fx.animation);
        setting_card(
            ui,
            "Animación principal",
            "Efecto cinematográfico reproducido a pantalla completa.",
            |ui| {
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

        let cur_mode_lbl = if cfg.shutdown_fx.render_mode == "cpu_fast" {
            "CPU Multicore (Rayon)"
        } else {
            "GPU WGSL (60–240 FPS)"
        };
        setting_card(
            ui,
            "Motor de renderizado (v1.1)",
            "GPU WGSL usa tu tarjeta gráfica a resolución nativa; CPU Multicore es ideal sin GPU dedicada.",
            |ui| {
                egui::ComboBox::from_id_salt("fx_render_mode")
                    .width(220.0)
                    .selected_text(cur_mode_lbl)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_value(
                                &mut cfg.shutdown_fx.render_mode,
                                "gpu".to_string(),
                                "GPU WGSL (60–240 FPS)",
                            )
                            .changed()
                        {
                            Self::mark_custom(cfg, actions);
                        }
                        if ui
                            .selectable_value(
                                &mut cfg.shutdown_fx.render_mode,
                                "cpu_fast".to_string(),
                                "CPU Multicore (Rayon)",
                            )
                            .changed()
                        {
                            Self::mark_custom(cfg, actions);
                        }
                    });
            },
        );

        setting_card(
            ui,
            "Mostrar contador de FPS en vivo (v1.1)",
            "Muestra FPS, ms/frame y motor activo en la esquina superior derecha.",
            |ui| {
                if toggle_switch(ui, &mut cfg.shutdown_fx.show_fps, accent).changed() {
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
        setting_card(
            ui,
            "Paleta del Agujero Negro",
            "Color del disco de acreción, plasma y chispas gravitacionales.",
            |ui| {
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

        let orig_lbl = if cfg.shutdown_fx.origin == "cursor" {
            "Posición del cursor"
        } else {
            "Centro de la pantalla"
        };
        setting_card(
            ui,
            "Origen de la singularidad",
            "El agujero negro / supernova nace en el centro o donde tengas el ratón.",
            |ui| {
                egui::ComboBox::from_id_salt("fx_orig")
                    .width(200.0)
                    .selected_text(orig_lbl)
                    .show_ui(ui, |ui| {
                        for (k, lbl) in [
                            ("center", "Centro de la pantalla"),
                            ("cursor", "Posición del cursor"),
                        ] {
                            if ui
                                .selectable_value(
                                    &mut cfg.shutdown_fx.origin,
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

        setting_card(
            ui,
            "Duración de la animación",
            "Tiempo total antes de ejecutar la acción de energía.",
            |ui| {
                if ui
                    .add(
                        egui::Slider::new(&mut cfg.shutdown_fx.duration_seconds, 1.5..=6.0)
                            .suffix(" s")
                            .fixed_decimals(1),
                    )
                    .changed()
                {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        let mut int_pct = (cfg.shutdown_fx.intensity * 100.0).round() as i32;
        setting_card(
            ui,
            "Intensidad del remolino / explosión",
            "Controla la fuerza de succión gravitacional o distorsión.",
            |ui| {
                if ui.add(egui::Slider::new(&mut int_pct, 50..=200).suffix("%")).changed() {
                    cfg.shutdown_fx.intensity = int_pct as f32 / 100.0;
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        setting_card(
            ui,
            "Sonido cinematográfico sintetizado",
            "Audio sub-grave (Agujero Negro, Supernova), Glitch o chasquido CRT.",
            |ui| {
                if toggle_switch(ui, &mut cfg.shutdown_fx.play_sound, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        setting_card(
            ui,
            "Distribución en modo Systemd TTY",
            "Encabezado que aparece en la consola estilo Linux.",
            |ui| {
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
            "Escuchar cierre nativo de Windows (experimental)",
            "Usa Ctrl+Alt+P o el acceso directo para la experiencia completa sin interrupciones.",
            |ui| {
                if toggle_switch(ui, &mut cfg.shutdown_fx.intercept_windows_shutdown, accent)
                    .changed()
                {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        section_label(ui, "Probar ahora (seguro — no apaga tu equipo)");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
            for kind in AnimationKind::ALL {
                let lbl = format!("▶ {}", kind.short_label());
                if *kind == AnimationKind::BlackHole || *kind == AnimationKind::Supernova {
                    if primary_button(ui, &lbl, accent).clicked() {
                        actions.preview_animation = Some(kind.as_key().to_string());
                    }
                } else if ui.button(lbl).clicked() {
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
        page_header(
            ui,
            "Barra de Tareas de Windows",
            "Modifica transparencia, color, dock flotante, alineación y visibilidad con vista previa en vivo.",
        );
        taskbar_preview(ui, &cfg.taskbar);

        setting_card(
            ui,
            "Activar personalización de barra",
            "Aplica los estilos en vivo sobre Shell_TrayWnd (Windows 10/11).",
            |ui| {
                if toggle_switch(ui, &mut cfg.taskbar.enabled, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        setting_card(
            ui,
            "Estilo de fondo",
            "Cambia el material de composición DWM.",
            |ui| {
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

        setting_card(
            ui,
            "Color de tinte",
            "Color base para acrílico, blur o sólido.",
            |ui| {
                if color_swatch(ui, "tb_color", &mut cfg.taskbar.color) {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        setting_card(ui, "Opacidad (0–255)", "Intensidad del tinte aplicado.", |ui| {
            if ui.add(egui::Slider::new(&mut cfg.taskbar.opacity, 0..=255)).changed() {
                Self::mark_custom(cfg, actions);
            }
        });

        setting_card(
            ui,
            "Cambio dinámico al maximizar ventana",
            "Al maximizar una ventana, cambia a un estilo más legible.",
            |ui| {
                if toggle_switch(ui, &mut cfg.taskbar.dynamic_on_maximize, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        setting_card(ui, "Estilo cuando hay ventana maximizada", "", |ui| {
            egui::ComboBox::from_id_salt("tb_max")
                .width(150.0)
                .selected_text(&cfg.taskbar.maximized_style)
                .show_ui(ui, |ui| {
                    for (k, lbl) in [
                        ("solid", "Sólido"),
                        ("acrylic", "Acrílico"),
                        ("blur", "Blur"),
                        ("default", "Por defecto"),
                    ] {
                        if ui
                            .selectable_value(&mut cfg.taskbar.maximized_style, k.to_string(), lbl)
                            .changed()
                        {
                            Self::mark_custom(cfg, actions);
                        }
                    }
                });
        });

        section_label(ui, "Modo Dock Flotante (estilo Linux/macOS)");
        setting_card(
            ui,
            "Recortar como dock flotante",
            "Convierte la barra de Windows en una isla flotante redondeada.",
            |ui| {
                if toggle_switch(ui, &mut cfg.taskbar.floating_dock, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(ui, "Margen lateral del dock", "", |ui| {
            if ui
                .add(egui::Slider::new(&mut cfg.taskbar.dock_margin_percent, 0..=30).suffix("%"))
                .changed()
            {
                Self::mark_custom(cfg, actions);
            }
        });
        setting_card(ui, "Radio de esquinas", "", |ui| {
            if ui
                .add(egui::Slider::new(&mut cfg.taskbar.dock_corner_radius, 0..=28).suffix(" px"))
                .changed()
            {
                Self::mark_custom(cfg, actions);
            }
        });

        section_label(ui, "Opciones del Registro de Windows 11 (reversibles)");
        setting_card(ui, "Alineación de iconos", "Guarda respaldo antes de modificar.", |ui| {
            egui::ComboBox::from_id_salt("tb_align")
                .width(140.0)
                .selected_text(if cfg.taskbar.alignment == "left" {
                    "Izquierda"
                } else {
                    "Centrado"
                })
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_value(&mut cfg.taskbar.alignment, "center".to_string(), "Centrado")
                        .changed()
                    {
                        Self::mark_custom(cfg, actions);
                    }
                    if ui
                        .selectable_value(&mut cfg.taskbar.alignment, "left".to_string(), "Izquierda")
                        .changed()
                    {
                        Self::mark_custom(cfg, actions);
                    }
                });
        });
        setting_card(ui, "Tamaño de la barra", "", |ui| {
            let lbl = match cfg.taskbar.size.as_str() {
                "small" => "Pequeña",
                "large" => "Grande",
                _ => "Normal",
            };
            egui::ComboBox::from_id_salt("tb_size")
                .width(140.0)
                .selected_text(lbl)
                .show_ui(ui, |ui| {
                    for (k, l) in [("small", "Pequeña"), ("normal", "Normal"), ("large", "Grande")] {
                        if ui
                            .selectable_value(&mut cfg.taskbar.size, k.to_string(), l)
                            .changed()
                        {
                            Self::mark_custom(cfg, actions);
                        }
                    }
                });
        });
        setting_card(ui, "Ocultar automáticamente", "Se revela al acercar el cursor.", |ui| {
            if toggle_switch(ui, &mut cfg.taskbar.auto_hide, accent).changed() {
                Self::mark_custom(cfg, actions);
            }
        });
        setting_card(ui, "Ocultar búsqueda", "", |ui| {
            if toggle_switch(ui, &mut cfg.taskbar.hide_search, accent).changed() {
                Self::mark_custom(cfg, actions);
            }
        });
        setting_card(ui, "Ocultar vista de tareas", "", |ui| {
            if toggle_switch(ui, &mut cfg.taskbar.hide_task_view, accent).changed() {
                Self::mark_custom(cfg, actions);
            }
        });
        setting_card(ui, "Ocultar widgets", "", |ui| {
            if toggle_switch(ui, &mut cfg.taskbar.hide_widgets, accent).changed() {
                Self::mark_custom(cfg, actions);
            }
        });
        setting_card(ui, "Mostrar segundos en el reloj", "", |ui| {
            if toggle_switch(ui, &mut cfg.taskbar.show_clock_seconds, accent).changed() {
                Self::mark_custom(cfg, actions);
            }
        });

        ui.add_space(6.0);
        ui.columns(3, |cols| {
            if primary_button(&mut cols[0], "Aplicar opciones de Registro", accent).clicked() {
                actions.apply_taskbar_registry = true;
            }
            if cols[1]
                .add(
                    egui::Button::new("Reiniciar Explorer")
                        .min_size(Vec2::new(cols[1].available_width(), 34.0)),
                )
                .clicked()
            {
                actions.restart_explorer = true;
            }
            if danger_button(&mut cols[2], "Restaurar barra original").clicked() {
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
        page_header(
            ui,
            "Barra Linux (Waybar / Polybar)",
            "Detalle opcional: añade una barra superior o inferior flotante con CPU, RAM, red, espacios y botón de apagado.",
        );

        setting_card(ui, "Activar Barra Linux", "Totalmente opcional.", |ui| {
            if toggle_switch(ui, &mut cfg.top_bar.enabled, accent).changed() {
                Self::mark_custom(cfg, actions);
            }
        });
        setting_card(ui, "Estilo visual", "", |ui| {
            let lbl = match cfg.top_bar.style.as_str() {
                "islands" => "Islas separadas (Hyprland)",
                "full_bar" => "Barra completa",
                _ => "Píldora flotante",
            };
            egui::ComboBox::from_id_salt("tp_style")
                .width(210.0)
                .selected_text(lbl)
                .show_ui(ui, |ui| {
                    for (k, l) in [
                        ("floating_pill", "Píldora flotante"),
                        ("islands", "Islas separadas (Hyprland)"),
                        ("full_bar", "Barra completa"),
                    ] {
                        if ui
                            .selectable_value(&mut cfg.top_bar.style, k.to_string(), l)
                            .changed()
                        {
                            Self::mark_custom(cfg, actions);
                        }
                    }
                });
        });
        setting_card(ui, "Posición", "", |ui| {
            egui::ComboBox::from_id_salt("tp_pos")
                .width(140.0)
                .selected_text(if cfg.top_bar.position == "bottom" {
                    "Inferior"
                } else {
                    "Superior"
                })
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_value(&mut cfg.top_bar.position, "top".to_string(), "Superior")
                        .changed()
                    {
                        Self::mark_custom(cfg, actions);
                    }
                    if ui
                        .selectable_value(&mut cfg.top_bar.position, "bottom".to_string(), "Inferior")
                        .changed()
                    {
                        Self::mark_custom(cfg, actions);
                    }
                });
        });
        setting_card(ui, "Altura de la barra", "", |ui| {
            if ui
                .add(egui::Slider::new(&mut cfg.top_bar.height, 28..=44).suffix(" px"))
                .changed()
            {
                Self::mark_custom(cfg, actions);
            }
        });
        setting_card(ui, "Opacidad de la barra", "", |ui| {
            if ui.add(egui::Slider::new(&mut cfg.top_bar.opacity, 60..=255)).changed() {
                Self::mark_custom(cfg, actions);
            }
        });
        setting_card(
            ui,
            "Reservar espacio de pantalla (AppBar)",
            "Evita que las ventanas maximizadas queden debajo de la barra en Windows.",
            |ui| {
                if toggle_switch(ui, &mut cfg.top_bar.reserve_screen_space, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        section_label(ui, "Módulos visibles");
        let toggles: [(&str, &mut bool); 8] = [
            ("Indicador de espacios de trabajo (1–4)", &mut cfg.top_bar.show_workspaces),
            ("Título de ventana activa", &mut cfg.top_bar.show_active_window),
            ("Reloj central", &mut cfg.top_bar.show_clock),
            ("Uso de CPU", &mut cfg.top_bar.show_cpu),
            ("Uso de RAM", &mut cfg.top_bar.show_ram),
            ("Velocidad de red", &mut cfg.top_bar.show_network),
            ("Batería (portátiles)", &mut cfg.top_bar.show_battery),
            ("Botón de energía Winux (⏻)", &mut cfg.top_bar.show_power_button),
        ];
        let mut changed = false;
        for (lbl, flag) in toggles {
            setting_card(ui, lbl, "", |ui| {
                if toggle_switch(ui, flag, accent).changed() {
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
        page_header(
            ui,
            "Detalles Opcionales de Linux",
            "Inspirado en Hyprland, Rofi, Picom y Fastfetch — todos nativos y 100% reversibles.",
        );

        section_label(ui, "Lanzador rápido (Rofi / Wofi)");
        setting_card(
            ui,
            "Activar lanzador Rofi (Alt+Space)",
            "Busca apps, calcula '= 12*8', ejecuta '> cmd' o ':supernova'.",
            |ui| {
                if toggle_switch(ui, &mut cfg.linux_details.rofi_enabled, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        section_label(ui, "Bordes y esquinas estilo Hyprland (DWM Win11)");
        setting_card(ui, "Activar bordes Hyprland", "Colorea ventana activa e inactivas.", |ui| {
            if toggle_switch(ui, &mut cfg.linux_details.hyprland_borders_enabled, accent).changed()
            {
                Self::mark_custom(cfg, actions);
            }
        });
        setting_card(ui, "Color de borde activo", "", |ui| {
            if color_swatch(ui, "lx_bcol", &mut cfg.linux_details.border_color) {
                Self::mark_custom(cfg, actions);
            }
        });
        setting_card(ui, "Color de borde inactivo", "", |ui| {
            if color_swatch(ui, "lx_ibcol", &mut cfg.linux_details.inactive_border_color) {
                Self::mark_custom(cfg, actions);
            }
        });
        setting_card(ui, "Estilo de esquinas de ventana", "", |ui| {
            let lbl = match cfg.linux_details.window_corners.as_str() {
                "round" => "Redondeadas",
                "round_small" => "Redondeado suave",
                "square" => "Cuadradas (Arch/i3)",
                _ => "Por defecto",
            };
            egui::ComboBox::from_id_salt("lx_corners")
                .width(170.0)
                .selected_text(lbl)
                .show_ui(ui, |ui| {
                    for (k, l) in [
                        ("default", "Por defecto"),
                        ("round", "Redondeadas"),
                        ("round_small", "Redondeado suave"),
                        ("square", "Cuadradas (Arch/i3)"),
                    ] {
                        if ui
                            .selectable_value(&mut cfg.linux_details.window_corners, k.to_string(), l)
                            .changed()
                        {
                            Self::mark_custom(cfg, actions);
                        }
                    }
                });
        });

        section_label(ui, "Transparencia de inactivas (estilo Picom)");
        setting_card(ui, "Atenuar ventanas en segundo plano", "", |ui| {
            if toggle_switch(ui, &mut cfg.linux_details.picom_opacity_enabled, accent).changed() {
                Self::mark_custom(cfg, actions);
            }
        });
        setting_card(ui, "Opacidad de ventanas inactivas", "", |ui| {
            if ui
                .add(
                    egui::Slider::new(&mut cfg.linux_details.inactive_window_opacity, 70..=100)
                        .suffix("%"),
                )
                .changed()
            {
                Self::mark_custom(cfg, actions);
            }
        });

        section_label(ui, "Tiling con huecos (gaps)");
        setting_card(
            ui,
            "Atajos de tiling (Ctrl+Alt+Flechas)",
            "Acomoda ventanas a izquierda, derecha, arriba o abajo respetando huecos.",
            |ui| {
                if toggle_switch(ui, &mut cfg.linux_details.tiling_enabled, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(ui, "Hueco (gap) entre ventanas", "", |ui| {
            if ui
                .add(egui::Slider::new(&mut cfg.linux_details.tiling_gap, 0..=28).suffix(" px"))
                .changed()
            {
                Self::mark_custom(cfg, actions);
            }
        });

        section_label(ui, "HUD de escritorio WinuxFetch");
        setting_card(
            ui,
            "Mostrar WinuxFetch en el escritorio",
            "Especificaciones, uptime, CPU y RAM en vivo.",
            |ui| {
                if toggle_switch(ui, &mut cfg.linux_details.winuxfetch_enabled, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(ui, "Posición del widget", "", |ui| {
            let lbl = match cfg.linux_details.winuxfetch_position.as_str() {
                "top_left" => "Superior izquierda",
                "bottom_right" => "Inferior derecha",
                "bottom_left" => "Inferior izquierda",
                _ => "Superior derecha",
            };
            egui::ComboBox::from_id_salt("lx_fpos")
                .width(170.0)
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
        setting_card(ui, "Opacidad de WinuxFetch", "", |ui| {
            if ui
                .add(egui::Slider::new(&mut cfg.linux_details.winuxfetch_opacity, 80..=255))
                .changed()
            {
                Self::mark_custom(cfg, actions);
            }
        });
        setting_card(ui, "Permitir clics a través (click-through)", "", |ui| {
            if toggle_switch(ui, &mut cfg.linux_details.winuxfetch_click_through, accent).changed()
            {
                Self::mark_custom(cfg, actions);
            }
        });
    }

    fn render_system(
        &mut self,
        ui: &mut Ui,
        cfg: &mut WinuxConfig,
        accent: Color32,
        actions: &mut ControlCenterActions,
    ) {
        page_header(
            ui,
            "Sistema, Atajos y Perfiles",
            "Configura colores, atajos globales, inicio automático y exporta tus combinaciones JSON.",
        );

        setting_card(
            ui,
            "Color de acento global",
            "Actualiza la interfaz, la Barra Linux y el lanzador.",
            |ui| {
                if color_swatch(ui, "sys_accent", &mut cfg.system.accent_color) {
                    actions.accent_changed = true;
                    Self::mark_custom(cfg, actions);
                }
            },
        );
        setting_card(ui, "Atajo del Menú de Energía", "Ejemplo: Ctrl+Alt+P", |ui| {
            if ui
                .add(
                    egui::TextEdit::singleline(&mut cfg.shutdown_fx.power_menu_hotkey)
                        .desired_width(170.0),
                )
                .lost_focus()
            {
                Self::mark_custom(cfg, actions);
            }
        });
        setting_card(ui, "Atajo del Lanzador Rofi", "Ejemplo: Alt+Space", |ui| {
            if ui
                .add(
                    egui::TextEdit::singleline(&mut cfg.linux_details.rofi_hotkey)
                        .desired_width(170.0),
                )
                .lost_focus()
            {
                Self::mark_custom(cfg, actions);
            }
        });
        setting_card(ui, "Iniciar con Windows", "Registra Winux en HKCU\\...\\Run.", |ui| {
            if toggle_switch(ui, &mut cfg.system.start_with_windows, accent).changed() {
                Self::mark_custom(cfg, actions);
            }
        });
        setting_card(ui, "Iniciar minimizado en la bandeja", "", |ui| {
            if toggle_switch(ui, &mut cfg.system.start_minimized, accent).changed() {
                Self::mark_custom(cfg, actions);
            }
        });
        setting_card(
            ui,
            "Mantener cambios al cerrar Winux",
            "Desactivado por seguridad: restaura barra/bordes al salir.",
            |ui| {
                if toggle_switch(ui, &mut cfg.system.keep_changes_on_exit, accent).changed() {
                    Self::mark_custom(cfg, actions);
                }
            },
        );

        section_label(ui, "Importar / Exportar perfil JSON");
        ui.columns(3, |cols| {
            if cols[0]
                .add(
                    egui::Button::new("Exportar perfil...")
                        .min_size(Vec2::new(cols[0].available_width(), 34.0)),
                )
                .clicked()
            {
                actions.export_profile = true;
            }
            if cols[1]
                .add(
                    egui::Button::new("Importar perfil...")
                        .min_size(Vec2::new(cols[1].available_width(), 34.0)),
                )
                .clicked()
            {
                actions.import_profile = true;
            }
            if cols[2]
                .add(
                    egui::Button::new("Crear acceso directo")
                        .min_size(Vec2::new(cols[2].available_width(), 34.0)),
                )
                .clicked()
            {
                actions.create_shortcut = true;
            }
        });

        ui.add_space(16.0);
        Frame::new()
            .fill(Color32::from_rgb(0x11, 0x16, 0x26))
            .stroke(Stroke::new(1.0, BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::symmetric(16, 12))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    RichText::new("Winux v1.1.0 — Motor Nativo Rust + egui + wgpu (WGSL)")
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.label(
                    RichText::new(
                        "Compatible con perfiles y respaldos de Winux v1.0. \
                         Ejecutable único sin Python ni PySide6. Ejecuta `Winux.exe --benchmark` para medir el rendimiento.",
                    )
                    .size(12.0)
                    .color(TEXT_MUTED),
                );
            });
    }
}
