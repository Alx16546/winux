use crate::ui::theme::{ThemeMode, ThemePalette};
use eframe::egui;
use std::collections::HashMap;

/// Physical damped spring parameters tuned for Apple-style tactile motion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringSpec {
    pub stiffness: f32,
    pub damping: f32,
}

impl SpringSpec {
    /// Tactile press/release feedback (`1.0 -> 0.97` and elastic rebound).
    pub const PRESS: Self = Self {
        stiffness: 560.0,
        damping: 34.0,
    };

    /// Snappy micro-interactions (toggles, hover highlights, slider thumbs, color dots).
    pub const SNAPPY: Self = Self {
        stiffness: 420.0,
        damping: 32.0,
    };

    /// Smooth gliding transitions (sidebar pill, segmented selector, modals, pages).
    pub const SMOOTH: Self = Self {
        stiffness: 260.0,
        damping: 28.0,
    };

    /// Expressive rebound (toast drop-in, active checkmark pop, toggle knob).
    pub const BOUNCY: Self = Self {
        stiffness: 340.0,
        damping: 21.0,
    };

    /// Gentle morphing (live taskbar preview dimensions and position).
    pub const GENTLE: Self = Self {
        stiffness: 180.0,
        damping: 24.0,
    };

    /// Fluid gliding motion (sidebar pill stretch, segmented capsule, modals, workspace pill).
    pub const FLUID: Self = Self {
        stiffness: 310.0,
        damping: 24.5,
    };

    /// Crisp elastic pop (active checkmarks, icon lifts, micro-badges).
    pub const ELASTIC: Self = Self {
        stiffness: 440.0,
        damping: 22.0,
    };
}

/// Adaptive rendering tier ensuring 30+ FPS minimum on weak or software GPUs
/// without losing flat glass surfaces, specular borders, or core Apple animations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PerfTier {
    Full,
    Balanced,
}

impl PerfTier {
    pub fn label(self) -> &'static str {
        match self {
            PerfTier::Full => "Alta Fluidez",
            PerfTier::Balanced => "Adaptativo 30+ FPS",
        }
    }
}

/// User-selectable visual rendering mode balancing Liquid Glass optics vs flat speed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiQualityMode {
    Quality,
    Performance,
}

impl UiQualityMode {
    pub fn from_key(key: &str) -> Self {
        if key == "performance" {
            Self::Performance
        } else {
            Self::Quality
        }
    }

    pub fn as_key(self) -> &'static str {
        match self {
            Self::Quality => "quality",
            Self::Performance => "performance",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Quality => "Modo Calidad",
            Self::Performance => "Modo Rendimiento",
        }
    }

    #[inline]
    pub fn is_quality(self) -> bool {
        matches!(self, Self::Quality)
    }
}

/// Computed per-widget hover/press/scale/flash animation state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InteractionAnim {
    pub hover: f32,
    pub press: f32,
    pub scale: f32,
    pub click_flash: f32,
}

/// Computed staggered entrance animation state for page headers and cards.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EntranceAnim {
    pub alpha: f32,
    pub offset_y: f32,
    pub scale: f32,
}

impl EntranceAnim {
    pub const STATIC: Self = Self {
        alpha: 1.0,
        offset_y: 0.0,
        scale: 1.0,
    };
}

#[inline]
pub fn ease_out_expo(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t >= 1.0 {
        1.0
    } else {
        1.0 - 2.0f32.powf(-10.0 * t)
    }
}

#[inline]
pub fn ease_out_cubic(t: f32) -> f32 {
    let inv = 1.0 - t.clamp(0.0, 1.0);
    1.0 - inv * inv * inv
}

#[inline]
pub fn ease_in_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        let f = -2.0 * t + 2.0;
        1.0 - (f * f * f) * 0.5
    }
}

#[inline]
pub fn ease_out_back(t: f32) -> f32 {
    const C1: f32 = 1.70158;
    const C3: f32 = C1 + 1.0;
    let x = t.clamp(0.0, 1.0) - 1.0;
    1.0 + C3 * x * x * x + C1 * x * x
}

#[inline]
pub fn stagger_progress(elapsed: f32, index: usize, step_sec: f32, duration_sec: f32) -> f32 {
    let capped = index.min(8) as f32;
    let start = capped * step_sec;
    let dur = duration_sec.max(0.05);
    ((elapsed - start) / dur).clamp(0.0, 1.0)
}

#[derive(Debug, Clone, Copy)]
struct SpringEntry {
    pos: f32,
    vel: f32,
    last_frame: u64,
}

#[derive(Debug, Clone, Copy)]
struct FlashEntry {
    value: f32,
    last_frame: u64,
}

/// Deterministic, zero-idle-overhead damped spring motion engine.
///
/// Sub-steps integration at max `1/120 s` so 30 FPS, 60 FPS, and 240 FPS produce
/// stable, consistent Apple-style spring physics. Repaints are only requested when
/// at least one spring, flash, or entrance animation is actively moving.
pub struct MotionEngine {
    springs: HashMap<egui::Id, SpringEntry>,
    flashes: HashMap<egui::Id, FlashEntry>,
    frame_index: u64,
    dt: f32,
    any_active: bool,
    ema_frame_ms: f32,
    perf_tier: PerfTier,
    quality_mode: UiQualityMode,
    theme_mode: ThemeMode,
    elapsed_time: f64,
}

impl Default for MotionEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl MotionEngine {
    pub fn new() -> Self {
        Self {
            springs: HashMap::with_capacity(64),
            flashes: HashMap::with_capacity(16),
            frame_index: 0,
            dt: 1.0 / 60.0,
            any_active: false,
            ema_frame_ms: 12.0,
            perf_tier: PerfTier::Full,
            quality_mode: UiQualityMode::Quality,
            theme_mode: ThemeMode::Dark,
            elapsed_time: 0.0,
        }
    }

    pub fn begin_frame(&mut self, ctx: &egui::Context) {
        let raw_dt = ctx.input(|i| i.stable_dt);
        let dt = if raw_dt.is_finite() && raw_dt > 0.0 {
            raw_dt
        } else {
            1.0 / 60.0
        };
        self.begin_frame_with_dt(dt);
    }

    pub fn begin_frame_with_dt(&mut self, raw_dt: f32) {
        let safe_raw = if raw_dt.is_finite() && raw_dt > 0.0 {
            raw_dt
        } else {
            1.0 / 60.0
        };
        let frame_ms = (safe_raw * 1000.0).clamp(1.0, 200.0);
        self.ema_frame_ms = self.ema_frame_ms * 0.88 + frame_ms * 0.12;

        // Hysteresis prevents rapid flipping near threshold.
        match self.perf_tier {
            PerfTier::Full if self.ema_frame_ms > 24.0 => self.perf_tier = PerfTier::Balanced,
            PerfTier::Balanced if self.ema_frame_ms < 16.0 => self.perf_tier = PerfTier::Full,
            _ => {}
        }

        self.dt = safe_raw.clamp(0.001, 0.05);
        self.elapsed_time += self.dt as f64;
        self.frame_index = self.frame_index.wrapping_add(1);
        self.any_active = false;

        if self.frame_index.is_multiple_of(240) {
            let cur = self.frame_index;
            self.springs
                .retain(|_, entry| cur.wrapping_sub(entry.last_frame) <= 240);
            self.flashes
                .retain(|_, entry| cur.wrapping_sub(entry.last_frame) <= 240);
        }
    }

    pub fn end_frame(&self, ctx: &egui::Context) {
        if self.any_active {
            ctx.request_repaint();
        }
    }

    /// Reads a spring's current value without stepping or marking animations active.
    pub fn peek_spring(&self, id: egui::Id) -> f32 {
        self.springs.get(&id).map(|e| e.pos).unwrap_or(0.0)
    }

    /// Reads a spring's current velocity (useful for liquid stretch effects while moving).
    pub fn spring_velocity(&self, id: egui::Id) -> f32 {
        self.springs.get(&id).map(|e| e.vel).unwrap_or(0.0)
    }

    /// Resets a spring to a specific position with zero velocity and marks animations active.
    pub fn reset_spring(&mut self, id: egui::Id, value: f32) {
        self.springs.insert(
            id,
            SpringEntry {
                pos: value,
                vel: 0.0,
                last_frame: self.frame_index,
            },
        );
        self.any_active = true;
    }

    pub fn spring(&mut self, id: egui::Id, target: f32, spec: SpringSpec) -> f32 {
        self.spring_from(id, target, target, spec)
    }

    pub fn spring_from(
        &mut self,
        id: egui::Id,
        target: f32,
        initial: f32,
        spec: SpringSpec,
    ) -> f32 {
        let frame_idx = self.frame_index;
        let entry = self.springs.entry(id).or_insert(SpringEntry {
            pos: initial,
            vel: 0.0,
            last_frame: frame_idx,
        });
        entry.last_frame = frame_idx;

        if (entry.pos - target).abs() < 0.0008 && entry.vel.abs() < 0.005 {
            entry.pos = target;
            entry.vel = 0.0;
            return target;
        }

        // Sub-step integration keeps springs rock-solid even at 15-30 FPS.
        let max_step = 1.0 / 120.0;
        let mut remaining = self.dt;
        let mut steps = 0u32;
        while remaining > 0.0 && steps < 10 {
            let h = remaining.min(max_step);
            let force = (target - entry.pos) * spec.stiffness - entry.vel * spec.damping;
            entry.vel += force * h;
            entry.pos += entry.vel * h;
            remaining -= h;
            steps += 1;
        }

        if !entry.pos.is_finite() || !entry.vel.is_finite() {
            entry.pos = target;
            entry.vel = 0.0;
            return target;
        }

        if (entry.pos - target).abs() < 0.0008 && entry.vel.abs() < 0.005 {
            entry.pos = target;
            entry.vel = 0.0;
        } else {
            self.any_active = true;
        }

        entry.pos
    }

    pub fn trigger_flash(&mut self, id: egui::Id) {
        self.flashes.insert(
            id,
            FlashEntry {
                value: 1.0,
                last_frame: self.frame_index,
            },
        );
        self.any_active = true;
    }

    pub fn flash_value(&mut self, id: egui::Id) -> f32 {
        let Some(entry) = self.flashes.get_mut(&id) else {
            return 0.0;
        };
        entry.last_frame = self.frame_index;
        if entry.value <= 0.004 {
            entry.value = 0.0;
            return 0.0;
        }
        entry.value *= (-self.dt * 9.5).exp();
        if entry.value <= 0.004 {
            entry.value = 0.0;
        } else {
            self.any_active = true;
        }
        entry.value
    }

    /// Computes Apple-style hover lift (`1.012`) and tactile press feedback (`0.97`).
    pub fn press_hover(
        &mut self,
        id: egui::Id,
        hovered: bool,
        pressed: bool,
        clicked: bool,
    ) -> InteractionAnim {
        if clicked {
            self.trigger_flash(id.with("flash"));
        }
        let hover = self.spring(
            id.with("hover"),
            if hovered { 1.0 } else { 0.0 },
            SpringSpec::SNAPPY,
        );
        let press = self.spring(
            id.with("press"),
            if pressed { 1.0 } else { 0.0 },
            SpringSpec::PRESS,
        );
        let click_flash = self.flash_value(id.with("flash"));

        // Exact 0.970 when both hovered and pressed (1.0 + 0.012 - 0.042 = 0.970).
        let scale = (1.0 + 0.012 * hover - 0.042 * press).clamp(0.955, 1.028);
        InteractionAnim {
            hover,
            press,
            scale,
            click_flash,
        }
    }

    /// Computes a smooth staggered directional fade, slide, and micro-scale entrance.
    pub fn entrance(&mut self, elapsed_sec: f32, index: usize, dir: f32) -> EntranceAnim {
        let raw = stagger_progress(elapsed_sec, index, 0.036, 0.42);
        if raw < 0.999 {
            self.any_active = true;
        }
        let alpha = ease_out_cubic(raw);
        let glide = ease_out_expo(raw);
        let sign = if dir < 0.0 { -1.0 } else { 1.0 };
        EntranceAnim {
            alpha: alpha.clamp(0.0, 1.0),
            offset_y: (1.0 - glide) * 16.0 * sign,
            scale: 0.975 + 0.025 * glide,
        }
    }

    #[inline]
    pub fn has_active_animations(&self) -> bool {
        self.any_active
    }

    #[inline]
    pub fn perf_tier(&self) -> PerfTier {
        self.perf_tier
    }

    #[inline]
    pub fn set_quality_mode(&mut self, mode: UiQualityMode) {
        self.quality_mode = mode;
    }

    #[inline]
    pub fn quality_mode(&self) -> UiQualityMode {
        self.quality_mode
    }

    #[inline]
    pub fn set_theme_mode(&mut self, mode: ThemeMode) {
        self.theme_mode = mode;
    }

    #[inline]
    pub fn theme_mode(&self) -> ThemeMode {
        self.theme_mode
    }

    #[inline]
    pub fn palette(&self) -> ThemePalette {
        ThemePalette::for_mode(self.theme_mode)
    }

    #[inline]
    pub fn fps_estimate(&self) -> f32 {
        (1000.0 / self.ema_frame_ms.max(1.0)).clamp(1.0, 500.0)
    }

    #[inline]
    pub fn frame_ms(&self) -> f32 {
        self.ema_frame_ms
    }

    #[inline]
    pub fn elapsed_time(&self) -> f64 {
        self.elapsed_time
    }

    #[inline]
    pub fn dt(&self) -> f32 {
        self.dt
    }

    #[inline]
    pub fn mark_active(&mut self) {
        self.any_active = true;
    }
}
