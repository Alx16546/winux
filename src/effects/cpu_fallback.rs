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
fn sd_rounded_box(px: f32, py: f32, bx: f32, by: f32, r_in: f32) -> f32 {
    let r = r_in.min(bx.min(by)).max(0.0);
    let qx = px.abs() - bx + r;
    let qy = py.abs() - by + r;
    let out = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    out + qx.max(qy).min(0.0) - r
}

#[inline]
fn sd_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let pax = px - ax;
    let pay = py - ay;
    let bax = bx - ax;
    let bay = by - ay;
    let denom = (bax * bax + bay * bay).max(1e-6);
    let h = ((pax * bax + pay * bay) / denom).clamp(0.0, 1.0);
    let dx = pax - bax * h;
    let dy = pay - bay * h;
    (dx * dx + dy * dy).sqrt()
}

#[inline]
fn aa_fill(sd: f32, edge: f32) -> f32 {
    let e = edge.max(1e-4);
    ((e - sd) / (2.0 * e)).clamp(0.0, 1.0)
}

#[inline]
fn aa_stroke(sd: f32, half_w: f32, edge: f32) -> f32 {
    let e = edge.max(1e-4);
    (((half_w + e) - sd.abs()) / (2.0 * e)).clamp(0.0, 1.0)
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
            AnimationKind::MinimalIris => self.render_minimal_iris(t),
            AnimationKind::RetroArcade => self.render_retro_arcade(t),
            AnimationKind::RetroScope => self.render_retro_scope(t),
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
                        let u_s = sx / bw_f;
                        let v_s = sy / bh_f;
                        let sd_f = sd_rounded_box(
                            (u_s - 0.5) * aspect,
                            v_s - 0.5,
                            0.495 * aspect,
                            0.495,
                            0.075 + 0.055 * open_e,
                        );
                        let alpha = aa_fill(sd_f, 0.012) * desktop_fade;
                        if alpha > 0.001 {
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
                    if t < 0.44 {
                        let ph = t / 0.44;
                        let ease = ph * ph;
                        let scale_y = (1.0 - 0.988 * ease).max(0.012);
                        let scale_x = 1.0 + 0.03 * ease;
                        let bx = 0.485 * aspect * scale_x;
                        let by = 0.485 * scale_y;
                        let rad = (0.075 + 0.03 * ph).min(bx.min(by));
                        let sd = sd_rounded_box((u - 0.5) * aspect, v - 0.5, bx, by, rad);
                        let mask = aa_fill(sd, 0.008);
                        if mask > 0.001 {
                            let su = ((u - 0.5) / scale_x + 0.5).clamp(0.0, 1.0);
                            let sv = ((v - 0.5) / scale_y + 0.5).clamp(0.0, 1.0);
                            let sx = (su * (bw - 1) as f32) as usize;
                            let sy = (sv * (bh - 1) as f32) as usize;
                            let s = src_rgb[sy * bw + sx];
                            let boost = ph.powf(1.45);
                            let scan = if y % 3 == 0 { 0.78 } else { 1.0 };
                            r = (s[0] + 165.0 * boost) * scan * mask;
                            g = (s[1] + 225.0 * boost) * scan * mask;
                            b = (s[2] + 255.0 * boost) * scan * mask;
                        }
                        let rim = aa_stroke(sd, 0.004, 0.004);
                        r += (90.0 + 110.0 * ph) * rim;
                        g += (140.0 + 100.0 * ph) * rim;
                        b += (170.0 + 85.0 * ph) * rim;
                    } else if t < 0.78 {
                        let ph = (t - 0.44) / 0.34;
                        let ease = ph * ph;
                        let half_w = (0.49 * aspect * (1.0 - 0.985 * ease)).max(0.008);
                        let seg_sd = sd_segment((u - 0.5) * aspect, v - 0.5, -half_w, 0.0, half_w, 0.0);
                        let core_w = 0.007 * (1.0 - 0.45 * ease);
                        let core = aa_fill(seg_sd - core_w, 0.005);
                        let halo = (-((seg_sd / (core_w * 3.4)).powi(2))).exp();
                        r = 255.0 * core + 140.0 * halo * 0.75;
                        g = 255.0 * core + 225.0 * halo * 0.75;
                        b = 255.0 * core + 255.0 * halo * 0.75;
                    } else {
                        let ph = (t - 0.78) / 0.22;
                        let fade = (1.0 - ph).max(0.0).powi(2);
                        let dx = (u - 0.5) * aspect;
                        let dy = v - 0.5;
                        let d = (dx * dx + dy * dy).sqrt();
                        let rad = (0.045 * (1.0 - 0.65 * ph)).max(0.008);
                        let core = aa_fill(d - rad * 0.45, 0.006) * fade;
                        let glow = (-((d / (rad * 2.4)).powi(2)) * 2.0).exp() * fade;
                        r = 255.0 * core + 180.0 * glow;
                        g = 255.0 * core + 235.0 * glow;
                        b = 255.0 * core + 255.0 * glow;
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
                            let f_sd = sd_rounded_box(
                                (su - 0.5) * aspect,
                                sv - 0.5,
                                0.49 * aspect,
                                0.49,
                                0.065 + 0.06 * u1,
                            );
                            let in_b = aa_fill(f_sd, 0.012);
                            if in_b > 0.001 {
                                let sx = (su * (bw - 1) as f32) as usize;
                                let sy = (sv * (bh - 1) as f32) as usize;
                                let s = src_rgb[sy * bw + sx];
                                fr = fr * (1.0 - in_b) + s[0] * (1.0 - 0.50 * u1) * in_b;
                                fg = fg * (1.0 - in_b) + s[1] * (1.0 - 0.50 * u1) * in_b;
                                fb = fb * (1.0 - in_b) + s[2] * (1.0 - 0.50 * u1) * in_b;
                            }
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

    fn render_minimal_iris(&mut self, t: f32) {
        if t >= 0.99 {
            self.clear_black();
            return;
        }
        let bw = self.bw;
        let bh = self.bh;
        let aspect = self.aspect;
        let inv_aspect = self.inv_aspect;
        let src_rgb = &self.src_rgb;
        let p1 = (t / 0.32).clamp(0.0, 1.0);
        let p1_e = 1.0 - (1.0 - p1).powi(3);
        let card_scale = 1.0 + (0.84 - 1.0) * p1_e;
        let card_bx = 0.495 * aspect * card_scale;
        let card_by = 0.495 * card_scale;
        let card_r = 0.018 + (0.095 - 0.018) * p1_e;
        let iris_t = ((t - 0.24) / 0.54).clamp(0.0, 1.0);
        let iris_e = iris_t * iris_t * (3.0 - 2.0 * iris_t);
        let max_ap = ((0.52 * aspect).powi(2) + 0.52 * 0.52).sqrt();
        let ap_r = max_ap * (1.0 - iris_e);
        let rot_twist = iris_e * 0.68;
        let end_fade = 1.0 - ((t - 0.90) / 0.09).max(0.0).powf(1.45);
        let sym_alpha = ((t - 0.72) / 0.10).clamp(0.0, 1.0) * (1.0 - ((t - 0.88) / 0.105).clamp(0.0, 1.0));
        let sym_scale = 1.12 + (0.65 - 1.12) * ((t - 0.78) / 0.20).clamp(0.0, 1.0);
        let pr = 0.072 * sym_scale;

        let mut normals = [(0.0f32, 0.0f32); 8];
        for (i, n) in normals.iter_mut().enumerate() {
            let a = i as f32 * (std::f32::consts::TAU / 8.0) + rot_twist;
            *n = (a.cos(), a.sin());
        }

        self.out_rgba
            .par_chunks_mut(bw * 4)
            .enumerate()
            .for_each(|(y, row)| {
                let v = y as f32 / bh as f32;
                let qy = v - 0.5;
                for x in 0..bw {
                    let u = x as f32 / bw as f32;
                    let qx = (u - 0.5) * aspect;
                    let (mut fr, mut fg, mut fb) = (5.0f32, 6.0f32, 8.0f32);

                    let c_sd = sd_rounded_box(qx, qy, card_bx, card_by, card_r);
                    let c_mask = aa_fill(c_sd, 0.008);
                    if c_mask > 0.001 {
                        let du = ((u - 0.5) / card_scale + 0.5).clamp(0.0, 1.0);
                        let dv = ((v - 0.5) / card_scale + 0.5).clamp(0.0, 1.0);
                        let s = src_rgb[(dv * (bh - 1) as f32) as usize * bw + (du * (bw - 1) as f32) as usize];
                        let dim = 1.0 - 0.32 * p1_e;
                        fr = fr * (1.0 - c_mask) + s[0] * dim * c_mask;
                        fg = fg * (1.0 - c_mask) + s[1] * dim * c_mask;
                        fb = fb * (1.0 - c_mask) + s[2] * dim * c_mask;
                    }
                    let c_rim = aa_stroke(c_sd, 0.003, 0.003) * (1.0 - ((t - 0.72) / 0.14).clamp(0.0, 1.0));
                    fr += 225.0 * c_rim * 0.52;
                    fg += 235.0 * c_rim * 0.52;
                    fb += 245.0 * c_rim * 0.52;

                    if iris_t > 0.001 {
                        let mut min_sd = 10.0f32;
                        let mut shade = 0.0f32;
                        for (i, &(nx, ny)) in normals.iter().enumerate() {
                            let d_plane = qx * nx + qy * ny - ap_r;
                            let sd_b = -d_plane;
                            if sd_b < min_sd {
                                min_sd = sd_b;
                            }
                            if d_plane > 0.0 {
                                shade = (i & 1) as f32;
                            }
                        }
                        let in_b = aa_fill(min_sd, 0.007);
                        if in_b > 0.001 {
                            let br = 17.0 + shade * 6.0;
                            let bg = 19.0 + shade * 6.0;
                            let bb = 24.0 + shade * 7.0;
                            fr = fr * (1.0 - in_b) + br * in_b;
                            fg = fg * (1.0 - in_b) + bg * in_b;
                            fb = fb * (1.0 - in_b) + bb * in_b;
                        }
                        let ap_rim = aa_stroke(min_sd, 0.003, 0.003) * (1.0 - ((iris_t - 0.90) / 0.10).clamp(0.0, 1.0));
                        fr += 220.0 * ap_rim * 0.72;
                        fg += 230.0 * ap_rim * 0.72;
                        fb += 245.0 * ap_rim * 0.72;
                    }

                    if sym_alpha > 0.001 {
                        let r = (qx * qx + qy * qy).sqrt();
                        let ang = qy.atan2(qx);
                        let gap = (((ang + std::f32::consts::FRAC_PI_2).abs() - 0.58) / 0.12).clamp(0.0, 1.0);
                        let ring = aa_stroke(r - pr, 0.006 * sym_scale, 0.004) * gap;
                        let stem = aa_fill(sd_segment(qx, qy, 0.0, -pr * 1.25, 0.0, -pr * 0.08) - 0.006 * sym_scale, 0.004);
                        let sym = (ring + stem).clamp(0.0, 1.0) * sym_alpha;
                        fr += 235.0 * sym;
                        fg += 242.0 * sym;
                        fb += 250.0 * sym;
                    }

                    let _ = inv_aspect;
                    let o = x * 4;
                    row[o] = (fr * end_fade).clamp(0.0, 255.0) as u8;
                    row[o + 1] = (fg * end_fade).clamp(0.0, 255.0) as u8;
                    row[o + 2] = (fb * end_fade).clamp(0.0, 255.0) as u8;
                    row[o + 3] = 255;
                }
            });
    }

    fn render_retro_arcade(&mut self, t: f32) {
        if t >= 0.99 {
            self.clear_black();
            return;
        }
        let bw = self.bw;
        let bh = self.bh;
        let aspect = self.aspect;
        let src_rgb = &self.src_rgb;
        let horizon_y = 0.04f32;
        let end_fade = 1.0 - ((t - 0.90) / 0.09).max(0.0).powf(1.4);
        let scene_fade = 1.0 - ((t - 0.76) / 0.14).clamp(0.0, 1.0);
        let sun_in = ((t - 0.10) / 0.24).clamp(0.0, 1.0);
        let ct = (t / 0.78).clamp(0.0, 1.0);
        let card_scale = (1.0 - ct).max(0.001).powf(1.35);
        let card_cy = horizon_y * ct.powf(1.2);
        let card_bx = 0.495 * aspect * card_scale;
        let card_by = 0.495 * card_scale;
        let card_r = (0.025 + 0.070 * (ct / 0.30).clamp(0.0, 1.0)).min(card_bx.min(card_by));

        self.out_rgba
            .par_chunks_mut(bw * 4)
            .enumerate()
            .for_each(|(y, row)| {
                let v = y as f32 / bh as f32;
                let qy = v - 0.5;
                for x in 0..bw {
                    let u = x as f32 / bw as f32;
                    let qx = (u - 0.5) * aspect;
                    let sky_t = ((horizon_y - qy) / 0.55).clamp(0.0, 1.0);
                    let mut fr = 28.0 * (1.0 - sky_t) + 6.0 * sky_t;
                    let mut fg = 8.0 * (1.0 - sky_t) + 5.0 * sky_t;
                    let mut fb = 36.0 * (1.0 - sky_t) + 18.0 * sky_t;

                    // Sliced geometric vector sun
                    if qy < horizon_y + 0.002 && sun_in > 0.01 {
                        let sun_r = 0.215 * (0.85 + 0.15 * sun_in);
                        let sy = horizon_y - 0.045;
                        let sd = (qx * qx + (qy - sy) * (qy - sy)).sqrt() - sun_r;
                        let mask = aa_fill(sd, 0.006);
                        if mask > 0.001 {
                            let sv = ((qy - (sy - sun_r)) / (2.0 * sun_r)).clamp(0.0, 1.0);
                            let stripe = if sv > 0.42 {
                                let band = ((sv - 0.42) * 12.0).fract();
                                let cut = 0.10 + 0.38 * ((sv - 0.42) / 0.58);
                                ((band - cut) / 0.06).clamp(0.0, 1.0)
                            } else {
                                1.0
                            };
                            let m = mask * stripe * sun_in * scene_fade;
                            let sp = sv.powf(1.15);
                            fr = fr * (1.0 - m) + (255.0 * (1.0 - sp) + 250.0 * sp) * m;
                            fg = fg * (1.0 - m) + (199.0 * (1.0 - sp) + 71.0 * sp) * m;
                            fb = fb * (1.0 - m) + (51.0 * (1.0 - sp) + 158.0 * sp) * m;
                        }
                    }

                    // 3D perspective vector grid
                    if qy >= horizon_y {
                        let dy = (qy - horizon_y).max(0.006);
                        let z = 0.24 / dy;
                        let gx = (qx * z * 1.45).fract().abs();
                        let gz = (z + t * 9.5).fract().abs();
                        let lx = (gx - 0.5).abs();
                        let lz = (gz - 0.5).abs();
                        let hit = (lx > 0.46 || lz > 0.45) as i32 as f32;
                        let gfade = ((t - 0.05) / 0.23).clamp(0.0, 1.0) * scene_fade;
                        fr = fr * (1.0 - gfade) + 5.0 * gfade;
                        fg = fg * (1.0 - gfade) + 3.0 * gfade;
                        fb = fb * (1.0 - gfade) + 12.0 * gfade;
                        if hit > 0.5 {
                            let mix_c = ((dy - 0.04) / 0.31).clamp(0.0, 1.0);
                            fr += (250.0 * (1.0 - mix_c) + 26.0 * mix_c) * gfade * 0.9;
                            fg += (71.0 * (1.0 - mix_c) + 224.0 * mix_c) * gfade * 0.9;
                            fb += (158.0 * (1.0 - mix_c) + 245.0 * mix_c) * gfade * 0.9;
                        }
                    }

                    let hor_l = aa_stroke(qy - horizon_y, 0.003, 0.003) * ((t - 0.06) / 0.20).clamp(0.0, 1.0) * scene_fade;
                    fr += 26.0 * hor_l;
                    fg += 224.0 * hor_l;
                    fb += 245.0 * hor_l;

                    // Receding rounded arcade monitor card
                    if t < 0.78 {
                        let cpx = qx;
                        let cpy = qy - card_cy;
                        let c_sd = sd_rounded_box(cpx, cpy, card_bx, card_by, card_r);
                        let c_mask = aa_fill(c_sd, 0.007);
                        if c_mask > 0.001 {
                            let du = (cpx / (aspect * card_scale).max(0.01) + 0.5).clamp(0.0, 1.0);
                            let dv = (cpy / card_scale.max(0.01) + 0.5).clamp(0.0, 1.0);
                            let s = src_rgb[(dv * (bh - 1) as f32) as usize * bw + (du * (bw - 1) as f32) as usize];
                            let scan = if y % 3 == 0 { 0.84 } else { 1.0 };
                            let dim = 1.0 - 0.3 * ct;
                            fr = fr * (1.0 - c_mask) + s[0] * scan * dim * c_mask;
                            fg = fg * (1.0 - c_mask) + s[1] * scan * dim * c_mask;
                            fb = fb * (1.0 - c_mask) + s[2] * scan * dim * c_mask;
                        }
                        let rim = aa_stroke(c_sd, 0.004, 0.004);
                        fr += 26.0 * rim;
                        fg += 224.0 * rim;
                        fb += 245.0 * rim;
                    } else {
                        let u3 = ((t - 0.76) / 0.23).clamp(0.0, 1.0);
                        let hw = (0.49 * aspect * (1.0 - u3.powf(1.35))).max(0.004);
                        let seg_sd = sd_segment(qx, qy, -hw, horizon_y, hw, horizon_y);
                        let beam = aa_fill(seg_sd - 0.007, 0.005);
                        let fade = 1.0 - ((u3 - 0.65) / 0.35).max(0.0).powf(1.6);
                        fr += 240.0 * beam * fade;
                        fg += 250.0 * beam * fade;
                        fb += 255.0 * beam * fade;
                    }

                    let o = x * 4;
                    row[o] = (fr * end_fade).clamp(0.0, 255.0) as u8;
                    row[o + 1] = (fg * end_fade).clamp(0.0, 255.0) as u8;
                    row[o + 2] = (fb * end_fade).clamp(0.0, 255.0) as u8;
                    row[o + 3] = 255;
                }
            });
    }

    fn render_retro_scope(&mut self, t: f32) {
        if t >= 0.99 {
            self.clear_black();
            return;
        }
        let bw = self.bw;
        let bh = self.bh;
        let aspect = self.aspect;
        let src_rgb = &self.src_rgb;
        let bezel_t = (t / 0.30).clamp(0.0, 1.0);
        let bezel_e = 1.0 - (1.0 - bezel_t).powi(3);
        let box_bx = 0.46 * aspect * (1.08 + (0.96 - 1.08) * bezel_e);
        let box_by = 0.45 * (1.08 + (0.94 - 1.08) * bezel_e);
        let box_r = 0.03 + (0.088 - 0.03) * bezel_e;
        let scene_fade = 1.0 - ((t - 0.76) / 0.16).clamp(0.0, 1.0);
        let fold_t = ((t - 0.04) / 0.44).clamp(0.0, 1.0);
        let wave_in = ((t - 0.24) / 0.16).clamp(0.0, 1.0);
        let collapse_x = ((t - 0.78) / 0.205).clamp(0.0, 1.0);
        let span_half = (box_bx * 0.92 * (1.0 - collapse_x.powf(1.45))).max(0.004);
        let damp = (1.0 - ((t - 0.34) / 0.48).clamp(0.0, 1.0)).powf(1.5);
        let phase = t * 22.0;
        let end_fade = 1.0 - ((t - 0.90) / 0.09).max(0.0).powf(1.45);

        self.out_rgba
            .par_chunks_mut(bw * 4)
            .enumerate()
            .for_each(|(y, row)| {
                let v = y as f32 / bh as f32;
                let qy = v - 0.5;
                for x in 0..bw {
                    let u = x as f32 / bw as f32;
                    let qx = (u - 0.5) * aspect;
                    let b_sd = sd_rounded_box(qx, qy, box_bx, box_by, box_r);
                    let in_s = aa_fill(b_sd, 0.006);
                    let (mut fr, mut fg, mut fb) = (0.0f32, 0.0f32, 0.0f32);

                    if in_s > 0.001 {
                        fr = 2.5;
                        fg = 6.0;
                        fb = 4.5;

                        // Calibration graticule grid
                        let gx = ((qx / 0.14) + 0.5).fract().abs();
                        let gy = ((qy / 0.14) + 0.5).fract().abs();
                        let gl = ((gx - 0.5).abs() < 0.025 || (gy - 0.5).abs() < 0.025) as i32 as f32;
                        let ax = (qx.abs() < 0.004 || qy.abs() < 0.004) as i32 as f32;
                        let g_amp = (gl * 0.42 + ax * 0.65) * bezel_e * scene_fade;
                        fr += 20.0 * g_amp;
                        fg += 86.0 * g_amp;
                        fb += 61.0 * g_amp;

                        // Folding desktop
                        if fold_t < 0.99 {
                            let fold_y = (1.0 - fold_t.powf(1.55)).max(0.006);
                            let d_sd = sd_rounded_box(
                                qx,
                                qy,
                                box_bx * 0.96,
                                box_by * fold_y * 0.96,
                                box_r.min(box_by * fold_y * 0.96),
                            );
                            let d_m = aa_fill(d_sd, 0.006) * (1.0 - ((fold_t - 0.75) / 0.25).clamp(0.0, 1.0));
                            if d_m > 0.001 {
                                let dv = ((v - 0.5) / fold_y + 0.5).clamp(0.0, 1.0);
                                let s = src_rgb[(dv * (bh - 1) as f32) as usize * bw + x];
                                let luma = 0.299 * s[0] + 0.587 * s[1] + 0.114 * s[2];
                                let pm = ((fold_t - 0.15) / 0.60).clamp(0.0, 1.0);
                                fr = fr * (1.0 - d_m) + (s[0] * 0.75 * (1.0 - pm) + luma * 0.20 * pm) * d_m;
                                fg = fg * (1.0 - d_m) + (s[1] * 0.75 * (1.0 - pm) + luma * 1.15 * pm) * d_m;
                                fb = fb * (1.0 - d_m) + (s[2] * 0.75 * (1.0 - pm) + luma * 0.75 * pm) * d_m;
                            }
                        }

                        // Harmonic oscilloscope waveform
                        if wave_in > 0.01 {
                            let nx = qx / (box_bx * 0.92).max(0.001);
                            let env_x = ((1.0 - nx.abs()) / 0.42).clamp(0.0, 1.0);
                            let amp = 0.21 * damp * env_x * wave_in;
                            let wy = amp * ((qx * 24.0 - phase).sin() + 0.32 * (qx * 52.0 + phase * 1.6).sin());
                            let slope = amp * (24.0 * (qx * 24.0 - phase).cos() + 0.32 * 52.0 * (qx * 52.0 + phase * 1.6).cos());
                            let d_wave = (qy - wy).abs() / (1.0 + slope * slope).sqrt();
                            let in_sp = aa_fill(qx.abs() - span_half, 0.006);
                            let trace = aa_fill(d_wave - 0.0055, 0.004) * in_sp;
                            let halo = (-((d_wave / 0.016).powi(2))).exp() * in_sp;
                            fr += 199.0 * trace + 46.0 * halo * 0.72;
                            fg += 255.0 * trace + 245.0 * halo * 0.72;
                            fb += 229.0 * trace + 158.0 * halo * 0.72;
                        }
                    }

                    let rim_fade = 1.0 - ((t - 0.84) / 0.12).clamp(0.0, 1.0);
                    let rim = aa_stroke(b_sd, 0.004, 0.004) * rim_fade;
                    fr = fr * in_s + 46.0 * rim * 0.72;
                    fg = fg * in_s + 245.0 * rim * 0.72;
                    fb = fb * in_s + 158.0 * rim * 0.72;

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
        let aspect = self.aspect;
        let lines = ((t / 0.86).min(1.0) * 18.0) as usize + 1;
        let fade = 1.0 - ((t - 0.90) / 0.09).max(0.0);
        let row_h = (bh / 22).max(6);

        self.out_rgba
            .par_chunks_mut(bw * 4)
            .enumerate()
            .for_each(|(y, row)| {
                let v = y as f32 / bh as f32;
                let line_idx = y / row_h;
                let inside_bar = (y % row_h) > 1 && (y % row_h) + 2 < row_h;
                let active_line = line_idx < lines && inside_bar;
                for x in 0..bw {
                    let u = x as f32 / bw as f32;
                    let f_sd = sd_rounded_box(
                        (u - 0.5) * aspect,
                        v - 0.5,
                        0.46 * aspect,
                        0.45,
                        0.05,
                    );
                    let in_frame = aa_fill(f_sd, 0.006);
                    let rim = aa_stroke(f_sd, 0.003, 0.003) * 0.4;
                    let o = x * 4;
                    let (r, g, b) = if in_frame < 0.05 {
                        (3.0 + 70.0 * rim, 4.0 + 95.0 * rim, 6.0 + 130.0 * rim)
                    } else if active_line && (28..58).contains(&x) && line_idx >= 1 {
                        (34.0, 197.0, 94.0) // [ OK ] capsule
                    } else if active_line
                        && line_idx >= 1
                        && x >= 68
                        && x < bw / 2 + (line_idx * 17) % (bw / 3)
                    {
                        (210.0, 218.0, 226.0) // text line
                    } else {
                        (8.0 + 70.0 * rim, 10.0 + 95.0 * rim, 15.0 + 130.0 * rim)
                    };
                    row[o] = (r * fade).clamp(0.0, 255.0) as u8;
                    row[o + 1] = (g * fade).clamp(0.0, 255.0) as u8;
                    row[o + 2] = (b * fade).clamp(0.0, 255.0) as u8;
                    row[o + 3] = 255;
                }
            });
    }
}
