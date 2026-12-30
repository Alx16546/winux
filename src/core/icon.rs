/// Generates a crisp procedural cosmic black-hole badge icon in RGBA8 format.
pub fn generate_winux_icon_rgba(size: u32) -> Vec<u8> {
    let mut buf = vec![0u8; (size * size * 4) as usize];
    let s = size as f32;
    let c = s * 0.5;
    let rad = s * 0.28;
    let pad = (s * 0.04).max(1.5);
    let border_w = (s * 0.05).max(1.5);
    let angle = 18.0f32.to_radians();
    let (sin_a, cos_a) = angle.sin_cos();

    for py in 0..size {
        for px in 0..size {
            let x = px as f32 + 0.5;
            let y = py as f32 + 0.5;

            let half = s * 0.5 - pad - rad;
            let dx = (x - c).abs() - half;
            let dy = (y - c).abs() - half;
            let out_dist = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
            let in_dist = dx.max(dy).min(0.0);
            let sd = out_dist + in_dist - rad;

            let badge_alpha = (0.5 - sd).clamp(0.0, 1.0);
            if badge_alpha <= 0.001 {
                continue;
            }

            let mut r = 13.0f32;
            let mut g = 15.0f32;
            let mut b = 24.0f32;

            let gdx = x - c;
            let gdy = y - c;
            let dist = (gdx * gdx + gdy * gdy).sqrt() / (s * 0.42);
            if dist < 1.0 {
                let (gr, gg, gb, ga) = if dist < 0.45 {
                    let u = dist / 0.45;
                    (
                        245.0 * (1.0 - u) + 124.0 * u,
                        158.0 * (1.0 - u) + 92.0 * u,
                        11.0 * (1.0 - u) + 255.0 * u,
                        1.0 * (1.0 - u) + 0.86 * u,
                    )
                } else {
                    let u = (dist - 0.45) / 0.55;
                    (
                        124.0 * (1.0 - u),
                        92.0 * (1.0 - u) + 212.0 * u,
                        255.0,
                        0.86 * (1.0 - u),
                    )
                };
                r = r * (1.0 - ga) + gr * ga;
                g = g * (1.0 - ga) + gg * ga;
                b = b * (1.0 - ga) + gb * ga;
            }

            // Tilted golden accretion belt
            let rx = gdx * cos_a - gdy * sin_a;
            let ry = gdx * sin_a + gdy * cos_a;
            let ea = s * 0.34;
            let eb = s * 0.12;
            let ed = ((rx / ea).powi(2) + (ry / eb).powi(2)).sqrt();
            let ring_dist = (ed - 1.0).abs() * (ea * 0.35 + eb * 0.65);
            let ring_thick = (s * 0.038).max(1.2);
            let ring_a = ((ring_thick - ring_dist) / 1.2 + 0.5).clamp(0.0, 1.0);
            if ring_a > 0.0 {
                r = r * (1.0 - ring_a) + 251.0 * ring_a;
                g = g * (1.0 - ring_a) + 191.0 * ring_a;
                b = b * (1.0 - ring_a) + 36.0 * ring_a;
            }

            // Pitch-black event horizon core + luminous photon rim
            let core_r = s * 0.18;
            let core_d = (gdx * gdx + gdy * gdy).sqrt();
            if core_d < core_r + 1.0 {
                let core_a = (core_r - core_d + 0.5).clamp(0.0, 1.0);
                r = r * (1.0 - core_a) + 2.0 * core_a;
                g = g * (1.0 - core_a) + 2.0 * core_a;
                b = b * (1.0 - core_a) + 6.0 * core_a;
            }
            let rim_thick = (s * 0.018).max(0.8);
            let rim_a = ((rim_thick - (core_d - core_r).abs()) / 0.8 + 0.5).clamp(0.0, 1.0);
            if rim_a > 0.0 {
                r = r * (1.0 - rim_a) + 254.0 * rim_a;
                g = g * (1.0 - rim_a) + 240.0 * rim_a;
                b = b * (1.0 - rim_a) + 138.0 * rim_a;
            }

            // Outer badge purple border (#7c5cff)
            let bd_a = ((border_w * 0.5 - (sd + border_w * 0.5).abs()) + 0.5).clamp(0.0, 1.0);
            if bd_a > 0.0 {
                r = r * (1.0 - bd_a) + 124.0 * bd_a;
                g = g * (1.0 - bd_a) + 92.0 * bd_a;
                b = b * (1.0 - bd_a) + 255.0 * bd_a;
            }

            let idx = ((py * size + px) * 4) as usize;
            buf[idx] = r.clamp(0.0, 255.0) as u8;
            buf[idx + 1] = g.clamp(0.0, 255.0) as u8;
            buf[idx + 2] = b.clamp(0.0, 255.0) as u8;
            buf[idx + 3] = (badge_alpha * 255.0).clamp(0.0, 255.0) as u8;
        }
    }
    buf
}
