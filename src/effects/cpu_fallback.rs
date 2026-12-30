use crate::effects::{AnimationKind, BlackHolePalette, DesktopFrame, PaletteColors};
use rayon::prelude::*;
use std::f32::consts::PI;

#[inline]
fn fast_hash(a: u32, b: u32) -> f32 {
    let mut x = a.wrapping_mul(374_761_393).wrapping_add(b.wrapping_mul(668_265_263));
    x = (x ^ (x >> 13)).wrapping_mul(1_274_126_177);
    ((x ^ (x >> 16)) & 0x00FF_FFFF) as f32 / 16_777_215.0
}

#[inline]
fn downsample_bilinear(src: &DesktopFrame, dst_w: usize, dst_h: usize) -> Vec<[f32; 3]> {
    let mut out = vec![[0.0f32; 3]; dst_w * dst_h];
    let sw = src.width.max(1) as f32;
    let sh = src.height.max(1) as f32;
    let dw = dst_w.max(1) as f32;
    let dh = dst_h.max(1) as f32;

    out.par_chunks_mut(dst_w).enumerate().for_each(|(y, row)| {
        let sy = ((y as f32 + 0.5) * sh / dh - 0.5).clamp(0.0, sh - 1.0);
        let y0 = sy.floor() as usize;
        let y1 = (y0 + 1).min(src.height.saturating_sub(1) as usize);
        let fy = sy - y0 as f32;
        for (x, px) in row.iter_mut().enumerate() {
            let sx = ((x as f32 + 0.5) * sw / dw - 0.5).clamp(0.0, sw - 1.0);
            let x0 = sx.floor() as usize;
            let x1 = (x0 + 1).min(src.width.saturating_sub(1) as usize);
            let fx = sx - x0 as f32;

            let i00 = (y0 * src.width as usize + x0) * 4;
            let i10 = (y0 * src.width as usize + x1) * 4;
            let i01 = (y1 * src.width as usize + x0) * 4;
            let i11 = (y1 * src.width as usize + x1) * 4;

            for c in 0..3 {
                let top = src.pixels[i00 + c] as f32 * (1.0 - fx) + src.pixels[i10 + c] as f32 * fx;
                let bot = src.pixels[i01 + c] as f32 * (1.0 - fx) + src.pixels[i11 + c] as f32 * fx;
                px[c] = top * (1.0 - fy) + bot * fy;
            }
        }
    });
    out
}

/// Multi-threaded (`rayon`) zero-allocation-per-frame CPU effect renderer.
/// Used for `render_mode = "cpu_fast"`, `--benchmark`, and headless tests.
pub struct CpuEffectRenderer {
    pub bw: usize,
    pub bh: usize,
    cx_norm: f32,
    cy_norm: f32,
    aspect: f32,
    inv_aspect: f32,
    intensity: f32,
    pal: PaletteColors,
    src_rgb: Vec<[f32; 3]>,
    space_rgb: Vec<[f32; 3]>,
    // Precomputed polar LUTs
    r_lut: Vec<f32>,
    theta_lut: Vec<f32>,
    r_pow_lut: Vec<f32>,
    inv_r_swirl: Vec<f32>,
    inv_r_lens: Vec<f32>,
    out_rgba: Vec<u8>,
}

impl CpuEffectRenderer {
    pub fn new(
        desktop: &DesktopFrame,
        palette: BlackHolePalette,
        origin_norm: (f32, f32),
        intensity: f32,
        buffer_width: usize,
    ) -> Self {
        let bw = buffer_width.clamp(240, 1280);
        let src_ratio = desktop.height.max(1) as f32 / desktop.width.max(1) as f32;
        let bh = ((bw as f32 * src_ratio).round() as usize).max(135);
        let cx_norm = origin_norm.0.clamp(0.15, 0.85);
        let cy_norm = origin_norm.1.clamp(0.15, 0.85);
        let aspect = bw as f32 / bh.max(1) as f32;
        let inv_aspect = 1.0 / aspect;
        let pal = palette.colors();

        let src_rgb = downsample_bilinear(desktop, bw, bh);
        let total = bw * bh;

        let mut r_lut = vec![0.0f32; total];
        let mut theta_lut = vec![0.0f32; total];
        let mut r_pow_lut = vec![0.0f32; total];
        let mut inv_r_swirl = vec![0.0f32; total];
        let mut inv_r_lens = vec![0.0f32; total];
        let mut max_r = 0.0f32;

        for y in 0..bh {
            let dy = y as f32 / bh as f32 - cy_norm;
            for x in 0..bw {
                let dx = (x as f32 / bw as f32 - cx_norm) * aspect;
                let r = (dx * dx + dy * dy).sqrt() + 1e-6;
                let idx = y * bw + x;
                r_lut[idx] = r;
                theta_lut[idx] = dy.atan2(dx);
                r_pow_lut[idx] = r.powf(0.72);
                inv_r_swirl[idx] = 1.0 / (r + 0.11);
                inv_r_lens[idx] = 1.0 / (r + 0.06);
                if r > max_r {
                    max_r = r;
                }
            }
        }

        let outer = pal.outer;
        let star_t = pal.star;
        let mut space_rgb = vec![[0.0f32; 3]; total];
        let denom = max_r.max(0.5);
        for (idx, px) in space_rgb.iter_mut().enumerate() {
            let glow = (1.0 - r_lut[idx] / denom).clamp(0.0, 1.0);
            let mut r = 2.0 + glow * outer[0] as f32 * 0.12;
            let mut g = 2.0 + glow * outer[1] as f32 * 0.12;
            let mut b = 6.0 + glow * outer[2] as f32 * 0.16;

            let sx = (idx % bw) as u32;
            let sy = (idx / bw) as u32;
            let h = fast_hash(sx, sy);
            if h > 0.9965 {
                let bright = 105.0 + (h - 0.9965) / 0.0035 * 150.0;
                r = (r + bright * (0.72 + 0.28 * star_t[0] as f32 / 255.0)).min(255.0);
                g = (g + bright * (0.72 + 0.28 * star_t[1] as f32 / 255.0)).min(255.0);
                b = (b + bright * (0.72 + 0.28 * star_t[2] as f32 / 255.0)).min(255.0);
            }
            *px = [r, g, b];
        }

        Self {
            bw,
            bh,
            cx_norm,
            cy_norm,
            aspect,
            inv_aspect,
            intensity: intensity.clamp(0.5, 2.0),
            pal,
            src_rgb,
            space_rgb,
            r_lut,
            theta_lut,
            r_pow_lut,
            inv_r_swirl,
            inv_r_lens,
            out_rgba: vec![255u8; total * 4],
        }
    }

    pub fn render(&mut self, kind: AnimationKind, progress: f32) -> &[u8] {
        let t = progress.clamp(0.0, 1.0);
        match kind {
            AnimationKind::BlackHole => self.render_black_hole(t),
            AnimationKind::CrtTv => self.render_crt(t),
            AnimationKind::MatrixDissolve => self.render_matrix(t),
            AnimationKind::GlitchVortex => self.render_glitch(t),
            AnimationKind::Supernova => self.render_supernova(t),
            AnimationKind::SystemdLinux => self.render_systemd_preview(t),
        }
        &self.out_rgba
    }

    fn clear_black(&mut self) {
        self.out_rgba.par_chunks_exact_mut(4).for_each(|px| {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
            px[3] = 255;
        });
    }

    fn render_black_hole(&mut self, t: f32) {
        if t >= 0.992 {
            self.clear_black();
            return;
        }
        let open_e = (t / 0.18).clamp(0.0, 1.0);
        let open_e = open_e * open_e * (3.0 - 2.0 * open_e);
        let vortex_t = ((t - 0.08) / 0.84).max(0.0);
        let vortex_e = vortex_t.powf(1.85);
        let collapse_t = ((t - 0.78) / 0.22).max(0.0);
        let collapse_e = collapse_t * collapse_t;

        let bh_base = 0.015 + 0.115 * open_e + 0.22 * vortex_t.powf(1.4);
        let r_bh = bh_base * (1.0 - 0.88 * collapse_e);
        let pull = (0.06 * open_e + 1.95 * vortex_e + 1.25 * collapse_e)
            * (0.55 + 0.45 * self.intensity);
        let lens_coeff = (0.025 + 0.075 * open_e) * self.intensity * 0.12;
        let swirl = (0.55 * open_e + 6.8 * vortex_e) * self.intensity;

        let bw = self.bw;
        let bh = self.bh;
        let bw_f = (bw - 1) as f32;
        let bh_f = (bh - 1) as f32;
        let cx_f = self.cx_norm;
        let cy_f = self.cy_norm;
        let inv_aspect = self.inv_aspect;
        let aspect = self.aspect;

        let heat_scale = 1.0 / (0.055 + 0.055 * (1.0 - collapse_e)).max(0.02);
        let heat_amp = (0.42 + 0.78 * open_e) * (1.0 - 0.84 * collapse_e);
        let desktop_fade = (1.0 - ((t - 0.72) / 0.22).max(0.0).powf(1.6)).max(0.0);
        let ring_inv_w = 1.0 / (0.032 * (1.0 - 0.55 * collapse_e)).max(0.015);
        let ring_strength = (0.35 + 0.85 * open_e) * (1.0 - 0.78 * collapse_e) * 0.85;
        let inv_soft = 1.0 / (r_bh * 0.14).max(0.008);
        let end_fade = 1.0 - ((t - 0.91) / 0.09).max(0.0).powf(1.4);
        let alpha_env = (t / 0.12).min(1.0) * (1.0 - ((t - 0.90) / 0.10).max(0.0)).max(0.0);

        let inner_c = [
            self.pal.inner[0] as f32,
            self.pal.inner[1] as f32,
            self.pal.inner[2] as f32,
        ];
        let mid_c = [
            self.pal.mid[0] as f32,
            self.pal.mid[1] as f32,
            self.pal.mid[2] as f32,
        ];
        let glow_c = [
            self.pal.core_glow[0] as f32,
            self.pal.core_glow[1] as f32,
            self.pal.core_glow[2] as f32,
        ];
        let heat_c = [
            mid_c[0] * 0.5 + inner_c[0] * 0.5,
            mid_c[1] * 0.5 + inner_c[1] * 0.5,
            mid_c[2] * 0.5 + inner_c[2] * 0.5,
        ];
        let ring_c = [
            inner_c[0] * 0.72 + glow_c[0] * 0.28,
            inner_c[1] * 0.72 + glow_c[1] * 0.28,
            inner_c[2] * 0.72 + glow_c[2] * 0.28,
        ];

        let tilt = -0.18 + 0.06 * (t * PI).sin();
        let (sin_t, cos_t) = tilt.sin_cos();
        let flash = if t > 0.82 && t < 0.985 {
            (((t - 0.82) / 0.165) * PI).sin().max(0.0).powf(1.8)
        } else {
            0.0
        };
        let flash_r = (0.28 + 0.35 * flash).max(0.05);

        let src_rgb = &self.src_rgb;
        let space_rgb = &self.space_rgb;
        let r_lut = &self.r_lut;
        let theta_lut = &self.theta_lut;
        let r_pow_lut = &self.r_pow_lut;
        let inv_r_swirl = &self.inv_r_swirl;
        let inv_r_lens = &self.inv_r_lens;

        self.out_rgba
            .par_chunks_mut(bw * 4)
            .enumerate()
            .for_each(|(y, row)| {
                let dy = y as f32 / bh as f32 - cy_f;
                let row_off = y * bw;
                for x in 0..bw {
                    let idx = row_off + x;
                    let r = r_lut[idx];
                    let theta = theta_lut[idx];
                    let r_src = r + pull * r_pow_lut[idx] + lens_coeff * inv_r_lens[idx];
                    let th_src = theta - swirl * inv_r_swirl[idx];
                    let (sin_s, cos_s) = th_src.sin_cos();
                    let sx = (cos_s * r_src * inv_aspect + cx_f) * bw_f;
                    let sy = (sin_s * r_src + cy_f) * bh_f;

                    let base = space_rgb[idx];
                    let mut fr = base[0];
                    let mut fg = base[1];
                    let mut fb = base[2];

                    if sx >= 0.0 && sx <= bw_f && sy >= 0.0 && sy <= bh_f {
                        let edge = sx.min(bw_f - sx).min(sy.min(bh_f - sy));
                        let alpha = (edge * (1.0 / 16.0)).clamp(0.0, 1.0) * desktop_fade;
                        let xi = sx as usize;
                        let yi = sy as usize;
                        let s_px = src_rgb[yi * bw + xi];
                        let hd = (r - r_bh).max(0.0) * heat_scale;
                        let heat = (1.0 / (1.0 + hd * hd * 1.8)) * heat_amp;
                        let hr = s_px[0] * (1.0 - 0.5 * heat) + heat_c[0] * (0.6 * heat);
                        let hg = s_px[1] * (1.0 - 0.5 * heat) + heat_c[1] * (0.6 * heat);
                        let hb = s_px[2] * (1.0 - 0.5 * heat) + heat_c[2] * (0.6 * heat);
                        fr = fr * (1.0 - alpha) + hr * alpha;
                        fg = fg * (1.0 - alpha) + hg * alpha;
                        fb = fb * (1.0 - alpha) + hb * alpha;
                    }

                    // Photon ring glow
                    let rd = (r - r_bh * 1.05) * ring_inv_w;
                    let ring = (1.0 / (1.0 + rd * rd * 2.6)) * ring_strength;
                    fr += ring_c[0] * ring;
                    fg += ring_c[1] * ring;
                    fb += ring_c[2] * ring;

                    // Event horizon shadow
                    let hs = ((r - r_bh * 0.92) * inv_soft).clamp(0.0, 1.0);
                    fr *= hs;
                    fg *= hs;
                    fb *= hs;

                    // Foreground tilted plasma belt passing across event horizon
                    let dx = (x as f32 / bw as f32 - cx_f) * aspect;
                    let rpy = dx * sin_t + dy * cos_t;
                    let rpx = dx * cos_t - dy * sin_t;
                    if rpx.abs() < r_bh * 2.9 {
                        let belt_h = (r_bh * 0.20).max(0.014);
                        let by = (rpy - r_bh * 0.05) / belt_h;
                        let bw_mask = (1.0 - (rpx / (r_bh * 2.9)).powi(2)).max(0.0);
                        let belt = (-(by * by * 2.6)).exp() * bw_mask * alpha_env;
                        fr += (inner_c[0] * 0.55 + glow_c[0] * 0.45) * belt;
                        fg += (inner_c[1] * 0.55 + glow_c[1] * 0.45) * belt;
                        fb += (inner_c[2] * 0.55 + glow_c[2] * 0.45) * belt;
                    }

                    // Implosion starburst flash
                    if flash > 0.0 {
                        let fd = r / flash_r;
                        let fg_amp = (-(fd * fd * 3.8)).exp() * flash;
                        fr += (glow_c[0] * 0.45 + 255.0 * 0.55) * fg_amp;
                        fg += (glow_c[1] * 0.45 + 255.0 * 0.55) * fg_amp;
                        fb += (glow_c[2] * 0.45 + 255.0 * 0.55) * fg_amp;
                    }

                    let o = x * 4;
                    row[o] = (fr * end_fade).clamp(0.0, 255.0) as u8;
                    row[o + 1] = (fg * end_fade).clamp(0.0, 255.0) as u8;
                    row[o + 2] = (fb * end_fade).clamp(0.0, 255.0) as u8;
                    row[o + 3] = 255;
                }
            });
    }

    fn render_crt(&mut self, t: f32) {
        if t >= 0.99 {
            self.clear_black();
            return;
        }
        let bw = self.bw;
        let bh = self.bh;
        let aspect = self.aspect;
        let src_rgb = &self.src_rgb;

        self.out_rgba
            .par_chunks_mut(bw * 4)
            .enumerate()
            .for_each(|(y, row)| {
                let v = y as f32 / bh as f32;
                for x in 0..bw {
                    let u = x as f32 / bw as f32;
                    let (mut r, mut g, mut b) = (0.0f32, 0.0f32, 0.0f32);
                    if t < 0.42 {
                        let ph = t / 0.42;
                        let ease = ph * ph;
                        let scale_y = (1.0 - 0.992 * ease).max(0.008);
                        let scale_x = 1.0 + 0.04 * ease;
                        let su = (u - 0.5) / scale_x + 0.5;
                        let sv = (v - 0.5) / scale_y + 0.5;
                        if (0.0..=1.0).contains(&su) && (0.0..=1.0).contains(&sv) {
                            let sx = (su * (bw - 1) as f32) as usize;
                            let sy = (sv * (bh - 1) as f32) as usize;
                            let s = src_rgb[sy * bw + sx];
                            let boost = ph.powf(1.3);
                            let scan = if y % 3 == 0 { 0.72 } else { 1.0 };
                            r = (s[0] + 190.0 * boost) * scan;
                            g = (s[1] + 235.0 * boost) * scan;
                            b = (s[2] + 255.0 * boost) * scan;
                        }
                    } else if t < 0.78 {
                        let ph = (t - 0.42) / 0.36;
                        let ease = ph * ph;
                        let half_w = (0.52 * (1.0 - 0.99 * ease)).max(0.008);
                        let dx = (u - 0.5).abs();
                        if dx <= half_w + 0.03 {
                            let beam_h = 0.005 + 0.009 * (1.0 - ease);
                            let dy = (v - 0.5).abs();
                            let glow = (-((dy / (beam_h * 2.5)).powi(2))).exp();
                            let core = (-((dy / beam_h).powi(2))).exp();
                            let hfade = (1.0 - (dx / (half_w + 0.03)).powi(4)).max(0.0);
                            r = (140.0 * glow + 255.0 * core) * hfade;
                            g = (225.0 * glow + 255.0 * core) * hfade;
                            b = (255.0 * glow + 255.0 * core) * hfade;
                        }
                    } else {
                        let ph = (t - 0.78) / 0.22;
                        let fade = (1.0 - ph).max(0.0).powi(2);
                        let dx = (u - 0.5) * aspect;
                        let dy = v - 0.5;
                        let d = (dx * dx + dy * dy).sqrt();
                        let rad = (0.10 * (1.0 - 0.65 * ph)).max(0.01);
                        let glow = (-((d / rad).powi(2)) * 2.4).exp() * fade;
                        r = 255.0 * glow;
                        g = 240.0 * glow;
                        b = 255.0 * glow;
                    }
                    let o = x * 4;
                    row[o] = r.clamp(0.0, 255.0) as u8;
                    row[o + 1] = g.clamp(0.0, 255.0) as u8;
                    row[o + 2] = b.clamp(0.0, 255.0) as u8;
                    row[o + 3] = 255;
                }
            });
    }

    fn render_matrix(&mut self, t: f32) {
        if t >= 0.99 {
            self.clear_black();
            return;
        }
        let bw = self.bw;
        let bh = self.bh;
        let src_rgb = &self.src_rgb;
        let desk_alpha = (1.0 - t * 1.25).max(0.0);
        let end_fade = 1.0 - ((t - 0.84) / 0.16).max(0.0);
        let cols = 76.0f32;
        let rows = 40.0f32;

        self.out_rgba
            .par_chunks_mut(bw * 4)
            .enumerate()
            .for_each(|(y, row)| {
                let row_id = (y as f32 / bh as f32 * rows).floor();
                let gy = ((y as f32 / bh as f32 * rows).fract() * 6.0) as u32;
                let src_off = y * bw;
                for x in 0..bw {
                    let s = src_rgb[src_off + x];
                    let mut r = s[0] * desk_alpha * 0.6;
                    let mut g = s[1] * desk_alpha * 0.6 + 6.0 * (1.0 - desk_alpha);
                    let mut b = s[2] * desk_alpha * 0.6;

                    let col_f = x as f32 / bw as f32 * cols;
                    let col_id = col_f.floor() as u32;
                    let gx = (col_f.fract() * 5.0) as u32;
                    let speed = 0.78 + fast_hash(col_id, 11) * 0.9;
                    let delay = fast_hash(col_id, 29) * 0.34;
                    let head = ((t - delay).max(0.0) * speed) * (rows + 14.0);
                    let behind = head - row_id;
                    if (0.0..14.0).contains(&behind) {
                        let bit = fast_hash(
                            col_id.wrapping_add(gx * 7),
                            (row_id as u32).wrapping_add(gy * 13).wrapping_add((t * 20.0) as u32),
                        );
                        if bit > 0.38 {
                            let trail = (1.0 - behind / 14.0).powf(1.2);
                            if behind < 1.0 {
                                r += 220.0;
                                g += 255.0;
                                b += 225.0;
                            } else {
                                r += 24.0 * trail;
                                g += 220.0 * trail;
                                b += 72.0 * trail;
                            }
                        }
                    }

                    let o = x * 4;
                    row[o] = (r * end_fade).clamp(0.0, 255.0) as u8;
                    row[o + 1] = (g * end_fade).clamp(0.0, 255.0) as u8;
                    row[o + 2] = (b * end_fade).clamp(0.0, 255.0) as u8;
                    row[o + 3] = 255;
                }
            });
    }

    fn render_glitch(&mut self, t: f32) {
        if t >= 0.99 {
            self.clear_black();
            return;
        }
        let bw = self.bw;
        let bh = self.bh;
        let src_rgb = &self.src_rgb;
        let step_t = (t * 36.0) as u32;
        let shift = (6.0 + 48.0 * t.powf(1.6)) as isize;
        let fade = 1.0 - ((t - 0.78) / 0.22).max(0.0).powf(1.3);
        let noise_prob = 0.04 + 0.72 * t.powf(1.9);

        self.out_rgba
            .par_chunks_mut(bw * 4)
            .enumerate()
            .for_each(|(y, row)| {
                let band = (y / (bh / 24).max(1)) as u32;
                let rnd = fast_hash(band, step_t);
                let tear_dx = if rnd > 0.70 - 0.35 * t {
                    ((fast_hash(step_t, band) - 0.5) * bw as f32 * (0.14 + 0.22 * t)) as isize
                } else {
                    0
                };
                let blank_slice = rnd > 0.94 - 0.24 * t;
                let src_row = y * bw;
                let scan = if y % 5 == 0 { 0.78 } else { 1.0 };

                for x in 0..bw {
                    let o = x * 4;
                    if blank_slice || fast_hash(x as u32 ^ step_t.wrapping_mul(31), y as u32) < noise_prob {
                        row[o] = 0;
                        row[o + 1] = 0;
                        row[o + 2] = 0;
                        row[o + 3] = 255;
                        continue;
                    }
                    let bx = (x as isize + tear_dx).rem_euclid(bw as isize) as usize;
                    let rx = (bx as isize + shift).rem_euclid(bw as isize) as usize;
                    let blx = (bx as isize - shift).rem_euclid(bw as isize) as usize;

                    let r = src_rgb[src_row + rx][0];
                    let g = src_rgb[src_row + bx][1];
                    let b = src_rgb[src_row + blx][2];
                    row[o] = (r * scan * fade).clamp(0.0, 255.0) as u8;
                    row[o + 1] = (g * scan * fade).clamp(0.0, 255.0) as u8;
                    row[o + 2] = (b * scan * fade).clamp(0.0, 255.0) as u8;
                    row[o + 3] = 255;
                }
            });
    }

    fn render_supernova(&mut self, t: f32) {
        if t >= 0.992 {
            self.clear_black();
            return;
        }
        let bw = self.bw;
        let bh = self.bh;
        let cx_f = self.cx_norm;
        let cy_f = self.cy_norm;
        let aspect = self.aspect;
        let inv_aspect = self.inv_aspect;
        let intensity = self.intensity;
        let end_fade = 1.0 - ((t - 0.91) / 0.09).max(0.0).powf(1.4);
        let src_rgb = &self.src_rgb;
        let r_lut = &self.r_lut;

        self.out_rgba
            .par_chunks_mut(bw * 4)
            .enumerate()
            .for_each(|(y, row)| {
                let v = y as f32 / bh as f32;
                let dy = v - cy_f;
                let row_off = y * bw;
                for x in 0..bw {
                    let u = x as f32 / bw as f32;
                    let dx = (u - cx_f) * aspect;
                    let r = r_lut[row_off + x];
                    let inv_r = 1.0 / r.max(1e-4);
                    let dir_x = dx * inv_r;
                    let dir_y = dy * inv_r;

                    let (mut fr, mut fg, mut fb) = (4.0f32, 2.0f32, 12.0f32);
                    if t < 0.38 {
                        let u1 = t / 0.38;
                        let squeeze = u1.powf(2.2) * (0.55 + 0.35 * intensity);
                        let sr = r * (1.0 + squeeze * 1.45 / (r + 0.35));
                        let su = cx_f + dir_x * sr * inv_aspect;
                        let sv = cy_f + dir_y * sr;
                        if (0.0..=1.0).contains(&su) && (0.0..=1.0).contains(&sv) {
                            let sx = (su * (bw - 1) as f32) as usize;
                            let sy = (sv * (bh - 1) as f32) as usize;
                            let s = src_rgb[sy * bw + sx];
                            fr = s[0] * (1.0 - 0.55 * u1);
                            fg = s[1] * (1.0 - 0.55 * u1);
                            fb = s[2] * (1.0 - 0.55 * u1);
                        }
                        let core_r = 0.28 + (0.045 - 0.28) * u1;
                        let core = (-((r / core_r).powi(2)) * 3.0).exp() * (0.25 + 1.8 * u1.powf(2.4));
                        fr += 195.0 * core;
                        fg += 245.0 * core;
                        fb += 255.0 * core;
                    } else if t < 0.78 {
                        let u2 = (t - 0.38) / 0.40;
                        let shock_r = u2.powf(0.72) * 1.25;
                        let wave_w = 0.08 + 0.06 * u2;
                        let wave = (-(((r - shock_r) / wave_w).powi(2))).exp();
                        if r > shock_r - 0.04 {
                            let s = src_rgb[row_off + x];
                            let dmix = ((r - shock_r + 0.04) / 0.16).clamp(0.0, 1.0) * (1.0 - 0.65 * u2);
                            fr = fr * (1.0 - dmix) + s[0] * dmix;
                            fg = fg * (1.0 - dmix) + s[1] * dmix;
                            fb = fb * (1.0 - dmix) + s[2] * dmix;
                        }
                        let shell = wave * (1.85 - 0.9 * u2);
                        fr += 255.0 * shell * 0.9;
                        fg += (110.0 + 140.0 * wave) * shell;
                        fb += 245.0 * shell;
                        let flash = (-u2 * 8.5).exp() * (-r * 1.5).exp();
                        fr += 255.0 * flash * 1.8;
                        fg += 252.0 * flash * 1.8;
                        fb += 244.0 * flash * 1.8;
                    } else {
                        let u3 = (t - 0.78) / 0.22;
                        let fade = (1.0 - u3).max(0.0).powf(1.6);
                        let glow = (-r * 1.9).exp() * fade;
                        fr += 195.0 * glow;
                        fg += 90.0 * glow;
                        fb += 210.0 * glow;
                    }
                    let o = x * 4;
                    row[o] = (fr * end_fade).clamp(0.0, 255.0) as u8;
                    row[o + 1] = (fg * end_fade).clamp(0.0, 255.0) as u8;
                    row[o + 2] = (fb * end_fade).clamp(0.0, 255.0) as u8;
                    row[o + 3] = 255;
                }
            });
    }

    fn render_systemd_preview(&mut self, t: f32) {
        if t >= 0.99 {
            self.clear_black();
            return;
        }
        let bw = self.bw;
        let bh = self.bh;
        let lines = ((t / 0.86).min(1.0) * 18.0) as usize + 1;
        let fade = 1.0 - ((t - 0.90) / 0.10).max(0.0);
        let row_h = (bh / 22).max(6);

        self.out_rgba
            .par_chunks_mut(bw * 4)
            .enumerate()
            .for_each(|(y, row)| {
                let line_idx = y / row_h;
                let inside_bar = (y % row_h) > 1 && (y % row_h) + 2 < row_h;
                let active_line = line_idx < lines && inside_bar;
                for x in 0..bw {
                    let o = x * 4;
                    let (r, g, b) = if active_line && (16..42).contains(&x) {
                        (34.0, 197.0, 94.0) // [ OK ] badge
                    } else if active_line && x >= 52 && x < bw / 2 + (line_idx * 17) % (bw / 3) {
                        (210.0, 218.0, 226.0) // text line
                    } else {
                        (4.0, 6.0, 8.0)
                    };
                    row[o] = (r * fade) as u8;
                    row[o + 1] = (g * fade) as u8;
                    row[o + 2] = (b * fade) as u8;
                    row[o + 3] = 255;
                }
            });
    }
}
