//! Stereo analysis and per-frame motion from CavaVisualizerPlayer.
use std::f64::consts::TAU;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

pub(super) const RATE: usize = 16_000;
const N: usize = 512;
const CHUNK: usize = N / 2;
pub(super) const CHUNK_BYTES: usize = CHUNK * 4;

type Pair = [f64; 2];
type Samples = [Pair; N];

pub(super) struct Monitor {
    samples: Samples,
    signal: Option<Instant>,
}

impl Monitor {
    pub(super) fn new() -> Self {
        Self {
            samples: [[0.0; 2]; N],
            signal: None,
        }
    }

    pub(super) fn push(&mut self, pcm: &[u8; CHUNK_BYTES], now: Instant) {
        self.samples.copy_within(CHUNK.., 0);
        let mut energy = [0.0; 2];
        for (sample, frame) in self.samples[N - CHUNK..]
            .iter_mut()
            .zip(pcm.chunks_exact(4))
        {
            for ch in 0..2 {
                let i = ch * 2;
                sample[ch] = i16::from_le_bytes([frame[i], frame[i + 1]]) as f64 / 32768.0;
                energy[ch] += sample[ch].abs();
            }
        }
        // A track hard-panned to either side is still a real signal.
        if energy[0].max(energy[1]) / CHUNK as f64 > 0.0004 {
            self.signal = Some(now);
        }
    }

    pub(super) fn latest(&self, now: Instant) -> Option<Samples> {
        self.signal
            .filter(|&t| now.duration_since(t) < Duration::from_millis(600))
            .map(|_| self.samples)
    }
}

fn fft(data: &mut [(f64, f64); N]) {
    static TWIDDLES: OnceLock<[(f64, f64); 9]> = OnceLock::new();
    let twiddles = TWIDDLES.get_or_init(|| {
        std::array::from_fn(|stage| {
            let len = 2usize << stage;
            (-TAU / len as f64).sin_cos()
        })
    });
    for i in 0..N {
        let j = i.reverse_bits() >> (usize::BITS - N.trailing_zeros());
        if i < j {
            data.swap(i, j);
        }
    }
    let mut stage = 0;
    let mut len = 2;
    while len <= N {
        let (sin, cos) = twiddles[stage];
        for block in data.chunks_exact_mut(len) {
            let (left, right) = block.split_at_mut(len / 2);
            let (mut re, mut im) = (1.0, 0.0);
            for (a, b) in left.iter_mut().zip(right) {
                let x = b.0 * re - b.1 * im;
                let y = b.0 * im + b.1 * re;
                *b = (a.0 - x, a.1 - y);
                *a = (a.0 + x, a.1 + y);
                (re, im) = (re * cos - im * sin, re * sin + im * cos);
            }
        }
        stage += 1;
        len *= 2;
    }
}

fn magnitudes(samples: &Samples, ch: usize) -> [f64; N / 2 - 1] {
    static HANN: OnceLock<[f64; N]> = OnceLock::new();
    let window = HANN.get_or_init(|| {
        std::array::from_fn(|i| 0.5 * (1.0 - (TAU * i as f64 / (N - 1) as f64).cos()))
    });
    let mut data = std::array::from_fn(|i| (samples[i][ch] * window[i], 0.0));
    fft(&mut data);
    std::array::from_fn(|i| {
        let (re, im) = data[i + 1]; // Omit DC.
        re.hypot(im) / (N / 2) as f64
    })
}

fn monstercat(bars: &[Pair]) -> Vec<Pair> {
    // Spread each local peak over three neighbouring bars on both sides.
    let mut out = bars.to_vec();
    for (i, bar) in out.iter_mut().enumerate() {
        let first = i.saturating_sub(3);
        for (j, neighbour) in bars[first..(i + 4).min(bars.len())].iter().enumerate() {
            let attenuation = 1.55_f64.powi(i.abs_diff(first + j) as i32);
            for ch in 0..2 {
                bar[ch] = bar[ch].max(neighbour[ch] / attenuation);
            }
        }
    }
    out
}

fn spectrum(samples: &Samples, count: usize, gain_peak: &mut f64, steps: f64) -> Vec<Pair> {
    let channels = [magnitudes(samples, 0), magnitudes(samples, 1)];
    // Logarithmic bins from 45 Hz to 7200 Hz.
    let bin = |i: usize| {
        let hz = 45.0 * 160_f64.powf(i as f64 / count as f64);
        (hz * N as f64 / RATE as f64) as usize
    };
    let mut levels = Vec::with_capacity(count);
    for b in 0..count {
        let start = bin(b);
        let end = bin(b + 1) + 1;
        let boost = 1.0 + b as f64 / count as f64 * 2.4;
        levels.push(std::array::from_fn(|ch| {
            channels[ch][start..end].iter().sum::<f64>() / (end - start) as f64 * boost
        }));
    }
    let mut levels = monstercat(&levels);
    let peak = levels.iter().flatten().copied().fold(0.0, f64::max);
    *gain_peak = if peak > *gain_peak {
        let retained = 0.7_f64.powf(steps);
        *gain_peak * retained + peak * (1.0 - retained)
    } else {
        (*gain_peak * 0.992_f64.powf(steps)).max(0.015)
    };
    for v in levels.iter_mut().flatten() {
        *v = (*v / *gain_peak).powf(0.82).min(1.0);
    }
    levels
}

// The Python player keeps moving during playback even without an output monitor.
fn fallback(count: usize, now: f64) -> Vec<Pair> {
    let mut bars = Vec::with_capacity(count);
    for b in 0..count {
        let x = b as f64 / count as f64;
        let bass = (now * 6.2 + x * 2.5).sin() * 0.5 + 0.5;
        let mid = (now * 11.5 - x * 7.0).sin() * 0.5 + 0.5;
        let treble = (now * 17.3 + x * 15.0).sin() * 0.5 + 0.5;
        let envelope = (-x * 1.4).exp() * 0.55 + 0.35;
        bars.push([
            ((bass * 0.48 + mid * 0.32 + treble * 0.20) * envelope).clamp(0.05, 1.0),
            ((bass * 0.45 + mid * 0.35 + treble * 0.20) * envelope * 0.96).clamp(0.05, 1.0),
        ]);
    }
    monstercat(&bars)
}

#[derive(Default, Clone)]
pub(super) struct Bar {
    pub(super) levels: Pair,
    pub(super) peak: f64,
    velocity: f64,
}

// The Python reference advances once per 25 ms. Integrate its recurrences
// over fractional steps so the motion keeps the same speed at other rates.
struct Motion {
    steps: f64,
    attack: f64,
    release: f64,
    drop: f64,
}

impl Motion {
    fn new(dt: Duration) -> Self {
        let steps = dt.as_secs_f64() / 0.025;
        let release = 0.86_f64.powf(steps);
        Self {
            steps,
            attack: 0.25_f64.powf(steps),
            release,
            // Geometric sum of the offset in level = 0.86 * level - 0.012.
            drop: 0.012 * ((1.0 - release) / (1.0 - 0.86)),
        }
    }
}

impl Bar {
    fn step(&mut self, target: Pair, motion: &Motion) {
        for (level, new) in self.levels.iter_mut().zip(target) {
            *level = if new >= *level {
                *level * motion.attack + new * (1.0 - motion.attack)
            } else {
                (*level * motion.release - motion.drop).max(0.0)
            };
        }
        let current = self.levels[0].max(self.levels[1]);
        if current >= self.peak {
            self.peak = current;
            self.velocity = 0.0;
        } else {
            // The reference increments velocity before moving the peak.
            let n = motion.steps;
            let distance = n * (self.velocity + 0.0022 * (n + 1.0) / 2.0);
            self.peak = (self.peak - distance).max(0.0);
            self.velocity += 0.0022 * n;
        }
    }
}

pub(super) struct Visualizer {
    bars: Vec<Bar>,
    gain_peak: f64,
}

impl Visualizer {
    pub(super) fn new() -> Self {
        Self {
            bars: Vec::new(),
            gain_peak: 0.15,
        }
    }

    pub(super) fn update(
        &mut self,
        count: usize,
        input: Option<&Samples>,
        state: &super::State,
        now: f64,
        dt: Duration,
    ) -> &[Bar] {
        if self.bars.len() != count {
            self.bars = vec![Bar::default(); count];
        }
        if dt.is_zero() {
            return &self.bars;
        }
        let motion = Motion::new(dt);
        let targets = match input {
            _ if state.paused => vec![[0.0; 2]; count],
            Some(samples) => spectrum(samples, count, &mut self.gain_peak, motion.steps),
            None if state.time > 0.0 => fallback(count, now),
            None => vec![[0.0; 2]; count],
        };
        for (bar, target) in self.bars.iter_mut().zip(targets) {
            bar.step(target, &motion);
        }
        &self.bars
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stereo_monitor_rolls_and_expires_silent_frames() {
        let mut monitor = Monitor::new();
        let now = Instant::now();
        let mut data = [0; CHUNK_BYTES];
        data[2..4].copy_from_slice(&(-16384i16).to_le_bytes());
        monitor.push(&data, now);
        let window = monitor.latest(now).unwrap();
        assert_eq!(window[0], [0.0, 0.0]);
        assert_eq!(window[CHUNK], [0.0, -0.5]);
        monitor.push(&[0; CHUNK_BYTES], now + Duration::from_millis(20));
        assert_eq!(
            monitor.latest(now + Duration::from_millis(599)).unwrap()[0],
            [0.0, -0.5]
        );
        assert!(monitor.latest(now + Duration::from_millis(600)).is_none());
    }

    #[test]
    fn stereo_fft_and_agc_match_python_reference() {
        let samples = std::array::from_fn(|i| {
            [
                (TAU * 12.0 * i as f64 / N as f64).sin() * 0.95,
                (TAU * 102.0 * i as f64 / N as f64).sin() * 0.5,
            ]
        });
        let mut peak = 0.15;
        let levels = spectrum(&samples, 12, &mut peak, 1.0);
        assert!((peak - 0.1819269109852963).abs() < 1e-10);
        assert_eq!(levels[4][0], 1.0);
        assert!((levels[5][0] - 0.9826843072544587).abs() < 1e-10);
        assert!((levels[10][1] - 0.21757712687064387).abs() < 1e-10);
        assert!((levels[7][1] - 0.0740282120066092).abs() < 1e-10);
    }

    #[test]
    fn forty_and_sixty_fps_share_attack_gain_decay_and_peak_gravity() {
        let mut reference = Visualizer::new();
        let mut fast = Visualizer::new();
        let tone = std::array::from_fn(|i| [(TAU * 12.0 * i as f64 / N as f64).sin() * 0.95; 2]);
        let silence = [[0.0; 2]; N];
        let state = super::super::State::default();
        // The loudest bin stays saturated throughout the attack. Compare
        // motion at 50 ms intervals, using exact integer nanosecond totals.
        for samples in [&tone, &silence, &silence] {
            for dt in [Duration::from_millis(25); 2] {
                reference.update(12, Some(samples), &state, 0.0, dt);
            }
            for nanos in [16_666_667, 16_666_666, 16_666_667] {
                fast.update(12, Some(samples), &state, 0.0, Duration::from_nanos(nanos));
            }
            fast.update(12, Some(&silence), &state, 0.0, Duration::ZERO);
            assert!((reference.gain_peak - fast.gain_peak).abs() < 1e-12);
            let (a, b) = (&reference.bars[4], &fast.bars[4]);
            assert!(a.levels[0] > 0.0);
            assert!((a.levels[0] - b.levels[0]).abs() < 1e-12);
            assert!((a.peak - b.peak).abs() < 1e-12);
            assert!((a.velocity - b.velocity).abs() < 1e-12);
        }
    }

    #[test]
    fn no_monitor_fallback_matches_python_and_decays_on_pause() {
        let mut visualizer = Visualizer::new();
        let mut state = super::super::State::default();
        let dt = Duration::from_millis(25);
        assert!(visualizer
            .update(12, None, &state, 42.125, dt)
            .iter()
            .all(|bar| bar.peak == 0.0));
        state.time = 0.2;
        let first = visualizer.update(12, None, &state, 42.125, dt)[0].clone();
        assert!((first.levels[0] - 0.43864646061792306 * 0.75).abs() < 1e-10);
        assert!((first.levels[1] - 0.4340770701194642 * 0.75).abs() < 1e-10);
        state.paused = true;
        let paused = &visualizer.update(12, None, &state, 42.15, dt)[0];
        assert_eq!(paused.levels[0], first.levels[0] * 0.86 - 0.012);
        assert_eq!(paused.peak, first.peak - 0.0022);
        assert!(visualizer
            .update(24, None, &state, 42.175, dt)
            .iter()
            .all(|bar| bar.peak == 0.0));
    }
}
