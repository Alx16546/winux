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
