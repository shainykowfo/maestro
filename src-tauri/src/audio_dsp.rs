//! 24-band logarithmic FFT spectrum analyzer with automatic gain control (AGC).
//! Quiet and loud audio produce comparably lively bars; silence decays cleanly to zero.
use rustfft::{num_complex::Complex, FftPlanner};
use std::sync::Arc;

pub const BANDS: usize = 24;
const FFT_SIZE: usize = 1024;
const MIN_FREQ: f32 = 40.0;
const MAX_FREQ: f32 = 16000.0;

pub struct SpectrumAnalyzer {
    fft: Arc<dyn rustfft::Fft<f32>>,
    window: Vec<f32>,
    ring: Vec<f32>,
    ring_pos: usize,
    buf: Vec<Complex<f32>>,
    levels: [f32; BANDS],
    agc_peak: f32,
}

impl SpectrumAnalyzer {
    pub fn new() -> Self {
        let mut planner = FftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(FFT_SIZE);
        // Hann window
        let window: Vec<f32> = (0..FFT_SIZE)
            .map(|i| 0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / (FFT_SIZE as f32 - 1.0)).cos()))
            .collect();
        Self {
            fft,
            window,
            ring: vec![0.0; FFT_SIZE],
            ring_pos: 0,
            buf: vec![Complex { re: 0.0, im: 0.0 }; FFT_SIZE],
            levels: [0.0; BANDS],
            agc_peak: 0.02,
        }
    }

    pub fn push_samples(&mut self, samples: &[f32]) {
        for &s in samples {
            self.ring[self.ring_pos] = s;
            self.ring_pos = (self.ring_pos + 1) % FFT_SIZE;
        }
    }

    /// Compute 24 normalized bars in `0.0..=1.0`.
    pub fn compute(&mut self, sample_rate: u32) -> [f32; BANDS] {
        let sr = sample_rate.max(8000) as f32;
        for i in 0..FFT_SIZE {
            let idx = (self.ring_pos + i) % FFT_SIZE;
            self.buf[i] = Complex { re: self.ring[idx] * self.window[i], im: 0.0 };
        }
        self.fft.process(&mut self.buf);

        let nyquist_bins = FFT_SIZE / 2;
        let max_f = MAX_FREQ.min(sr * 0.48);
        let ratio = (max_f / MIN_FREQ).max(2.0);
        let mut raw = [0.0f32; BANDS];
        let mut frame_max = 0.0f32;

        for b in 0..BANDS {
            let f0 = MIN_FREQ * ratio.powf(b as f32 / BANDS as f32);
            let f1 = MIN_FREQ * ratio.powf((b + 1) as f32 / BANDS as f32);
            let i0 = ((f0 * FFT_SIZE as f32) / sr).floor() as usize;
            let i1 = (((f1 * FFT_SIZE as f32) / sr).ceil() as usize).max(i0 + 1);
            let i0 = i0.clamp(1, nyquist_bins - 1);
            let i1 = i1.clamp(i0 + 1, nyquist_bins);

            let mut sum_sq = 0.0f32;
            for k in i0..i1 {
                let c = self.buf[k];
                sum_sq += c.re * c.re + c.im * c.im;
            }
            let rms = (sum_sq / (i1 - i0) as f32).sqrt() / (FFT_SIZE as f32 * 0.25);
            // Gentle perceptual tilt so highs don't disappear next to bass
            let tilt = 1.0 + (b as f32 / BANDS as f32) * 0.9;
            let v = rms * tilt;
            raw[b] = v;
            if v > frame_max {
                frame_max = v;
            }
        }

        // Silence gate + AGC
        const NOISE_FLOOR: f32 = 0.0004;
        if frame_max < NOISE_FLOOR {
            for l in &mut self.levels {
                *l *= 0.72;
                if *l < 0.008 {
                    *l = 0.0;
                }
            }
            self.agc_peak = (self.agc_peak * 0.98).max(0.015);
            return self.levels;
        }

        // Fast attack, slow decay for AGC peak tracking
        if frame_max > self.agc_peak {
            self.agc_peak = self.agc_peak * 0.55 + frame_max * 0.45;
        } else {
            self.agc_peak = (self.agc_peak * 0.985 + frame_max * 0.015).max(0.002);
        }

        for b in 0..BANDS {
            let norm = (raw[b] / self.agc_peak).clamp(0.0, 1.0).powf(0.75);
            if norm > self.levels[b] {
                self.levels[b] = self.levels[b] * 0.30 + norm * 0.70;
            } else {
                self.levels[b] = self.levels[b] * 0.78 + norm * 0.22;
            }
        }
        self.levels
    }
}

impl Default for SpectrumAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine_wave(freq: f32, amp: f32, sr: u32, len: usize) -> Vec<f32> {
        (0..len)
            .map(|i| amp * (2.0 * std::f32::consts::PI * freq * i as f32 / sr as f32).sin())
            .collect()
    }

    #[test]
    fn silence_decays_to_zero() {
        let mut a = SpectrumAnalyzer::new();
        let loud = sine_wave(440.0, 0.8, 48000, 2048);
        a.push_samples(&loud);
        let b1 = a.compute(48000);
        assert!(b1.iter().any(|&v| v > 0.3));

        let silence = vec![0.0; 2048];
        let mut last = b1;
        for _ in 0..40 {
            a.push_samples(&silence);
            last = a.compute(48000);
        }
        assert!(last.iter().all(|&v| v == 0.0), "expected zeros, got {:?}", last);
    }

    #[test]
    fn agc_matches_quiet_and_loud_signals() {
        let mut quiet = SpectrumAnalyzer::new();
        let mut loud = SpectrumAnalyzer::new();
        let s_quiet = sine_wave(440.0, 0.02, 48000, 2048);
        let s_loud = sine_wave(440.0, 0.80, 48000, 2048);
        let mut bq = [0.0; BANDS];
        let mut bl = [0.0; BANDS];
        for _ in 0..25 {
            quiet.push_samples(&s_quiet);
            bq = quiet.compute(48000);
            loud.push_samples(&s_loud);
            bl = loud.compute(48000);
        }
        let max_q = bq.iter().copied().fold(0.0f32, f32::max);
        let max_l = bl.iter().copied().fold(0.0f32, f32::max);
        assert!(max_q > 0.6, "quiet peak too low: {max_q}");
        assert!(max_l > 0.6, "loud peak too low: {max_l}");
        assert!((max_q - max_l).abs() < 0.2, "AGC mismatch: quiet={max_q} loud={max_l}");
    }

    #[test]
    fn low_and_high_frequencies_hit_distinct_bands() {
        let mut low = SpectrumAnalyzer::new();
        let mut high = SpectrumAnalyzer::new();
        low.push_samples(&sine_wave(100.0, 0.5, 48000, 2048));
        high.push_samples(&sine_wave(6000.0, 0.5, 48000, 2048));
        let bl = low.compute(48000);
        let bh = high.compute(48000);
        let argmax = |arr: &[f32; BANDS]| {
            arr.iter()
                .enumerate()
                .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
                .unwrap()
                .0
        };
        assert!(argmax(&bl) < argmax(&bh), "low band {} should be < high band {}", argmax(&bl), argmax(&bh));
    }
}
