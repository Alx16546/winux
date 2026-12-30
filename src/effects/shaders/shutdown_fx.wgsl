// Winux v1.1 Unified GPU Fragment Shader (WGSL)
// Renders 5 cinematic fullscreen shutdown effects at native resolution (60–240+ FPS):
//   0 = Black Hole (Gargantua relativistic lensing + volumetric turbulent accretion disk)
//   1 = CRT TV Retro (barrel curvature + vertical squash + phosphor beam collapse)
//   2 = Matrix Dissolve (procedural 5x7 bit-packed glyph rain over darkening desktop)
//   3 = Glitch Cyber RGB (chromatic split + horizontal slice tears + blackout static)
//   4 = Supernova Cósmica (implosion compression + relativistic shockwave + embers)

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
    let glow = clamp(1.0 - r * 0.72, 0.0, 1.0);
    var col = vec3<f32>(0.008, 0.008, 0.022) + glow * outer_c * 0.14;

    // Two parallax layers of crisp twinkling stars
    let p1 = uv * vec2<f32>(aspect, 1.0) * 62.0;
    let id1 = floor(p1);
    let f1 = fract(p1) - 0.5;
    let h1 = hash21(id1);
    if h1 > 0.962 {
        let j = vec2<f32>(hash21(id1 + 3.1), hash21(id1 + 7.7)) - 0.5;
        let d = length(f1 - j * 0.65);
        let tw = 0.7 + 0.3 * sin(time_s * 3.0 + h1 * 80.0);
        let bright = smoothstep(0.16, 0.0, d) * tw;
        col += mix(vec3<f32>(0.85, 0.9, 1.0), star_c, 0.55) * bright * 1.15;
    }

    let p2 = uv * vec2<f32>(aspect, 1.0) * 115.0 + vec2<f32>(4.2, 9.8);
    let id2 = floor(p2);
    let f2 = fract(p2) - 0.5;
    let h2 = hash21(id2);
    if h2 > 0.975 {
        let d2 = length(f2);
        let bright2 = smoothstep(0.18, 0.0, d2) * (0.55 + 0.45 * h2);
        col += star_c * bright2 * 0.65;
    }
    return col;
}

fn render_black_hole(uv: vec2<f32>, t: f32) -> vec3<f32> {
    if t >= 0.995 {
        return vec3<f32>(0.0);
    }

    let aspect = u.params0.x / max(1.0, u.params0.y);
    let center = clamp(u.params0.zw, vec2<f32>(0.15), vec2<f32>(0.85));
    let intensity = clamp(u.params1.y, 0.5, 2.0);
    let time_s = u.params1.w;

    let glow_c = pal_col(u.core_glow.xyz);
    let inner_c = pal_col(u.inner_col.xyz);
    let mid_c = pal_col(u.mid_col.xyz);
    let outer_c = pal_col(u.outer_col.xyz);
    let star_c = pal_col(u.star_col.xyz);
    let heat_c = mix(mid_c, inner_c, 0.5);
    let ring_c = mix(inner_c, glow_c, 0.35);

    let d_vec = vec2<f32>((uv.x - center.x) * aspect, uv.y - center.y);
    let r = length(d_vec) + 1e-5;
    let theta = atan2(d_vec.y, d_vec.x);

    var open_e = clamp(t / 0.18, 0.0, 1.0);
    open_e = open_e * open_e * (3.0 - 2.0 * open_e);
    let vortex_t = max(0.0, (t - 0.08) / 0.84);
    let vortex_e = pow(vortex_t, 1.85);
    let collapse_t = max(0.0, (t - 0.78) / 0.22);
    let collapse_e = collapse_t * collapse_t;

    let bh_base = 0.015 + 0.115 * open_e + 0.22 * pow(vortex_t, 1.4);
    let r_bh = bh_base * (1.0 - 0.88 * collapse_e);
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

    let edge_d = min(min(src_uv.x, 1.0 - src_uv.x), min(src_uv.y, 1.0 - src_uv.y));
    let in_bounds = select(0.0, 1.0, edge_d >= 0.0);
    let edge_alpha = clamp(edge_d * 34.0, 0.0, 1.0) * in_bounds;
    let desktop_fade = max(0.0, 1.0 - pow(max(0.0, (t - 0.72) / 0.22), 1.6));

    let clamped_uv = clamp(src_uv, vec2<f32>(0.0), vec2<f32>(1.0));
    let desktop_sample = textureSampleLevel(desktop_tex, desktop_samp, clamped_uv, 0.0).rgb;

    var col = starfield(uv, aspect, r, outer_c, star_c, time_s);

    // Heated inner accretion glow on pulled desktop edge
    let dist_bh = max(0.0, r - r_bh);
    let heat_s = 1.0 / max(0.02, 0.055 + 0.055 * (1.0 - collapse_e));
    let hd = dist_bh * heat_s;
    let heat = (1.0 / (1.0 + hd * hd * 1.8)) * (0.42 + 0.78 * open_e) * (1.0 - 0.84 * collapse_e);
    let heated_desk = desktop_sample * (1.0 - 0.45 * heat) + heat_c * (0.62 * heat);
    col = mix(col, heated_desk, edge_alpha * desktop_fade);

    // Ambient cosmic aura around Gargantua
    let aura_d = r / max(0.08, r_bh * 3.8 + 0.14 * open_e);
    let aura = exp(-aura_d * aura_d * 2.2) * alpha_env;
    col += mix(outer_c, mid_c, 0.45) * aura * 0.42;

    // Tilted Gargantua coordinate frame
    let tilt = -0.18 + 0.06 * sin(t * PI);
    let ct = cos(tilt);
    let st = sin(tilt);
    let rp = vec2<f32>(d_vec.x * ct - d_vec.y * st, d_vec.x * st + d_vec.y * ct);

    // Gravitational Einstein-bent upper & lower arches behind the black hole
    let arch_r = r_bh * 1.18;
    let arch_w = max(0.015, r_bh * 0.28);
    let arch_band = exp(-pow((r - arch_r) / arch_w, 2.0));
    let arch_turb = fbm(vec2<f32>(theta * 5.0 - time_s * 1.4, r * 18.0));
    let arch_mask = smoothstep(0.0, 0.18, abs(rp.y) / max(0.01, r)) * (0.62 + 0.55 * arch_turb);
    col += mix(mid_c, glow_c, arch_band * 0.72) * arch_band * arch_mask * alpha_env * 0.88;

    // Volumetric tilted equatorial accretion disk with turbulent plasma + Doppler beaming
    let disk_r = length(vec2<f32>(rp.x, rp.y * 4.5));
    let disk_ang = atan2(rp.y * 4.5, rp.x);
    let disk_outer = max(0.06, r_bh * 3.1);
    let disk_inner = r_bh * 0.96;
    if disk_r < disk_outer && disk_r > disk_inner * 0.75 {
        let u_d = clamp((disk_r - disk_inner) / max(0.02, disk_outer - disk_inner), 0.0, 1.0);
        let radial = smoothstep(0.0, 0.12, u_d) * pow(max(0.0, 1.0 - u_d), 1.65);
        let swirl_ang = disk_ang + 3.2 / (u_d + 0.25) - time_s * (1.8 + 1.5 * intensity);
        let streak = fbm(vec2<f32>(cos(swirl_ang) * 2.5 + u_d * 6.0, sin(swirl_ang) * 2.5));
        let doppler = 0.72 + 0.45 * clamp(-rp.x / max(0.04, disk_outer * 0.45), -1.0, 1.0);
        let plasma = mix(outer_c, mix(mid_c, glow_c, pow(max(0.0, 1.0 - u_d), 1.8)), clamp(streak * 1.25, 0.0, 1.0));
        let belt_front = smoothstep(-0.01, 0.012, rp.y);
        let disk_strength = radial * (0.55 + 0.95 * streak) * doppler * alpha_env;
        // Foreground belt wraps cleanly in front of event horizon shadow
        col += plasma * disk_strength * mix(0.95, 1.35, belt_front);
    }

    // Spiraling cosmic sparks/debris
    let sp_ang = theta + 4.8 * pow(max(0.0, t), 1.2) + 8.0 * r;
    let sp_cell = vec2<f32>(floor(sp_ang * 7.0), floor(r * 28.0 - t * 14.0));
    let sp_h = hash21(sp_cell);
    if sp_h > 0.955 && r > r_bh * 0.98 {
        let sp_fade = smoothstep(0.99, 0.96, sp_h) * alpha_env;
        let sp_col = mix(inner_c, glow_c, sp_h);
        col += sp_col * (1.0 - sp_fade) * 0.72;
    }

    // Crisp pitch-black event horizon shadow behind the foreground plasma belt
    let front_belt_y = exp(-pow(rp.y / max(0.014, r_bh * 0.16), 2.0));
    let front_belt_x = smoothstep(r_bh * 1.35, r_bh * 0.65, abs(rp.x));
    let front_belt = front_belt_y * front_belt_x * select(0.0, 1.0, abs(rp.x) < disk_outer * 0.9);
    let shadow_mask = smoothstep(r_bh * 0.90, r_bh * 1.02, r);
    col *= mix(shadow_mask, 1.0, clamp(front_belt * 1.25, 0.0, 1.0));

    // Crisp luminous photon ring hugging the event horizon
    let rw = max(0.008, 0.022 * (1.0 - 0.5 * collapse_e));
    let rd = (r - r_bh * 1.02) / rw;
    let photon = (1.0 / (1.0 + rd * rd * 2.8)) * (0.45 + 0.85 * open_e) * (1.0 - 0.78 * collapse_e);
    col += ring_c * photon * 0.95;

    // Brilliant foreground equatorial plasma core streak crossing the black shadow
    let streak_core = exp(-pow((rp.y - r_bh * 0.04) / max(0.007, r_bh * 0.09), 2.0))
        * smoothstep(disk_outer * 0.85, r_bh * 0.4, abs(rp.x));
    col += mix(inner_c, glow_c, 0.75) * streak_core * alpha_env * 0.92;

    // Implosion starburst flash near t = 0.90
    if t > 0.82 && t < 0.985 {
        let flash = pow(max(0.0, sin(((t - 0.82) / 0.165) * PI)), 1.8);
        let fd = r / max(0.05, 0.28 + 0.35 * flash);
        let f_glow = exp(-fd * fd * 3.8) * flash;
        col += mix(inner_c, vec3<f32>(1.0), clamp(f_glow * 1.2, 0.0, 1.0)) * f_glow * 1.65;
    }

    let end_fade = 1.0 - pow(max(0.0, (t - 0.91) / 0.09), 1.4);
    return max(vec3<f32>(0.0), col * end_fade);
}

fn render_crt(uv: vec2<f32>, t: f32) -> vec3<f32> {
    if t >= 0.99 {
        return vec3<f32>(0.0);
    }
    let aspect = u.params0.x / max(1.0, u.params0.y);
    let glow_tint = pal_col(vec3<f32>(0.55, 0.88, 1.0));

    // Gentle analog tube barrel distortion increasing as power drops
    let p = uv - 0.5;
    let barrel = 1.0 + dot(p, p) * (0.08 + 0.25 * t);
    let cuv = p * barrel + 0.5;

    if t < 0.42 {
        let phase = t / 0.42;
        let ease = phase * phase;
        let scale_y = max(0.008, 1.0 - 0.992 * ease);
        let scale_x = 1.0 + 0.04 * ease;
        let suv = vec2<f32>((cuv.x - 0.5) / scale_x + 0.5, (cuv.y - 0.5) / scale_y + 0.5);
        if suv.x < 0.0 || suv.x > 1.0 || suv.y < 0.0 || suv.y > 1.0 {
            return vec3<f32>(0.0);
        }
        var col = textureSampleLevel(desktop_tex, desktop_samp, suv, 0.0).rgb;
        // Phosphor overdrive flash
        col += glow_tint * (0.85 * pow(phase, 1.3));
        // Scanlines
        let scan = 0.72 + 0.28 * sin(uv.y * u.params0.y * 1.57);
        return col * scan;
    } else if t < 0.78 {
        let phase = (t - 0.42) / 0.36;
        let ease = phase * phase;
        let beam_half_w = max(0.008, 0.52 * (1.0 - 0.99 * ease));
        let dx = abs(uv.x - 0.5);
        if dx > beam_half_w + 0.04 {
            return vec3<f32>(0.0);
        }
        let beam_h = 0.004 + 0.007 * (1.0 - ease);
        let dy = abs(uv.y - 0.5);
        let v_glow = exp(-pow(dy / (beam_h * 2.4), 2.0));
        let h_fade = smoothstep(beam_half_w + 0.03, beam_half_w * 0.78, dx);
        let core = exp(-pow(dy / beam_h, 2.0));
        return (glow_tint * v_glow * 0.85 + vec3<f32>(1.0) * core * 1.3) * h_fade;
    } else {
        let phase = (t - 0.78) / 0.22;
        let fade = pow(max(0.0, 1.0 - phase), 2.0);
        let d = length(vec2<f32>((uv.x - 0.5) * aspect, uv.y - 0.5));
        let rad = max(0.008, 0.095 * (1.0 - 0.65 * phase));
        let dot_glow = exp(-pow(d / rad, 2.0) * 2.4) * fade;
        return mix(glow_tint, vec3<f32>(1.0), clamp(dot_glow * 1.35, 0.0, 1.0)) * dot_glow * 1.5;
    }
}

// Procedural 5x7 crisp digital glyph pattern for GPU Matrix rain
fn matrix_glyph_bit(gid: u32, gx: u32, gy: u32) -> f32 {
    if gx >= 5u || gy >= 7u {
        return 0.0;
    }
    let idx = gy * 5u + gx;
    let seed = (gid * 2654435761u) ^ (idx * 2246822519u);
    let bit = ((seed >> 16u) & 3u);
    // Bias strokes for readable blocky katakana/binary silhouette
    let border = select(0.0, 1.0, gx == 0u || gx == 4u || gy == 0u || gy == 3u || gy == 6u);
    if (gid & 3u) == 0u {
        return select(0.0, 1.0, (gx == 2u && gy > 0u && gy < 6u) || (gy == 1u && gx == 1u) || gy == 6u);
    }
    if (gid & 3u) == 1u {
        return select(0.0, 1.0, ((gx == 0u || gx == 4u) && gy > 0u && gy < 6u) || ((gy == 0u || gy == 6u) && gx > 0u && gx < 4u));
    }
    return select(0.0, 1.0, bit > 1u || (border > 0.5 && ((seed >> 20u) & 1u) == 1u));
}

fn render_matrix(uv: vec2<f32>, t: f32) -> vec3<f32> {
    if t >= 0.99 {
        return vec3<f32>(0.0);
    }
    let desk = textureSampleLevel(desktop_tex, desktop_samp, uv, 0.0).rgb;
    let desk_alpha = max(0.0, 1.0 - t * 1.25);
    let tint_bg = pal_col(vec3<f32>(0.0, 0.03, 0.01));
    var col = mix(tint_bg, desk * 0.65, desk_alpha);

    let cols = 84.0;
    let rows = 44.0;
    let cell = vec2<f32>(uv.x * cols, uv.y * rows);
    let col_id = floor(cell.x);
    let row_id = floor(cell.y);
    let local = fract(cell);

    let speed = 0.78 + hash21(vec2<f32>(col_id, 1.7)) * 0.92;
    let delay = hash21(vec2<f32>(col_id, 9.3)) * 0.34;
    let head = max(0.0, (t - delay) * speed) * (rows + 16.0);
    let dist_behind = head - row_id;

    let end_fade = max(0.0, 1.0 - max(0.0, (t - 0.84) / 0.16));
    let green_col = pal_col(vec3<f32>(0.09, 0.88, 0.28));
    let head_col = pal_col(vec3<f32>(0.86, 1.0, 0.88));

    if dist_behind >= 0.0 && dist_behind < 15.0 {
        let gx = u32(clamp(floor(local.x * 6.0), 0.0, 5.0));
        let gy = u32(clamp(floor(local.y * 8.0), 0.0, 7.0));
        let gid = u32(hash21(vec2<f32>(col_id, row_id)) * 97.0 + floor(t * 22.0));
        let lit = matrix_glyph_bit(gid, gx, gy);
        let trail = pow(max(0.0, 1.0 - dist_behind / 15.0), 1.35);
        let is_head = select(0.0, 1.0, dist_behind < 1.0);
        let glyph_c = mix(green_col * trail * 1.15, head_col * 1.35, is_head);
        col += glyph_c * lit * end_fade;
        // Soft phosphor glow around active trail
        col += green_col * trail * 0.12 * end_fade;
    }

    return max(vec3<f32>(0.0), col * end_fade);
}

fn render_glitch(uv: vec2<f32>, t: f32) -> vec3<f32> {
    if t >= 0.99 {
        return vec3<f32>(0.0);
    }
    let step_t = floor(t * 38.0);
    var suv = uv;

    // Horizontal slice tears
    let slice_band = floor(uv.y * 28.0);
    let tear_rnd = hash21(vec2<f32>(slice_band, step_t));
    if tear_rnd > (0.72 - 0.36 * t) {
        let dx = (hash21(vec2<f32>(step_t, slice_band)) - 0.5) * (0.14 + 0.22 * t);
        suv.x = fract(suv.x + dx);
        if tear_rnd > (0.94 - 0.22 * t) {
            return vec3<f32>(0.0);
        }
    }

    // Chromatic RGB split
    let shift = (0.008 + 0.065 * pow(t, 1.6));
    let r = textureSampleLevel(desktop_tex, desktop_samp, clamp(vec2<f32>(suv.x + shift, suv.y), vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).r;
    let g = textureSampleLevel(desktop_tex, desktop_samp, clamp(suv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).g;
    let b = textureSampleLevel(desktop_tex, desktop_samp, clamp(vec2<f32>(suv.x - shift, suv.y), vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).b;
    var col = vec3<f32>(r, g, b);

    // Cyber neon cyan/magenta accents on tear edges
    if tear_rnd > 0.85 {
        col += pal_col(vec3<f32>(0.0, 0.85, 1.0)) * 0.18 * (1.0 - t);
    } else if tear_rnd < 0.08 {
        col += pal_col(vec3<f32>(1.0, 0.1, 0.6)) * 0.15 * (1.0 - t);
    }

    // Digital static blackout
    let noise_p = floor(uv * vec2<f32>(320.0, 180.0)) + step_t * 17.0;
    if hash21(noise_p) < (0.04 + 0.72 * pow(t, 1.9)) {
        col = vec3<f32>(0.0);
    }

    // Neon scanlines
    let scan = 0.82 + 0.18 * sin(uv.y * u.params0.y * 1.05);
    let fade = max(0.0, 1.0 - pow(max(0.0, (t - 0.78) / 0.22), 1.3));
    return max(vec3<f32>(0.0), col * scan * fade);
}

fn render_supernova(uv: vec2<f32>, t: f32) -> vec3<f32> {
    if t >= 0.995 {
        return vec3<f32>(0.0);
    }

    let aspect = u.params0.x / max(1.0, u.params0.y);
    let center = clamp(u.params0.zw, vec2<f32>(0.15), vec2<f32>(0.85));
    let intensity = clamp(u.params1.y, 0.5, 2.0);
    let time_s = u.params1.w;

    let d_vec = vec2<f32>((uv.x - center.x) * aspect, uv.y - center.y);
    let r = length(d_vec) + 1e-5;
    let dir = d_vec / r;
    let theta = atan2(d_vec.y, d_vec.x);

    let c_white = vec3<f32>(1.0, 0.98, 0.95);
    let c_cyan = pal_col(vec3<f32>(0.0, 0.94, 1.0));
    let c_magenta = pal_col(vec3<f32>(1.0, 0.28, 0.60));
    let c_gold = pal_col(vec3<f32>(1.0, 0.72, 0.22));
    let c_deep = pal_col(vec3<f32>(0.04, 0.02, 0.09));

    var col = starfield(uv, aspect, r, c_magenta * 0.5, c_cyan, time_s);

    if t < 0.38 {
        // Phase 1: Gravitational implosion compression into blinding core
        let u1 = t / 0.38;
        let squeeze = pow(u1, 2.2) * (0.55 + 0.35 * intensity);
        let src_r = r * (1.0 + squeeze * 1.45 / (r + 0.35));
        let src_uv = center + vec2<f32>(dir.x * src_r / aspect, dir.y * src_r);
        let in_b = select(0.0, 1.0, src_uv.x >= 0.0 && src_uv.x <= 1.0 && src_uv.y >= 0.0 && src_uv.y <= 1.0);
        let desk = textureSampleLevel(desktop_tex, desktop_samp, clamp(src_uv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb;
        col = mix(col, desk * (1.0 - 0.55 * u1), in_b);

        // Building stellar pinch core
        let core_r = mix(0.28, 0.045, u1);
        let core = exp(-pow(r / core_r, 2.0) * 3.0) * (0.25 + 1.8 * pow(u1, 2.4));
        col += mix(c_cyan, c_white, clamp(core, 0.0, 1.0)) * core;
    } else if t < 0.78 {
        // Phase 2: Relativistic shockwave detonation & volumetric rays
        let u2 = (t - 0.38) / 0.40;
        let shock_r = pow(u2, 0.72) * 1.25;
        let wave_w = 0.08 + 0.06 * u2;
        let wave = exp(-pow((r - shock_r) / wave_w, 2.0));

        // Refracted desktop blast with chromatic dispersion
        let refract = wave * 0.055 * intensity;
        let uv_r = clamp(uv - vec2<f32>(dir.x * refract * 1.35 / aspect, dir.y * refract * 1.35), vec2<f32>(0.0), vec2<f32>(1.0));
        let uv_g = clamp(uv - vec2<f32>(dir.x * refract / aspect, dir.y * refract), vec2<f32>(0.0), vec2<f32>(1.0));
        let uv_b = clamp(uv - vec2<f32>(dir.x * refract * 0.65 / aspect, dir.y * refract * 0.65), vec2<f32>(0.0), vec2<f32>(1.0));
        let desk_refr = vec3<f32>(
            textureSampleLevel(desktop_tex, desktop_samp, uv_r, 0.0).r,
            textureSampleLevel(desktop_tex, desktop_samp, uv_g, 0.0).g,
            textureSampleLevel(desktop_tex, desktop_samp, uv_b, 0.0).b,
        );
        let desk_left = smoothstep(shock_r - 0.06, shock_r + 0.14, r) * (1.0 - 0.7 * u2);
        col = mix(col + c_deep * 0.6, desk_refr, desk_left);

        // Volumetric starburst rays
        let rays = pow(max(0.0, 0.5 + 0.5 * fbm(vec2<f32>(theta * 11.0, u2 * 3.0 - r * 2.0))), 2.2);
        let ray_env = exp(-r * 2.2) * (1.0 - u2) * 1.3;
        col += mix(c_gold, c_cyan, u2) * rays * ray_env;

        // Luminous shockwave shell (magenta inner -> cyan rim -> white peak)
        let shell_col = mix(c_magenta, c_cyan, clamp((r - shock_r + wave_w) / (wave_w * 2.0), 0.0, 1.0));
        col += mix(shell_col, c_white, clamp(wave * 1.15, 0.0, 1.0)) * wave * (1.85 - 0.9 * u2);

        // Initial whiteout flash right after detonation
        let flash = exp(-u2 * 8.5) * exp(-r * 1.5);
        col += c_white * flash * 2.0;
    } else {
        // Phase 3: Drifting glowing supernova embers fading to black
        let u3 = (t - 0.78) / 0.22;
        let fade = pow(max(0.0, 1.0 - u3), 1.6);
        let nebula = fbm(vec2<f32>(uv.x * 5.0 - u3 * 0.4, uv.y * 5.0));
        let ember_glow = exp(-r * 1.8) * nebula * fade;
        col = c_deep * fade * 0.35 + mix(c_magenta, c_cyan, nebula) * ember_glow * 1.1;

        // Crisp embers
        let p = vec2<f32>(theta * 12.0, r * 22.0 - u3 * 6.0);
        let h = hash21(floor(p));
        if h > 0.92 {
            let e_fade = smoothstep(0.92, 0.99, h) * fade;
            col += mix(c_gold, c_white, h) * e_fade * 1.2;
        }
    }

    let end_fade = 1.0 - pow(max(0.0, (t - 0.91) / 0.09), 1.4);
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
    } else {
        col = render_supernova(vin.uv, t);
    }

    return vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
