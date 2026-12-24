//! Listens to what the computer is playing and reduces it to a few numbers
//! the visuals can react to. Nothing is recorded or kept.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

use rodio::cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use rodio::cpal::{self, SampleFormat};

use crate::tokens::motion;

/// Number of frequency bands, from bass to treble.
pub const BANDS: usize = 16;
const WINDOW: usize = 1024;

/// How loud the output is right now, overall and by band, each from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spectrum {
    pub level: f32,
    pub bands: [f32; BANDS],
}

/// Shared view of the latest [`Spectrum`].
#[derive(Clone, Debug, Default)]
pub struct Levels {
    spectrum: Arc<Mutex<Spectrum>>,
    /// The levels as last handed out by [`Levels::eased`], and when.
    eased: Arc<Mutex<(Spectrum, Option<Instant>)>>,
    enabled: Arc<AtomicBool>,
    listening: Arc<AtomicBool>,
}

impl Levels {
    /// Starts listening to the default output device. If that is not
    /// possible the levels simply stay at zero.
    pub fn spawn() -> Self {
        let levels = Self::default();
        let shared = levels.clone();
        let _ = thread::Builder::new().name("levels".into()).spawn(move || {
            let listening = Arc::clone(&shared.listening);
            if let Some(stream) = capture(shared)
                && stream.play().is_ok()
            {
                listening.store(true, Ordering::Relaxed);
                // The stream stops when dropped, so keep this thread alive.
                loop {
                    thread::park();
                }
            }
        });
        levels
    }

    /// Turns analysis on or off. While off, the levels fall to zero.
    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Relaxed);
        if !enabled && let Ok(mut spectrum) = self.spectrum.lock() {
            *spectrum = Spectrum::default();
        }
    }

    /// Whether the output device could be opened for listening.
    pub fn is_listening(&self) -> bool {
        self.listening.load(Ordering::Relaxed)
    }

    pub fn get(&self) -> Spectrum {
        self.spectrum.lock().map(|s| *s).unwrap_or_default()
    }

    /// The levels eased towards the latest heard, so a picture drawn from
    /// them swells and settles instead of jumping with every beat. Call it
    /// once per picture.
    pub fn eased(&self) -> Spectrum {
        let heard = self.get();
        let Ok(mut eased) = self.eased.lock() else {
            return heard;
        };
        let now = Instant::now();
        let passed = eased
            .1
            .map_or(0.0, |last| now.duration_since(last).as_secs_f32());
        // Two shaders ask within the same picture; the second gets the same answer.
        if passed > 0.001 || eased.1.is_none() {
            let ease = 1.0 - (-passed / motion::SOUND_EASE).exp();
            eased.0.level += (heard.level - eased.0.level) * ease;
            for (shown, latest) in eased.0.bands.iter_mut().zip(heard.bands) {
                *shown += (latest - *shown) * ease;
            }
            eased.1 = Some(now);
        }
        eased.0
    }
}

fn capture(levels: Levels) -> Option<cpal::Stream> {
    // On Windows, opening an input stream on an output device captures
    // whatever that device is playing.
    let device = cpal::default_host().default_output_device()?;
    let config = device.default_output_config().ok()?;
    let channels = usize::from(config.channels()).max(1);
    let rate = config.sample_rate() as f32;
    let format = config.sample_format();
    let mut analyser = Analyser::new(rate);
    let mut mono = Vec::with_capacity(WINDOW);

    let mut feed = move |frames: &mut dyn Iterator<Item = f32>| {
        if !levels.enabled.load(Ordering::Relaxed) {
            mono.clear();
            return;
        }
        for sample in frames {
            mono.push(sample);
            if mono.len() == WINDOW {
                let spectrum = analyser.process(&mono);
                if let Ok(mut shared) = levels.spectrum.lock() {
                    *shared = spectrum;
                }
                // Overlap windows by half for smoother motion.
                mono.drain(..WINDOW / 2);
            }
        }
    };
    let on_error = |_| {};
    let stream = match format {
        SampleFormat::F32 => device.build_input_stream(
            config.into(),
            move |data: &[f32], _: &_| {
                feed(
                    &mut data
                        .chunks(channels)
                        .map(|frame| frame.iter().sum::<f32>() / channels as f32),
                );
            },
            on_error,
            None,
        ),
        SampleFormat::I16 => device.build_input_stream(
            config.into(),
            move |data: &[i16], _: &_| {
                feed(&mut data.chunks(channels).map(|frame| {
                    frame.iter().map(|s| f32::from(*s) / 32_768.0).sum::<f32>() / channels as f32
                }));
            },
            on_error,
            None,
        ),
        _ => return None,
    };
    stream.ok()
}

/// Turns windows of samples into smoothed band levels.
pub struct Analyser {
    /// First and last FFT bin of each band.
    ranges: [(usize, usize); BANDS],
    window: Vec<f32>,
    smoothed: Spectrum,
}

impl Analyser {
    pub fn new(sample_rate: f32) -> Self {
        // Bands are spaced evenly in pitch from 40 Hz to 14 kHz.
        let (low, high) = (40.0f32, 14_000.0f32.min(sample_rate / 2.0));
        let edge = |i: usize| low * (high / low).powf(i as f32 / BANDS as f32);
        let bin = |frequency: f32| (frequency * WINDOW as f32 / sample_rate) as usize;
        let mut ranges = [(0, 0); BANDS];
        for (i, range) in ranges.iter_mut().enumerate() {
            let start = bin(edge(i)).clamp(1, WINDOW / 2 - 1);
            let end = bin(edge(i + 1)).clamp(start + 1, WINDOW / 2);
            *range = (start, end);
        }
        let window = (0..WINDOW)
            .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / WINDOW as f32).cos())
            .collect();
        Self {
            ranges,
            window,
            smoothed: Spectrum::default(),
        }
    }

    /// Analyses exactly `WINDOW` samples and returns the smoothed result.
    pub fn process(&mut self, samples: &[f32]) -> Spectrum {
        let mut real: Vec<f32> = samples
            .iter()
            .zip(&self.window)
            .map(|(s, w)| s * w)
            .collect();
        let mut imaginary = vec![0.0f32; WINDOW];
        fft(&mut real, &mut imaginary);

        // Map loudness in decibels onto 0..1, with -60 dB as silence.
        let scale =
            |magnitude: f32| ((20.0 * (magnitude + 1e-9).log10() + 60.0) / 60.0).clamp(0.0, 1.0);
        let rms = (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt();
        // Rise quickly, fall slowly, so beats read clearly without flicker.
        let follow = |current: f32, target: f32| {
            current + (target - current) * if target > current { 0.6 } else { 0.12 }
        };
        self.smoothed.level = follow(self.smoothed.level, scale(rms * 2.0));
        for (band, (start, end)) in self.ranges.iter().enumerate() {
            let peak = (*start..*end)
                .map(|i| (real[i] * real[i] + imaginary[i] * imaginary[i]).sqrt())
                .fold(0.0f32, f32::max);
            let target = scale(peak * 4.0 / WINDOW as f32);
            self.smoothed.bands[band] = follow(self.smoothed.bands[band], target);
        }
        self.smoothed
    }
}

/// In-place fast Fourier transform. The length must be a power of two.
fn fft(real: &mut [f32], imaginary: &mut [f32]) {
    let n = real.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            real.swap(i, j);
            imaginary.swap(i, j);
        }
    }
    let mut length = 2;
    while length <= n {
        let angle = -std::f32::consts::TAU / length as f32;
        let (step_re, step_im) = (angle.cos(), angle.sin());
        for start in (0..n).step_by(length) {
            let (mut w_re, mut w_im) = (1.0f32, 0.0f32);
            for k in 0..length / 2 {
                let (a, b) = (start + k, start + k + length / 2);
                let t_re = real[b] * w_re - imaginary[b] * w_im;
                let t_im = real[b] * w_im + imaginary[b] * w_re;
                real[b] = real[a] - t_re;
                imaginary[b] = imaginary[a] - t_im;
                real[a] += t_re;
                imaginary[a] += t_im;
                (w_re, w_im) = (
                    w_re * step_re - w_im * step_im,
                    w_re * step_im + w_im * step_re,
                );
            }
        }
        length <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(frequency: f32, rate: f32) -> Vec<f32> {
        (0..WINDOW)
            .map(|i| 0.5 * (std::f32::consts::TAU * frequency * i as f32 / rate).sin())
            .collect()
    }

    #[test]
    fn silence_gives_zero() {
        let mut analyser = Analyser::new(48_000.0);
        let spectrum = analyser.process(&[0.0; WINDOW]);
        assert_eq!(spectrum, Spectrum::default());
    }

    #[test]
    fn a_tone_lights_its_own_band() {
        let rate = 48_000.0;
        let loudest = |frequency: f32| {
            let mut analyser = Analyser::new(rate);
            let mut spectrum = Spectrum::default();
            for _ in 0..10 {
                spectrum = analyser.process(&tone(frequency, rate));
            }
            assert!(spectrum.level > 0.5);
            (0..BANDS)
                .max_by(|a, b| spectrum.bands[*a].total_cmp(&spectrum.bands[*b]))
                .unwrap()
        };
        let (bass, mid, treble) = (loudest(100.0), loudest(1000.0), loudest(8000.0));
        assert!(bass < mid && mid < treble, "{bass} {mid} {treble}");
    }

    #[test]
    fn levels_fall_away_after_sound_stops() {
        let mut analyser = Analyser::new(48_000.0);
        for _ in 0..10 {
            analyser.process(&tone(440.0, 48_000.0));
        }
        let mut spectrum = Spectrum::default();
        for _ in 0..80 {
            spectrum = analyser.process(&[0.0; WINDOW]);
        }
        assert!(spectrum.level < 0.01);
    }
}
