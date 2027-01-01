#[cfg(all(target_os = "windows", target_env = "msvc"))]
fn generate_icon_rgba(size: u32) -> Vec<u8> {
    let mut buf = vec![0u8; (size * size * 4) as usize];
    let s = size as f32;
    let c = s * 0.5;
    let rad = s * 0.30;
    let pad = (s * 0.04).max(1.5);
    let border_w = (s * 0.05).max(1.5);

    for py in 0..size {
        for px in 0..size {
            let x = px as f32 + 0.5;
            let y = py as f32 + 0.5;

            // Signed distance to rounded square badge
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

            // Base dark badge (#0d0f18)
            let mut r = 13.0f32;
            let mut g = 15.0f32;
            let mut b = 24.0f32;

            // Cosmic accretion glow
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
                        124.0 * (1.0 - u) + 0.0 * u,
                        92.0 * (1.0 - u) + 212.0 * u,
                        255.0 * (1.0 - u) + 255.0 * u,
                        0.86 * (1.0 - u),
                    )
                };
                r = r * (1.0 - ga) + gr * ga;
                g = g * (1.0 - ga) + gg * ga;
                b = b * (1.0 - ga) + gb * ga;
            }

            // Tilted accretion belt (-18 deg)
            let angle = 18.0f32.to_radians();
            let rx = gdx * angle.cos() - gdy * angle.sin();
            let ry = gdx * angle.sin() + gdy * angle.cos();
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

            // Black event horizon core with rim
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

            // Badge purple border (#7c5cff)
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

#[cfg(all(target_os = "windows", target_env = "msvc"))]
fn build_ico_bytes(sizes: &[u32]) -> Vec<u8> {
    let mut images: Vec<(u32, Vec<u8>)> = Vec::with_capacity(sizes.len());
    for &sz in sizes {
        let rgba = generate_icon_rgba(sz);
        let xor_size = (sz * sz * 4) as usize;
        let and_row_bytes = (sz.div_ceil(32) * 4) as usize;
        let and_size = and_row_bytes * sz as usize;
        let mut dib = Vec::with_capacity(40 + xor_size + and_size);

        // BITMAPINFOHEADER
        dib.extend_from_slice(&40u32.to_le_bytes()); // biSize
        dib.extend_from_slice(&(sz as i32).to_le_bytes()); // biWidth
        dib.extend_from_slice(&((sz * 2) as i32).to_le_bytes()); // biHeight (XOR + AND)
        dib.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
        dib.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
        dib.extend_from_slice(&0u32.to_le_bytes()); // biCompression (BI_RGB)
        dib.extend_from_slice(&((xor_size + and_size) as u32).to_le_bytes()); // biSizeImage
        dib.extend_from_slice(&0i32.to_le_bytes()); // biXPelsPerMeter
        dib.extend_from_slice(&0i32.to_le_bytes()); // biYPelsPerMeter
        dib.extend_from_slice(&0u32.to_le_bytes()); // biClrUsed
        dib.extend_from_slice(&0u32.to_le_bytes()); // biClrImportant

        // Bottom-up BGRA pixels
        for y in (0..sz).rev() {
            for x in 0..sz {
                let i = ((y * sz + x) * 4) as usize;
                dib.push(rgba[i + 2]); // B
                dib.push(rgba[i + 1]); // G
                dib.push(rgba[i]); // R
                dib.push(rgba[i + 3]); // A
            }
        }
        // AND mask (zeros since we use 32-bit alpha)
        dib.resize(dib.len() + and_size, 0);
        images.push((sz, dib));
    }

    let count = images.len() as u16;
    let mut ico = Vec::new();
    ico.extend_from_slice(&0u16.to_le_bytes()); // reserved
    ico.extend_from_slice(&1u16.to_le_bytes()); // type: ICO
    ico.extend_from_slice(&count.to_le_bytes());

    let mut offset = 6u32 + (count as u32) * 16u32;
    for (sz, dib) in &images {
        ico.push(if *sz >= 256 { 0 } else { *sz as u8 });
        ico.push(if *sz >= 256 { 0 } else { *sz as u8 });
        ico.push(0); // color count
        ico.push(0); // reserved
        ico.extend_from_slice(&1u16.to_le_bytes()); // planes
        ico.extend_from_slice(&32u16.to_le_bytes()); // bpp
        ico.extend_from_slice(&(dib.len() as u32).to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset += dib.len() as u32;
    }
    for (_, dib) in images {
        ico.extend_from_slice(&dib);
    }
    ico
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    #[cfg(all(target_os = "windows", target_env = "msvc"))]
    {
        let out_dir = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR missing"));
        let ico_path = out_dir.join("winux.ico");
        let ico_bytes = build_ico_bytes(&[32, 64]);
        std::fs::write(&ico_path, ico_bytes).expect("failed to write procedural winux.ico");

        let mut res = winresource::WindowsResource::new();
        res.set_icon(ico_path.to_str().expect("utf8 ico path"));
        res.set("ProductName", "Winux");
        res.set(
            "FileDescription",
            "Winux alpha 2.6.0 - Reloj Liquid Glass en escritorio, Barra Linux inteligente y WinuxFetch integrado",
        );
        res.set("FileVersion", "2.6.0");
        res.set("ProductVersion", "alpha 2.6.0");
        res.set_manifest(
            r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0" xmlns:asmv3="urn:schemas-microsoft-com:asm.v3">
  <assemblyIdentity version="2.6.0.0" processorArchitecture="*" name="Winux" type="win32"/>
  <asmv3:application>
    <asmv3:windowsSettings>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
    </asmv3:windowsSettings>
  </asmv3:application>
</assembly>"#,
        );
        res.compile().expect("winresource compile failed");
    }
}
