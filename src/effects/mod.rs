pub mod capture;
pub mod cpu_fallback;
pub mod shader;
pub mod systemd;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnimationKind {
    BlackHole,
    SystemdLinux,
    CrtTv,
    MatrixDissolve,
    GlitchVortex,
    Supernova,
    MinimalIris,
    RetroArcade,
    RetroScope,
}

impl AnimationKind {
    pub fn from_key(key: &str) -> Self {
        match key {
            "systemd_linux" => Self::SystemdLinux,
            "crt_tv" => Self::CrtTv,
            "matrix_dissolve" => Self::MatrixDissolve,
            "glitch_vortex" => Self::GlitchVortex,
            "supernova" => Self::Supernova,
            "minimal_iris" => Self::MinimalIris,
            "retro_arcade" => Self::RetroArcade,
            "retro_scope" => Self::RetroScope,
            _ => Self::BlackHole,
        }
    }

    pub fn as_key(&self) -> &'static str {
        match self {
            Self::BlackHole => "black_hole",
            Self::SystemdLinux => "systemd_linux",
            Self::CrtTv => "crt_tv",
            Self::MatrixDissolve => "matrix_dissolve",
            Self::GlitchVortex => "glitch_vortex",
            Self::Supernova => "supernova",
            Self::MinimalIris => "minimal_iris",
            Self::RetroArcade => "retro_arcade",
            Self::RetroScope => "retro_scope",
        }
    }

    pub fn spanish_name(&self) -> &'static str {
        match self {
            Self::BlackHole => "Agujero Negro (Gargantúa)",
            Self::SystemdLinux => "Systemd Linux TTY",
            Self::CrtTv => "TV CRT Retro",
            Self::MatrixDissolve => "Lluvia Matrix",
            Self::GlitchVortex => "Glitch Cyber RGB",
            Self::Supernova => "Supernova Cósmica",
            Self::MinimalIris => "Iris Minimalista",
            Self::RetroArcade => "Retro Arcade Vector",
            Self::RetroScope => "Osciloscopio Vectorial",
        }
    }

    pub fn short_label(&self) -> &'static str {
        match self {
            Self::BlackHole => "Agujero Negro",
            Self::SystemdLinux => "Systemd Linux",
            Self::CrtTv => "TV CRT",
            Self::MatrixDissolve => "Matrix",
            Self::GlitchVortex => "Glitch",
            Self::Supernova => "Supernova",
            Self::MinimalIris => "Iris Minimal",
            Self::RetroArcade => "Retro Arcade",
            Self::RetroScope => "Osciloscopio",
        }
    }

    pub fn category_tag(&self) -> &'static str {
        match self {
            Self::BlackHole | Self::Supernova => "Cósmico",
            Self::MinimalIris => "Minimalista",
            Self::RetroArcade | Self::RetroScope | Self::CrtTv => "Retro",
            Self::SystemdLinux => "Linux",
            Self::MatrixDissolve | Self::GlitchVortex => "Cyber",
        }
    }

    pub fn shader_effect_id(&self) -> Option<f32> {
        match self {
            Self::BlackHole => Some(0.0),
            Self::CrtTv => Some(1.0),
            Self::MatrixDissolve => Some(2.0),
            Self::GlitchVortex => Some(3.0),
            Self::Supernova => Some(4.0),
            Self::MinimalIris => Some(5.0),
            Self::RetroArcade => Some(6.0),
            Self::RetroScope => Some(7.0),
            Self::SystemdLinux => None,
        }
    }

    pub const ALL: &'static [AnimationKind] = &[
        Self::BlackHole,
        Self::Supernova,
        Self::MinimalIris,
        Self::RetroArcade,
        Self::RetroScope,
        Self::CrtTv,
        Self::SystemdLinux,
        Self::MatrixDissolve,
        Self::GlitchVortex,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaletteColors {
    pub core_glow: [u8; 3],
    pub inner: [u8; 3],
    pub mid: [u8; 3],
    pub outer: [u8; 3],
    pub star: [u8; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlackHolePalette {
    Interstellar,
    CosmicViolet,
    BlueStar,
    Crimson,
}

impl BlackHolePalette {
    pub fn from_key(key: &str) -> Self {
        match key {
            "cosmic_violet" => Self::CosmicViolet,
            "blue_star" => Self::BlueStar,
            "crimson" => Self::Crimson,
            _ => Self::Interstellar,
        }
    }

    pub fn as_key(&self) -> &'static str {
        match self {
            Self::Interstellar => "interstellar",
            Self::CosmicViolet => "cosmic_violet",
            Self::BlueStar => "blue_star",
            Self::Crimson => "crimson",
        }
    }

    pub fn colors(&self) -> PaletteColors {
        match self {
            Self::Interstellar => PaletteColors {
                core_glow: [255, 244, 214],
                inner: [255, 192, 96],
                mid: [240, 110, 26],
                outer: [148, 42, 14],
                star: [255, 238, 210],
            },
            Self::CosmicViolet => PaletteColors {
                core_glow: [238, 246, 255],
                inner: [176, 98, 252],
                mid: [0, 212, 255],
                outer: [78, 24, 128],
                star: [205, 192, 255],
            },
            Self::BlueStar => PaletteColors {
                core_glow: [240, 250, 255],
                inner: [96, 165, 250],
                mid: [14, 165, 233],
                outer: [24, 48, 128],
                star: [186, 230, 253],
            },
            Self::Crimson => PaletteColors {
                core_glow: [255, 232, 220],
                inner: [255, 96, 64],
                mid: [216, 36, 36],
                outer: [118, 22, 22],
                star: [254, 202, 202],
            },
        }
    }
}

#[derive(Debug, Clone)]
pub struct DesktopFrame {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    pub generation: u64,
}
