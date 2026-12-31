use crate::effects::DesktopFrame;
use crate::platform::PlatformBackend;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_GEN: AtomicU64 = AtomicU64::new(1);

pub fn next_generation() -> u64 {
    NEXT_GEN.fetch_add(1, Ordering::Relaxed)
}

/// Checks if a captured RGBA desktop image is nearly pitch black (e.g., blocked headless capture).
pub fn is_nearly_blank(frame: &DesktopFrame) -> bool {
    if frame.width == 0 || frame.height == 0 || frame.pixels.len() < (frame.width * frame.height * 4) as usize {
        return true;
    }
    let sx = 48u32.min(frame.width);
    let sy = 27u32.min(frame.height);
    let mut total_luma = 0f64;
    let mut max_luma = 0u32;
    let mut count = 0u32;

    for gy in 0..sy {
        let y = (gy * frame.height) / sy;
        for gx in 0..sx {
            let x = (gx * frame.width) / sx;
            let i = ((y * frame.width + x) * 4) as usize;
            let luma = (0.299 * frame.pixels[i] as f32
                + 0.587 * frame.pixels[i + 1] as f32
                + 0.114 * frame.pixels[i + 2] as f32) as u32;
            total_luma += luma as f64;
            if luma > max_luma {
                max_luma = luma;
            }
            count += 1;
        }
    }
    (total_luma / count.max(1) as f64) < 6.0 && max_luma < 20
}

fn blend_pixel(buf: &mut [u8], w: u32, h: u32, x: i32, y: i32, rgb: [u8; 3], alpha: f32) {
    if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 || alpha <= 0.001 {
        return;
    }
    let a = alpha.clamp(0.0, 1.0);
    let i = ((y as u32 * w + x as u32) * 4) as usize;
    buf[i] = (buf[i] as f32 * (1.0 - a) + rgb[0] as f32 * a).clamp(0.0, 255.0) as u8;
    buf[i + 1] = (buf[i + 1] as f32 * (1.0 - a) + rgb[1] as f32 * a).clamp(0.0, 255.0) as u8;
    buf[i + 2] = (buf[i + 2] as f32 * (1.0 - a) + rgb[2] as f32 * a).clamp(0.0, 255.0) as u8;
    buf[i + 3] = 255;
}

struct Canvas<'a> {
    buf: &'a mut [u8],
    w: u32,
    h: u32,
}

struct RoundedRectSpec {
    rx: i32,
    ry: i32,
    rw: i32,
    rh: i32,
    rad: f32,
    rgb: [u8; 3],
    alpha: f32,
    border: Option<([u8; 3], f32, f32)>,
}

fn fill_rounded_rect(canvas: &mut Canvas<'_>, spec: RoundedRectSpec) {
    let x0 = spec.rx.max(0);
    let y0 = spec.ry.max(0);
    let x1 = (spec.rx + spec.rw).min(canvas.w as i32);
    let y1 = (spec.ry + spec.rh).min(canvas.h as i32);
    let cx = spec.rx as f32 + spec.rw as f32 * 0.5;
    let cy = spec.ry as f32 + spec.rh as f32 * 0.5;
    let half_w = (spec.rw as f32 * 0.5 - spec.rad).max(0.0);
    let half_h = (spec.rh as f32 * 0.5 - spec.rad).max(0.0);

    for y in y0..y1 {
        for x in x0..x1 {
            let px = x as f32 + 0.5 - cx;
            let py = y as f32 + 0.5 - cy;
            let dx = px.abs() - half_w;
            let dy = py.abs() - half_h;
            let sd = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt()
                + dx.max(dy).min(0.0)
                - spec.rad;
            let cov = (0.5 - sd).clamp(0.0, 1.0);
            if cov > 0.0 {
                blend_pixel(canvas.buf, canvas.w, canvas.h, x, y, spec.rgb, spec.alpha * cov);
                if let Some((bcol, balpha, bwidth)) = spec.border {
                    let bcov = (bwidth * 0.5 - (sd + bwidth * 0.5).abs() + 0.5).clamp(0.0, 1.0);
                    if bcov > 0.0 {
                        blend_pixel(canvas.buf, canvas.w, canvas.h, x, y, bcol, balpha * bcov);
                    }
                }
            }
        }
    }
}

/// Builds a crisp procedural mock Windows+Linux desktop image for previews, tests, and fallback.
pub fn build_simulated_desktop(width: u32, height: u32) -> DesktopFrame {
    let w = width.max(64);
    let h = height.max(36);
    let mut buf = vec![0u8; (w as usize) * (h as usize) * 4];
    let wf = w as f32;
    let hf = h as f32;

    // Dusk nebula gradient + glowing wallpaper orb + crisp reference grid
    let step = (w / 22).max(32) as i32;
    for y in 0..h {
        let vy = y as f32 / hf;
        for x in 0..w {
            let vx = x as f32 / wf;
            let g = (vx + vy) * 0.5;
            let (mut r, mut gr, mut b) = if g < 0.45 {
                let u = g / 0.45;
                (
                    17.0 * (1.0 - u) + 31.0 * u,
                    25.0 * (1.0 - u) + 22.0 * u,
                    54.0 * (1.0 - u) + 59.0 * u,
                )
            } else if g < 0.78 {
                let u = (g - 0.45) / 0.33;
                (
                    31.0 * (1.0 - u) + 44.0 * u,
                    22.0 * (1.0 - u) + 29.0 * u,
                    59.0 * (1.0 - u) + 79.0 * u,
                )
            } else {
                let u = (g - 0.78) / 0.22;
                (
                    44.0 * (1.0 - u) + 13.0 * u,
                    29.0 * (1.0 - u) + 34.0 * u,
                    79.0 * (1.0 - u) + 56.0 * u,
                )
            };

            // Subtle architectural diagonal contour band (crisp, non-blurry matte look)
            let band = ((vx * 0.72 + vy * 0.28) - 0.52).abs();
            if band < 0.008 {
                let b_a = (1.0 - band / 0.008) * 0.28;
                r = r * (1.0 - b_a) + 124.0 * b_a;
                gr = gr * (1.0 - b_a) + 92.0 * b_a;
                b = b * (1.0 - b_a) + 255.0 * b_a;
            }
            let ring_d = (((vx - 0.50) * (wf / hf)).powi(2) + (vy - 0.45).powi(2)).sqrt();
            let ring_edge = (ring_d - 0.26).abs();
            if ring_edge < 0.0045 {
                let ra = (1.0 - ring_edge / 0.0045) * 0.32;
                r = r * (1.0 - ra) + 56.0 * ra;
                gr = gr * (1.0 - ra) + 189.0 * ra;
                b = b * (1.0 - ra) + 248.0 * ra;
            }

            // Reference warp grid
            if (x as i32 % step == 0) || (y as i32 % step == 0) {
                r = r * 0.91 + 255.0 * 0.09;
                gr = gr * 0.91 + 255.0 * 0.09;
                b = b * 0.91 + 255.0 * 0.09;
            }

            let i = ((y * w + x) * 4) as usize;
            buf[i] = r.clamp(0.0, 255.0) as u8;
            buf[i + 1] = gr.clamp(0.0, 255.0) as u8;
            buf[i + 2] = b.clamp(0.0, 255.0) as u8;
            buf[i + 3] = 255;
        }
    }

    let mut canvas = Canvas {
        buf: &mut buf,
        w,
        h,
    };

    // Mock top Linux bar
    let bar_h = (h / 21).clamp(18, 36) as i32;
    fill_rounded_rect(
        &mut canvas,
        RoundedRectSpec {
            rx: (wf * 0.04) as i32,
            ry: 8,
            rw: (wf * 0.92) as i32,
            rh: bar_h,
            rad: 10.0,
            rgb: [17, 17, 27],
            alpha: 0.88,
            border: Some(([124, 92, 255], 0.58, 1.5)),
        },
    );

    // Desktop icons column
    let icon_colors = [
        [56, 189, 248],
        [245, 158, 11],
        [168, 85, 247],
        [34, 197, 94],
        [244, 63, 94],
    ];
    let icon_sz = (h / 16).clamp(18, 46) as i32;
    let icon_step = (h / 8).clamp(32, 86) as i32;
    for (idx, col) in icon_colors.iter().enumerate() {
        fill_rounded_rect(
            &mut canvas,
            RoundedRectSpec {
                rx: (w / 38).max(12) as i32,
                ry: bar_h + 24 + idx as i32 * icon_step,
                rw: icon_sz,
                rh: icon_sz,
                rad: (icon_sz as f32 * 0.25).max(4.0),
                rgb: *col,
                alpha: 0.96,
                border: None,
            },
        );
    }

    // Terminal window
    let wx = (wf * 0.14) as i32;
    let wy = (hf * 0.16) as i32;
    let ww = (wf * 0.42) as i32;
    let wh = (hf * 0.48) as i32;
    fill_rounded_rect(
        &mut canvas,
        RoundedRectSpec {
            rx: wx,
            ry: wy,
            rw: ww,
            rh: wh,
            rad: 16.0,
            rgb: [13, 15, 24],
            alpha: 0.92,
            border: Some(([124, 92, 255], 0.92, 2.0)),
        },
    );
    fill_rounded_rect(
        &mut canvas,
        RoundedRectSpec {
            rx: wx + 2,
            ry: wy + 2,
            rw: ww - 4,
            rh: (wh / 9).clamp(14, 30),
            rad: 11.0,
            rgb: [30, 35, 54],
            alpha: 0.98,
            border: None,
        },
    );
    for (idx, col) in [[239, 68, 68], [245, 158, 11], [34, 197, 94]].iter().enumerate() {
        fill_rounded_rect(
            &mut canvas,
            RoundedRectSpec {
                rx: wx + 12 + idx as i32 * 18,
                ry: wy + 9,
                rw: 10,
                rh: 10,
                rad: 5.0,
                rgb: *col,
                alpha: 1.0,
                border: None,
            },
        );
    }
    let line_colors = [
        ([203, 213, 225], 0.55),
        ([56, 189, 248], 0.68),
        ([167, 139, 250], 0.62),
        ([251, 191, 36], 0.72),
        ([74, 222, 128], 0.58),
        ([74, 222, 128], 0.48),
    ];
    for (idx, (col, frac)) in line_colors.iter().enumerate() {
        fill_rounded_rect(
            &mut canvas,
            RoundedRectSpec {
                rx: wx + 20,
                ry: wy + (wh / 5) + idx as i32 * (wh / 10).max(10),
                rw: ((ww - 48) as f32 * frac) as i32,
                rh: (wh / 28).clamp(4, 10),
                rad: 3.0,
                rgb: *col,
                alpha: 0.85,
                border: None,
            },
        );
    }

    // Secondary code editor window
    let bx = (wf * 0.59) as i32;
    let by = (hf * 0.24) as i32;
    let bw = (wf * 0.34) as i32;
    let bh = (hf * 0.44) as i32;
    fill_rounded_rect(
        &mut canvas,
        RoundedRectSpec {
            rx: bx,
            ry: by,
            rw: bw,
            rh: bh,
            rad: 16.0,
            rgb: [22, 26, 42],
            alpha: 0.92,
            border: Some(([0, 212, 255], 0.9, 2.0)),
        },
    );
    let code_lines = [
        ([147, 197, 253], 0.42),
        ([226, 232, 240], 0.20),
        ([251, 191, 36], 0.65),
        ([192, 132, 252], 0.58),
        ([56, 189, 248], 0.62),
        ([74, 222, 128], 0.48),
    ];
    for (idx, (col, frac)) in code_lines.iter().enumerate() {
        fill_rounded_rect(
            &mut canvas,
            RoundedRectSpec {
                rx: bx + 20,
                ry: by + (bh / 6) + idx as i32 * (bh / 9).max(10),
                rw: ((bw - 44) as f32 * frac) as i32,
                rh: (bh / 26).clamp(4, 10),
                rad: 3.0,
                rgb: *col,
                alpha: 0.85,
                border: None,
            },
        );
    }

    // Bottom floating Windows dock taskbar
    let dw = (wf * 0.62) as i32;
    let dx = (w as i32 - dw) / 2;
    let dh = (h / 15).clamp(24, 50) as i32;
    let dy = h as i32 - dh - 12;
    fill_rounded_rect(
        &mut canvas,
        RoundedRectSpec {
            rx: dx,
            ry: dy,
            rw: dw,
            rh: dh,
            rad: 14.0,
            rgb: [17, 17, 27],
            alpha: 0.90,
            border: Some(([255, 255, 255], 0.22, 1.2)),
        },
    );
    let dock_cols = [
        [56, 189, 248],
        [124, 92, 255],
        [245, 158, 11],
        [34, 197, 94],
        [244, 63, 94],
        [236, 72, 153],
        [6, 182, 212],
    ];
    let ds = (dh - 16).clamp(12, 30);
    let gap = ds + 14;
    let sx = (w as i32 - (dock_cols.len() as i32 * gap - 14)) / 2;
    for (idx, col) in dock_cols.iter().enumerate() {
        fill_rounded_rect(
            &mut canvas,
            RoundedRectSpec {
                rx: sx + idx as i32 * gap,
                ry: dy + (dh - ds) / 2,
                rw: ds,
                rh: ds,
                rad: 7.0,
                rgb: *col,
                alpha: 1.0,
                border: None,
            },
        );
    }

    DesktopFrame {
        width: w,
        height: h,
        pixels: buf,
        generation: next_generation(),
    }
}

/// Captures the real primary screen via the platform backend; falls back to simulated desktop.
pub fn capture_desktop(
    backend: &dyn PlatformBackend,
    fallback_w: u32,
    fallback_h: u32,
) -> DesktopFrame {
    if let Some((w, h, pixels)) = backend.capture_primary_screen_rgba() {
        let frame = DesktopFrame {
            width: w,
            height: h,
            pixels,
            generation: next_generation(),
        };
        if !is_nearly_blank(&frame) {
            return frame;
        }
    }
    build_simulated_desktop(fallback_w.max(640), fallback_h.max(360))
}
