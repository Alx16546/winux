use crate::config::{DesktopWidgetsConfig, LinuxDetailsConfig, TopBarConfig};
use crate::core::system_stats::{format_rate, StaticSystemInfo, SystemSnapshot};
use crate::platform::win32_types::compute_appbar_reserved_height;
use crate::ui::motion::{ease_out_expo, MotionEngine, PerfTier, SpringSpec};
use crate::ui::theme::{
    contrast_text_on, hex_to_color32, is_light_color, lerp_color, multiply_alpha, with_alpha,
    ThemeMode, ThemePalette,
};
use crate::ui::widgets::{build_themed_glass_shapes, GlassSurfaceSpec};
use crate::ui::winuxfetch::{is_winuxfetch_merged_with_topbar, winuxfetch_size_ex};
use chrono::{Datelike, Local, NaiveDate, Timelike};
use eframe::egui::epaint::PathShape;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Margin, Pos2, Rect, Stroke, Vec2,
    ViewportBuilder, ViewportCommand, ViewportId, WindowLevel,
};
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::time::Instant;

pub const WIDGET_TITLE_CLOCK: &str = "Winux Widget: Clock";
pub const WIDGET_TITLE_CALENDAR: &str = "Winux Widget: Calendar";
pub const WIDGET_TITLE_MONITOR: &str = "Winux Widget: Monitor";
pub const WIDGET_TITLE_GREETING: &str = "Winux Widget: Greeting";
pub const WIDGET_TITLE_VISUALIZER: &str = "Winux Widget: Visualizer";

const STACK_GAP: f32 = 12.0;

const ES_DAYS_FULL: [&str; 7] = [
    "Lunes",
    "Martes",
    "Miércoles",
    "Jueves",
    "Viernes",
    "Sábado",
    "Domingo",
];
const ES_MONTHS_FULL: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];
const ES_MONTHS_TITLE: [&str; 12] = [
    "Enero",
    "Febrero",
    "Marzo",
    "Abril",
    "Mayo",
    "Junio",
    "Julio",
    "Agosto",
    "Septiembre",
    "Octubre",
    "Noviembre",
    "Diciembre",
];

#[derive(Default)]
struct SingleWidgetRuntime {
    last_geom: Option<(f32, f32, f32, f32)>,
    last_passthrough: Option<bool>,
    opened_at: Option<Instant>,
    motion: MotionEngine,
}

impl SingleWidgetRuntime {
    fn reset(&mut self) {
        self.last_geom = None;
        self.last_passthrough = None;
        self.opened_at = None;
    }
}

#[derive(Default)]
pub struct DesktopWidgetsRuntimeState {
    clock: SingleWidgetRuntime,
    calendar: SingleWidgetRuntime,
    monitor: SingleWidgetRuntime,
    greeting: SingleWidgetRuntime,
    visualizer: SingleWidgetRuntime,
}

impl DesktopWidgetsRuntimeState {
    pub fn reset_all(&mut self) {
        self.clock.reset();
        self.calendar.reset();
        self.monitor.reset();
        self.greeting.reset();
        self.visualizer.reset();
    }
}

#[derive(Clone, Copy)]
struct WidgetTheme {
    accent: Color32,
    bg_base: Color32,
    light_bg: bool,
    eff_theme: ThemeMode,
    pal: ThemePalette,
    opacity: u8,
    radius: u8,
    accent_glow: bool,
}

impl WidgetTheme {
    fn from_cfg(cfg: &DesktopWidgetsConfig, global_accent_hex: &str, theme_mode: ThemeMode) -> Self {
        let accent_hex = if cfg.use_custom_accent {
            cfg.accent_color.as_str()
        } else {
            global_accent_hex
        };
        let accent = hex_to_color32(accent_hex);
        let bg_base = if theme_mode.is_light() && cfg.bg_color.eq_ignore_ascii_case("#101624") {
            Color32::from_rgb(0xf4, 0xf7, 0xfc)
        } else {
            hex_to_color32(&cfg.bg_color)
        };
        let light_bg = is_light_color(bg_base);
        let eff_theme = if light_bg {
            ThemeMode::Light
        } else {
            ThemeMode::Dark
        };
        Self {
            accent,
            bg_base,
            light_bg,
            eff_theme,
            pal: ThemePalette::for_mode(eff_theme),
            opacity: cfg.opacity.clamp(60, 255) as u8,
            radius: cfg.corner_radius.clamp(0, 28) as u8,
            accent_glow: cfg.accent_glow,
        }
    }
}

/// Computes the exact logical `(x, y, w, h)` rect for a desktop widget anchored
/// at one of the 9 screen slots, respecting top/bottom bar clearances and stacking
/// multiple widgets assigned to the same anchor without overlap.
pub fn compute_widget_rect(
    position: &str,
    size: (f32, f32),
    screen_size: (f32, f32),
    margin: f32,
    top_clearance: f32,
    bottom_clearance: f32,
    stack_offset: f32,
) -> (f32, f32, f32, f32) {
    let sw = screen_size.0.max(320.0);
    let sh = screen_size.1.max(240.0);
    let pad = margin.max(4.0);
    let w = size.0.max(48.0).min((sw - 16.0).max(48.0));
    let h = size.1.max(48.0).min((sh - 16.0).max(48.0));
    let top_min = pad.max(top_clearance);
    let bot_pad = pad.max(bottom_clearance);
    let max_x = (sw - w - 8.0).max(8.0);
    let max_y = (sh - h - 8.0).max(8.0);

    let (x, raw_y) = match position {
        "top_left" => (pad, top_min + stack_offset),
        "top_center" => ((sw - w) * 0.5, top_min + stack_offset),
        "top_right" => (sw - w - pad, top_min + stack_offset),
        "center_left" => (pad, (sh - h) * 0.5 + stack_offset),
        "center" => ((sw - w) * 0.5, (sh - h) * 0.5 + stack_offset),
        "center_right" => (sw - w - pad, (sh - h) * 0.5 + stack_offset),
        "bottom_left" => (pad, sh - h - bot_pad - stack_offset),
        "bottom_center" => ((sw - w) * 0.5, sh - h - bot_pad - stack_offset),
        _ => (sw - w - pad, sh - h - bot_pad - stack_offset),
    };

    (x.clamp(8.0, max_x), raw_y.clamp(8.0, max_y), w, h)
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let (ny, nm) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    let next_first = NaiveDate::from_ymd_opt(ny, nm, 1);
    let cur_first = NaiveDate::from_ymd_opt(year, month, 1);
    match (cur_first, next_first) {
        (Some(c), Some(n)) => (n - c).num_days().max(28) as u32,
        _ => 30,
    }
}

fn widget_glass_card(
    ui: &mut egui::Ui,
    rect: Rect,
    wt: WidgetTheme,
    enter_t: f32,
) {
    let draw_rect = rect.translate(Vec2::new(0.0, (1.0 - enter_t) * 8.0));
    let fill = multiply_alpha(with_alpha(wt.bg_base, wt.opacity), enter_t);
    let glow_alpha = if wt.accent_glow { 26.0 } else { 10.0 };
    let shapes = build_themed_glass_shapes(
        draw_rect,
        GlassSurfaceSpec {
            fill,
            border: multiply_alpha(wt.pal.border_hover, enter_t),
            border_width: 1.0,
            radius: wt.radius,
            specular_alpha: (125.0 * enter_t).round() as u8,
            glow_color: wt.accent_glow.then_some(wt.accent),
            glow_alpha: (glow_alpha * enter_t).round() as u8,
            glow_blur: 0.0,
        },
        wt.eff_theme,
        PerfTier::Full,
    );
    for shape in shapes {
        ui.painter().add(shape);
    }
}

fn paint_arc(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    start_angle: f32,
    sweep: f32,
    segments: usize,
    stroke: Stroke,
) {
    if sweep <= 0.01 || radius <= 1.0 {
        return;
    }
    let steps = segments.max(4);
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let a = start_angle + sweep * t;
        pts.push(Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius));
    }
    painter.add(PathShape::line(pts, stroke));
}

pub fn clock_widget_size(cfg: &DesktopWidgetsConfig) -> (f32, f32) {
    if cfg.clock_style == "analog" {
        if cfg.clock_show_date {
            (172.0, 190.0)
        } else {
            (172.0, 172.0)
        }
    } else {
        (252.0, 106.0)
    }
}

pub fn paint_clock_widget(
    ui: &mut egui::Ui,
    rect: Rect,
    cfg: &DesktopWidgetsConfig,
    global_accent_hex: &str,
    theme_mode: ThemeMode,
    enter_t: f32,
) {
    let wt = WidgetTheme::from_cfg(cfg, global_accent_hex, theme_mode);
    widget_glass_card(ui, rect, wt, enter_t);
    let now = Local::now();
    let p = ui.painter().with_clip_rect(rect);

    if cfg.clock_style == "analog" {
        let dial_r = (rect.width().min(rect.height()) * 0.36).clamp(40.0, 66.0);
        let center = Pos2::new(
            rect.center().x,
            if cfg.clock_show_date {
                rect.top() + dial_r + 18.0
            } else {
                rect.center().y
            },
        );
        let ring_col = if wt.light_bg {
            Color32::from_rgba_unmultiplied(15, 23, 42, 34)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 36)
        };
        p.circle_filled(
            center,
            dial_r,
            if wt.light_bg {
                Color32::from_rgba_unmultiplied(255, 255, 255, 90)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 10)
            },
        );
        p.circle_stroke(center, dial_r, Stroke::new(1.2, ring_col));

        for i in 0..12 {
            let ang = (i as f32 / 12.0) * TAU - FRAC_PI_2;
            let major = i % 3 == 0;
            let r_in = dial_r * if major { 0.77 } else { 0.85 };
            let r_out = dial_r * 0.93;
            let col = if major { wt.accent } else { wt.pal.text_muted };
            let w = if major { 2.0 } else { 1.1 };
            p.line_segment(
                [
                    Pos2::new(center.x + ang.cos() * r_in, center.y + ang.sin() * r_in),
                    Pos2::new(center.x + ang.cos() * r_out, center.y + ang.sin() * r_out),
                ],
                Stroke::new(w, multiply_alpha(col, enter_t)),
            );
        }

        let sec = now.second() as f32;
        let min = now.minute() as f32 + sec / 60.0;
        let hour = (now.hour() % 12) as f32 + min / 60.0;

        let h_ang = (hour / 12.0) * TAU - FRAC_PI_2;
        let m_ang = (min / 60.0) * TAU - FRAC_PI_2;
        let s_ang = (sec / 60.0) * TAU - FRAC_PI_2;

        p.line_segment(
            [
                center,
                Pos2::new(
                    center.x + h_ang.cos() * dial_r * 0.48,
                    center.y + h_ang.sin() * dial_r * 0.48,
                ),
            ],
            Stroke::new(3.0, multiply_alpha(wt.pal.text_primary, enter_t)),
        );
        p.line_segment(
            [
                center,
                Pos2::new(
                    center.x + m_ang.cos() * dial_r * 0.72,
                    center.y + m_ang.sin() * dial_r * 0.72,
                ),
            ],
            Stroke::new(2.0, multiply_alpha(wt.pal.text_body, enter_t)),
        );
        if cfg.clock_show_seconds {
            p.line_segment(
                [
                    Pos2::new(
                        center.x - s_ang.cos() * dial_r * 0.14,
                        center.y - s_ang.sin() * dial_r * 0.14,
                    ),
                    Pos2::new(
                        center.x + s_ang.cos() * dial_r * 0.80,
                        center.y + s_ang.sin() * dial_r * 0.80,
                    ),
                ],
                Stroke::new(1.3, multiply_alpha(wt.accent, enter_t)),
            );
        }
        p.circle_filled(center, 3.6, multiply_alpha(wt.accent, enter_t));
        p.circle_filled(center, 1.5, multiply_alpha(wt.bg_base, enter_t));

        if cfg.clock_show_date {
            let day_name = ES_DAYS_FULL[now.weekday().num_days_from_monday() as usize];
            let mon_name = ES_MONTHS_FULL[(now.month().saturating_sub(1)) as usize];
            let short_date = format!("{day_name} {:02} {}", now.day(), &mon_name[..3]);
            let pill = Rect::from_center_size(
                Pos2::new(rect.center().x, rect.bottom() - 18.0),
                Vec2::new((rect.width() - 28.0).min(132.0), 20.0),
            );
            p.rect_filled(
                pill,
                CornerRadius::same(10),
                multiply_alpha(with_alpha(wt.accent, 28), enter_t),
            );
            p.text(
                pill.center(),
                Align2::CENTER_CENTER,
                short_date,
                FontId::proportional(10.2),
                multiply_alpha(wt.pal.text_primary, enter_t),
            );
        }
    } else {
        let hm = format!("{:02}:{:02}", now.hour(), now.minute());
        let time_y = if cfg.clock_show_date {
            rect.center().y - 11.0
        } else {
            rect.center().y
        };
        let hm_galley = p.layout_no_wrap(
            hm,
            FontId::proportional(42.0),
            multiply_alpha(wt.pal.text_primary, enter_t),
        );
        let mut total_w = hm_galley.size().x;
        let sec_galley = if cfg.clock_show_seconds {
            let g = p.layout_no_wrap(
                format!("{:02}", now.second()),
                FontId::monospace(14.0),
                multiply_alpha(wt.accent, enter_t),
            );
            total_w += 8.0 + g.size().x + 12.0;
            Some(g)
        } else {
            None
        };
        let start_x = rect.center().x - total_w * 0.5;
        let hm_pos = Pos2::new(start_x, time_y - hm_galley.size().y * 0.5);
        let hm_end_x = start_x + hm_galley.size().x;
        p.galley(hm_pos, hm_galley, wt.pal.text_primary);

        if let Some(sg) = sec_galley {
            let badge_rect = Rect::from_min_size(
                Pos2::new(hm_end_x + 8.0, time_y - 11.0),
                Vec2::new(sg.size().x + 12.0, 22.0),
            );
            p.rect_filled(
                badge_rect,
                CornerRadius::same(8),
                multiply_alpha(with_alpha(wt.accent, 34), enter_t),
            );
            p.galley(
                Pos2::new(
                    badge_rect.center().x - sg.size().x * 0.5,
                    badge_rect.center().y - sg.size().y * 0.5,
                ),
                sg,
                wt.accent,
            );
        }

        // Subtle minute progress hairline.
        let line_w = rect.width() - 44.0;
        let line_y = if cfg.clock_show_date {
            rect.center().y + 18.0
        } else {
            rect.bottom() - 16.0
        };
        let track = Rect::from_min_size(Pos2::new(rect.left() + 22.0, line_y), Vec2::new(line_w, 2.5));
        p.rect_filled(
            track,
            CornerRadius::same(2),
            if wt.light_bg {
                Color32::from_rgba_unmultiplied(15, 23, 42, 22)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 22)
            },
        );
        let prog = (now.second() as f32 / 60.0).clamp(0.05, 1.0);
        let fill_r = Rect::from_min_size(track.min, Vec2::new(line_w * prog, 2.5));
        p.rect_filled(fill_r, CornerRadius::same(2), multiply_alpha(wt.accent, enter_t));

        if cfg.clock_show_date {
            let day_name = ES_DAYS_FULL[now.weekday().num_days_from_monday() as usize];
            let mon_name = ES_MONTHS_FULL[(now.month().saturating_sub(1)) as usize];
            let date_str = format!("{day_name}, {:02} de {mon_name}", now.day());
            p.text(
                Pos2::new(rect.center().x, rect.bottom() - 19.0),
                Align2::CENTER_CENTER,
                date_str,
                FontId::proportional(11.4),
                multiply_alpha(wt.pal.text_body, enter_t),
            );
        }
    }
}

pub fn paint_calendar_widget(
    ui: &mut egui::Ui,
    rect: Rect,
    cfg: &DesktopWidgetsConfig,
    global_accent_hex: &str,
    theme_mode: ThemeMode,
    enter_t: f32,
) {
    let wt = WidgetTheme::from_cfg(cfg, global_accent_hex, theme_mode);
    widget_glass_card(ui, rect, wt, enter_t);
    let now = Local::now().date_naive();
    let year = now.year();
    let month = now.month();
    let today = now.day();
    let p = ui.painter().with_clip_rect(rect);

    let title = format!("{} {year}", ES_MONTHS_TITLE[(month - 1) as usize]);
    p.text(
        Pos2::new(rect.left() + 18.0, rect.top() + 22.0),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(13.5),
        multiply_alpha(wt.pal.text_primary, enter_t),
    );
    let day_pill = Rect::from_center_size(
        Pos2::new(rect.right() - 32.0, rect.top() + 22.0),
        Vec2::new(30.0, 20.0),
    );
    p.rect_filled(
        day_pill,
        CornerRadius::same(10),
        multiply_alpha(with_alpha(wt.accent, 36), enter_t),
    );
    p.text(
        day_pill.center(),
        Align2::CENTER_CENTER,
        format!("{today:02}"),
        FontId::monospace(10.5),
        multiply_alpha(wt.accent, enter_t),
    );

    // Subtle divider
    p.line_segment(
        [
            Pos2::new(rect.left() + 16.0, rect.top() + 38.0),
            Pos2::new(rect.right() - 16.0, rect.top() + 38.0),
        ],
        Stroke::new(1.0, multiply_alpha(wt.pal.border, enter_t)),
    );

    let grid_left = rect.left() + 14.0;
    let cell_w = (rect.width() - 28.0) / 7.0;
    let header_y = rect.top() + 52.0;
    let headers = ["L", "M", "X", "J", "V", "S", "D"];
    for (col, h) in headers.iter().enumerate() {
        let cx = grid_left + cell_w * (col as f32 + 0.5);
        let col_color = if col >= 5 { wt.accent } else { wt.pal.text_muted };
        p.text(
            Pos2::new(cx, header_y),
            Align2::CENTER_CENTER,
            *h,
            FontId::proportional(10.0),
            multiply_alpha(col_color, enter_t),
        );
    }

    let first_dow = NaiveDate::from_ymd_opt(year, month, 1)
        .map(|d| d.weekday().num_days_from_monday() as usize)
        .unwrap_or(0);
    let total_days = days_in_month(year, month);
    let rows = (first_dow + total_days as usize).div_ceil(7).max(5);
    let grid_top = rect.top() + 68.0;
    let cell_h = ((rect.bottom() - 14.0 - grid_top) / rows as f32).clamp(18.0, 24.0);

    for day in 1..=total_days {
        let slot = first_dow + (day - 1) as usize;
        let col = slot % 7;
        let row = slot / 7;
        let center = Pos2::new(
            grid_left + cell_w * (col as f32 + 0.5),
            grid_top + cell_h * (row as f32 + 0.5),
        );
        let is_today = day == today;
        if is_today {
            p.circle_filled(
                center,
                (cell_h.min(cell_w) * 0.44).max(9.0),
                multiply_alpha(wt.accent, enter_t),
            );
            p.text(
                center,
                Align2::CENTER_CENTER,
                day.to_string(),
                FontId::proportional(10.6),
                multiply_alpha(contrast_text_on(wt.accent), enter_t),
            );
        } else {
            let txt_col = if col >= 5 {
                lerp_color(wt.pal.text_muted, wt.accent, 0.35)
            } else {
                wt.pal.text_body
            };
            p.text(
                center,
                Align2::CENTER_CENTER,
                day.to_string(),
                FontId::proportional(10.4),
                multiply_alpha(txt_col, enter_t),
            );
        }
    }
}

pub fn monitor_widget_size(cfg: &DesktopWidgetsConfig) -> (f32, f32) {
    if cfg.monitor_show_network {
        (268.0, 136.0)
    } else {
        (268.0, 108.0)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn paint_monitor_widget(
    ui: &mut egui::Ui,
    rect: Rect,
    cfg: &DesktopWidgetsConfig,
    global_accent_hex: &str,
    snap: &SystemSnapshot,
    theme_mode: ThemeMode,
    motion: &mut MotionEngine,
    enter_t: f32,
) {
    let wt = WidgetTheme::from_cfg(cfg, global_accent_hex, theme_mode);
    widget_glass_card(ui, rect, wt, enter_t);
    let p = ui.painter().with_clip_rect(rect);

    let cpu_col = if wt.light_bg {
        Color32::from_rgb(0x02, 0x84, 0xc7)
    } else {
        Color32::from_rgb(0x38, 0xbd, 0xf8)
    };
    let ram_col = if wt.light_bg {
        Color32::from_rgb(0x7c, 0x3a, 0xed)
    } else {
        Color32::from_rgb(0xc0, 0x84, 0xfc)
    };
    let disk_col = if snap.disk_percent >= 85.0 {
        Color32::from_rgb(0xf5, 0x9e, 0x0b)
    } else if wt.light_bg {
        Color32::from_rgb(0x05, 0x96, 0x69)
    } else {
        Color32::from_rgb(0x34, 0xd3, 0x99)
    };

    let cpu_t = motion
        .spring_from(
            egui::Id::unique("ww_ring_cpu"),
            (snap.cpu_percent / 100.0).clamp(0.0, 1.0),
            (snap.cpu_percent / 100.0).clamp(0.0, 1.0),
            SpringSpec::SMOOTH,
        )
        .clamp(0.0, 1.0);
    let ram_t = motion
        .spring_from(
            egui::Id::unique("ww_ring_ram"),
            (snap.ram_percent / 100.0).clamp(0.0, 1.0),
            (snap.ram_percent / 100.0).clamp(0.0, 1.0),
            SpringSpec::SMOOTH,
        )
        .clamp(0.0, 1.0);
    let disk_t = motion
        .spring_from(
            egui::Id::unique("ww_ring_disk"),
            (snap.disk_percent / 100.0).clamp(0.0, 1.0),
            (snap.disk_percent / 100.0).clamp(0.0, 1.0),
            SpringSpec::SMOOTH,
        )
        .clamp(0.0, 1.0);

    let ring_y = if cfg.monitor_show_network {
        rect.top() + 48.0
    } else {
        rect.center().y - 6.0
    };
    let ring_r = 28.0;
    let track_col = if wt.light_bg {
        Color32::from_rgba_unmultiplied(15, 23, 42, 24)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 22)
    };

    let items = [
        ("CPU", snap.cpu_percent, cpu_t, cpu_col),
        ("RAM", snap.ram_percent, ram_t, ram_col),
        ("DISCO", snap.disk_percent, disk_t, disk_col),
    ];
    let col_w = (rect.width() - 24.0) / 3.0;
    for (idx, (label, pct, anim_t, color)) in items.into_iter().enumerate() {
        let cx = rect.left() + 12.0 + col_w * (idx as f32 + 0.5);
        let center = Pos2::new(cx, ring_y);
        p.circle_stroke(center, ring_r, Stroke::new(5.0, track_col));
        paint_arc(
            &p,
            center,
            ring_r,
            -FRAC_PI_2,
            anim_t * TAU,
            28,
            Stroke::new(5.0, multiply_alpha(color, enter_t)),
        );
        p.text(
            center,
            Align2::CENTER_CENTER,
            format!("{pct:.0}%"),
            FontId::proportional(11.8),
            multiply_alpha(wt.pal.text_primary, enter_t),
        );
        p.text(
            Pos2::new(cx, ring_y + ring_r + 14.0),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(9.4),
            multiply_alpha(wt.pal.text_muted, enter_t),
        );
    }

    if cfg.monitor_show_network {
        let strip = Rect::from_min_max(
            Pos2::new(rect.left() + 14.0, rect.bottom() - 32.0),
            Pos2::new(rect.right() - 14.0, rect.bottom() - 10.0),
        );
        p.rect_filled(
            strip,
            CornerRadius::same(9),
            if wt.light_bg {
                Color32::from_rgba_unmultiplied(15, 23, 42, 12)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 14)
            },
        );
        let net_txt = if let Some(bat) = snap.battery_percent {
            let plus = if snap.battery_plugged == Some(true) {
                "+"
            } else {
                ""
            };
            format!(
                "↓ {}   ↑ {}   BAT {bat}%{plus}",
                format_rate(snap.net_rx_kbps),
                format_rate(snap.net_tx_kbps)
            )
        } else {
            format!(
                "↓ {}   •   ↑ {}",
                format_rate(snap.net_rx_kbps),
                format_rate(snap.net_tx_kbps)
            )
        };
        p.text(
            strip.center(),
            Align2::CENTER_CENTER,
            net_txt,
            FontId::monospace(9.8),
            multiply_alpha(wt.pal.text_body, enter_t),
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub fn paint_greeting_widget(
    ui: &mut egui::Ui,
    rect: Rect,
    cfg: &DesktopWidgetsConfig,
    global_accent_hex: &str,
    static_info: &StaticSystemInfo,
    snap: &SystemSnapshot,
    theme_mode: ThemeMode,
    enter_t: f32,
) {
    let wt = WidgetTheme::from_cfg(cfg, global_accent_hex, theme_mode);
    widget_glass_card(ui, rect, wt, enter_t);
    let p = ui.painter().with_clip_rect(rect);
    let hour = Local::now().hour();

    let greeting = if (5..12).contains(&hour) {
        "Buenos días"
    } else if (12..20).contains(&hour) {
        "Buenas tardes"
    } else {
        "Buenas noches"
    };
    let name = if cfg.greeting_name.trim().is_empty() {
        static_info.hostname.as_str()
    } else {
        cfg.greeting_name.trim()
    };

    // Celestial vector emblem on the left.
    let emblem_center = Pos2::new(rect.left() + 36.0, rect.top() + 38.0);
    p.circle_filled(
        emblem_center,
        20.0,
        multiply_alpha(with_alpha(wt.accent, 28), enter_t),
    );
    if (5..12).contains(&hour) {
        // Morning sun with crisp rays.
        let sun_col = Color32::from_rgb(0xfb, 0xbf, 0x24);
        p.circle_filled(emblem_center, 7.5, multiply_alpha(sun_col, enter_t));
        for i in 0..8 {
            let a = (i as f32 / 8.0) * TAU;
            p.line_segment(
                [
                    Pos2::new(emblem_center.x + a.cos() * 10.5, emblem_center.y + a.sin() * 10.5),
                    Pos2::new(emblem_center.x + a.cos() * 14.0, emblem_center.y + a.sin() * 14.0),
                ],
                Stroke::new(1.5, multiply_alpha(sun_col, enter_t)),
            );
        }
    } else if (12..20).contains(&hour) {
        // Afternoon horizon sun.
        let dusk_col = Color32::from_rgb(0xf9, 0x73, 0x16);
        let hy = emblem_center.y + 4.0;
        p.circle_filled(
            Pos2::new(emblem_center.x, hy - 2.0),
            8.0,
            multiply_alpha(dusk_col, enter_t),
        );
        p.line_segment(
            [
                Pos2::new(emblem_center.x - 12.0, hy),
                Pos2::new(emblem_center.x + 12.0, hy),
            ],
            Stroke::new(1.5, multiply_alpha(wt.pal.text_body, enter_t)),
        );
        p.line_segment(
            [
                Pos2::new(emblem_center.x - 8.0, hy + 4.5),
                Pos2::new(emblem_center.x + 8.0, hy + 4.5),
            ],
            Stroke::new(1.2, multiply_alpha(wt.accent, enter_t)),
        );
    } else {
        // Night crescent moon + two sparkle dots.
        let moon_col = wt.accent;
        p.circle_filled(emblem_center, 9.5, multiply_alpha(moon_col, enter_t));
        p.circle_filled(
            Pos2::new(emblem_center.x + 4.2, emblem_center.y - 3.2),
            8.0,
            multiply_alpha(wt.bg_base, enter_t),
        );
        p.circle_filled(
            Pos2::new(emblem_center.x + 10.0, emblem_center.y - 9.0),
            1.6,
            multiply_alpha(wt.pal.text_primary, enter_t),
        );
        p.circle_filled(
            Pos2::new(emblem_center.x + 12.0, emblem_center.y + 2.0),
            1.1,
            multiply_alpha(wt.pal.text_muted, enter_t),
        );
    }

    let text_x = rect.left() + 68.0;
    p.text(
        Pos2::new(text_x, rect.top() + 28.0),
        Align2::LEFT_CENTER,
        greeting,
        FontId::proportional(11.0),
        multiply_alpha(wt.pal.text_muted, enter_t),
    );
    p.text(
        Pos2::new(text_x, rect.top() + 47.0),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(15.5),
        multiply_alpha(wt.pal.text_primary, enter_t),
    );

    p.line_segment(
        [
            Pos2::new(rect.left() + 18.0, rect.top() + 68.0),
            Pos2::new(rect.right() - 18.0, rect.top() + 68.0),
        ],
        Stroke::new(1.0, multiply_alpha(with_alpha(wt.accent, 90), enter_t)),
    );

    let note = if cfg.greeting_note.trim().is_empty() {
        "Hecho con Winux"
    } else {
        cfg.greeting_note.trim()
    };
    p.text(
        Pos2::new(rect.left() + 18.0, rect.bottom() - 20.0),
        Align2::LEFT_CENTER,
        note,
        FontId::proportional(10.6),
        multiply_alpha(wt.pal.text_body, enter_t),
    );

    let up_txt = format!("UP {}", snap.uptime_str);
    let up_g = p.layout_no_wrap(
        up_txt,
        FontId::monospace(9.4),
        multiply_alpha(wt.accent, enter_t),
    );
    let pill = Rect::from_min_size(
        Pos2::new(rect.right() - up_g.size().x - 28.0, rect.bottom() - 29.0),
        Vec2::new(up_g.size().x + 12.0, 18.0),
    );
    p.rect_filled(
        pill,
        CornerRadius::same(9),
        multiply_alpha(with_alpha(wt.accent, 26), enter_t),
    );
    p.galley(
        Pos2::new(
            pill.center().x - up_g.size().x * 0.5,
            pill.center().y - up_g.size().y * 0.5,
        ),
        up_g,
        wt.accent,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn paint_visualizer_widget(
    ui: &mut egui::Ui,
    rect: Rect,
    cfg: &DesktopWidgetsConfig,
    global_accent_hex: &str,
    snap: &SystemSnapshot,
    theme_mode: ThemeMode,
    time_s: f32,
    enter_t: f32,
) {
    let wt = WidgetTheme::from_cfg(cfg, global_accent_hex, theme_mode);
    widget_glass_card(ui, rect, wt, enter_t);
    let p = ui.painter().with_clip_rect(rect.shrink(6.0));
    let load = (snap.cpu_percent / 100.0).clamp(0.12, 1.0);
    let inner = rect.shrink2(Vec2::new(16.0, 14.0));

    match cfg.visualizer_style.as_str() {
        "bars" => {
            let count = 18usize;
            let gap = 4.0;
            let bw = ((inner.width() - gap * (count as f32 - 1.0)) / count as f32).max(4.0);
            let alt_col = if wt.light_bg {
                Color32::from_rgb(0x38, 0xbd, 0xf8)
            } else {
                Color32::from_rgb(0x67, 0xe8, 0xf9)
            };
            for i in 0..count {
                let x = inner.left() + i as f32 * (bw + gap);
                let wave = (time_s * 3.0 + i as f32 * 0.55).sin() * 0.5 + 0.5;
                let wave2 = (time_s * 1.9 - i as f32 * 0.37).cos() * 0.5 + 0.5;
                let center_bias = 1.0 - ((i as f32 / (count - 1) as f32) - 0.5).abs() * 1.1;
                let h_frac = (0.18 + (wave * 0.5 + wave2 * 0.35) * load * center_bias.max(0.35))
                    .clamp(0.14, 0.92);
                let bh = inner.height() * h_frac;
                let bar_r = Rect::from_min_max(
                    Pos2::new(x, inner.bottom() - bh),
                    Pos2::new(x + bw, inner.bottom()),
                );
                let col = lerp_color(wt.accent, alt_col, i as f32 / (count - 1) as f32);
                p.rect_filled(
                    bar_r,
                    CornerRadius::same((bw * 0.5).clamp(2.0, 6.0) as u8),
                    multiply_alpha(col, enter_t * 0.88),
                );
                let peak_y = (bar_r.top() - 4.5).max(inner.top());
                p.circle_filled(
                    Pos2::new(bar_r.center().x, peak_y),
                    1.8,
                    multiply_alpha(wt.pal.text_primary, enter_t * 0.7),
                );
            }
        }
        "orbit" => {
            let center = inner.center();
            let base_r = inner.height().min(inner.width() * 0.38) * 0.44;
            let alt_col = Color32::from_rgb(0x38, 0xbd, 0xf8);
            let pulse = 1.0 + (time_s * 2.4).sin() * 0.12 * load;
            p.circle_filled(
                center,
                base_r * 0.52 * pulse,
                multiply_alpha(with_alpha(wt.accent, 65), enter_t),
            );
            p.circle_filled(
                center,
                base_r * 0.28 * pulse,
                multiply_alpha(wt.accent, enter_t),
            );

            for ring in 0..3 {
                let rx = base_r * (1.2 + ring as f32 * 0.85);
                let ry = base_r * (0.48 + ring as f32 * 0.24);
                let pts_n = 40usize;
                let tilt: f32 = match ring {
                    0 => -0.22,
                    1 => 0.18,
                    _ => -0.05,
                };
                let (ct, st) = (tilt.cos(), tilt.sin());
                let mut pts = Vec::with_capacity(pts_n);
                for i in 0..pts_n {
                    let a = (i as f32 / pts_n as f32) * TAU;
                    let lx = a.cos() * rx;
                    let ly = a.sin() * ry;
                    pts.push(Pos2::new(center.x + lx * ct - ly * st, center.y + lx * st + ly * ct));
                }
                let ring_col = if ring % 2 == 0 { wt.accent } else { alt_col };
                p.add(PathShape::closed_line(
                    pts,
                    Stroke::new(1.1, multiply_alpha(with_alpha(ring_col, 110), enter_t)),
                ));

                let speed = (1.1 + ring as f32 * 0.45) * (0.7 + load * 0.8);
                let dir = if ring == 1 { -1.0 } else { 1.0 };
                let orb_a = time_s * speed * dir + ring as f32 * 2.1;
                let lx = orb_a.cos() * rx;
                let ly = orb_a.sin() * ry;
                let orb_p = Pos2::new(center.x + lx * ct - ly * st, center.y + lx * st + ly * ct);
                p.circle_filled(
                    orb_p,
                    5.2,
                    multiply_alpha(with_alpha(ring_col, 70), enter_t),
                );
                p.circle_filled(orb_p, 2.8, multiply_alpha(ring_col, enter_t));
            }
        }
        _ => {
            // "aurora": three layered harmonic wave ribbons + soft ambient nodes.
            let samples = 36usize;
            let mid_y = inner.center().y;
            let amp_base = inner.height() * (0.20 + 0.18 * load);
            let colors = [
                wt.accent,
                Color32::from_rgb(0x38, 0xbd, 0xf8),
                Color32::from_rgb(0x34, 0xd3, 0x99),
            ];
            for (layer, col) in colors.into_iter().enumerate() {
                let mut pts = Vec::with_capacity(samples);
                let phase = layer as f32 * 1.45;
                let freq = 2.0 + layer as f32 * 0.65;
                let speed = 1.4 + layer as f32 * 0.35;
                let amp = amp_base * (1.0 - layer as f32 * 0.18);
                for i in 0..samples {
                    let u = i as f32 / (samples - 1) as f32;
                    let env = (u * PI).sin();
                    let y = mid_y
                        + (u * TAU * freq + time_s * speed + phase).sin() * amp * env
                        + (u * PI * 3.0 - time_s * 0.9 + phase).cos() * amp * 0.25 * env;
                    pts.push(Pos2::new(inner.left() + u * inner.width(), y));
                }
                p.add(PathShape::line(
                    pts.clone(),
                    Stroke::new(4.8 - layer as f32 * 1.0, multiply_alpha(with_alpha(col, 42), enter_t)),
                ));
                p.add(PathShape::line(
                    pts,
                    Stroke::new(1.8 - layer as f32 * 0.2, multiply_alpha(col, enter_t)),
                ));
            }
            for i in 0..4 {
                let u = 0.2 + i as f32 * 0.2;
                let x = inner.left() + u * inner.width();
                let y = mid_y + (time_s * 1.7 + i as f32 * 1.9).sin() * amp_base * 0.65;
                p.circle_filled(
                    Pos2::new(x, y),
                    2.2,
                    multiply_alpha(wt.pal.text_primary, enter_t * 0.72),
                );
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn show_widget_viewport(
    ctx: &egui::Context,
    id_salt: &str,
    title: &'static str,
    rect: (f32, f32, f32, f32),
    click_through: bool,
    theme_mode: ThemeMode,
    rt: &mut SingleWidgetRuntime,
    mut draw: impl FnMut(&mut egui::Ui, Rect, f32, &mut MotionEngine),
) {
    let (x, y, w, h) = rect;
    if rt.opened_at.is_none() {
        rt.opened_at = Some(Instant::now());
    }
    let elapsed = rt
        .opened_at
        .map(|ts| ts.elapsed().as_secs_f32())
        .unwrap_or(1.0);
    let enter_t = ease_out_expo((elapsed / 0.34).clamp(0.0, 1.0));

    let builder = ViewportBuilder::default()
        .with_title(title)
        .with_decorations(false)
        .with_transparent(true)
        .with_taskbar(false)
        .with_resizable(false)
        .with_mouse_passthrough(click_through)
        .with_window_level(WindowLevel::AlwaysOnBottom)
        .with_position([x, y])
        .with_inner_size([w, h]);

    ctx.show_viewport_immediate(ViewportId::from_hash_of(id_salt), builder, |ui, _class| {
        let geom_changed = rt.last_geom.is_none_or(|prev| {
            (prev.0 - x).abs() > 0.5
                || (prev.1 - y).abs() > 0.5
                || (prev.2 - w).abs() > 0.5
                || (prev.3 - h).abs() > 0.5
        });
        if geom_changed {
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::OuterPosition(egui::pos2(x, y)));
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(w, h)));
            rt.last_geom = Some(rect);
        }
        if rt.last_passthrough != Some(click_through) {
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::MousePassthrough(click_through));
            rt.last_passthrough = Some(click_through);
        }

        rt.motion.set_theme_mode(theme_mode);
        rt.motion.begin_frame(ui.ctx());
        if elapsed < 0.36 {
            rt.motion.mark_active();
        }

        egui::CentralPanel::default()
            .frame(Frame::NONE.inner_margin(Margin::ZERO))
            .show(ui, |ui| {
                let card_rect = ui.max_rect().shrink(1.0);
                draw(ui, card_rect, enter_t, &mut rt.motion);
            });

        rt.motion.end_frame(ui.ctx());
    });
}

/// Renders all enabled aesthetic desktop widgets and returns their viewport window
/// titles so the host can strip frameless Win32 chrome on each newly created window.
#[allow(clippy::too_many_arguments)]
pub fn show_desktop_widgets<'a>(
    ctx: &egui::Context,
    cfg: &'a DesktopWidgetsConfig,
    linux_cfg: &'a LinuxDetailsConfig,
    top_bar_cfg: &TopBarConfig,
    global_accent_hex: &str,
    static_info: &StaticSystemInfo,
    snap: &SystemSnapshot,
    screen_size: (f32, f32),
    theme_mode: ThemeMode,
    runtime: &mut DesktopWidgetsRuntimeState,
) -> Vec<&'static str> {
    let mut active_titles = Vec::new();
    let margin = cfg.margin.clamp(8, 64) as f32;

    let top_clearance = if top_bar_cfg.enabled && top_bar_cfg.position != "bottom" {
        compute_appbar_reserved_height(top_bar_cfg, 1.0) as f32 + 10.0
    } else {
        0.0
    };
    let bottom_clearance = if top_bar_cfg.enabled && top_bar_cfg.position == "bottom" {
        compute_appbar_reserved_height(top_bar_cfg, 1.0) as f32 + 10.0
    } else {
        54.0
    };

    let mut stack_offsets: HashMap<&'a str, f32> = HashMap::new();
    if linux_cfg.winuxfetch_enabled {
        let merged = is_winuxfetch_merged_with_topbar(linux_cfg, top_bar_cfg);
        let (_, fh) = winuxfetch_size_ex(linux_cfg, top_bar_cfg, screen_size, merged);
        let fetch_slot = if merged {
            if top_bar_cfg.position == "bottom" {
                "bottom_right"
            } else {
                "top_right"
            }
        } else {
            linux_cfg.winuxfetch_position.as_str()
        };
        let extra = if merged {
            0.0
        } else {
            (linux_cfg.winuxfetch_margin.clamp(8, 64) as f32 - margin).max(0.0)
        };
        stack_offsets.insert(fetch_slot, fh + STACK_GAP + extra);
    }

    let mut reserve = |pos: &'a str, size: (f32, f32)| -> (f32, f32, f32, f32) {
        let offset = *stack_offsets.get(pos).unwrap_or(&0.0);
        let rect = compute_widget_rect(
            pos,
            size,
            screen_size,
            margin,
            top_clearance,
            bottom_clearance,
            offset,
        );
        stack_offsets.insert(pos, offset + rect.3 + STACK_GAP);
        rect
    };

    if cfg.clock_enabled {
        let rect = reserve(cfg.clock_position.as_str(), clock_widget_size(cfg));
        show_widget_viewport(
            ctx,
            "winux_widget_clock",
            WIDGET_TITLE_CLOCK,
            rect,
            cfg.click_through,
            theme_mode,
            &mut runtime.clock,
            |ui, card_rect, enter_t, _motion| {
                paint_clock_widget(ui, card_rect, cfg, global_accent_hex, theme_mode, enter_t);
            },
        );
        active_titles.push(WIDGET_TITLE_CLOCK);
    } else {
        runtime.clock.reset();
    }

    if cfg.calendar_enabled {
        let rect = reserve(cfg.calendar_position.as_str(), (248.0, 208.0));
        show_widget_viewport(
            ctx,
            "winux_widget_calendar",
            WIDGET_TITLE_CALENDAR,
            rect,
            cfg.click_through,
            theme_mode,
            &mut runtime.calendar,
            |ui, card_rect, enter_t, _motion| {
                paint_calendar_widget(ui, card_rect, cfg, global_accent_hex, theme_mode, enter_t);
            },
        );
        active_titles.push(WIDGET_TITLE_CALENDAR);
    } else {
        runtime.calendar.reset();
    }

    if cfg.monitor_enabled {
        let rect = reserve(cfg.monitor_position.as_str(), monitor_widget_size(cfg));
        show_widget_viewport(
            ctx,
            "winux_widget_monitor",
            WIDGET_TITLE_MONITOR,
            rect,
            cfg.click_through,
            theme_mode,
            &mut runtime.monitor,
            |ui, card_rect, enter_t, motion| {
                paint_monitor_widget(
                    ui,
                    card_rect,
                    cfg,
                    global_accent_hex,
                    snap,
                    theme_mode,
                    motion,
                    enter_t,
                );
            },
        );
        active_titles.push(WIDGET_TITLE_MONITOR);
    } else {
        runtime.monitor.reset();
    }

    if cfg.greeting_enabled {
        let rect = reserve(cfg.greeting_position.as_str(), (272.0, 106.0));
        show_widget_viewport(
            ctx,
            "winux_widget_greeting",
            WIDGET_TITLE_GREETING,
            rect,
            cfg.click_through,
            theme_mode,
            &mut runtime.greeting,
            |ui, card_rect, enter_t, _motion| {
                paint_greeting_widget(
                    ui,
                    card_rect,
                    cfg,
                    global_accent_hex,
                    static_info,
                    snap,
                    theme_mode,
                    enter_t,
                );
            },
        );
        active_titles.push(WIDGET_TITLE_GREETING);
    } else {
        runtime.greeting.reset();
    }

    if cfg.visualizer_enabled {
        let rect = reserve(cfg.visualizer_position.as_str(), (264.0, 98.0));
        let time_s = ctx.input(|i| i.time as f32);
        show_widget_viewport(
            ctx,
            "winux_widget_visualizer",
            WIDGET_TITLE_VISUALIZER,
            rect,
            cfg.click_through,
            theme_mode,
            &mut runtime.visualizer,
            |ui, card_rect, enter_t, motion| {
                motion.mark_active();
                paint_visualizer_widget(
                    ui,
                    card_rect,
                    cfg,
                    global_accent_hex,
                    snap,
                    theme_mode,
                    time_s,
                    enter_t,
                );
            },
        );
        active_titles.push(WIDGET_TITLE_VISUALIZER);
    } else {
        runtime.visualizer.reset();
    }

    active_titles
}
