//! The app's own sounds: the chime at the end of a phase and the looping
//! ambient background. A worker thread owns the audio device.

use std::num::NonZero;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use pomodoro_core::chime::{Chime, Wave, chime};
use pomodoro_core::settings::{AmbientSound, ChimeSound};
use rodio::buffer::SamplesBuffer;
use rodio::{DeviceSinkBuilder, Source};

const SAMPLE_RATE: u32 = 44_100;

enum Command {
    Chime(ChimeSound, f32),
    Ambient(AmbientSound, f32),
}

/// A handle for asking the sound thread to play things.
#[derive(Clone, Debug)]
pub struct Sound {
    commands: mpsc::Sender<Command>,
}

impl Sound {
    pub fn spawn() -> Self {
        let (commands, inbox) = mpsc::channel();
        thread::Builder::new()
            .name("sound".into())
            .spawn(move || run(&inbox))
            .expect("the sound thread can start");
        Self { commands }
    }

    /// Plays a chime once. `volume` runs from 0 to 1.
    pub fn chime(&self, sound: ChimeSound, volume: f32) {
        let _ = self.commands.send(Command::Chime(sound, volume));
    }

    /// Sets the looping ambient sound and its volume. `Off` stops it.
    pub fn ambient(&self, sound: AmbientSound, volume: f32) {
        let _ = self.commands.send(Command::Ambient(sound, volume));
    }
}

/// Opens the output device and plays a chime too quiet to hear, to confirm
/// that sound works. Returns the device's sample rate.
pub fn check() -> Result<u32, String> {
    let mut sink = DeviceSinkBuilder::open_default_sink().map_err(|error| error.to_string())?;
    sink.log_on_drop(false);
    let samples = chime(ChimeSound::Bell)
        .map(|chime| render_chime(&chime, 0.001))
        .unwrap_or_default();
    let player = rodio::Player::connect_new(sink.mixer());
    player.append(SamplesBuffer::new(
        NonZero::<u16>::MIN,
        NonZero::new(SAMPLE_RATE).expect("non-zero"),
        samples,
    ));
    thread::sleep(Duration::from_millis(200));
    Ok(sink.config().sample_rate().get())
}

fn run(inbox: &mpsc::Receiver<Command>) {
    // The device is opened on first use, so a PC with no speakers still runs.
    let mut device = None;
    let mut ambient: Option<(AmbientSound, rodio::Player)> = None;

    while let Ok(command) = inbox.recv() {
        if device.is_none() {
            device = DeviceSinkBuilder::open_default_sink()
                .map(|mut sink| {
                    sink.log_on_drop(false);
                    sink
                })
                .ok();
        }
        let Some(sink) = &device else { continue };
        match command {
            Command::Chime(sound, volume) => {
                if let Some(samples) = chime(sound).map(|chime| render_chime(&chime, volume)) {
                    let player = rodio::Player::connect_new(sink.mixer());
                    player.append(SamplesBuffer::new(
                        NonZero::<u16>::MIN,
                        NonZero::new(SAMPLE_RATE).expect("non-zero"),
                        samples,
                    ));
                    player.detach();
                }
            }
            Command::Ambient(AmbientSound::Off, _) => {
                if let Some((_, player)) = ambient.take() {
                    fade_out(&player);
                }
            }
            Command::Ambient(sound, volume) => match &ambient {
                Some((current, player)) if *current == sound => player.set_volume(volume),
                _ => {
                    if let Some((_, old)) = ambient.take() {
                        fade_out(&old);
                    }
                    let player = rodio::Player::connect_new(sink.mixer());
                    player.set_volume(volume);
                    player.append(Ambient::new(sound).fade_in(Duration::from_millis(800)));
                    ambient = Some((sound, player));
                }
            },
        }
    }
}

fn fade_out(player: &rodio::Player) {
    let start = player.volume();
    for step in (0..12).rev() {
        player.set_volume(start * step as f32 / 12.0);
        thread::sleep(Duration::from_millis(25));
    }
    player.stop();
}

/// Turns a chime's notes into mono samples. Each note rises quickly and
/// dies away exponentially, like a struck bell.
pub fn render_chime(chime: &Chime, volume: f32) -> Vec<f32> {
    let rate = SAMPLE_RATE as f32;
    let peak = volume.clamp(0.0, 1.0) * chime.peak();
    let mut samples = vec![0.0f32; ((chime.duration() + 0.05) * rate) as usize];
    for tone in chime.tones {
        let start = (tone.at * rate) as usize;
        let length = (tone.length * rate) as usize;
        let attack = 0.02 * rate;
        // Reach one thousandth of the peak by the end of the note.
        let decay = (0.001f32).ln() / (length as f32 - attack).max(1.0);
        for i in 0..length {
            let phase = (i as f32 * tone.frequency / rate).fract();
            let wave = match chime.wave {
                Wave::Sine => (phase * std::f32::consts::TAU).sin(),
                Wave::Triangle => 1.0 - 4.0 * (phase - 0.5).abs(),
                Wave::Square => {
                    if phase < 0.5 {
                        1.0
                    } else {
                        -1.0
                    }
                }
            };
            let envelope = if (i as f32) < attack {
                i as f32 / attack
            } else {
                (decay * (i as f32 - attack)).exp()
            };
            if let Some(sample) = samples.get_mut(start + i) {
                *sample += wave * envelope * peak;
            }
        }
    }
    for sample in &mut samples {
        *sample = sample.clamp(-1.0, 1.0);
    }
    samples
}

/// A small, fast random number generator. Quality is ample for noise.
struct Rng(u32);

impl Rng {
    /// A value from -1 to 1.
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / (u32::MAX as f32 / 2.0) - 1.0
    }

    /// True with the given chance per call.
    fn chance(&mut self, probability: f32) -> bool {
        (self.next() + 1.0) / 2.0 < probability
    }
}

/// One channel of noise with its filter memory.
struct Voice {
    rng: Rng,
    pink: [f32; 3],
    brown: f32,
    /// A crackle or raindrop dying away.
    burst: f32,
    burst_decay: f32,
    low: f32,
}

impl Voice {
    fn new(seed: u32) -> Self {
        Self {
            rng: Rng(seed),
            pink: [0.0; 3],
            brown: 0.0,
            burst: 0.0,
            burst_decay: 0.0,
            low: 0.0,
        }
    }

    fn pink(&mut self) -> f32 {
        // Paul Kellet's economy filter: white noise shaped to fall 3 dB per octave.
        let white = self.rng.next();
        self.pink[0] = 0.99765 * self.pink[0] + white * 0.099_046;
        self.pink[1] = 0.96300 * self.pink[1] + white * 0.296_516_4;
        self.pink[2] = 0.57000 * self.pink[2] + white * 1.052_691_3;
        (self.pink[0] + self.pink[1] + self.pink[2] + white * 0.1848) * 0.2
    }

    fn brown(&mut self) -> f32 {
        self.brown = (self.brown + self.rng.next() * 0.02) * 0.998;
        self.brown * 2.0
    }

    fn sample(&mut self, sound: AmbientSound, swell: f32) -> f32 {
        match sound {
            AmbientSound::Off => 0.0,
            AmbientSound::Pink => self.pink() * 0.6,
            AmbientSound::Brown => self.brown() * 0.6,
            AmbientSound::Rain => {
                // A steady hiss with the rumble removed, plus many small drops.
                let pink = self.pink();
                self.low += (pink - self.low) * 0.02;
                let hiss = (pink - self.low) * (0.45 + 0.2 * swell);
                if self.rng.chance(0.0025) {
                    self.burst = 0.25 + 0.35 * self.rng.next().abs();
                    self.burst_decay = 0.90 + 0.06 * self.rng.next().abs();
                }
                self.burst *= self.burst_decay;
                hiss + self.rng.next() * self.burst * 0.5 + self.brown() * 0.08
            }
            AmbientSound::Vinyl => {
                // Faint hiss, a slow rumble, and the occasional pop.
                if self.rng.chance(0.000_35) {
                    self.burst = 0.3 + 0.6 * self.rng.next().abs();
                    self.burst_decay = 0.6 + 0.3 * self.rng.next().abs();
                }
                self.burst *= self.burst_decay;
                self.pink() * 0.05 + self.brown() * 0.12 + self.rng.next() * self.burst
            }
        }
    }
}

/// An endless stereo stream of the chosen ambient sound.
struct Ambient {
    sound: AmbientSound,
    voices: [Voice; 2],
    frame: u64,
    channel: usize,
}

impl Ambient {
    fn new(sound: AmbientSound) -> Self {
        Self {
            sound,
            voices: [Voice::new(0x9E37_79B9), Voice::new(0x7F4A_7C15)],
            frame: 0,
            channel: 0,
        }
    }
}

impl Iterator for Ambient {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        // The rain slowly gets heavier and lighter, over about 20 seconds.
        let swell = (self.frame as f32 / SAMPLE_RATE as f32 * 0.3).sin();
        let sample = self.voices[self.channel].sample(self.sound, swell);
        self.channel ^= 1;
        if self.channel == 0 {
            self.frame += 1;
        }
        // Round off rare peaks instead of cutting them flat.
        Some(sample.tanh())
    }
}

impl Source for Ambient {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> rodio::ChannelCount {
        NonZero::new(2).expect("non-zero")
    }

    fn sample_rate(&self) -> rodio::SampleRate {
        NonZero::new(SAMPLE_RATE).expect("non-zero")
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chimes_are_audible_and_never_clip() {
        for sound in [ChimeSound::Bell, ChimeSound::Soft, ChimeSound::Digital] {
            let samples = render_chime(&chime(sound).unwrap(), 1.0);
            let peak = samples.iter().fold(0.0f32, |max, s| max.max(s.abs()));
            assert!(peak > 0.1 && peak <= 1.0, "{sound:?} peak {peak}");
            assert!(
                samples.last().unwrap().abs() < 0.01,
                "{sound:?} ends quietly"
            );
        }
    }

    #[test]
    fn zero_volume_is_silent() {
        let samples = render_chime(&chime(ChimeSound::Bell).unwrap(), 0.0);
        assert!(samples.iter().all(|s| *s == 0.0));
    }

    #[test]
    fn ambient_sounds_stay_in_range_and_are_not_silent() {
        for sound in [
            AmbientSound::Rain,
            AmbientSound::Brown,
            AmbientSound::Pink,
            AmbientSound::Vinyl,
        ] {
            let samples: Vec<f32> = Ambient::new(sound).take(SAMPLE_RATE as usize * 4).collect();
            let energy = samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32;
            assert!(samples.iter().all(|s| (-1.0..=1.0).contains(s)));
            assert!(energy > 1e-6, "{sound:?} energy {energy}");
            let clipped = samples.iter().filter(|s| s.abs() >= 0.95).count();
            assert!(
                clipped < samples.len() / 1000,
                "{sound:?} clips {clipped} times"
            );
        }
    }
}
