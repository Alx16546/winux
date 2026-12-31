use std::f64::consts::TAU;

pub const SAMPLE_RATE: u32 = 44_100;

/// Simple deterministic xorshift64 PRNG for zero-dependency noise synthesis.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    fn next_f64(&mut self) -> f64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x as f64) / (u64::MAX as f64)
    }

    /// Approximate normal distribution centered at 0 with std ~ 1.
    fn next_normal(&mut self) -> f64 {
        let sum = self.next_f64()
            + self.next_f64()
            + self.next_f64()
            + self.next_f64()
            + self.next_f64()
            + self.next_f64();
        (sum - 3.0) * std::f64::consts::SQRT_2
    }
}

fn samples_to_wav(samples: &[f64], sample_rate: u32) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let file_len = 36u32.saturating_add(data_len);
    let mut buf = Vec::with_capacity(44 + data_len as usize);

    // RIFF header
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&file_len.to_le_bytes());
    buf.extend_from_slice(b"WAVE");

    // fmt chunk
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    buf.extend_from_slice(&1u16.to_le_bytes()); // AudioFormat = PCM
    buf.extend_from_slice(&1u16.to_le_bytes()); // NumChannels = 1
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&(sample_rate * 2).to_le_bytes()); // ByteRate
    buf.extend_from_slice(&2u16.to_le_bytes()); // BlockAlign
    buf.extend_from_slice(&16u16.to_le_bytes()); // BitsPerSample

    // data chunk
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        let pcm = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        buf.extend_from_slice(&pcm.to_le_bytes());
    }
    buf
}

fn moving_average_64(input: &[f64]) -> Vec<f64> {
    let n = input.len();
    let mut out = vec![0.0f64; n];
    let mut sum = 0.0f64;
    let win = 64usize;
    let inv = 1.0 / win as f64;
    for i in 0..n {
        sum += input[i];
        if i >= win {
            sum -= input[i - win];
        }
        out[i] = sum * inv;
    }
    out
}

/// Deep gravitational bass sweep, cosmic harmonic swell, and collapse pop.
pub fn generate_black_hole_wav(duration_sec: f32) -> Vec<u8> {
    let dur = (duration_sec as f64).clamp(1.0, 8.0);
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut rng = Rng::new(42);
    let raw_noise: Vec<f64> = (0..n).map(|_| rng.next_normal()).collect();
    let filtered = moving_average_64(&raw_noise);

    let mut samples = Vec::with_capacity(n);
    let mut phase_sub = 0.0f64;
    let mut phase_harm = 0.0f64;
    let inv_sr = 1.0 / SAMPLE_RATE as f64;

    for (i, &noise_val) in filtered.iter().enumerate() {
        let t = i as f64 * inv_sr;
        let u = t / dur;

        let f_sub = 98.0 * 0.32f64.powf(u) + 18.0;
        phase_sub += TAU * f_sub * inv_sr;
        let sub = phase_sub.sin() * (0.48 + 0.25 * (std::f64::consts::PI * u).sin());

        let f_harm = 190.0 + 420.0 * u.powf(2.4);
        phase_harm += TAU * f_harm * inv_sr;
        let harm_env = (std::f64::consts::PI * (u / 0.90).clamp(0.0, 1.0))
            .sin()
            .powf(1.5);
        let shimmer = phase_harm.sin() * (0.12 * harm_env);

        let rumble = noise_val * 1.8 * u.powf(1.1) * (-((u - 0.85).powi(2)) * 28.0).exp();
        let env = (u / 0.12).clamp(0.0, 1.0) * ((0.92 - u) / 0.12).clamp(0.0, 1.0);
        let mixed = (sub + shimmer + rumble) * env;

        let pop_env = (-((u - 0.90) / 0.018).powi(2)).exp();
        let pop = (TAU * 140.0 * t).sin() * pop_env * 0.55;

        samples.push(mixed + pop);
    }

    samples_to_wav(&samples, SAMPLE_RATE)
}

/// Classic CRT television flyback whine + capacitor discharge snap.
pub fn generate_crt_wav(duration_sec: f32) -> Vec<u8> {
    let dur = (duration_sec as f64).clamp(0.8, 6.0);
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut rng = Rng::new(7);
    let mut samples = Vec::with_capacity(n);
    let mut phase = 0.0f64;
    let inv_sr = 1.0 / SAMPLE_RATE as f64;

    for i in 0..n {
        let t = i as f64 * inv_sr;
        let u = t / dur;

        let f_whine = 9600.0 * (-3.2 * u).exp() + 320.0;
        phase += TAU * f_whine * inv_sr;
        let whine = phase.sin() * 0.16 * (-2.1 * u).exp();

        let click = (-((u - 0.42) / 0.008).powi(2)).exp() * (TAU * 220.0 * t).sin() * 0.5;
        let static_tail = rng.next_normal() * 0.06 * (-3.5 * u).exp();

        samples.push(whine + click + static_tail);
    }

    samples_to_wav(&samples, SAMPLE_RATE)
}

/// Supernova implosion swell, relativistic shockwave boom, and crystalline shimmer.
pub fn generate_supernova_wav(duration_sec: f32) -> Vec<u8> {
    let dur = (duration_sec as f64).clamp(1.0, 8.0);
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut rng = Rng::new(2026);
    let raw_noise: Vec<f64> = (0..n).map(|_| rng.next_normal()).collect();
    let filtered = moving_average_64(&raw_noise);

    let mut samples = Vec::with_capacity(n);
    let mut phase_rise = 0.0f64;
    let mut phase_boom = 0.0f64;
    let inv_sr = 1.0 / SAMPLE_RATE as f64;

    for (i, &noise_val) in filtered.iter().enumerate() {
        let t = i as f64 * inv_sr;
        let u = t / dur;

        // Rising tension chirp before blast at u = 0.38
        let rise_u = (u / 0.38).clamp(0.0, 1.0);
        let f_rise = 80.0 + 980.0 * rise_u.powf(2.2);
        phase_rise += TAU * f_rise * inv_sr;
        let rise = if u < 0.40 {
            phase_rise.sin() * 0.28 * rise_u.powf(1.4) * ((0.40 - u) / 0.04).clamp(0.0, 1.0)
        } else {
            0.0
        };

        // Shockwave sub boom starting at u = 0.38
        let boom = if u >= 0.37 {
            let bu = ((u - 0.37) / 0.63).clamp(0.0, 1.0);
            let f_boom = 135.0 * (-3.6 * bu).exp() + 26.0;
            phase_boom += TAU * f_boom * inv_sr;
            let b_env = (-2.6 * bu).exp() * ((u - 0.37) / 0.015).clamp(0.0, 1.0);
            let blast_noise = noise_val * 2.1 * (-3.2 * bu).exp();
            let sparkle = ((TAU * 1320.0 * t).sin() + (TAU * 1980.0 * t).sin())
                * 0.045
                * (-4.0 * bu).exp();
            (phase_boom.sin() * 0.72 + blast_noise + sparkle) * b_env
        } else {
            0.0
        };

        let end_fade = ((1.0 - u) / 0.08).clamp(0.0, 1.0);
        samples.push((rise + boom) * end_fade);
    }

    samples_to_wav(&samples, SAMPLE_RATE)
}

/// Cyberpunk stutter glitch bursts + power-down pitch drop.
pub fn generate_glitch_wav(duration_sec: f32) -> Vec<u8> {
    let dur = (duration_sec as f64).clamp(0.8, 6.0);
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut rng = Rng::new(777);
    let mut samples = Vec::with_capacity(n);
    let mut phase = 0.0f64;
    let inv_sr = 1.0 / SAMPLE_RATE as f64;

    let mut gate = 1.0f64;
    let mut freq = 440.0f64;

    for i in 0..n {
        let t = i as f64 * inv_sr;
        let u = t / dur;

        if i % 1600 == 0 {
            gate = if rng.next_f64() > 0.30 { 1.0 } else { 0.15 };
            let step = (rng.next_f64() * 5.0).floor();
            freq = (180.0 + step * 165.0) * (1.0 - 0.65 * u);
        }

        phase += TAU * freq.max(35.0) * inv_sr;
        let sq = if phase.sin() >= 0.0 { 0.22 } else { -0.22 };
        let buzz = (TAU * (90.0 * (1.0 - 0.5 * u)) * t).sin() * 0.16;
        let static_n = rng.next_normal() * 0.12 * (0.25 + 0.75 * u);
        let env = ((1.0 - u) / 0.12).clamp(0.0, 1.0);

        samples.push((sq * gate + buzz + static_n) * env);
    }

    samples_to_wav(&samples, SAMPLE_RATE)
}

/// Minimalist mechanical optical iris shutter click + warm fifth harmonic chime.
pub fn generate_minimal_iris_wav(duration_sec: f32) -> Vec<u8> {
    let dur = (duration_sec as f64).clamp(1.0, 8.0);
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut rng = Rng::new(31415);
    let mut samples = Vec::with_capacity(n);
    let inv_sr = 1.0 / SAMPLE_RATE as f64;

    for i in 0..n {
        let t = i as f64 * inv_sr;
        let u = t / dur;

        // Crisp subtle shutter click around u = 0.28
        let click_env = (-((u - 0.28) / 0.0045).powi(2)).exp();
        let click = (rng.next_normal() * 0.22 + (TAU * 1850.0 * t).sin() * 0.26) * click_env;

        // Secondary delicate iris blade lock tick near u = 0.78
        let lock_env = (-((u - 0.78) / 0.004).powi(2)).exp();
        let lock = (TAU * 1240.0 * t).sin() * 0.16 * lock_env;

        // Pure warm harmonic fifth chime (C5 + G5) fading smoothly into silence
        let chime_u = (u - 0.12).max(0.0);
        let chime_env = (chime_u / 0.06).clamp(0.0, 1.0)
            * (-chime_u * 3.1).exp()
            * ((0.96 - u) / 0.08).clamp(0.0, 1.0);
        let f1 = 523.25;
        let f2 = 783.99;
        let chime = ((TAU * f1 * t).sin() * 0.24 + (TAU * f2 * t).sin() * 0.14) * chime_env;

        // Soft sub-bass settle
        let sub = (TAU * 130.81 * t).sin() * 0.10 * chime_env;

        samples.push(click + lock + chime + sub);
    }

    samples_to_wav(&samples, SAMPLE_RATE)
}

/// Authentic 1980s vector arcade power-down: descending arpeggio + bass sweep.
pub fn generate_retro_arcade_wav(duration_sec: f32) -> Vec<u8> {
    let dur = (duration_sec as f64).clamp(1.0, 8.0);
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut samples = Vec::with_capacity(n);
    let mut phase_lead = 0.0f64;
    let mut phase_bass = 0.0f64;
    let inv_sr = 1.0 / SAMPLE_RATE as f64;
    let notes = [659.25, 587.33, 523.25, 440.0, 392.0, 329.63, 261.63, 196.0];

    for i in 0..n {
        let t = i as f64 * inv_sr;
        let u = t / dur;

        // Stepped descending retro triangle/pulse arpeggio (0.0 -> 0.72)
        let arp = if u < 0.74 {
            let au = (u / 0.74).clamp(0.0, 0.9999);
            let idx = (au * notes.len() as f64) as usize;
            let step_f = (au * notes.len() as f64).fract();
            let note_freq = notes[idx.min(notes.len() - 1)];
            phase_lead += TAU * note_freq * inv_sr;
            let tri = (2.0 / std::f64::consts::PI) * phase_lead.sin().asin();
            let soft_sq = (phase_lead.sin() * 2.2).tanh() * 0.45;
            let gate = ((1.0 - step_f) * 1.4).clamp(0.0, 1.0) * (step_f / 0.06).clamp(0.0, 1.0);
            (tri * 0.55 + soft_sq * 0.45) * 0.28 * gate
        } else {
            0.0
        };

        // Classic arcade power-down bass pitch sweep
        let f_bass = 220.0 * 0.14f64.powf(u) + 28.0;
        phase_bass += TAU * f_bass * inv_sr;
        let bass_tri = (2.0 / std::f64::consts::PI) * phase_bass.sin().asin();
        let bass_env = (u / 0.05).clamp(0.0, 1.0) * ((0.96 - u) / 0.14).clamp(0.0, 1.0);
        let bass = bass_tri * 0.28 * bass_env;

        samples.push(arp + bass);
    }

    samples_to_wav(&samples, SAMPLE_RATE)
}

/// Precision analog oscilloscope shutdown: damped harmonic sine + soft relay tick.
pub fn generate_retro_scope_wav(duration_sec: f32) -> Vec<u8> {
    let dur = (duration_sec as f64).clamp(1.0, 8.0);
    let n = (SAMPLE_RATE as f64 * dur) as usize;
    let mut rng = Rng::new(1974);
    let mut samples = Vec::with_capacity(n);
    let mut phase = 0.0f64;
    let mut phase_h = 0.0f64;
    let inv_sr = 1.0 / SAMPLE_RATE as f64;

    for i in 0..n {
        let t = i as f64 * inv_sr;
        let u = t / dur;

        // Clean descending sine trace 660 Hz -> 110 Hz
        let f = 660.0 * (110.0 / 660.0f64).powf(u.powf(0.85));
        phase += TAU * f * inv_sr;
        phase_h += TAU * (f * 1.5) * inv_sr;
        let env = (u / 0.05).clamp(0.0, 1.0) * (-u * 2.3).exp() * ((0.96 - u) / 0.08).clamp(0.0, 1.0);
        let tone = (phase.sin() * 0.30 + phase_h.sin() * 0.08) * env;

        // Soft lab relay tick at u ~ 0.78
        let relay_env = (-((u - 0.78) / 0.005).powi(2)).exp();
        let relay = (rng.next_normal() * 0.14 + (TAU * 980.0 * t).sin() * 0.28) * relay_env;

        // Faint analog floor disappearing with power
        let hum = (TAU * 60.0 * t).sin() * 0.04 * (1.0 - u).max(0.0).powi(2);

        samples.push(tone + relay + hum);
    }

    samples_to_wav(&samples, SAMPLE_RATE)
}

#[cfg(target_os = "windows")]
mod win_audio {
    use std::ptr;
    use std::sync::Mutex;
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

    static ACTIVE_WAV: Mutex<Option<Vec<u8>>> = Mutex::new(None);

    pub fn play_wav_async(wav_bytes: Vec<u8>) {
        if wav_bytes.is_empty() {
            return;
        }
        let Ok(mut guard) = ACTIVE_WAV.lock() else {
            return;
        };
        unsafe {
            // Always stop any prior async playback before replacing/dropping the old buffer.
            PlaySoundW(ptr::null(), ptr::null_mut(), 0);
            *guard = Some(wav_bytes);
            if let Some(buf) = guard.as_ref() {
                PlaySoundW(
                    buf.as_ptr() as *const u16,
                    ptr::null_mut(),
                    SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
                );
            }
        }
    }

    pub fn stop_sound() {
        let Ok(mut guard) = ACTIVE_WAV.lock() else {
            return;
        };
        unsafe {
            PlaySoundW(ptr::null(), ptr::null_mut(), 0);
        }
        *guard = None;
    }
}

#[cfg(not(target_os = "windows"))]
mod win_audio {
    pub fn play_wav_async(_wav_bytes: Vec<u8>) {}
    pub fn stop_sound() {}
}

pub fn play_wav_async(wav_bytes: Vec<u8>) {
    win_audio::play_wav_async(wav_bytes);
}

pub fn stop_sound() {
    win_audio::stop_sound();
}
