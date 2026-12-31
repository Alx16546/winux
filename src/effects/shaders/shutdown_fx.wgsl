// Winux alpha 2.0.0 Unified GPU Fragment Shader (WGSL)
// Renders 8 razor-sharp, anti-aliased SDF procedural graphic shutdown effects (60–240+ FPS):
//   0 = Black Hole (Gargantua lensing + rounded SDF frame + pinpoint sparks + photon rings)
//   1 = CRT TV Retro (rounded CRT glass bezel SDF + aperture grille + capsule beam collapse)
//   2 = Matrix Dissolve (vector sd_segment katakana/circuit rain + rounded viewport frame)
//   3 = Glitch Cyber RGB (rounded horizontal slice tears + RGB split + oscilloscope sync lines)
//   4 = Supernova Cósmica (rounded implosion + diffraction spikes + twin rings + pinpoint sparks)
//   5 = Minimal Iris (optical 8-blade shutter + squircle bezel + minimalist power emblem)
//   6 = Retro Arcade Vector (rounded arcade monitor + 3D perspective grid + sliced vector sun)
//   7 = Retro Oscilloscope (rounded CRT graticule + analytically AA harmonic phosphor waveform)

struct Uniforms {
    // (resolution.x, resolution.y, origin.x, origin.y)
    params0: vec4<f32>,
    // (progress, intensity, effect_id, time_sec)
    params1: vec4<f32>,
    // (is_srgb_target, unused, unused, unused)
    params2: vec4<f32>,
    core_glow: vec4<f32>,
    inner_col: vec4<f32>,
    mid_col: vec4<f32>,
    outer_col: vec4<f32>,
    star_col: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var desktop_tex: texture_2d<f32>;
@group(0) @binding(2) var desktop_samp: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> VsOut {
    // Single fullscreen triangle covering clip space [-1..3]
    let x = f32((vi << 1u) & 2u);
    let y = f32(vi & 2u);
    var out: VsOut;
    out.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    out.uv = vec2<f32>(x, y);
    return out;
}

const PI: f32 = 3.14159265;
const TAU: f32 = 6.28318530;

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

fn pal_col(c: vec3<f32>) -> vec3<f32> {
    if u.params2.x > 0.5 {
        return srgb_to_linear(c);
    }
    return c;
}

fn px_size() -> f32 {
    return 1.0 / max(1.0, min(u.params0.x, u.params0.y));
}

fn sd_rounded_box(p: vec2<f32>, b: vec2<f32>, r_in: f32) -> f32 {
    let r = min(r_in, min(b.x, b.y));
    let q = abs(p) - b + vec2<f32>(r, r);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

fn sd_segment(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-6), 0.0, 1.0);
    return length(pa - ba * h);
}

fn aa_fill(sd: f32, px: f32) -> f32 {
    return smoothstep(px, -px, sd);
}

fn aa_stroke(sd: f32, half_w: f32, px: f32) -> f32 {
    return smoothstep(half_w + px, max(0.0, half_w - px), abs(sd));
}

fn rot2(p: vec2<f32>, a: f32) -> vec2<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec2<f32>(p.x * c - p.y * s, p.x * s + p.y * c);
}

fn hash21(p_in: vec2<f32>) -> f32 {
    var p = fract(p_in * vec2<f32>(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}

fn fbm(p_in: vec2<f32>) -> f32 {
    var p = p_in;
    var val = 0.0;
    var amp = 0.5;
    for (var i = 0; i < 4; i = i + 1) {
        val += amp * noise2(p);
        p = p * 2.07 + vec2<f32>(17.1, 31.7);
        amp *= 0.5;
    }
    return val;
}

fn starfield(uv: vec2<f32>, aspect: f32, r: f32, outer_c: vec3<f32>, star_c: vec3<f32>, time_s: f32) -> vec3<f32> {
    let px = px_size();
    let glow = clamp(1.0 - r * 0.78, 0.0, 1.0);
    var col = vec3<f32>(0.006, 0.006, 0.016) + glow * outer_c * 0.11;

    // Two parallax layers of pinpoint anti-aliased stars
    let p1 = uv * vec2<f32>(aspect, 1.0) * 58.0;
    let id1 = floor(p1);
    let f1 = fract(p1) - 0.5;
    let h1 = hash21(id1);
    if h1 > 0.958 {
        let j = vec2<f32>(hash21(id1 + 3.1), hash21(id1 + 7.7)) - 0.5;
        let d = length(f1 - j * 0.62);
        let tw = 0.72 + 0.28 * sin(time_s * 3.0 + h1 * 80.0);
        let star_dot = aa_fill(d - 0.075, max(0.025, px * 28.0)) * tw;
        col += mix(vec3<f32>(0.88, 0.92, 1.0), star_c, 0.45) * star_dot * 1.15;
    }

    let p2 = uv * vec2<f32>(aspect, 1.0) * 112.0 + vec2<f32>(4.2, 9.8);
    let id2 = floor(p2);
    let f2 = fract(p2) - 0.5;
    let h2 = hash21(id2);
    if h2 > 0.972 {
        let d2 = length(f2);
        let star_dot2 = aa_fill(d2 - 0.065, max(0.03, px * 42.0)) * (0.55 + 0.45 * h2);
        col += star_c * star_dot2 * 0.72;
    }
    return col;
}

fn render_black_hole(uv: vec2<f32>, t: f32) -> vec3<f32> {
    if t >= 0.99 {
        return vec3<f32>(0.0);
    }

    let px = px_size();
    let aspect = u.params0.x / max(1.0, u.params0.y);
    let center = clamp(u.params0.zw, vec2<f32>(0.15), vec2<f32>(0.85));
    let intensity = clamp(u.params1.y, 0.5, 2.0);
    let time_s = u.params1.w;

    let glow_c = pal_col(u.core_glow.xyz);
    let inner_c = pal_col(u.inner_col.xyz);
    let mid_c = pal_col(u.mid_col.xyz);
    let outer_c = pal_col(u.outer_col.xyz);
    let star_c = pal_col(u.star_col.xyz);
    let heat_c = mix(mid_c, inner_c, 0.55);
    let ring_c = mix(inner_c, glow_c, 0.55);

    let d_vec = vec2<f32>((uv.x - center.x) * aspect, uv.y - center.y);
    let r = length(d_vec) + 1e-5;
    let theta = atan2(d_vec.y, d_vec.x);

    var open_e = clamp(t / 0.18, 0.0, 1.0);
    open_e = open_e * open_e * (3.0 - 2.0 * open_e);
    let vortex_t = max(0.0, (t - 0.08) / 0.84);
    let vortex_e = pow(vortex_t, 1.85);
    let collapse_t = max(0.0, (t - 0.78) / 0.22);
    let collapse_e = collapse_t * collapse_t;

    let bh_base = 0.016 + 0.115 * open_e + 0.215 * pow(vortex_t, 1.4);
    let r_bh = bh_base * (1.0 - 0.89 * collapse_e);
    let alpha_env = clamp(t / 0.12, 0.0, 1.0) * max(0.0, 1.0 - max(0.0, (t - 0.90) / 0.10));

    // Relativistic gravitational pull & spiral swirl
    let pull = (0.06 * open_e + 1.95 * vortex_e + 1.25 * collapse_e) * (0.55 + 0.45 * intensity);
    let lens_c = (0.025 + 0.075 * open_e) * intensity * 0.12;
    let r_src = r + pull * pow(r, 0.72) + lens_c / (r + 0.06);
    let swirl = (0.55 * open_e + 6.8 * vortex_e) * intensity;
    let theta_src = theta - swirl / (r + 0.11);

    let src_uv = vec2<f32>(
        cos(theta_src) * r_src / aspect + center.x,
        sin(theta_src) * r_src + center.y,
    );

    // Super-defined rounded-box SDF mask for the warping desktop frame (zero square corners)
    let frame_p = (src_uv - vec2<f32>(0.5, 0.5)) * vec2<f32>(aspect, 1.0);
    let frame_sd = sd_rounded_box(frame_p, vec2<f32>(0.495 * aspect, 0.495), 0.075 + 0.055 * open_e);
    let edge_alpha = aa_fill(frame_sd, px * 2.5);
    let rim_line = aa_stroke(frame_sd, px * 1.4, px * 1.2) * (1.0 - collapse_e) * 0.55;
    let desktop_fade = max(0.0, 1.0 - pow(max(0.0, (t - 0.72) / 0.22), 1.6));

    let clamped_uv = clamp(src_uv, vec2<f32>(0.0), vec2<f32>(1.0));
    let desktop_sample = textureSampleLevel(desktop_tex, desktop_samp, clamped_uv, 0.0).rgb;

    var col = starfield(uv, aspect, r, outer_c, star_c, time_s);

    // Heated edge around the event horizon
    let dist_bh = max(0.0, r - r_bh);
    let hd = dist_bh / max(0.02, 0.048 + 0.045 * (1.0 - collapse_e));
    let heat = (1.0 / (1.0 + hd * hd * 2.3)) * (0.40 + 0.72 * open_e) * (1.0 - 0.85 * collapse_e);
    let heated_desk = desktop_sample * (1.0 - 0.40 * heat) + heat_c * (0.58 * heat);
    col = mix(col, heated_desk, edge_alpha * desktop_fade);
    col += ring_c * rim_line * desktop_fade;

    // Tilted Gargantua coordinate frame
    let tilt = -0.18 + 0.06 * sin(t * PI);
    let rp = rot2(d_vec, tilt);

    // Crisp Einstein secondary gravitational lensing ring
    let einstein_r = r_bh * 1.24;
    let einstein_sd = r - einstein_r;
    let einstein_ring = aa_stroke(einstein_sd, max(px * 1.5, r_bh * 0.028), px * 1.8) * alpha_env;
    let einstein_mask = smoothstep(0.02, 0.20, abs(rp.y) / max(0.01, r));
    col += mix(mid_c, glow_c, 0.65) * einstein_ring * einstein_mask * 0.85;

    // Crisp high-contrast equatorial accretion disk with geometric Doppler bands
    let disk_r = length(vec2<f32>(rp.x, rp.y * 4.7));
    let disk_ang = atan2(rp.y * 4.7, rp.x);
    let disk_outer = max(0.055, r_bh * 3.05);
    let disk_inner = r_bh * 0.97;
    if disk_r < disk_outer && disk_r > disk_inner * 0.85 {
        let u_d = clamp((disk_r - disk_inner) / max(0.02, disk_outer - disk_inner), 0.0, 1.0);
        let radial = smoothstep(0.0, 0.09, u_d) * pow(max(0.0, 1.0 - u_d), 1.55);
        let swirl_ang = disk_ang + 3.0 / (u_d + 0.22) - time_s * (1.8 + 1.4 * intensity);
        let bands = 0.55 + 0.45 * sin(u_d * 26.0 - time_s * 3.0 + sin(swirl_ang * 2.0) * 0.7);
        let streak = mix(bands, fbm(vec2<f32>(cos(swirl_ang) * 2.2 + u_d * 5.0, sin(swirl_ang) * 2.2)), 0.38);
        let doppler = 0.76 + 0.42 * clamp(-rp.x / max(0.04, disk_outer * 0.45), -1.0, 1.0);
        let plasma = mix(outer_c, mix(mid_c, glow_c, pow(max(0.0, 1.0 - u_d), 1.5)), clamp(streak * 1.15, 0.0, 1.0));
        let belt_front = smoothstep(-0.008, 0.010, rp.y);
        col += plasma * radial * (0.45 + 0.85 * streak) * doppler * alpha_env * mix(0.9, 1.32, belt_front);
    }

    // Crisp anti-aliased pinpoint orbital sparks (replacing blocky grid cells)
    let spark_coord = vec2<f32>((theta + 4.4 * pow(max(0.0, t), 1.15) + 7.2 * r) * 4.5, r * 22.0 - t * 11.0);
    let sp_id = floor(spark_coord);
    let sp_f = fract(spark_coord) - 0.5;
    let sp_h = hash21(sp_id);
    if sp_h > 0.945 && r > r_bh * 1.02 {
        let j = vec2<f32>(hash21(sp_id + 1.9), hash21(sp_id + 5.3)) - 0.5;
        let d_sp = length(sp_f - j * 0.52);
        let spark_dot = aa_fill(d_sp - (0.06 + 0.06 * (sp_h - 0.945) / 0.055), 0.045) * alpha_env;
        col += mix(inner_c, glow_c, sp_h) * spark_dot * 0.95;
    }

    // Razor-sharp pitch-black event horizon shadow behind the foreground plasma belt
    let front_belt_y = smoothstep(max(0.012, r_bh * 0.14), max(0.004, r_bh * 0.03), abs(rp.y));
    let front_belt_x = smoothstep(disk_outer * 0.90, r_bh * 0.82, abs(rp.x));
    let front_belt = front_belt_y * front_belt_x;
    let shadow_mask = smoothstep(r_bh - px * 2.0, r_bh + px * 2.5, r);
    col *= mix(shadow_mask, 1.0, clamp(front_belt * 1.15, 0.0, 1.0));

    // Razor-sharp photon ring hugging the event horizon
    let photon_sharp = aa_stroke(r - r_bh * 1.015, max(px * 1.8, 0.0038 * (1.0 - 0.45 * collapse_e)), px * 1.5);
    let photon_halo = exp(-pow((r - r_bh * 1.02) / max(0.010, 0.020 * (1.0 - 0.5 * collapse_e)), 2.0) * 2.8);
    col += ring_c * (photon_sharp * 1.25 + photon_halo * 0.42) * alpha_env;

    // Crisp foreground equatorial plasma core line crossing the black shadow
    let core_line_sd = sd_segment(rp, vec2<f32>(-disk_outer * 0.78, 0.0), vec2<f32>(disk_outer * 0.78, 0.0));
    let core_line = aa_stroke(core_line_sd, max(px * 1.6, r_bh * 0.032), px * 2.0)
        * smoothstep(disk_outer * 0.80, r_bh * 0.35, abs(rp.x));
    col += mix(inner_c, glow_c, 0.82) * core_line * alpha_env * 1.15;

    // Clean implosion starburst flash near t = 0.90
    if t > 0.82 && t < 0.985 {
        let flash = pow(max(0.0, sin(((t - 0.82) / 0.165) * PI)), 1.9);
        let fd = r / max(0.04, 0.22 + 0.30 * flash);
        let f_glow = exp(-fd * fd * 4.5) * flash;
        col += mix(inner_c, vec3<f32>(1.0), clamp(f_glow * 1.2, 0.0, 1.0)) * f_glow * 1.45;
    }

    let end_fade = 1.0 - pow(max(0.0, (t - 0.90) / 0.09), 1.4);
    return max(vec3<f32>(0.0), col * end_fade);
}

fn render_crt(uv: vec2<f32>, t: f32) -> vec3<f32> {
    if t >= 0.99 {
        return vec3<f32>(0.0);
    }
    let px = px_size();
    let aspect = u.params0.x / max(1.0, u.params0.y);
    let glow_tint = pal_col(vec3<f32>(0.55, 0.90, 1.0));
    let bezel_tint = pal_col(vec3<f32>(0.24, 0.34, 0.42));

    // Authentic CRT tube barrel curvature
    let p = uv - 0.5;
    let barrel = 1.0 + dot(p, p) * (0.06 + 0.22 * t);
    let cuv = p * barrel + 0.5;

    if t < 0.44 {
        let phase = t / 0.44;
        let ease = phase * phase;
        let scale_y = max(0.012, 1.0 - 0.988 * ease);
        let scale_x = 1.0 + 0.03 * ease;
        let q = vec2<f32>((uv.x - 0.5) * aspect, uv.y - 0.5);
        let box_b = vec2<f32>(0.485 * aspect * scale_x, 0.485 * scale_y);
        let rad = min(0.075 + 0.03 * phase, min(box_b.x, box_b.y));
        let sd = sd_rounded_box(q, box_b, rad);
        let mask = aa_fill(sd, px * 1.6);
        let rim = aa_stroke(sd, px * 1.8, px * 1.4) * (0.5 + 0.5 * (1.0 - phase));

        let suv = vec2<f32>((cuv.x - 0.5) / scale_x + 0.5, (cuv.y - 0.5) / scale_y + 0.5);
        let desk = textureSampleLevel(desktop_tex, desktop_samp, clamp(suv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb;

        // Fine pixel-aligned scanlines + subtle RGB phosphor aperture grille
        let scan = 0.78 + 0.22 * sin(uv.y * u.params0.y * 1.57);
        let grille_x = fract(uv.x * u.params0.x * 0.333);
        let grille = mix(
            vec3<f32>(1.0),
            vec3<f32>(
                0.85 + 0.30 * select(0.0, 1.0, grille_x < 0.33),
                0.85 + 0.30 * select(0.0, 1.0, grille_x >= 0.33 && grille_x < 0.66),
                0.85 + 0.30 * select(0.0, 1.0, grille_x >= 0.66),
            ),
            0.22,
        );

        // Subtle curved top-left glass reflection rim
        let refl = smoothstep(0.08, 0.0, abs(sd + 0.015)) * smoothstep(0.25, -0.35, q.x + q.y) * 0.14 * (1.0 - phase);
        let tube_col = (desk * grille + glow_tint * (0.78 * pow(phase, 1.45))) * scan + vec3<f32>(refl);
        return tube_col * mask + mix(bezel_tint, glow_tint, phase * 0.7) * rim;
    } else if t < 0.78 {
        let phase = (t - 0.44) / 0.34;
        let ease = phase * phase;
        let half_w = max(0.008, 0.49 * aspect * (1.0 - 0.985 * ease));
        let q = vec2<f32>((uv.x - 0.5) * aspect, uv.y - 0.5);
        let seg_sd = sd_segment(q, vec2<f32>(-half_w, 0.0), vec2<f32>(half_w, 0.0));
        let core_w = max(px * 2.2, 0.006 * (1.0 - 0.45 * ease));
        let core = aa_fill(seg_sd - core_w, px * 1.8);
        let halo = exp(-pow(seg_sd / (core_w * 3.4), 2.0));
        return vec3<f32>(1.0) * core * 1.25 + glow_tint * halo * 0.75;
    } else {
        let phase = (t - 0.78) / 0.21;
        let fade = pow(max(0.0, 1.0 - clamp(phase, 0.0, 1.0)), 2.0);
        let d = length(vec2<f32>((uv.x - 0.5) * aspect, uv.y - 0.5));
        let rad = max(px * 3.0, 0.032 * (1.0 - 0.65 * clamp(phase, 0.0, 1.0)));
        let dot_core = aa_fill(d - rad * 0.45, px * 2.0) * fade;
        let dot_glow = exp(-pow(d / (rad * 2.4), 2.0) * 2.0) * fade;
        return vec3<f32>(1.0) * dot_core * 1.35 + glow_tint * dot_glow * 0.95;
    }
}

// Razor-sharp anti-aliased vector katakana / circuit glyph rendered via rounded sd_segment strokes
fn matrix_vector_glyph(local: vec2<f32>, gid: u32, px: f32) -> f32 {
    let p = (local - 0.5) * vec2<f32>(0.9, 1.0);
    let sw = max(px * 2.2, 0.055);
    var d = 10.0;
    let g = gid & 7u;

    if g == 0u {
        d = min(d, sd_segment(p, vec2<f32>(-0.24, -0.32), vec2<f32>(0.24, -0.32)));
        d = min(d, sd_segment(p, vec2<f32>(0.0, -0.32), vec2<f32>(0.0, 0.34)));
        d = min(d, sd_segment(p, vec2<f32>(-0.18, 0.10), vec2<f32>(0.22, -0.05)));
    } else if g == 1u {
        d = min(d, sd_segment(p, vec2<f32>(-0.22, -0.30), vec2<f32>(0.22, -0.30)));
        d = min(d, sd_segment(p, vec2<f32>(-0.22, -0.30), vec2<f32>(-0.22, 0.32)));
        d = min(d, sd_segment(p, vec2<f32>(0.22, -0.30), vec2<f32>(0.22, 0.32)));
        d = min(d, sd_segment(p, vec2<f32>(-0.22, 0.0), vec2<f32>(0.22, 0.0)));
    } else if g == 2u {
        d = min(d, sd_segment(p, vec2<f32>(-0.22, -0.34), vec2<f32>(-0.22, 0.34)));
        d = min(d, sd_segment(p, vec2<f32>(-0.22, -0.10), vec2<f32>(0.22, -0.30)));
        d = min(d, sd_segment(p, vec2<f32>(-0.22, 0.10), vec2<f32>(0.22, 0.30)));
    } else if g == 3u {
        d = min(d, sd_segment(p, vec2<f32>(-0.24, -0.30), vec2<f32>(0.24, -0.30)));
        d = min(d, sd_segment(p, vec2<f32>(0.24, -0.30), vec2<f32>(-0.16, 0.32)));
        d = min(d, sd_segment(p, vec2<f32>(-0.12, 0.02), vec2<f32>(0.22, 0.28)));
    } else if g == 4u {
        d = min(d, sd_segment(p, vec2<f32>(-0.18, -0.32), vec2<f32>(0.18, -0.32)));
        d = min(d, sd_segment(p, vec2<f32>(-0.18, 0.32), vec2<f32>(0.18, 0.32)));
        d = min(d, sd_segment(p, vec2<f32>(0.0, -0.32), vec2<f32>(0.0, 0.32)));
    } else if g == 5u {
        d = min(d, sd_segment(p, vec2<f32>(-0.22, -0.26), vec2<f32>(0.22, -0.26)));
        d = min(d, sd_segment(p, vec2<f32>(-0.22, 0.0), vec2<f32>(0.18, 0.0)));
        d = min(d, sd_segment(p, vec2<f32>(0.22, -0.26), vec2<f32>(0.22, 0.26)));
        d = min(d, sd_segment(p, vec2<f32>(-0.16, 0.28), vec2<f32>(0.22, 0.26)));
    } else if g == 6u {
        d = min(d, sd_segment(p, vec2<f32>(0.0, -0.34), vec2<f32>(-0.24, 0.22)));
        d = min(d, sd_segment(p, vec2<f32>(0.0, -0.34), vec2<f32>(0.24, 0.22)));
        d = min(d, sd_segment(p, vec2<f32>(-0.18, 0.08), vec2<f32>(0.18, 0.08)));
    } else {
        d = min(d, sd_segment(p, vec2<f32>(-0.20, -0.30), vec2<f32>(0.20, 0.30)));
        d = min(d, sd_segment(p, vec2<f32>(0.20, -0.30), vec2<f32>(-0.20, 0.30)));
        d = min(d, sd_segment(p, vec2<f32>(-0.24, 0.0), vec2<f32>(0.24, 0.0)));
    }
    return aa_fill(d - sw, 0.04);
}

fn render_matrix(uv: vec2<f32>, t: f32) -> vec3<f32> {
    if t >= 0.99 {
        return vec3<f32>(0.0);
    }
    let px = px_size();
    let aspect = u.params0.x / max(1.0, u.params0.y);
    let q = vec2<f32>((uv.x - 0.5) * aspect, uv.y - 0.5);
    let frame_sd = sd_rounded_box(q, vec2<f32>(0.49 * aspect, 0.49), 0.06);
    let frame_mask = aa_fill(frame_sd, px * 1.8);

    let desk = textureSampleLevel(desktop_tex, desktop_samp, uv, 0.0).rgb;
    let desk_alpha = max(0.0, 1.0 - t * 1.25);
    let tint_bg = pal_col(vec3<f32>(0.0, 0.022, 0.010));
    var col = mix(tint_bg, desk * 0.62, desk_alpha);

    let cols = 64.0;
    let rows = 36.0;
    let cell = vec2<f32>(uv.x * cols, uv.y * rows);
    let col_id = floor(cell.x);
    let row_id = floor(cell.y);
    let local = fract(cell);

    let speed = 0.78 + hash21(vec2<f32>(col_id, 1.7)) * 0.92;
    let delay = hash21(vec2<f32>(col_id, 9.3)) * 0.30;
    let head = max(0.0, (t - delay) * speed) * (rows + 16.0);
    let dist_behind = head - row_id;

    let end_fade = max(0.0, 1.0 - max(0.0, (t - 0.84) / 0.15));
    let green_col = pal_col(vec3<f32>(0.10, 0.90, 0.36));
    let head_col = pal_col(vec3<f32>(0.90, 1.0, 0.93));

    if dist_behind >= 0.0 && dist_behind < 14.0 {
        let gid = u32(hash21(vec2<f32>(col_id, row_id)) * 127.0 + floor(t * 14.0));
        let lit = matrix_vector_glyph(local, gid, px * rows * 0.5);
        let trail = pow(max(0.0, 1.0 - dist_behind / 14.0), 1.35);
        let is_head = select(0.0, 1.0, dist_behind < 1.0);
        let glyph_c = mix(green_col * trail * 1.15, head_col * 1.32, is_head);
        col += glyph_c * lit * end_fade;
    }

    let rim = aa_stroke(frame_sd, px * 1.5, px * 1.4) * end_fade * 0.5;
    col = col * frame_mask + green_col * rim;
    return max(vec3<f32>(0.0), col * end_fade);
}

fn render_glitch(uv: vec2<f32>, t: f32) -> vec3<f32> {
    if t >= 0.99 {
        return vec3<f32>(0.0);
    }
    let px = px_size();
    let aspect = u.params0.x / max(1.0, u.params0.y);
    let step_t = floor(t * 36.0);
    var suv = uv;

    // Sharp horizontal tear slices with rounded accent bars
    let slice_band = floor(uv.y * 24.0);
    let band_local_y = fract(uv.y * 24.0) - 0.5;
    let tear_rnd = hash21(vec2<f32>(slice_band, step_t));
    var sync_bar = 0.0;
    let cyan_c = pal_col(vec3<f32>(0.06, 0.88, 1.0));
    let mag_c = pal_col(vec3<f32>(1.0, 0.16, 0.58));

    if tear_rnd > (0.72 - 0.36 * t) {
        let dx = (hash21(vec2<f32>(step_t, slice_band)) - 0.5) * (0.12 + 0.20 * t);
        suv.x = fract(suv.x + dx);
        if tear_rnd > (0.93 - 0.24 * t) {
            return vec3<f32>(0.0);
        }
        let bar_w = 0.18 + 0.32 * hash21(vec2<f32>(slice_band, step_t + 3.0));
        let bar_cx = hash21(vec2<f32>(step_t + 9.0, slice_band)) * 0.7 - 0.35;
        let bar_sd = sd_rounded_box(
            vec2<f32>(uv.x - 0.5 - bar_cx, band_local_y * 0.042),
            vec2<f32>(bar_w, 0.008),
            0.007,
        );
        sync_bar = aa_fill(bar_sd, px * 1.5);
    }

    // Crisp chromatic RGB split
    let shift = 0.005 + 0.055 * pow(t, 1.55);
    let r = textureSampleLevel(desktop_tex, desktop_samp, clamp(vec2<f32>(suv.x + shift, suv.y), vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).r;
    let g = textureSampleLevel(desktop_tex, desktop_samp, clamp(suv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).g;
    let b = textureSampleLevel(desktop_tex, desktop_samp, clamp(vec2<f32>(suv.x - shift, suv.y), vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).b;
    var col = vec3<f32>(r, g, b);

    // Thin razor-sharp cyber sync lines
    let accent_mix = select(cyan_c, mag_c, tear_rnd > 0.85);
    col += accent_mix * sync_bar * 0.52 * (1.0 - t * 0.8);

    // Crisp horizontal scanlines + smooth rounded viewport wipe
    let scan = 0.86 + 0.14 * sin(uv.y * u.params0.y * 1.15);
    let q = vec2<f32>((uv.x - 0.5) * aspect, uv.y - 0.5);
    let wipe_y = max(0.015, 0.495 * (1.0 - pow(max(0.0, (t - 0.55) / 0.44), 1.8)));
    let frame_sd = sd_rounded_box(q, vec2<f32>(0.495 * aspect, wipe_y), min(0.065, wipe_y));
    let mask = aa_fill(frame_sd, px * 1.8);
    let rim = aa_stroke(frame_sd, px * 1.6, px * 1.4) * smoothstep(0.05, 0.35, t);
    let fade = max(0.0, 1.0 - pow(max(0.0, (t - 0.78) / 0.21), 1.35));

    col = col * scan * mask + mix(cyan_c, mag_c, 0.5) * rim * 0.9;
    return max(vec3<f32>(0.0), col * fade);
}

fn render_supernova(uv: vec2<f32>, t: f32) -> vec3<f32> {
    if t >= 0.99 {
        return vec3<f32>(0.0);
    }

    let px = px_size();
    let aspect = u.params0.x / max(1.0, u.params0.y);
    let center = clamp(u.params0.zw, vec2<f32>(0.15), vec2<f32>(0.85));
    let intensity = clamp(u.params1.y, 0.5, 2.0);
    let time_s = u.params1.w;

    let d_vec = vec2<f32>((uv.x - center.x) * aspect, uv.y - center.y);
    let r = length(d_vec) + 1e-5;
    let dir = d_vec / r;
    let theta = atan2(d_vec.y, d_vec.x);

    let c_white = vec3<f32>(1.0, 0.99, 0.96);
    let c_cyan = pal_col(vec3<f32>(0.06, 0.92, 1.0));
    let c_magenta = pal_col(vec3<f32>(1.0, 0.30, 0.62));
    let c_gold = pal_col(vec3<f32>(1.0, 0.76, 0.28));

    var col = starfield(uv, aspect, r, c_magenta * 0.4, c_cyan, time_s);

    if t < 0.38 {
        // Phase 1: Crisp rounded frame compression into precision optical star core
        let u1 = t / 0.38;
        let squeeze = pow(u1, 2.2) * (0.52 + 0.32 * intensity);
        let src_r = r * (1.0 + squeeze * 1.40 / (r + 0.35));
        let src_uv = center + vec2<f32>(dir.x * src_r / aspect, dir.y * src_r);
        let fp = (src_uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0);
        let f_sd = sd_rounded_box(fp, vec2<f32>(0.49 * aspect, 0.49), 0.065 + 0.06 * u1);
        let in_b = aa_fill(f_sd, px * 2.5);
        let desk = textureSampleLevel(desktop_tex, desktop_samp, clamp(src_uv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb;
        col = mix(col, desk * (1.0 - 0.50 * u1), in_b);
        col += c_cyan * aa_stroke(f_sd, px * 1.5, px * 1.5) * 0.65;

        // Crisp 4-point optical diffraction spikes + core sphere
        let sp_h = aa_stroke(sd_segment(d_vec, vec2<f32>(-0.22 * u1, 0.0), vec2<f32>(0.22 * u1, 0.0)), px * 1.4, px * 2.0);
        let sp_v = aa_stroke(sd_segment(d_vec, vec2<f32>(0.0, -0.22 * u1), vec2<f32>(0.0, 0.22 * u1)), px * 1.4, px * 2.0);
        let core_r = mix(0.14, 0.028, u1);
        let core_disc = aa_fill(r - core_r * 0.55, px * 2.5) * (0.35 + 1.15 * u1);
        let core_halo = exp(-pow(r / core_r, 2.0) * 3.0) * (0.25 + 1.4 * pow(u1, 2.2));
        col += c_white * (core_disc + (sp_h + sp_v) * 0.9 * u1) + mix(c_cyan, c_white, clamp(core_halo, 0.0, 1.0)) * core_halo;
    } else if t < 0.78 {
        // Phase 2: Twin razor-sharp geometric shockwave rings + optical diffraction star
        let u2 = (t - 0.38) / 0.40;
        let shock_r = pow(u2, 0.72) * 1.22;
        let shock_r2 = shock_r * 0.78;
        let refract = exp(-pow((r - shock_r) / 0.06, 2.0)) * 0.048 * intensity;
        let uv_r = clamp(uv - vec2<f32>(dir.x * refract * 1.3 / aspect, dir.y * refract * 1.3), vec2<f32>(0.0), vec2<f32>(1.0));
        let uv_g = clamp(uv - vec2<f32>(dir.x * refract / aspect, dir.y * refract), vec2<f32>(0.0), vec2<f32>(1.0));
        let uv_b = clamp(uv - vec2<f32>(dir.x * refract * 0.7 / aspect, dir.y * refract * 0.7), vec2<f32>(0.0), vec2<f32>(1.0));
        let desk_refr = vec3<f32>(
            textureSampleLevel(desktop_tex, desktop_samp, uv_r, 0.0).r,
            textureSampleLevel(desktop_tex, desktop_samp, uv_g, 0.0).g,
            textureSampleLevel(desktop_tex, desktop_samp, uv_b, 0.0).b,
        );
        let desk_left = smoothstep(shock_r - 0.04, shock_r + 0.12, r) * (1.0 - 0.75 * u2);
        col = mix(col, desk_refr, desk_left);

        // Twin anti-aliased shockwave rings
        let ring1 = aa_stroke(r - shock_r, max(px * 2.5, 0.011 * (1.0 - 0.55 * u2)), px * 2.5);
        let ring2 = aa_stroke(r - shock_r2, max(px * 1.6, 0.0045), px * 2.0);
        let glow1 = exp(-pow((r - shock_r) / 0.065, 2.0)) * (1.0 - 0.65 * u2);
        col += mix(c_cyan, c_white, 0.55) * ring1 * (1.4 - 0.6 * u2);
        col += c_magenta * ring2 * (1.0 - u2) * 0.9;
        col += mix(c_magenta, c_cyan, 0.5) * glow1 * 0.72;

        // Crisp 8-point diffraction spikes
        let ray_len = 0.42 * (1.0 - 0.45 * u2);
        let rp45 = rot2(d_vec, 0.785398);
        let spike_a = aa_stroke(sd_segment(d_vec, vec2<f32>(-ray_len, 0.0), vec2<f32>(ray_len, 0.0)), px * 1.5, px * 2.0)
            + aa_stroke(sd_segment(d_vec, vec2<f32>(0.0, -ray_len), vec2<f32>(0.0, ray_len)), px * 1.5, px * 2.0);
        let spike_b = aa_stroke(sd_segment(rp45, vec2<f32>(-ray_len * 0.62, 0.0), vec2<f32>(ray_len * 0.62, 0.0)), px * 1.2, px * 1.8)
            + aa_stroke(sd_segment(rp45, vec2<f32>(0.0, -ray_len * 0.62), vec2<f32>(0.0, ray_len * 0.62)), px * 1.2, px * 1.8);
        col += mix(c_gold, c_white, 0.65) * (spike_a + spike_b * 0.65) * (1.0 - u2) * 0.75;

        let flash = exp(-u2 * 9.5) * exp(-r * 1.8);
        col += c_white * flash * 1.65;
    } else {
        // Phase 3: Crisp circular pinpoint embers fading smoothly to black
        let u3 = (t - 0.78) / 0.21;
        let fade = pow(max(0.0, 1.0 - clamp(u3, 0.0, 1.0)), 1.6);
        let ring_fade = aa_stroke(r - (0.35 + 0.35 * u3), px * 1.5, px * 2.0) * fade * 0.45;
        col += c_cyan * ring_fade;

        let p = vec2<f32>(theta * 10.0, r * 18.0 - u3 * 4.5);
        let pid = floor(p);
        let pf = fract(p) - 0.5;
        let h = hash21(pid);
        if h > 0.88 {
            let j = vec2<f32>(hash21(pid + 2.1), hash21(pid + 6.4)) - 0.5;
            let dot_sd = length(pf - j * 0.45) - (0.07 + 0.05 * (h - 0.88) / 0.12);
            let e_dot = aa_fill(dot_sd, 0.05) * fade;
            col += mix(c_gold, c_white, h) * e_dot * 1.25;
        }
        col *= fade;
    }

    let end_fade = 1.0 - pow(max(0.0, (t - 0.90) / 0.09), 1.4);
    return max(vec3<f32>(0.0), col * end_fade);
}

// Effect 5: Minimalist Optical 8-Blade Iris Shutter + Squircle Frame + Power Emblem
fn render_minimal_iris(uv: vec2<f32>, t: f32) -> vec3<f32> {
    if t >= 0.99 {
        return vec3<f32>(0.0);
    }
    let px = px_size();
    let aspect = u.params0.x / max(1.0, u.params0.y);
    let q = vec2<f32>((uv.x - 0.5) * aspect, uv.y - 0.5);
    let r = length(q);
    let base_bg = pal_col(vec3<f32>(0.018, 0.020, 0.026));
    let rim_col = pal_col(vec3<f32>(0.88, 0.92, 0.96));
    let blade_col = pal_col(vec3<f32>(0.065, 0.072, 0.090));
    let blade_alt = pal_col(vec3<f32>(0.088, 0.096, 0.118));
    let blade_hi = pal_col(vec3<f32>(0.52, 0.58, 0.68));
    let accent_c = pal_col(u.inner_col.xyz);

    var col = base_bg;

    // Phase 1 & background: desktop shrinks cleanly inside a crisp rounded squircle card
    let p1 = clamp(t / 0.32, 0.0, 1.0);
    let p1_e = 1.0 - pow(1.0 - p1, 3.0);
    let card_scale = mix(1.0, 0.84, p1_e);
    let card_half = vec2<f32>(0.495 * aspect * card_scale, 0.495 * card_scale);
    let card_r = mix(0.018, 0.095, p1_e);
    let card_sd = sd_rounded_box(q, card_half, card_r);
    let card_mask = aa_fill(card_sd, px * 1.5);

    let desk_uv = vec2<f32>((uv.x - 0.5) / card_scale + 0.5, (uv.y - 0.5) / card_scale + 0.5);
    let desk = textureSampleLevel(desktop_tex, desktop_samp, clamp(desk_uv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb;
    let dim = 1.0 - 0.32 * p1_e;
    col = mix(col, desk * dim, card_mask);

    // Subtle crisp border around the rounded desktop card
    let card_rim = aa_stroke(card_sd, px * 1.5, px * 1.2) * (1.0 - clamp((t - 0.72) / 0.14, 0.0, 1.0));
    col += rim_col * card_rim * 0.52;

    // Phase 2 (0.24..0.80): Precision 8-blade mechanical optical iris shutter
    let iris_t = clamp((t - 0.24) / 0.54, 0.0, 1.0);
    if iris_t > 0.001 {
        let iris_e = iris_t * iris_t * (3.0 - 2.0 * iris_t);
        let max_ap = length(vec2<f32>(0.52 * aspect, 0.52));
        let ap_r = mix(max_ap, 0.0, iris_e);
        let rot_twist = iris_e * 0.68;

        // Octagonal curved blade aperture
        var min_blade_sd = 10.0;
        var blade_edge = 0.0;
        var blade_shade = 0.0;
        let blade_count = 8;
        let step_a = TAU / f32(blade_count);

        for (var i = 0; i < blade_count; i = i + 1) {
            let ang = f32(i) * step_a + rot_twist;
            let n = vec2<f32>(cos(ang), sin(ang));
            let t_dir = vec2<f32>(-n.y, n.x);
            // Straight-plus-subtle-curve edge for authentic camera aperture blades
            let d_plane = dot(q, n) - ap_r + 0.008 * sin(dot(q, t_dir) * 8.0);
            let sd_this = -d_plane;
            if sd_this < min_blade_sd {
                min_blade_sd = sd_this;
            }
            // Crisp blade seam highlight extending outward from each vertex
            let seam_a = ang + step_a * 0.5;
            let s_dir = vec2<f32>(cos(seam_a), sin(seam_a));
            let seam_start = n * ap_r + t_dir * (ap_r * 0.4142);
            let seam_end = seam_start + s_dir * 0.9;
            let seam_sd = sd_segment(q, seam_start, seam_end);
            blade_edge = max(blade_edge, aa_stroke(seam_sd, px * 1.1, px * 1.1) * select(0.0, 1.0, dot(q, n) > ap_r - 0.002));
            if dot(q, n) > ap_r {
                blade_shade = f32(i & 1);
            }
        }

        let in_blade = aa_fill(min_blade_sd, px * 1.6);
        let mat_col = mix(blade_col, blade_alt, blade_shade);
        let radial_sheen = 0.85 + 0.15 * cos(atan2(q.y, q.x) * 2.0 - 0.8);
        col = mix(col, mat_col * radial_sheen, in_blade);
        col += blade_hi * blade_edge * in_blade * 0.55;

        // Crisp aperture edge ring highlight
        let ap_rim = aa_stroke(min_blade_sd, px * 1.5, px * 1.2) * (1.0 - smoothstep(0.92, 1.0, iris_t));
        col += mix(rim_col, accent_c, 0.25) * ap_rim * 0.78;

        // Delicate calibration tick ring outside the aperture
        let tick_r = 0.34;
        let tick_ang = atan2(q.y, q.x);
        let tick_cell = fract((tick_ang / TAU) * 32.0 + 0.5) - 0.5;
        let tick_line = aa_fill(abs(tick_cell) - 0.035, 0.015)
            * aa_fill(abs(r - tick_r) - 0.012, px * 1.2)
            * smoothstep(0.20, 0.45, iris_t)
            * (1.0 - smoothstep(0.76, 0.90, t));
        col += blade_hi * tick_line * 0.55;
    }

    // Phase 3 (0.74..0.99): Minimalist crisp rounded Power emblem contracting to zero
    let sym_in = smoothstep(0.72, 0.82, t);
    let sym_out = 1.0 - smoothstep(0.88, 0.985, t);
    let sym_alpha = sym_in * sym_out;
    if sym_alpha > 0.001 {
        let sym_scale = mix(1.12, 0.65, smoothstep(0.78, 0.98, t));
        let pr = 0.072 * sym_scale;
        let ang = atan2(q.y, q.x);
        // Open top gap around -PI/2
        let gap = smoothstep(0.58, 0.70, abs(ang + 1.5707963));
        let ring = aa_stroke(r - pr, px * 2.4 * sym_scale, px * 1.4) * gap;
        let stem = aa_fill(
            sd_segment(q, vec2<f32>(0.0, -pr * 1.25), vec2<f32>(0.0, -pr * 0.08)) - px * 2.4 * sym_scale,
            px * 1.4,
        );
        col += rim_col * clamp(ring + stem, 0.0, 1.0) * sym_alpha;
    }

    let end_fade = 1.0 - pow(max(0.0, (t - 0.90) / 0.09), 1.45);
    return max(vec3<f32>(0.0), col * end_fade);
}

// Effect 6: Retro 1980s Arcade Vector Horizon (rounded arcade card + perspective grid + sliced sun)
fn render_retro_arcade(uv: vec2<f32>, t: f32) -> vec3<f32> {
    if t >= 0.99 {
        return vec3<f32>(0.0);
    }
    let px = px_size();
    let aspect = u.params0.x / max(1.0, u.params0.y);
    let q = vec2<f32>((uv.x - 0.5) * aspect, uv.y - 0.5);
    let horizon_y = 0.04;

    let c_bg_top = pal_col(vec3<f32>(0.025, 0.020, 0.072));
    let c_bg_hor = pal_col(vec3<f32>(0.11, 0.032, 0.14));
    let c_cyan = pal_col(vec3<f32>(0.10, 0.88, 0.96));
    let c_pink = pal_col(vec3<f32>(0.98, 0.28, 0.62));
    let c_amber = pal_col(vec3<f32>(1.0, 0.78, 0.20));
    let c_white = vec3<f32>(0.96, 0.99, 1.0);

    let sky_t = clamp((horizon_y - q.y) / 0.55, 0.0, 1.0);
    var col = mix(c_bg_hor, c_bg_top, sky_t);

    // Crisp retro vector horizon fade
    let scene_fade = 1.0 - smoothstep(0.76, 0.90, t);

    // Razor-sharp sliced geometric retro sunset disc behind horizon
    let sun_in = smoothstep(0.10, 0.34, t);
    if q.y < horizon_y + 0.002 && sun_in > 0.01 {
        let sun_r = 0.215 * mix(0.85, 1.0, sun_in);
        let sun_c = vec2<f32>(0.0, horizon_y - 0.045);
        let sun_sd = length(q - sun_c) - sun_r;
        let sun_mask = aa_fill(sun_sd, px * 1.6);
        if sun_mask > 0.001 {
            let sun_v = clamp((q.y - (sun_c.y - sun_r)) / (2.0 * sun_r), 0.0, 1.0);
            var stripe = 1.0;
            if sun_v > 0.42 {
                let band_u = fract((sun_v - 0.42) * 12.0);
                let cut_w = mix(0.10, 0.48, (sun_v - 0.42) / 0.58);
                stripe = smoothstep(cut_w, cut_w + 0.06, band_u);
            }
            let sun_col = mix(c_amber, c_pink, pow(sun_v, 1.15));
            col = mix(col, sun_col, sun_mask * stripe * sun_in * scene_fade);
        }
    }

    // Crisp geometric mountain ridge line along horizon
    let mx = q.x * 2.2;
    let ridge_h = (0.04 + 0.055 * abs(sin(mx * 1.7 + 0.4)) + 0.032 * abs(cos(mx * 3.1))) * smoothstep(0.10, 0.65, abs(q.x));
    let ridge_y = horizon_y - ridge_h;
    if q.y > ridge_y && q.y < horizon_y {
        col = mix(col, pal_col(vec3<f32>(0.03, 0.02, 0.06)), scene_fade);
    }
    let ridge_line = aa_stroke(q.y - ridge_y, px * 1.4, px * 1.3) * sun_in * scene_fade;
    col += c_pink * ridge_line * 0.9;

    // Analytically anti-aliased 3D perspective vector floor grid
    if q.y >= horizon_y {
        let dy = max(0.006, q.y - horizon_y);
        let z = 0.24 / dy;
        let gx = q.x * z * 1.45;
        let gz = z + t * 9.5;
        let fx = abs(fract(gx) - 0.5);
        let fz = abs(fract(gz) - 0.5);
        let lx = smoothstep(0.038 * (1.0 + dy * 2.2), 0.006, 0.5 - fx);
        let lz = smoothstep(0.045, 0.006, 0.5 - fz);
        let grid_mask = max(lx, lz) * smoothstep(0.0, 0.06, dy) * smoothstep(0.05, 0.28, t) * scene_fade;
        let floor_bg = pal_col(vec3<f32>(0.018, 0.012, 0.048));
        col = mix(col, floor_bg, smoothstep(0.05, 0.25, t) * scene_fade);
        col += mix(c_pink, c_cyan, smoothstep(0.04, 0.35, dy)) * grid_mask * 0.95;
    }

    // Crisp horizon laser line
    let hor_line = aa_stroke(q.y - horizon_y, px * 1.6, px * 1.5) * smoothstep(0.06, 0.26, t) * scene_fade;
    col += c_cyan * hor_line * 1.1;

    // Super-defined rounded 1980s arcade screen card receding smoothly to the horizon
    if t < 0.78 {
        let ct = clamp(t / 0.78, 0.0, 1.0);
        let scale = pow(max(0.001, 1.0 - ct), 1.35);
        let card_cy = mix(0.0, horizon_y, pow(ct, 1.2));
        let cp = q - vec2<f32>(0.0, card_cy);
        let card_b = vec2<f32>(0.495 * aspect * scale, 0.495 * scale);
        let card_r = min(mix(0.025, 0.095, smoothstep(0.0, 0.30, ct)), min(card_b.x, card_b.y));
        let card_sd = sd_rounded_box(cp, card_b, card_r);
        let card_mask = aa_fill(card_sd, px * 1.8);
        let desk_uv = vec2<f32>(cp.x / (max(0.01, aspect * scale)) + 0.5, cp.y / max(0.01, scale) + 0.5);
        let desk = textureSampleLevel(desktop_tex, desktop_samp, clamp(desk_uv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb;
        let scan = 0.84 + 0.16 * sin(uv.y * u.params0.y * 1.35);
        col = mix(col, desk * scan * (1.0 - 0.3 * ct), card_mask);

        // Crisp double vector bezel around the rounded card
        let rim_outer = aa_stroke(card_sd, px * 2.1, px * 1.4);
        let rim_inner = aa_stroke(card_sd + 0.010 * scale, px * 1.0, px * 1.1) * step(0.08, scale);
        col += c_cyan * rim_outer * 1.1 + c_pink * rim_inner * 0.75;
    }

    // Phase 3 (0.76..0.99): Horizon contracts into crisp rounded-cap vector beam -> pinpoint
    if t >= 0.76 {
        let u3 = clamp((t - 0.76) / 0.23, 0.0, 1.0);
        let half_w = max(0.002, 0.49 * aspect * (1.0 - pow(u3, 1.35)));
        let seg_sd = sd_segment(q, vec2<f32>(-half_w, horizon_y), vec2<f32>(half_w, horizon_y));
        let beam_w = max(px * 2.0, 0.007 * (1.0 - 0.65 * u3));
        let beam_core = aa_fill(seg_sd - beam_w, px * 1.6);
        let beam_halo = exp(-pow(seg_sd / (beam_w * 3.0), 2.0));
        let fade = 1.0 - pow(max(0.0, (u3 - 0.65) / 0.35), 1.6);
        col += (c_white * beam_core * 1.2 + c_cyan * beam_halo * 0.8) * fade;
    }

    let end_fade = 1.0 - pow(max(0.0, (t - 0.90) / 0.09), 1.4);
    return max(vec3<f32>(0.0), col * end_fade);
}

// Effect 7: Retro Analog Laboratory Oscilloscope (rounded CRT bezel + calibration graticule + live AA wave)
fn render_retro_scope(uv: vec2<f32>, t: f32) -> vec3<f32> {
    if t >= 0.99 {
        return vec3<f32>(0.0);
    }
    let px = px_size();
    let aspect = u.params0.x / max(1.0, u.params0.y);
    let q = vec2<f32>((uv.x - 0.5) * aspect, uv.y - 0.5);

    let c_bg = pal_col(vec3<f32>(0.010, 0.024, 0.018));
    let c_grid = pal_col(vec3<f32>(0.08, 0.34, 0.24));
    let c_phos = pal_col(vec3<f32>(0.18, 0.96, 0.62));
    let c_mint = pal_col(vec3<f32>(0.78, 1.0, 0.90));
    let c_echo = pal_col(vec3<f32>(0.08, 0.62, 0.42));

    let bezel_t = clamp(t / 0.30, 0.0, 1.0);
    let bezel_e = 1.0 - pow(1.0 - bezel_t, 3.0);
    let box_b = vec2<f32>(0.46 * aspect * mix(1.08, 0.96, bezel_e), 0.45 * mix(1.08, 0.94, bezel_e));
    let box_r = mix(0.03, 0.088, bezel_e);
    let box_sd = sd_rounded_box(q, box_b, box_r);
    let in_scope = aa_fill(box_sd, px * 1.6);

    var col = vec3<f32>(0.0);
    if in_scope > 0.001 {
        col = c_bg;
        let scene_fade = 1.0 - smoothstep(0.76, 0.92, t);

        // Precision calibration graticule grid + fine center-axis millimeter ticks
        let gx = q.x / 0.14;
        let gy = q.y / 0.14;
        let grid_line = max(
            aa_fill(abs(fract(gx + 0.5) - 0.5) - 0.012, px * 6.5),
            aa_fill(abs(fract(gy + 0.5) - 0.5) - 0.012, px * 6.5),
        );
        let axis_line = max(aa_stroke(q.x, px * 1.2, px * 1.0), aa_stroke(q.y, px * 1.2, px * 1.0));
        let tick_x = aa_fill(abs(fract(q.x / 0.035 + 0.5) - 0.5) - 0.04, px * 20.0) * aa_fill(abs(q.y) - 0.012, px * 1.2);
        let tick_y = aa_fill(abs(fract(q.y / 0.035 + 0.5) - 0.5) - 0.04, px * 20.0) * aa_fill(abs(q.x) - 0.012, px * 1.2);
        col += c_grid * (grid_line * 0.45 + axis_line * 0.72 + max(tick_x, tick_y) * 0.65) * bezel_e * scene_fade;

        // Desktop folds cleanly vertically into the oscilloscope trace
        let fold_t = clamp((t - 0.04) / 0.44, 0.0, 1.0);
        if fold_t < 0.99 {
            let fold_y = max(0.006, 1.0 - pow(fold_t, 1.55));
            let desk_uv = vec2<f32>(uv.x, (uv.y - 0.5) / fold_y + 0.5);
            let d_sd = sd_rounded_box(
                vec2<f32>(q.x, q.y),
                vec2<f32>(box_b.x * 0.96, box_b.y * fold_y * 0.96),
                min(box_r, box_b.y * fold_y * 0.96),
            );
            let d_mask = aa_fill(d_sd, px * 1.6);
            let desk = textureSampleLevel(desktop_tex, desktop_samp, clamp(desk_uv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb;
            let luma = dot(desk, vec3<f32>(0.299, 0.587, 0.114));
            let phos_desk = mix(desk * 0.75, c_phos * luma * 1.2, smoothstep(0.15, 0.75, fold_t));
            col = mix(col, phos_desk, d_mask * (1.0 - smoothstep(0.75, 1.0, fold_t)));
        }

        // Analytically anti-aliased harmonic phosphor waveform with damping amplitude
        let wave_in = smoothstep(0.24, 0.40, t);
        if wave_in > 0.01 {
            let collapse_x = smoothstep(0.78, 0.985, t);
            let span_half = max(0.003, box_b.x * 0.92 * (1.0 - pow(collapse_x, 1.45)));
            let nx = q.x / max(0.001, box_b.x * 0.92);
            let env_x = smoothstep(1.0, 0.58, abs(nx));
            let damp = pow(max(0.0, 1.0 - clamp((t - 0.34) / 0.48, 0.0, 1.0)), 1.5);
            let amp = 0.21 * damp * env_x * wave_in;
            let phase = t * 22.0;

            let w1_y = amp * (sin(q.x * 24.0 - phase) + 0.32 * sin(q.x * 52.0 + phase * 1.6));
            let w1_slope = amp * (24.0 * cos(q.x * 24.0 - phase) + 0.32 * 52.0 * cos(q.x * 52.0 + phase * 1.6));
            let d_wave = abs(q.y - w1_y) / sqrt(1.0 + w1_slope * w1_slope);
            let in_span = aa_fill(abs(q.x) - span_half, px * 2.5);

            // Secondary faint echo trace
            let w2_y = amp * 0.65 * sin(q.x * 24.0 - phase + 0.75);
            let w2_slope = amp * 0.65 * 24.0 * cos(q.x * 24.0 - phase + 0.75);
            let d_echo = abs(q.y - w2_y) / sqrt(1.0 + w2_slope * w2_slope);

            let stroke_w = max(px * 2.0, 0.0045 * (1.0 - 0.3 * collapse_x));
            let trace = aa_fill(d_wave - stroke_w, px * 1.5) * in_span;
            let trace_halo = exp(-pow(d_wave / (stroke_w * 3.2), 2.0)) * in_span;
            let echo = aa_fill(d_echo - stroke_w * 0.6, px * 1.5) * in_span;

            col += c_echo * echo * 0.55 * damp;
            col += c_mint * trace * 1.25 + c_phos * trace_halo * 0.72;

            // Crisp pinpoint center phosphor dot at the end
            if collapse_x > 0.35 {
                let dot_d = length(q);
                let dot_r = max(px * 2.5, 0.022 * (1.0 - 0.65 * collapse_x));
                let p_dot = aa_fill(dot_d - dot_r * 0.45, px * 1.8) + exp(-pow(dot_d / (dot_r * 2.2), 2.0)) * 0.6;
                col += mix(c_phos, c_mint, 0.6) * p_dot * smoothstep(0.35, 0.7, collapse_x);
            }
        }
    }

    // Crisp outer rounded Tektronix glass bezel rim
    let rim_fade = 1.0 - smoothstep(0.84, 0.96, t);
    let bezel_rim = aa_stroke(box_sd, px * 2.0, px * 1.4) * rim_fade;
    col = col * in_scope + c_phos * bezel_rim * 0.72;

    let end_fade = 1.0 - pow(max(0.0, (t - 0.90) / 0.09), 1.45);
    return max(vec3<f32>(0.0), col * end_fade);
}

@fragment
fn fs_main(vin: VsOut) -> @location(0) vec4<f32> {
    let t = clamp(u.params1.x, 0.0, 1.0);
    let effect = i32(round(u.params1.z));
    var col = vec3<f32>(0.0);

    if effect == 0 {
        col = render_black_hole(vin.uv, t);
    } else if effect == 1 {
        col = render_crt(vin.uv, t);
    } else if effect == 2 {
        col = render_matrix(vin.uv, t);
    } else if effect == 3 {
        col = render_glitch(vin.uv, t);
    } else if effect == 4 {
        col = render_supernova(vin.uv, t);
    } else if effect == 5 {
        col = render_minimal_iris(vin.uv, t);
    } else if effect == 6 {
        col = render_retro_arcade(vin.uv, t);
    } else if effect == 7 {
        col = render_retro_scope(vin.uv, t);
    } else {
        col = render_black_hole(vin.uv, t);
    }

    return vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
